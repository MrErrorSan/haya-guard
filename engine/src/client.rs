//! How the window, the watcher and setup talk to the service.
use crate::proto::{Refusal, Reply, Request, PIPE};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::time::Duration;

fn options() -> std::fs::OpenOptions {
    let mut o = File::options();
    o.read(true).write(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::access_mode(&mut o, crate::win::pipe::CLIENT_ACCESS);
    o
}

/// One connection. Keep it open from `Ask` to `Confirm`; dropping it cancels the wait.
pub struct Client {
    out: File,
    lines: BufReader<File>,
}

impl Client {
    pub fn connect() -> io::Result<Self> {
        let c = Self::connect_to(PIPE)?;
        // Only the installed service may answer. A debug build also talks to examples/rehearsal.rs.
        #[cfg(windows)]
        if !cfg!(debug_assertions) && !crate::win::install::is_service(&c.out) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(c)
    }

    pub fn connect_to(name: &str) -> io::Result<Self> {
        const PIPE_BUSY: i32 = 231;
        for _ in 0..40 {
            match options().open(name) {
                Ok(out) => {
                    return Ok(Client {
                        lines: BufReader::new(out.try_clone()?),
                        out,
                    })
                }
                Err(e) if e.raw_os_error() == Some(PIPE_BUSY) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::NotFound.into())
    }

    pub fn call(&mut self, r: &Request) -> io::Result<Reply> {
        let mut text = serde_json::to_string(r)?;
        text.push('\n');
        self.out.write_all(text.as_bytes())?;
        let mut line = String::new();
        self.lines.read_line(&mut line)?;
        if line.is_empty() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&line)?)
    }
}

/// One request on its own connection.
pub fn call(r: &Request) -> io::Result<Reply> {
    Client::connect()?.call(r)
}

/// For requests that answer with `Ok` or a refusal.
pub fn tell(r: &Request) -> Result<(), Refusal> {
    match call(r) {
        Ok(Reply::Ok) => Ok(()),
        Ok(Reply::Refused(why)) => Err(why),
        _ => Err(Refusal::Failed),
    }
}
