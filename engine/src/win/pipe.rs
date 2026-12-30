//! The service's side of the named pipe. One thread per connection; closing the connection cancels its wait.
use super::wide;
use crate::core::Session;
use crate::proto::{Reply, Request};
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, OpenProcess, OpenProcessToken, OpenThreadToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

const MAX_LINE: usize = 64 * 1024;
/// Someone could open many connections to keep others out. Each sign-in session has its own share, and administrators
/// always get in, so that the person in charge can still uninstall.
const MAX_PER_SESSION: usize = 16;
const MAX_CLIENTS: usize = 128;
/// Longer than the longest wait and the time to confirm it.
const MAX_IDLE: Duration = Duration::from_secs(1200);
const MAX_FIRST: Duration = Duration::from_secs(5);

/// What a client may do: read and write, but not create a second pipe with this name and pose as the service.
pub const CLIENT_ACCESS: u32 = 0x0012_019B;
/// SYSTEM, administrators and whoever created the pipe: everything. People signed in to this PC: `CLIENT_ACCESS`.
const ACCESS: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12019b;;;IU)";

/// SAFETY: `token` is a live token with TOKEN_QUERY. It is closed here.
unsafe fn elevated(token: HANDLE) -> bool {
    let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut n = 0;
    let ok = GetTokenInformation(
        token,
        TokenElevation,
        (&mut e as *mut TOKEN_ELEVATION).cast(),
        size_of::<TOKEN_ELEVATION>() as u32,
        &mut n,
    );
    CloseHandle(token);
    ok != 0 && e.TokenIsElevated != 0
}

/// Only decides who gets in first. What someone may do is decided by `is_admin`.
pub fn is_elevated(pid: u32) -> bool {
    // SAFETY: each handle is closed once.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return false;
        }
        let mut token = std::ptr::null_mut();
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut token) != 0;
        CloseHandle(p);
        ok && elevated(token)
    }
}

/// Waits until there is something to read. False when the other end closed or stayed silent too long.
fn has_more(pipe: HANDLE, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    let mut pause = 1;
    loop {
        let mut n = 0;
        // SAFETY: a live pipe handle and a plain out-parameter.
        let ok = unsafe {
            PeekNamedPipe(
                pipe,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut n,
                std::ptr::null_mut(),
            ) != 0
        };
        if !ok || n > 0 {
            return ok;
        }
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(pause));
        pause = (pause * 2).min(50);
    }
}

/// Is the program at the other end running as administrator?
fn is_admin(pipe: HANDLE) -> bool {
    // SAFETY: a live pipe handle; the token is closed once, and the thread always returns to its own identity.
    unsafe {
        if ImpersonateNamedPipeClient(pipe) == 0 {
            return false;
        }
        let mut token = std::ptr::null_mut();
        let opened = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) != 0;
        if RevertToSelf() == 0 {
            std::process::abort(); // never go on under someone else's identity
        }
        if !opened {
            return false;
        }
        elevated(token)
    }
}

/// The next line. None when the other end closed, stayed silent too long, or sent something that can't be a request.
fn next_line(pipe: &mut std::fs::File, held: &mut Vec<u8>, limit: Duration) -> Option<Vec<u8>> {
    // The rest of a line has to follow at once
    let mut limit = if held.is_empty() { limit } else { MAX_FIRST };
    loop {
        if let Some(i) = held.iter().position(|b| *b == b'\n') {
            return Some(held.drain(..=i).collect());
        }
        if held.len() > MAX_LINE || !has_more(pipe.as_raw_handle(), limit) {
            return None;
        }
        limit = MAX_FIRST;
        let mut part = [0u8; 4096];
        let n = pipe.read(&mut part).ok().filter(|n| *n > 0)?;
        held.extend(&part[..n]);
    }
}

fn talk(mut out: std::fs::File, mut s: Session, answer: &dyn Fn(&mut Session, Request) -> Reply) {
    let mut held = vec![];
    let mut first = true;
    loop {
        let Some(line) = next_line(&mut out, &mut held, if first { MAX_FIRST } else { MAX_IDLE }) else {
            return;
        };
        if first {
            // Windows can tell who is calling only after something was read
            s.admin = is_admin(out.as_raw_handle());
            first = false;
        }
        let Ok(r) = serde_json::from_slice(&line) else { return };
        let mut text = serde_json::to_string(&answer(&mut s, r)).unwrap_or_default();
        text.push('\n');
        if out.write_all(text.as_bytes()).is_err() {
            return;
        }
    }
}

