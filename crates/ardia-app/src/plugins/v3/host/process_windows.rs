#[path = "process/windows_command.rs"]
mod command;
#[path = "process/conpty.rs"]
mod conpty;

use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::WriteFile;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::JobObjects as job;
use windows_sys::Win32::System::Threading::{
    CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateEventW, INFINITE,
    OpenThread, ResumeThread, SetEvent, THREAD_SUSPEND_RESUME, WaitForMultipleObjects,
};

pub const PATH_SEPARATOR: char = ';';
pub const LAUNCHABLE: &[&str] = &[".com", ".exe", ".bat", ".cmd"];
pub const DEFAULT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

pub fn launchable_extensions(pathext: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for listed in pathext.split(';').map(str::trim) {
        let lower = listed.to_ascii_lowercase();
        if LAUNCHABLE.contains(&lower.as_str()) && !found.contains(&lower) {
            found.push(lower);
        }
    }
    if found.is_empty() {
        return LAUNCHABLE.iter().map(|ext| (*ext).to_owned()).collect();
    }
    found
}

pub fn extensions_for(command: &str, pathext: &str) -> Vec<String> {
    let launchable = launchable_extensions(pathext);
    let named = Path::new(command)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            LAUNCHABLE
                .iter()
                .any(|known| known[1..].eq_ignore_ascii_case(ext))
        });
    if named {
        vec![String::new()]
    } else {
        launchable
    }
}

pub fn extensions(command: &str) -> Vec<String> {
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| DEFAULT_PATHEXT.to_owned());
    extensions_for(command, &pathext)
}

pub struct Launch<'a> {
    pub program: &'a Path,
    pub args: &'a [String],
    pub cwd: Option<&'a Path>,
    pub env: &'a [(String, String)],
    pub pty: Option<(u16, u16)>,
}

enum Root {
    Piped(Child),
    Terminal(conpty::Root),
}

impl Root {
    fn wait(self) -> Option<i32> {
        match self {
            Root::Piped(mut child) => child.wait().ok().and_then(|status| status.code()),
            Root::Terminal(root) => root.wait(),
        }
    }
}

pub struct Tree {
    job: OwnedHandle,
    terminal: Option<conpty::Terminal>,
    child: Mutex<Option<Root>>,
    status: Mutex<Option<(Option<i32>, Option<i32>)>>,
    reaped: AtomicBool,
}

impl Tree {
    fn active(&self) -> u32 {
        let mut info: job::JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        let ok = unsafe {
            job::QueryInformationJobObject(
                self.job.as_raw_handle(),
                job::JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                std::mem::size_of_val(&info) as u32,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { 0 } else { info.ActiveProcesses }
    }

    pub fn terminate(&self) {
        self.kill();
    }

    pub fn kill(&self) {
        if self.active() > 0 {
            unsafe {
                job::TerminateJobObject(self.job.as_raw_handle(), 1);
            }
        }
    }

    pub fn exited(&self) -> bool {
        self.reaped.load(Ordering::Acquire) && self.active() == 0
    }

    pub fn wait(&self) -> (Option<i32>, Option<i32>) {
        let taken = self.child.lock().take();
        if let Some(root) = taken {
            *self.status.lock() = Some((root.wait(), None));
            self.reaped.store(true, Ordering::Release);
            if let Some(terminal) = &self.terminal {
                terminal.close();
            }
        }
        self.status.lock().unwrap_or((None, None))
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        self.terminal
            .as_ref()
            .ok_or("only a pty process can be resized")?
            .resize(cols, rows)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        self.kill();
    }
}

fn manual_event() -> std::io::Result<OwnedHandle> {
    let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if event.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(event) })
}

#[derive(Clone)]
pub struct StdinWaker {
    live: Arc<Mutex<Option<usize>>>,
    closing: Arc<OwnedHandle>,
}

impl StdinWaker {
    fn new() -> std::io::Result<Self> {
        Ok(StdinWaker {
            live: Arc::default(),
            closing: Arc::new(manual_event()?),
        })
    }

    pub fn wake(&self) {
        unsafe {
            SetEvent(self.closing.as_raw_handle());
        }
        let live = self.live.lock();
        if let Some(handle) = *live {
            unsafe {
                CancelIoEx(handle as RawHandle, std::ptr::null());
            }
        }
    }
}

