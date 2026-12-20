use std::collections::VecDeque;
use std::fs::File;
#[cfg(unix)]
use std::io::Read;
use std::io::Write;
#[cfg(unix)]
use std::os::fd::{FromRawFd, RawFd};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Child;
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::sync::mpsc::Sender;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[cfg(unix)]
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug)]
pub enum Incoming {
    Message(Value),
    Closed,
}

#[derive(Debug, thiserror::Error)]
pub enum PipeError {
    #[error("couldn't start the browser: {0}")]
    Launch(std::io::Error),
    #[error("the browser closed its DevTools pipe")]
    Closed,
    #[error("the browser didn't answer {0} in time")]
    Timeout(String),
    #[error("the browser refused {method}: {message}")]
    Refused { method: String, message: String },
    #[error("couldn't write to the browser: {0}")]
    Write(std::io::Error),
}

pub struct DevtoolsPipe {
    child: Child,
    to_browser: File,
    incoming: Receiver<Incoming>,
    pending: VecDeque<Value>,
    next_id: u64,
}

pub fn split_frames(buffer: &mut Vec<u8>) -> Vec<Value> {
    let mut frames = Vec::new();
    while let Some(end) = buffer.iter().position(|byte| *byte == 0) {
        let frame: Vec<u8> = buffer.drain(..=end).collect();
        if let Ok(value) = serde_json::from_slice::<Value>(&frame[..frame.len() - 1]) {
            frames.push(value);
        }
    }
    frames
}

#[cfg(unix)]
fn pipe_pair() -> std::io::Result<(RawFd, RawFd)> {
    let mut fds = [0 as RawFd; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut high = [0 as RawFd; 2];
    for (index, fd) in fds.iter().enumerate() {
        let moved = unsafe { libc::fcntl(*fd, libc::F_DUPFD_CLOEXEC, 10) };
        unsafe { libc::close(*fd) };
        if moved < 0 {
            return Err(std::io::Error::last_os_error());
        }
        high[index] = moved;
    }
    Ok((high[0], high[1]))
}

#[cfg(unix)]
fn read_loop(mut from_browser: File, sender: Sender<Incoming>) {
    let mut buffer = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        match from_browser.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.len() > MAX_MESSAGE_BYTES {
                    break;
                }
                for frame in split_frames(&mut buffer) {
                    if sender.send(Incoming::Message(frame)).is_err() {
                        return;
                    }
                }
            }
        }
    }
    let _ = sender.send(Incoming::Closed);
}

impl DevtoolsPipe {
    #[cfg(not(unix))]
    pub fn launch(_binary: &Path, _args: &[String]) -> Result<Self, PipeError> {
        Err(PipeError::Launch(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "signing in through another browser works only on macOS and Linux for now",
        )))
    }

    #[cfg(unix)]
    pub fn launch(binary: &Path, args: &[String]) -> Result<Self, PipeError> {
        let (browser_reads, we_write) = pipe_pair().map_err(PipeError::Launch)?;
        let (we_read, browser_writes) = pipe_pair().map_err(PipeError::Launch)?;
        let mut command = Command::new(binary);
        command
            .args(args)
            .arg("--remote-debugging-pipe")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            command.pre_exec(move || {
                if libc::dup2(browser_reads, 3) < 0 || libc::dup2(browser_writes, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let spawned = command.spawn();
        unsafe {
            libc::close(browser_reads);
            libc::close(browser_writes);
        }
        let child = match spawned {
            Ok(child) => child,
            Err(error) => {
                unsafe {
                    libc::close(we_write);
                    libc::close(we_read);
                }
                return Err(PipeError::Launch(error));
            }
        };
        let to_browser = unsafe { File::from_raw_fd(we_write) };
        let from_browser = unsafe { File::from_raw_fd(we_read) };
        let (sender, incoming) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("passkey-sign-in-devtools".into())
            .spawn(move || read_loop(from_browser, sender))
            .map_err(PipeError::Launch)?;
        Ok(Self {
            child,
            to_browser,
            incoming,
            pending: VecDeque::new(),
            next_id: 0,
        })
    }

    pub fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, PipeError> {
        self.next_id += 1;
        let id = self.next_id;
        let mut message =
            serde_json::to_vec(&json!({ "id": id, "method": method, "params": params }))
                .unwrap_or_default();
        message.push(0);
        self.to_browser
            .write_all(&message)
            .map_err(PipeError::Write)?;
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.incoming.recv_timeout(left) {
                Ok(Incoming::Message(value))
                    if value.get("id").and_then(Value::as_u64) == Some(id) =>
                {
                    if let Some(error) = value.get("error") {
                        return Err(PipeError::Refused {
                            method: method.to_owned(),
                            message: error
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown error")
                                .to_owned(),
                        });
                    }
                    return Ok(value.get("result").cloned().unwrap_or(Value::Null));
                }
                Ok(Incoming::Message(value)) => self.pending.push_back(value),
                Ok(Incoming::Closed) | Err(RecvTimeoutError::Disconnected) => {
                    return Err(PipeError::Closed);
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(PipeError::Timeout(method.to_owned()));
                }
            }
        }
    }

    pub fn next_event(&mut self, timeout: Duration) -> Result<Option<Value>, PipeError> {
        if let Some(event) = self.pending.pop_front() {
            return Ok(Some(event));
        }
        match self.incoming.recv_timeout(timeout) {
            Ok(Incoming::Message(value)) => Ok(Some(value)),
            Ok(Incoming::Closed) | Err(RecvTimeoutError::Disconnected) => Err(PipeError::Closed),
            Err(RecvTimeoutError::Timeout) => Ok(None),
        }
    }

    pub fn close(mut self, grace: Duration) {
        let _ = self.call("Browser.close", json!({}), grace);
        let deadline = Instant::now() + grace;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for DevtoolsPipe {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_split_on_nul_and_keep_a_partial_tail() {
        let mut buffer = b"{\"id\":1}\0{\"method\":\"Target.targetDestroyed\"}\0{\"id\":".to_vec();
        let frames = split_frames(&mut buffer);
        assert_eq!(
            frames,
            vec![
                json!({ "id": 1 }),
                json!({ "method": "Target.targetDestroyed" })
            ]
        );
        assert_eq!(buffer, b"{\"id\":".to_vec());
        buffer.extend_from_slice(b"2}\0");
        assert_eq!(split_frames(&mut buffer), vec![json!({ "id": 2 })]);
        assert!(buffer.is_empty());
    }

    #[test]
    fn a_frame_that_is_not_json_is_dropped() {
        let mut buffer = b"not json\0{\"id\":3}\0".to_vec();
        assert_eq!(split_frames(&mut buffer), vec![json!({ "id": 3 })]);
    }
}
