//! The background service. It has no stop button: it ends only for an update, an approved removal, or shutdown.
use super::host::{opinions, WinHost};
use super::{data_dir, install, log, pipe, updates};
use crate::client;
use crate::config::{Config, KEPT};
use crate::core::{site_to_check, After, Core, Session};
use crate::proto::{Reply, Request, PIPE};
use crate::{dns, rules::guards};
use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_service::service::*;
use windows_service::service_control_handler::{register, ServiceControlHandlerResult};
use windows_service::{define_windows_service, service_dispatcher};

pub const NAME: &str = "HayaGuard";

define_windows_service!(ffi_main, service_main);

pub fn run() -> windows_service::Result<()> {
    service_dispatcher::start(NAME, ffi_main)
}

enum Event {
    /// The network or the signed-in people changed: check now.
    Check,
    End,
}

fn status(state: ServiceState, accept: ServiceControlAccept) -> ServiceStatus {
    ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: accept,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::from_secs(10),
        process_id: None,
    }
}

fn service_main(_: Vec<OsString>) {
    let (tx, rx) = channel();
    let from_windows = tx.clone();
    let handle = register(NAME, move |c| match c {
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        ServiceControl::Shutdown => {
            let _ = from_windows.send(Event::End);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::SessionChange(_) => {
            let _ = from_windows.send(Event::Check);
            ServiceControlHandlerResult::NoError
        }
        _ => ServiceControlHandlerResult::NotImplemented,
    });
    let Ok(handle) = handle else { return };
    let accept = ServiceControlAccept::SHUTDOWN | ServiceControlAccept::SESSION_CHANGE;
    let _ = handle.set_service_status(status(ServiceState::Running, accept));
    if let Err(e) = work(tx, rx) {
        log(&format!("service: {e}"));
        // Not reporting "stopped" makes Windows restart the service
        std::process::exit(1);
    }
    let _ = handle.set_service_status(status(ServiceState::Stopped, ServiceControlAccept::empty()));
}

fn work(tx: Sender<Event>, rx: std::sync::mpsc::Receiver<Event>) -> std::io::Result<()> {
    let dir = data_dir();
    let config = match Config::load_from(&dir) {
        Ok(c) => c,
        // A new version that can't read the settings doesn't run, so setup goes back to the old one and its settings
        Err(e) if install::is_updating().unwrap_or(false) => return Err(e),
        Err(e) => {
            // Keep the damaged file for a look, and protect with the defaults
            log(&format!("settings: {e}"));
            let _ = std::fs::rename(dir.join("config.json"), dir.join("config.damaged.json"));
            Config::default()
        }
    };
    let host = WinHost::open(&dir, &config)?;
    let core = Arc::new(Mutex::new(Core::new(config, host)));
    let ending = Arc::new(AtomicBool::new(false));

    // Filters first, so that the first check already uses one that answers
    core.lock().unwrap().host.apply();

    let (c, end, stop) = (core.clone(), tx.clone(), ending.clone());
    std::thread::spawn(move || {
        let answer = move |s: &mut Session, r: Request| {
            // Before locking: the filters can take seconds to answer
            let heard = site_to_check(&r).map(|site| (site.clone(), opinions(&site)));
            let mut core = c.lock().unwrap();
            core.heard = heard;
            if let Some(session) = s.watcher_in {
                core.host.heard_from_watcher(session);
            }
            let (reply, after) = core.handle(s, r, Instant::now());
            drop(core);
            if after != After::Nothing {
                stop.store(true, Ordering::SeqCst);
                let end = end.clone();
                // The reply goes out first
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = end.send(Event::End);
                });
            }
            reply
        };
        let answer = Arc::new(answer);
        // The guards go on without it, so a taken name is no reason to end
        loop {
            let a = answer.clone();
            log(&format!("pipe: {}", pipe::serve(PIPE, move |s, r| a(s, r))));
            std::thread::sleep(Duration::from_secs(5));
        }
    });
    // The guards are in place, so an update may stop this service from here on. Not while a setup is still at work: this
    // may be the new version, and starting the updater writes down that it works, which is for the setup to find out.
    let c = core.clone();
    std::thread::spawn(move || {
        while install::is_updating().unwrap_or(false) {
            std::thread::sleep(Duration::from_secs(1));
        }
        // The settings were read, so the copy for an interrupted update has done its work. Later it would be out of date
        let _ = std::fs::remove_file(data_dir().join(KEPT));
        let answers = matches!(client::call(&Request::Version), Ok(Reply::Version(_)));
        let updating = updates::Updating::start(answers);
        c.lock().unwrap().host.updating = Some(updating);
    });
    // Only in a build for tests/restore-test.ps1: a version that runs for a moment and then crashes
    if option_env!("HAYA_TEST_CRASH").is_some() {
        std::thread::sleep(Duration::from_secs(3));
        std::process::exit(1);
    }
    std::thread::spawn(move || loop {
        // SAFETY: with two NULLs this waits until an address changes.
        let e = unsafe {
            windows_sys::Win32::NetworkManagement::IpHelper::NotifyAddrChange(std::ptr::null_mut(), std::ptr::null())
        };
        if e != 0 {
            std::thread::sleep(Duration::from_secs(5));
        }
        if tx.send(Event::Check).is_err() {
            return;
        }
    });
    let (c, moved) = (core.clone(), Arc::new(AtomicBool::new(false)));
    let new_network = moved.clone();
    std::thread::spawn(move || {
        let mut misses = 0;
        loop {
            // Outside the lock: asking the filters can take seconds
            let works: Vec<bool> = guards().family.iter().map(dns::works).collect();
            let up = works.contains(&true);
            // The network answers but no filter does, twice in a row: it lets nothing else out
            let own = if up {
                vec![]
            } else {
                c.lock().unwrap().host.network_dns()
            };
            let answers = |s: &String| dns::ask(s, &guards().reachable_name, Duration::from_secs(2)).is_some();
            misses = if !up && own.iter().any(answers) { misses + 1 } else { 0 };
            let mut core = c.lock().unwrap();
            let next = dns::pick(core.host.filter(), &works);
            core.host.use_filter(next);
            if up || misses >= 2 {
                core.host.use_network_dns((!up).then_some(own));
            }
            drop(core);
            for _ in 0..if up { 60 } else { 5 } {
                std::thread::sleep(Duration::from_secs(1));
                if new_network.swap(false, Ordering::SeqCst) {
                    break;
                }
            }
        }
    });

    let mut last = Instant::now();
    loop {
        let mut now = false;
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Event::End) | Err(RecvTimeoutError::Disconnected) => {
                // Names must not depend on this one network while nobody is there to change it back
                core.lock().unwrap().host.use_network_dns(None);
                return Ok(());
            }
            Ok(Event::Check) => {
                now = true;
                moved.store(true, Ordering::SeqCst);
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if ending.load(Ordering::SeqCst) {
            continue;
        }
        let mut core = core.lock().unwrap();
        core.host.close_bypass_apps();
        core.host.keep_watcher();
        if now || last.elapsed() >= Duration::from_secs(10) {
            core.host.apply();
            last = Instant::now();
            if !install::task_exists() {
                install::ensure_task();
            }
        }
    }
}

/// Tells Windows' DNS client that its rules changed.
pub fn notify_dns_client() {
    use super::wide;
    use windows_sys::Win32::System::Services::*;
    let name = wide("Dnscache");
    // SAFETY: NUL-terminated name; both handles are closed once.
    unsafe {
        let m = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if m.is_null() {
            return;
        }
        let s = OpenServiceW(m, name.as_ptr(), SERVICE_PAUSE_CONTINUE);
        if !s.is_null() {
            let mut st: SERVICE_STATUS = std::mem::zeroed();
            ControlService(s, SERVICE_CONTROL_PARAMCHANGE, &mut st);
            CloseServiceHandle(s);
        }
        CloseServiceHandle(m);
    }
}