fn write_until_closed(
    pipe: RawHandle,
    done: RawHandle,
    closing: RawHandle,
    buf: &[u8],
) -> std::io::Result<usize> {
    let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
    let mut overlapped = OVERLAPPED {
        hEvent: done,
        ..OVERLAPPED::default()
    };
    let started = unsafe {
        WriteFile(
            pipe,
            buf.as_ptr(),
            len,
            std::ptr::null_mut(),
            &raw mut overlapped,
        )
    };
    if started == 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
            return Err(error);
        }
    }
    let waits = [done, closing];
    let woke = unsafe { WaitForMultipleObjects(2, waits.as_ptr(), 0, INFINITE) };
    if woke != WAIT_OBJECT_0 {
        unsafe {
            CancelIoEx(pipe, &raw const overlapped);
        }
    }
    let mut written = 0u32;
    let finished = unsafe { GetOverlappedResult(pipe, &raw const overlapped, &mut written, 1) };
    if finished == 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_OPERATION_ABORTED as i32) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "its stdin was closed",
            ));
        }
        return Err(error);
    }
    Ok(written as usize)
}

struct CancellableStdin {
    pipe: Option<ChildStdin>,
    done: OwnedHandle,
    closed: Arc<AtomicBool>,
    waker: StdinWaker,
}

impl CancellableStdin {
    fn new(pipe: ChildStdin, closed: Arc<AtomicBool>, waker: StdinWaker) -> std::io::Result<Self> {
        let done = manual_event()?;
        *waker.live.lock() = Some(pipe.as_raw_handle() as usize);
        Ok(CancellableStdin {
            pipe: Some(pipe),
            done,
            closed,
            waker,
        })
    }

    fn pipe(&mut self) -> std::io::Result<&mut ChildStdin> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "its stdin was closed",
            ));
        }
        self.pipe
            .as_mut()
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::BrokenPipe))
    }
}

impl Write for CancellableStdin {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let done = self.done.as_raw_handle();
        let closing = self.waker.closing.as_raw_handle();
        let pipe = self.pipe()?.as_raw_handle();
        write_until_closed(pipe, done, closing, buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.pipe()?.flush()
    }
}

impl Drop for CancellableStdin {
    fn drop(&mut self) {
        self.waker.live.lock().take();
        self.pipe.take();
    }
}

pub struct Spawned {
    pub pid: u32,
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdin_closed: Arc<AtomicBool>,
    pub stdin_waker: StdinWaker,
    pub stdout: Box<dyn Read + Send>,
    pub stderr: Option<Box<dyn Read + Send>>,
    pub tree: Tree,
}

fn create_job() -> Result<OwnedHandle, String> {
    let handle = unsafe { job::CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if handle.is_null() {
        return Err(format!(
            "couldn't create a job object ({})",
            std::io::Error::last_os_error()
        ));
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut limits: job::JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = job::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let set = unsafe {
        job::SetInformationJobObject(
            handle.as_raw_handle(),
            job::JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        )
    };
    if set == 0 {
        return Err(format!(
            "couldn't configure the job object ({})",
            std::io::Error::last_os_error()
        ));
    }
    Ok(handle)
}

fn resume_threads(pid: u32) -> usize {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return 0;
    }
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
    let mut resumed = 0;
    let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == pid {
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
            if !thread.is_null() {
                if unsafe { ResumeThread(thread) } != u32::MAX {
                    resumed += 1;
                }
                unsafe {
                    CloseHandle(thread);
                }
            }
        }
        more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
    }
    unsafe {
        CloseHandle(snapshot);
    }
    resumed
}

fn spawn_in_terminal(launch: &Launch<'_>, cols: u16, rows: u16) -> Result<Spawned, String> {
    let tree_job = create_job()?;
    let stdin_waker =
        StdinWaker::new().map_err(|error| format!("couldn't set up its stdin ({error})"))?;
    let started = conpty::start(launch, cols, rows)?;
    let root = started.root;
    let assigned = unsafe {
        job::AssignProcessToJobObject(tree_job.as_raw_handle(), root.handle().as_raw_handle())
    };
    if assigned == 0 {
        let error = std::io::Error::last_os_error();
        root.kill();
        return Err(format!("couldn't hold it in a job object ({error})"));
    }
    if !root.resume() {
        root.kill();
        return Err("couldn't resume it".into());
    }
    Ok(Spawned {
        pid: root.pid,
        stdin: Some(Box::new(started.input)),
        stdin_closed: Arc::new(AtomicBool::new(false)),
        stdin_waker,
        stdout: Box::new(started.output),
        stderr: None,
        tree: Tree {
            job: tree_job,
            terminal: Some(started.terminal),
            child: Mutex::new(Some(Root::Terminal(root))),
            status: Mutex::new(None),
            reaped: AtomicBool::new(false),
        },
    })
}

