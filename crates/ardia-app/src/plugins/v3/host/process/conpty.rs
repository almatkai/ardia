use std::fs::File;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use parking_lot::Mutex;
use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, STARTUPINFOW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

use super::Launch;
use super::command::{command_line, environment, wide};

pub struct Terminal {
    console: Mutex<Option<HPCON>>,
}

pub struct Started {
    pub terminal: Terminal,
    pub root: Root,
    pub input: File,
    pub output: File,
}

pub struct Root {
    process: OwnedHandle,
    thread: OwnedHandle,
    pub pid: u32,
}

fn failed(what: &str) -> String {
    format!("{what} ({})", std::io::Error::last_os_error())
}

fn size(cols: u16, rows: u16) -> COORD {
    let side = |value: u16| i16::try_from(value.max(1)).unwrap_or(i16::MAX);
    COORD {
        X: side(cols),
        Y: side(rows),
    }
}

fn pipe() -> Result<(OwnedHandle, OwnedHandle), String> {
    let mut read = std::ptr::null_mut();
    let mut write = std::ptr::null_mut();
    if unsafe { CreatePipe(&raw mut read, &raw mut write, std::ptr::null(), 0) } == 0 {
        return Err(failed("couldn't open the terminal's pipes"));
    }
    Ok(unsafe {
        (
            OwnedHandle::from_raw_handle(read),
            OwnedHandle::from_raw_handle(write),
        )
    })
}

impl Terminal {
    fn open(
        cols: u16,
        rows: u16,
        input: &OwnedHandle,
        output: &OwnedHandle,
    ) -> Result<Self, String> {
        let mut console: HPCON = 0;
        let opened = unsafe {
            CreatePseudoConsole(
                size(cols, rows),
                input.as_raw_handle(),
                output.as_raw_handle(),
                0,
                &raw mut console,
            )
        };
        if opened < 0 {
            return Err(format!("couldn't open a terminal (0x{opened:08x})"));
        }
        Ok(Terminal {
            console: Mutex::new(Some(console)),
        })
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        let console = self.console.lock();
        let Some(console) = *console else {
            return Err("the process already exited".into());
        };
        let resized = unsafe { ResizePseudoConsole(console, size(cols, rows)) };
        if resized < 0 {
            return Err(format!("couldn't resize the terminal (0x{resized:08x})"));
        }
        Ok(())
    }

    pub fn close(&self) {
        let Some(console) = self.console.lock().take() else {
            return;
        };
        let close = move || unsafe { ClosePseudoConsole(console) };
        if std::thread::Builder::new()
            .name("close-terminal".into())
            .spawn(close)
            .is_err()
        {
            unsafe { ClosePseudoConsole(console) };
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.close();
    }
}

impl Root {
    pub fn handle(&self) -> &OwnedHandle {
        &self.process
    }

    pub fn resume(&self) -> bool {
        unsafe { ResumeThread(self.thread.as_raw_handle()) != u32::MAX }
    }

    pub fn kill(&self) {
        unsafe {
            TerminateProcess(self.process.as_raw_handle(), 1);
        }
    }

    pub fn wait(&self) -> Option<i32> {
        let mut code = 0u32;
        let process = self.process.as_raw_handle();
        let exited = unsafe {
            WaitForSingleObject(process, INFINITE) == WAIT_OBJECT_0
                && GetExitCodeProcess(process, &raw mut code) != 0
        };
        exited.then_some(code as i32)
    }
}

struct Attributes {
    list: Vec<usize>,
}

impl Attributes {
    fn new(console: HPCON) -> Result<Self, String> {
        let mut bytes = 0usize;
        unsafe {
            InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &raw mut bytes);
        }
        let mut list = vec![0usize; bytes.div_ceil(size_of::<usize>()).max(1)];
        let made = unsafe {
            InitializeProcThreadAttributeList(list.as_mut_ptr().cast(), 1, 0, &raw mut bytes)
        };
        if made == 0 {
            return Err(failed("couldn't prepare the terminal"));
        }
        let mut attributes = Attributes { list };
        let set = unsafe {
            UpdateProcThreadAttribute(
                attributes.list.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                console as *const core::ffi::c_void,
                size_of::<HPCON>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if set == 0 {
            return Err(failed("couldn't attach the terminal"));
        }
        Ok(attributes)
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.list.as_mut_ptr().cast()) };
    }
}

pub fn start(launch: &Launch<'_>, cols: u16, rows: u16) -> Result<Started, String> {
    let mut command = command_line(launch.program, launch.args)?;
    let mut added = launch.env.to_vec();
    added.push(("TERM".to_owned(), "xterm-256color".to_owned()));
    let block = environment(std::env::vars_os(), &added);
    let folder = launch.cwd.map(|cwd| wide(cwd.as_os_str()));
    let (console_input, input) = pipe()?;
    let (output, console_output) = pipe()?;
    let terminal = Terminal::open(cols, rows, &console_input, &console_output)?;
    let console = terminal.console.lock().unwrap_or_default();
    let mut attributes = Attributes::new(console)?;
    let startup = STARTUPINFOEXW {
        StartupInfo: STARTUPINFOW {
            cb: size_of::<STARTUPINFOEXW>() as u32,
            dwFlags: STARTF_USESTDHANDLES,
            hStdInput: INVALID_HANDLE_VALUE,
            hStdOutput: INVALID_HANDLE_VALUE,
            hStdError: INVALID_HANDLE_VALUE,
            ..STARTUPINFOW::default()
        },
        lpAttributeList: attributes.list.as_mut_ptr().cast(),
    };
    let mut made = PROCESS_INFORMATION::default();
    let started = unsafe {
        CreateProcessW(
            command.application.as_ptr(),
            command.line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT,
            block.as_ptr().cast(),
            folder
                .as_ref()
                .map_or(std::ptr::null(), |folder| folder.as_ptr()),
            (&raw const startup).cast(),
            &raw mut made,
        )
    };
    if started == 0 {
        return Err(failed("it couldn't start"));
    }
    let root = unsafe {
        Root {
            process: OwnedHandle::from_raw_handle(made.hProcess),
            thread: OwnedHandle::from_raw_handle(made.hThread),
            pid: made.dwProcessId,
        }
    };
    Ok(Started {
        terminal,
        root,
        input: File::from(input),
        output: File::from(output),
    })
}