/// Serves until the process ends.
pub fn serve(name: &str, answer: impl Fn(&mut Session, Request) -> Reply + Send + Sync + 'static) -> std::io::Error {
    let (name, access) = (wide(name), wide(ACCESS));
    let answer = Arc::new(answer);
    let clients: Arc<Mutex<Vec<u32>>> = Arc::default(); // the session of each
    let mut sd = std::ptr::null_mut();
    // SAFETY: the descriptor Windows allocates is used until the process ends, so it is never freed.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            access.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return std::io::Error::last_os_error();
    }
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    loop {
        // SAFETY: NUL-terminated name and live security attributes. The handle goes to a File, which closes it.
        let file = unsafe {
            let h = CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | first,
                PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                8192,
                8192,
                0,
                &sa,
            );
            if h == INVALID_HANDLE_VALUE {
                return std::io::Error::last_os_error();
            }
            first = 0;
            let connected = ConnectNamedPipe(h, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED;
            let file = std::fs::File::from_raw_handle(h);
            if !connected {
                continue;
            }
            file
        };
        let (mut session, mut pid) = (0, 0);
        // SAFETY: a live pipe handle and plain out-parameters.
        unsafe {
            GetNamedPipeClientSessionId(file.as_raw_handle(), &mut session);
            GetNamedPipeClientProcessId(file.as_raw_handle(), &mut pid);
        }
        let is_watcher = super::process::path_of(pid).is_some_and(|p| {
            p.to_string_lossy()
                .eq_ignore_ascii_case(&super::host::watcher_path().to_string_lossy())
        });
        {
            let mut all = clients.lock().unwrap();
            let own = all.iter().filter(|s| **s == session).count();
            if (own >= MAX_PER_SESSION || all.len() >= MAX_CLIENTS) && !is_watcher && !is_elevated(pid) {
                continue;
            }
            all.push(session);
        }
        let (answer, clients) = (answer.clone(), clients.clone());
        std::thread::spawn(move || {
            let mut s = Session::default();
            s.watcher_in = is_watcher.then_some(session);
            talk(file, s, &*answer);
            let mut all = clients.lock().unwrap();
            if let Some(i) = all.iter().position(|s| *s == session) {
                all.swap_remove(i);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;
    use crate::config::{Code, Config};
    use crate::core::{Core, Host, Opinions};
    use crate::proto::{GuardState, Refusal, Weaken};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    struct Quiet;
    impl Host for Quiet {
        fn status(&self) -> (Vec<GuardState>, u32) {
            (vec![], 3)
        }
        fn save(&mut self, _: &Config) -> bool {
            true
        }
        fn repair(&mut self) {}
        fn opinions(&self, _: &str) -> Opinions {
            Opinions {
                safety: None,
                family: vec![],
            }
        }
        fn new_code(&self, _: &str) -> Option<Code> {
            None
        }
        fn code_matches(&self, _: &str, _: &Code) -> bool {
            false
        }
    }

    /// If this breaks, the window can't reach the service, or closing the window no longer cancels an uninstall.
    #[test]
    fn a_wait_belongs_to_its_connection() {
        let name = format!(r"\\.\pipe\HayaGuardTest-{}", std::process::id());
        let (core, skipped) = (
            Mutex::new(Core::new(Config::default(), Quiet)),
            Arc::new(Mutex::new(Duration::ZERO)),
        );
        let (n, skip) = (name.clone(), skipped.clone());
        std::thread::spawn(move || {
            serve(&n, move |s, r| {
                core.lock()
                    .unwrap()
                    .handle(s, r, Instant::now() + *skip.lock().unwrap())
                    .0
            })
        });

        let uninstall = Request::Ask {
            what: Weaken::Uninstall,
            code: None,
        };
        let mut a = Client::connect_to(&name).unwrap();
        let mut b = Client::connect_to(&name).unwrap();
        assert_eq!(
            a.call(&Request::Status).unwrap(),
            Reply::Status {
                guards: vec![],
                closed_apps: 3
            }
        );
        // An ordinary client can't add a pipe of its own under this name
        const CREATE_PIPE_INSTANCE: u32 = 4;
        assert_eq!(CLIENT_ACCESS & CREATE_PIPE_INSTANCE, 0);
        // Idle connections use up a share, and never all of them
        let idle: Vec<_> = (0..40).map(|_| Client::connect_to(&name)).collect();
        assert_eq!(b.call(&Request::Confirm).unwrap(), Reply::Refused(Refusal::NotAsked));
        drop(idle);
        std::thread::sleep(Duration::from_millis(300)); // until their places are free
                                                        // Half a request keeps nobody waiting, and two in one go are both answered
        let mut raw = std::fs::File::options().read(true).write(true).open(&name).unwrap();
        raw.write_all(b"\"confirm\"\n\"confirm\"\n\"conf").unwrap();
        let (mut got, start) = (String::new(), Instant::now());
        let _ = raw.read_to_string(&mut got);
        assert_eq!(got.lines().count(), 2);
        assert!(start.elapsed() < MAX_FIRST * 2);
        assert_eq!(a.call(&uninstall).unwrap(), Reply::Wait(300));
        assert_eq!(a.call(&Request::Confirm).unwrap(), Reply::Refused(Refusal::TooSoon));
        *skipped.lock().unwrap() = Duration::from_secs(301);
        assert_eq!(b.call(&Request::Confirm).unwrap(), Reply::Refused(Refusal::NotAsked));
        assert_eq!(a.call(&Request::Confirm).unwrap(), Reply::Ok);
        // Without administrator rights even an approved removal is refused. GitHub's PCs have them
        let removal = match is_elevated(std::process::id()) {
            true => Reply::Ok,
            false => Reply::Refused(Refusal::NotAllowed),
        };
        assert_eq!(a.call(&Request::Remove).unwrap(), removal);
    }
}