pub fn spawn(launch: &Launch<'_>) -> Result<Spawned, String> {
    if let Some((cols, rows)) = launch.pty {
        return spawn_in_terminal(launch, cols, rows);
    }
    let tree_job = create_job()?;
    let mut command = Command::new(launch.program);
    command
        .args(launch.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    if let Some(cwd) = launch.cwd {
        command.current_dir(cwd);
    }
    for (key, value) in launch.env {
        command.env(key, value);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("it couldn't start ({error})"))?;
    let assigned =
        unsafe { job::AssignProcessToJobObject(tree_job.as_raw_handle(), child.as_raw_handle()) };
    if assigned == 0 {
        let error = std::io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("couldn't hold it in a job object ({error})"));
    }
    if resume_threads(child.id()) == 0 {
        unsafe {
            job::TerminateJobObject(tree_job.as_raw_handle(), 1);
        }
        let _ = child.wait();
        return Err("couldn't resume it".into());
    }
    let stdin_closed = Arc::new(AtomicBool::new(false));
    let prepared = StdinWaker::new().and_then(|waker| {
        let stdin = match child.stdin.take() {
            Some(pipe) => Some(Box::new(CancellableStdin::new(
                pipe,
                Arc::clone(&stdin_closed),
                waker.clone(),
            )?) as Box<dyn Write + Send>),
            None => None,
        };
        Ok((waker, stdin))
    });
    let (stdin_waker, stdin) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            unsafe {
                job::TerminateJobObject(tree_job.as_raw_handle(), 1);
            }
            let _ = child.wait();
            return Err(format!("couldn't set up its stdin ({error})"));
        }
    };
    let stdout: Box<dyn Read + Send> = match child.stdout.take() {
        Some(pipe) => Box::new(pipe),
        None => Box::new(std::io::empty()),
    };
    let stderr = child
        .stderr
        .take()
        .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>);
    Ok(Spawned {
        pid: child.id(),
        stdin,
        stdin_closed,
        stdin_waker,
        stdout,
        stderr,
        tree: Tree {
            job: tree_job,
            terminal: None,
            child: Mutex::new(Some(Root::Piped(child))),
            status: Mutex::new(None),
            reaped: AtomicBool::new(false),
        },
    })
}

pub fn is_executable(path: &Path) -> bool {
    path.is_file()
}

pub fn login_path() -> Option<String> {
    std::env::var("PATH").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pathext_decides_which_extensions_windows_can_launch() {
        assert_eq!(
            launchable_extensions(".COM;.EXE;.BAT;.CMD;.VBS;.JS;.WSF;.MSC"),
            vec![".com", ".exe", ".bat", ".cmd"]
        );
        assert_eq!(
            launchable_extensions(".CMD;.EXE;.cmd"),
            vec![".cmd", ".exe"]
        );
        assert_eq!(
            launchable_extensions(""),
            vec![".com", ".exe", ".bat", ".cmd"]
        );
        assert_eq!(extensions_for("tool.cmd", DEFAULT_PATHEXT), vec![""]);
        assert_eq!(extensions_for("Node.EXE", DEFAULT_PATHEXT), vec![""]);
        assert_eq!(extensions_for("tool.exe", ".CMD"), vec![""]);
        assert_eq!(extensions_for("tool.bat", ".EXE"), vec![""]);
        assert_eq!(
            extensions_for("tool", DEFAULT_PATHEXT),
            vec![".com", ".exe", ".bat", ".cmd"]
        );
        assert_eq!(
            extensions_for("tool.v2", DEFAULT_PATHEXT),
            vec![".com", ".exe", ".bat", ".cmd"]
        );
    }

    #[test]
    fn an_npm_shim_folder_resolves_to_the_cmd_and_never_the_shell_script() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("tool"), "#!/bin/sh\n").unwrap();
        std::fs::write(dir.path().join("tool.cmd"), "@echo off\r\n").unwrap();
        std::fs::write(dir.path().join("only"), "#!/bin/sh\n").unwrap();
        let path = dir.path().to_string_lossy().into_owned();
        assert_eq!(
            super::super::resolve_program("tool", &path, None),
            Some(dir.path().join("tool.cmd"))
        );
        assert_eq!(
            super::super::resolve_program("tool.cmd", &path, None),
            Some(dir.path().join("tool.cmd"))
        );
        assert_eq!(super::super::resolve_program("only", &path, None), None);
        let explicit = dir.path().join("tool");
        assert_eq!(
            super::super::resolve_program(&explicit.to_string_lossy(), &path, None),
            Some(dir.path().join("tool.cmd"))
        );
    }

    #[test]
    fn killing_the_job_ends_the_child_and_its_children() {
        let comspec =
            std::env::var("ComSpec").unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".into());
        let spawned = spawn(&Launch {
            program: Path::new(&comspec),
            args: &["/C".to_owned(), "ping -n 30 127.0.0.1 > NUL".to_owned()],
            cwd: None,
            env: &[],
            pty: None,
        })
        .expect("cmd starts");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while spawned.tree.active() < 2 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(spawned.tree.active() >= 1);
        spawned.tree.kill();
        let (code, _) = spawned.tree.wait();
        assert_eq!(code, Some(1));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !spawned.tree.exited() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(spawned.tree.exited(), "no process of the job is left");
    }

    fn in_terminal(script: &str) -> Spawned {
        let comspec =
            std::env::var("ComSpec").unwrap_or_else(|_| "C:\\Windows\\System32\\cmd.exe".into());
        spawn(&Launch {
            program: Path::new(&comspec),
            args: &[
                "/D".to_owned(),
                "/Q".to_owned(),
                "/K".to_owned(),
                script.to_owned(),
            ],
            cwd: None,
            env: &[("ARDIA_PTY_TEST".to_owned(), "from-env".to_owned())],
            pty: Some((100, 30)),
        })
        .expect("cmd starts in a terminal")
    }

    struct Screen {
        chunks: std::sync::mpsc::Receiver<String>,
        seen: String,
    }

    impl Screen {
        fn of(mut stdout: Box<dyn Read + Send>) -> Self {
            let (send, chunks) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut buffer = [0u8; 4096];
                while let Ok(read) = stdout.read(&mut buffer) {
                    let text = String::from_utf8_lossy(&buffer[..read]).into_owned();
                    if read == 0 || send.send(text).is_err() {
                        break;
                    }
                }
            });
            Screen {
                chunks,
                seen: String::new(),
            }
        }

        fn wait_for(&mut self, text: &str) {
            while !self.seen.contains(text) {
                match self.chunks.recv_timeout(std::time::Duration::from_secs(20)) {
                    Ok(chunk) => self.seen.push_str(&chunk),
                    Err(error) => panic!("{text:?} never showed ({error}): {:?}", self.seen),
                }
            }
        }

        fn wait_for_end(&mut self) {
            while let Ok(chunk) = self.chunks.recv_timeout(std::time::Duration::from_secs(20)) {
                self.seen.push_str(&chunk);
            }
            assert_eq!(
                self.chunks.try_recv(),
                Err(std::sync::mpsc::TryRecvError::Disconnected),
                "the terminal's output ends with the process"
            );
        }
    }

    #[test]
    fn a_terminal_process_takes_typing_resizes_and_reports_its_exit() {
        let spawned = in_terminal("echo ready-%ARDIA_PTY_TEST%");
        let mut screen = Screen::of(spawned.stdout);
        let mut stdin = spawned.stdin.expect("a terminal takes input");
        screen.wait_for("ready-from-env");
        spawned.tree.resize(132, 40).expect("it resizes");
        stdin.write_all(b"mode con\r").unwrap();
        screen.wait_for("132");
        stdin.write_all(b"exit 7\r").unwrap();
        assert_eq!(spawned.tree.wait(), (Some(7), None));
        screen.wait_for_end();
        assert!(spawned.tree.resize(80, 24).is_err());
    }

    #[test]
    fn killing_a_terminal_process_ends_everything_it_started() {
        let spawned = in_terminal("ping -n 30 127.0.0.1");
        let mut screen = Screen::of(spawned.stdout);
        screen.wait_for("127.0.0.1");
        spawned.tree.kill();
        assert_eq!(spawned.tree.wait(), (Some(1), None));
        screen.wait_for_end();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !spawned.tree.exited() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(spawned.tree.exited(), "no process of the job is left");
    }

    #[test]
    fn a_batch_file_in_a_terminal_gets_its_arguments_as_plain_text() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("a tool.cmd");
        std::fs::write(&script, "@echo off\r\necho one=%1\r\necho two=%2\r\n").unwrap();
        let spawned = spawn(&Launch {
            program: &script,
            args: &["x&echo hacked".to_owned(), "%ARDIA_PTY_TEST%".to_owned()],
            cwd: Some(dir.path()),
            env: &[("ARDIA_PTY_TEST".to_owned(), "from-env".to_owned())],
            pty: Some((100, 30)),
        })
        .expect("the batch file starts in a terminal");
        let mut screen = Screen::of(spawned.stdout);
        screen.wait_for("two=");
        assert_eq!(spawned.tree.wait(), (Some(0), None));
        screen.wait_for_end();
        assert!(
            screen.seen.contains("one=\"x&echo hacked\""),
            "{:?}",
            screen.seen
        );
        assert!(
            screen.seen.contains("%ARDIA_PTY_TEST%"),
            "{:?}",
            screen.seen
        );
    }
}
