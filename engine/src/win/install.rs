//! What setup runs: put everything in place, stop for an update, and put everything back.
use super::host::{TASK, WATCHER};
use super::journal::Journal;
use super::service::NAME;
use super::updates::VERSION;
use super::{adapters, data_dir, firewall, log, policy, process, program_dir, run, wide};
use crate::client;
use crate::config::KEPT;
use crate::proto::{Guard, Reply, Request};
use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_service::service::*;
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Setup writes this file in the data folder just before it stops the service, and deletes it when it is done.
const UPDATE_MARK: &str = "updating";
/// Longer than any update takes. After that the file means nothing, so a setup that was killed can't block a removal.
const UPDATE_LIMIT: Duration = Duration::from_secs(600);
/// What `--ensure` and `--remove` end with while an update runs. Setup knows it too.
pub const UPDATE_RUNS: i32 = 3;

/// An error when this program may not look: only administrators can.
pub fn is_updating() -> io::Result<bool> {
    is_marked(&data_dir().join(UPDATE_MARK), SystemTime::now())
}

fn is_marked(file: &std::path::Path, now: SystemTime) -> io::Result<bool> {
    match std::fs::metadata(file).and_then(|m| m.modified()) {
        // From the future: the clock was changed, so it says nothing
        Ok(made) => Ok(now.duration_since(made).is_ok_and(|age| age < UPDATE_LIMIT)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// While an update runs the service is stopped, and `remove` doesn't ask a stopped service. So nothing is removed then,
/// and only setup starts the service.
pub fn must_wait(command: Option<&str>, by_setup: bool, updating: bool) -> bool {
    updating
        && match command {
            Some("--ensure") => !by_setup,
            Some("--remove") => true,
            _ => false,
        }
}

/// A file or folder made by SYSTEM or an administrator, and not a link to somewhere else.
fn is_trusted(dir: &std::path::Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Security::*;
    const REPARSE_POINT: u32 = 0x400;
    let path = wide(&dir.to_string_lossy());
    let mut buf = [0u64; 512];
    let mut n = 0;
    // SAFETY: an aligned buffer passed with its size; the owner points into it.
    unsafe {
        let sd = buf.as_mut_ptr().cast();
        let (mut owner, mut by_default) = (std::ptr::null_mut(), 0);
        GetFileSecurityW(
            path.as_ptr(),
            OWNER_SECURITY_INFORMATION,
            sd,
            size_of_val(&buf) as u32,
            &mut n,
        ) != 0
            && GetSecurityDescriptorOwner(sd, &mut owner, &mut by_default) != 0
            && (IsWellKnownSid(owner, WinLocalSystemSid) != 0
                || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0)
            && std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_attributes() & REPARSE_POINT == 0)
    }
}

/// Closed to everyone but SYSTEM and administrators, with nothing in it that someone else wrote.
fn is_our_folder(dir: &std::path::Path) -> bool {
    let files = ["journal.json", "config.json", KEPT, "journal.tmp", "config.tmp"].map(|f| dir.join(f));
    is_trusted(dir)
        && dir.is_dir()
        && access_of(dir).is_some_and(|a| a.starts_with("D:P") && a.ends_with(ACCESS))
        && files
            .iter()
            .all(|f| std::fs::symlink_metadata(f).is_err() || is_trusted(f))
}

const ACCESS: &str = "(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

fn access_of(path: &std::path::Path) -> Option<String> {
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::*;
    let path = wide(&path.to_string_lossy());
    let mut buf = [0u64; 512];
    let (mut text, mut n) = (std::ptr::null_mut::<u16>(), 0);
    // SAFETY: an aligned buffer passed with its size; Windows returns a NUL-terminated text, left to the exit.
    unsafe {
        let sd = buf.as_mut_ptr().cast();
        (GetFileSecurityW(
            path.as_ptr(),
            DACL_SECURITY_INFORMATION,
            sd,
            size_of_val(&buf) as u32,
            &mut n,
        ) != 0
            && ConvertSecurityDescriptorToStringSecurityDescriptorW(
                sd,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut text,
                std::ptr::null_mut(),
            ) != 0)
            .then(|| {
                let len = (0..).take_while(|&i| *text.add(i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
            })
    }
}

/// Creates the settings folder, closed to everyone but SYSTEM and administrators from its first moment. Anyone may create
/// folders in ProgramData, so before the first install one that isn't exactly like ours is moved aside, never used. Once
/// the service exists the folder is left alone, or an administrator who looks inside would lose the record.
fn secure_data_dir() -> io::Result<()> {
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::*;
    let dir = data_dir();
    let exists = std::fs::symlink_metadata(&dir).is_ok();
    if exists && !is_missing() {
        return Ok(());
    }
    if exists && !is_our_folder(&dir) {
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        std::fs::rename(&dir, dir.with_file_name(format!("HayaGuard.unknown-{t}")))?;
    }
    let (path, access) = (wide(&dir.to_string_lossy()), wide(&format!("O:BAD:P{ACCESS}")));
    // SAFETY: NUL-terminated strings; the descriptor Windows allocates is small enough to leave to the exit.
    let ok = unsafe {
        let mut sd = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            access.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        windows_sys::Win32::Storage::FileSystem::CreateDirectoryW(path.as_ptr(), &sa) != 0 || is_our_folder(&dir)
    };
    if ok {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn manager(create: bool) -> windows_service::Result<ServiceManager> {
    let access = if create {
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE
    } else {
        ServiceManagerAccess::CONNECT
    };
    ServiceManager::local_computer(None::<&str>, access)
}

/// Is the program at the other end of this pipe the installed service?
pub fn is_service(pipe: &std::fs::File) -> bool {
    use std::os::windows::io::AsRawHandle;
    let mut pid = 0;
    // SAFETY: a live pipe handle and a plain out-parameter.
    let ok =
        unsafe { windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) != 0 };
    ok && state().is_ok_and(|s| s.process_id == Some(pid))
}

/// True only when Windows itself says that the service is stopped or missing. Not answering isn't enough.
pub fn is_stopped() -> bool {
    is_missing() || state().is_ok_and(|s| s.current_state == ServiceState::Stopped)
}

fn state() -> windows_service::Result<ServiceStatus> {
    manager(false)?
        .open_service(NAME, ServiceAccess::QUERY_STATUS)?
        .query_status()
}

fn is_missing() -> bool {
    const NO_SUCH_SERVICE: i32 = 1060;
    matches!(state(), Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(NO_SUCH_SERVICE))
}

/// Creates the service if it is missing, corrects it if it was changed, and starts it.
pub fn ensure_service() -> Result<()> {
    secure_data_dir()?;
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: "Haya Guard".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: program_dir().join("haya-guard-service.exe"),
        launch_arguments: vec![],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::START | ServiceAccess::CHANGE_CONFIG;
    let m = manager(true)?;
    let s = match m.open_service(NAME, access) {
        Ok(s) => {
            s.change_config(&info)?;
            s
        }
        Err(_) => m.create_service(&info, access)?,
    };
    let again = ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: Duration::from_secs(1),
    };
    s.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![again.clone(), again.clone(), again]),
    })?;
    s.set_description("Keeps the protection on this PC in place.")?;
    if s.query_status()?.current_state == ServiceState::Stopped {
        s.start::<&str>(&[])?;
    }
    Ok(())
}

/// `by_setup`: also waits until this version runs, because setup has nothing else to go back to.
pub fn ensure(by_setup: bool) -> Result<()> {
    let mark = data_dir().join(UPDATE_MARK);
    // Still there, but out of date (see must_wait): an update was interrupted
    if !by_setup && mark.exists() {
        match settle(&program_dir()) {
            Ok(changed) => {
                if changed {
                    end_watchers(); // the service starts the right ones
                }
                let _ = std::fs::remove_file(mark);
            }
            // Tried again at the task's next turn
            Err(e) => log(&format!("after an interrupted update: {e}")),
        }
    }
    ensure_service()?;
    if by_setup {
        wait_until_runs(Duration::from_secs(60))?;
    }
    Ok(())
}

/// Beside the programs. Setup makes it under another name and renames it, so it is always complete.
const KEPT_PROGRAMS: &str = "previous";

/// After an update that was interrupted: either all of the programs in `app` are new, or all of them become the old ones
/// again. Setup replaces the service last and puts it back first, so when that is the old one, the others have to be too.
/// The service itself is never touched, so it can go on running. True when something was put back.
fn settle(app: &std::path::Path) -> io::Result<bool> {
    let kept = app.join(KEPT_PROGRAMS);
    let service = "haya-guard-service.exe";
    if !kept.is_dir() {
        return Ok(false);
    }
    let old_service = match std::fs::read(kept.join(service)) {
        Ok(old) => old == std::fs::read(app.join(service))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => true, // it was put back already
        Err(e) => return Err(e),
    };
    let mut done = vec![];
    if old_service {
        for name in ["haya-guard.exe", "haya-guard-watcher.exe", r"page\blocked.html"] {
            let (old, now) = (kept.join(name), app.join(name));
            if !old.exists() {
                continue;
            }
            let aside = app.join(format!("{name}.failed"));
            let _ = std::fs::remove_file(&aside);
            // Renaming works while a program runs, and never leaves half a file
            let there = now.exists();
            let put = (if there { std::fs::rename(&now, &aside) } else { Ok(()) }).and_then(|()| {
                std::fs::rename(&old, &now).inspect_err(|_| {
                    let _ = std::fs::rename(&aside, &now);
                })
            });
            if let Err(e) = put {
                for (old, now, aside) in done.into_iter().rev() {
                    let _ = std::fs::rename(&now, &old).and_then(|()| std::fs::rename(&aside, &now));
                }
                return Err(e);
            }
            done.push((old, now, aside));
        }
    }
    let changed = !done.is_empty();
    // Those that still run can't be deleted. The next setup does that
    for (_, _, aside) in done {
        let _ = std::fs::remove_file(aside);
    }
    let _ = std::fs::remove_dir_all(kept);
    Ok(changed)
}

const TASK_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\";

pub fn task_exists() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(format!("{TASK_KEY}{TASK}"))
        .is_ok()
}

/// For Windows' scheduler, which takes this as UTC.
fn utc(t: SystemTime) -> String {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let n = (secs + 11_644_473_600) * 10_000_000; // counted from 1601
    let from = FILETIME {
        dwLowDateTime: n as u32,
        dwHighDateTime: (n >> 32) as u32,
    };
    // SAFETY: a plain struct for which zeroes are valid; both pointers live through the call.
    let s = unsafe {
        let mut s: SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::Time::FileTimeToSystemTime(&from, &mut s);
        s
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond
    )
}

/// The second check: Windows' own scheduler starts the service again if it is ever missing. While an update runs, its
/// first turn comes just after the update's time is over. That needs no undoing, and holds if setup is killed.
pub fn ensure_task() -> bool {
    ensure_task_in(&program_dir())
}

/// Run by setup from its own copy of this program, for the programs in `app`: up to 0.1.3, `--stop-for-update` deletes the
/// task. Only while an update runs, so it always comes later.
pub fn repair_later(app: Option<std::ffi::OsString>) -> Result<()> {
    let app = std::path::PathBuf::from(app.ok_or("which folder?")?);
    if !is_updating()? || !app.join("haya-guard-service.exe").exists() {
        return Err("only for setup".into());
    }
    ensure_task_in(&app)
        .then_some(())
        .ok_or_else(|| "no repair task".into())
}

fn ensure_task_in(app: &std::path::Path) -> bool {
    let start = if is_updating().unwrap_or(false) {
        utc(SystemTime::now() + UPDATE_LIMIT + Duration::from_secs(30))
    } else {
        "2025-01-01T00:00:00".into()
    };
    let xml = task_xml(&app.join("haya-guard-service.exe"), &start);
    let file = data_dir().join("task.xml");
    let bytes: Vec<u8> = std::iter::once(0xFEFF)
        .chain(xml.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    let ok = std::fs::write(&file, bytes).is_ok()
        && run(
            "schtasks.exe",
            &["/Create", "/F", "/TN", TASK, "/XML", &file.to_string_lossy()],
        );
    let _ = std::fs::remove_file(file);
    if !ok {
        log("repair task: could not be created");
    }
    ok
}

fn task_xml(exe: &std::path::Path, start: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><BootTrigger><Enabled>true</Enabled></BootTrigger>
<TimeTrigger><Repetition><Interval>PT5M</Interval></Repetition><StartBoundary>{start}</StartBoundary><Enabled>true</Enabled></TimeTrigger></Triggers>
<Principals><Principal id="A"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT2M</ExecutionTimeLimit></Settings>
<Actions Context="A"><Exec><Command>{}</Command><Arguments>--ensure</Arguments></Exec></Actions></Task>"#,
        exe.display()
    )
}

fn wait_until_stopped(limit: Duration) -> bool {
    let end = Instant::now() + limit;
    while !is_stopped() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

fn end_watchers() {
    for p in process::list()
        .into_iter()
        .filter(|p| p.name.eq_ignore_ascii_case(WATCHER))
    {
        process::end(p.pid);
    }
}

/// Installs or updates. If protection doesn't come up on a first install, everything is put back. After an update setup
/// goes back to the old version instead, so nothing is undone.
pub fn install() -> Result<()> {
    secure_data_dir()?;
    let first = is_missing();
    let fresh = first && Journal::open(&data_dir().join("journal.json"))?.is_empty();
    let up = ensure_service().and_then(|()| {
        ensure_task();
        if first {
            wait_until_on(Duration::from_secs(40))
        } else {
            wait_until_runs(Duration::from_secs(60))
        }
    });
    if let Err(e) = up {
        log(&format!("install: {e}"));
        if fresh {
            let _ = client::call(&Request::StopForUpdate);
            if let Err(e) = put_everything_back() {
                log(&format!("putting back: {e}"));
            }
        }
        return Err(e);
    }
    Ok(())
}

/// The watcher is left out: nobody may be signed in during a silent install.
fn wait_until_on(limit: Duration) -> Result<()> {
    let end = Instant::now() + limit;
    loop {
        let off = match client::call(&Request::Status) {
            Ok(Reply::Status { guards, .. }) => guards
                .into_iter()
                .filter(|g| !g.on && g.guard != Guard::Watcher)
                .map(|g| format!("{:?}", g.guard))
                .collect(),
            _ => vec!["service".to_string()],
        };
        if off.is_empty() {
            return Ok(());
        }
        if Instant::now() > end {
            return Err(format!("still off: {}", off.join(", ")).into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The process of the service, once this version answers. It does only after it read its settings and its record and
/// applied the guards once.
fn answers() -> Option<u32> {
    match client::call(&Request::Version) {
        Ok(Reply::Version(v)) if v == VERSION => state().ok()?.process_id,
        _ => None,
    }
}

/// Whether every guard is on isn't asked: a network that lets no filter through would make a good version look bad.
/// The same process has to answer twice, or one that crashes just after its start would pass. On a thread of its own,
/// because a service that hangs keeps its caller waiting forever.
fn wait_until_runs(limit: Duration) -> Result<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || loop {
        let first = answers();
        if first.is_some() {
            std::thread::sleep(Duration::from_secs(5));
            if answers() == first {
                let _ = tx.send(());
                return;
            }
        } else if is_stopped() {
            let _ = ensure_service();
        }
        std::thread::sleep(Duration::from_millis(500));
    });
    rx.recv_timeout(limit)
        .map_err(|_| format!("version {VERSION} doesn't run").into())
}

/// Before new files are copied. The settings on the PC stay as they are, so it is still protected.
pub fn stop_for_update() -> Result<()> {
    ensure_task(); // postponed, because setup has said that it updates
    let _ = client::call(&Request::StopForUpdate);
    if !wait_until_stopped(Duration::from_secs(20)) {
        return Err("the service didn't stop".into());
    }
    ensure_task(); // its last request may have been a repair
    end_watchers();
    Ok(())
}

/// After an approved uninstall. Only when Windows says that the service is stopped or gone is there nobody to ask: someone
/// with a broken install must still be able to get their PC back. A service that runs has to approve.
pub fn remove() -> Result<()> {
    if !is_stopped() {
        match client::call(&Request::Remove)? {
            Reply::Ok => {}
            _ => return Err("not approved".into()),
        }
    }
    put_everything_back()
}

fn put_everything_back() -> Result<()> {
    let end_task = || run("schtasks.exe", &["/Delete", "/F", "/TN", TASK]);
    end_task(); // so that it can't start the service again meanwhile
                // Never while it still runs: it would put its settings back in place after their record is gone
    if !wait_until_stopped(Duration::from_secs(20)) {
        return Err("the service didn't stop".into());
    }
    end_task(); // the service's last check may have made a new one
    if let Ok(s) = manager(false).and_then(|m| m.open_service(NAME, ServiceAccess::DELETE)) {
        s.delete()?;
    }
    end_watchers();
    let mut journal = Journal::open(&data_dir().join("journal.json"))?;
    // Try all of them before reporting a failure
    let network = adapters::restore(&journal);
    let values = journal.restore_values();
    let names = policy::remove_our_names();
    let rules = firewall::remove();
    policy::reload_names();
    network?;
    values?;
    names?;
    rules?;
    // Only after everything went back: the journal is the one record of the original state
    match std::fs::remove_dir_all(data_dir()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this breaks, a setup that was killed blocks removal for good, or the clock does.
    #[test]
    fn the_mark_of_an_update_ends_by_itself() {
        let file = std::env::temp_dir().join(format!("haya-mark-{}", std::process::id()));
        let now = SystemTime::now();
        assert!(!is_marked(&file, now).unwrap());
        std::fs::write(&file, "").unwrap();
        let made = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert!(is_marked(&file, made).unwrap());
        assert!(is_marked(&file, made + UPDATE_LIMIT - Duration::from_secs(1)).unwrap());
        assert!(!is_marked(&file, made + UPDATE_LIMIT).unwrap());
        assert!(!is_marked(&file, made - Duration::from_secs(60)).unwrap());
        std::fs::remove_file(file).unwrap();
    }

    /// If this breaks, an update is a way to remove Haya Guard without its question, wait and guardian code.
    #[test]
    fn nothing_is_removed_while_an_update_runs() {
        for by_setup in [false, true] {
            assert!(must_wait(Some("--remove"), by_setup, true));
            // Afterwards a removal goes to the service again, as always
            assert!(!must_wait(Some("--remove"), by_setup, false));
            assert!(!must_wait(Some("--install"), by_setup, true) && !must_wait(None, by_setup, true));
        }
        assert!(must_wait(Some("--ensure"), false, true));
        assert!(!must_wait(Some("--ensure"), true, true) && !must_wait(Some("--ensure"), false, false));
    }

    /// If this breaks, Windows starts the service in the middle of an update, or never after one that was killed.
    #[test]
    fn the_repair_task_can_start_later() {
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(951_827_696)),
            "2000-02-29T12:34:56Z"
        );
        let xml = task_xml(std::path::Path::new(r"C:\x\service.exe"), "2030-01-02T03:04:05Z");
        assert!(xml.contains("<StartBoundary>2030-01-02T03:04:05Z</StartBoundary>"));
        assert!(xml.contains("<BootTrigger>") && xml.contains("<Interval>PT5M</Interval>"));
    }

    /// If this breaks, a power cut during an update leaves programs of two versions, or undoes a complete new one.
    #[test]
    fn an_interrupted_update_ends_with_one_version() {
        const ALL: [&str; 4] = [
            "haya-guard.exe",
            "haya-guard-watcher.exe",
            r"page\blocked.html",
            "haya-guard-service.exe",
        ];
        let app = std::env::temp_dir().join(format!("haya-settle-{}", std::process::id()));
        // `now` and `kept` name the version of each file in the order of ALL; a space means that it isn't there
        let lay = |now: &str, kept: &str| {
            let _ = std::fs::remove_dir_all(&app);
            for (dir, versions) in [(app.clone(), now), (app.join(KEPT_PROGRAMS), kept)] {
                for (name, v) in ALL.iter().zip(versions.chars()) {
                    std::fs::create_dir_all(dir.join("page")).unwrap();
                    if v != ' ' {
                        std::fs::write(dir.join(name), v.to_string()).unwrap();
                    }
                }
            }
        };
        let now = || -> String {
            ALL.map(|n| std::fs::read_to_string(app.join(n)).unwrap_or(" ".into()))
                .concat()
        };
        let nothing_left = || !app.join(KEPT_PROGRAMS).exists() && !app.join("haya-guard.exe.failed").exists();

        for (was, kept, want, changed) in [
            ("2111", "1111", "1111", true),  // stopped after the first file
            ("222 ", "1111", "", false),     // the service's own file is missing: an error, and nothing changes
            ("2221", "1111", "1111", true),  // just before the service
            (" 111", "1111", "1111", true),  // in the middle of a swap
            ("2222", "1111", "2222", false), // complete
            ("2221", "111 ", "1111", true),  // while going back: the service is back already
            ("1221", " 11 ", "1111", true),
        ] {
            lay(was, kept);
            let got = settle(&app);
            if want.is_empty() {
                assert!(got.is_err() && now() == was && app.join(KEPT_PROGRAMS).exists());
            } else {
                assert_eq!((got.unwrap(), now().as_str()), (changed, want), "{was} {kept}");
                assert!(nothing_left(), "{was} {kept}");
            }
        }
        // One that can't be replaced: all stay as they were, for another try
        lay("2221", "1111");
        use std::os::windows::fs::OpenOptionsExt;
        let page = app.join(ALL[2]);
        let held = std::fs::File::options().read(true).share_mode(1).open(&page).unwrap();
        assert!(settle(&app).is_err());
        assert_eq!(now(), "2221");
        drop(held);
        assert!(settle(&app).unwrap());
        assert_eq!(now(), "1111");
        // No update was interrupted
        lay("1111", "");
        let _ = std::fs::remove_dir_all(app.join(KEPT_PROGRAMS));
        assert!(!settle(&app).unwrap());
        std::fs::remove_dir_all(&app).unwrap();
    }

    /// If this breaks, any user can plant settings that the service then writes with full rights.
    #[test]
    fn a_folder_made_by_a_user_is_not_trusted() {
        let mine = std::env::temp_dir().join(format!("haya-dir-{}", std::process::id()));
        std::fs::create_dir(&mine).unwrap();
        // What an administrator makes, as on GitHub's PCs, belongs to administrators
        assert_eq!(is_trusted(&mine), super::super::pipe::is_elevated(std::process::id()));
        assert!(!is_our_folder(&mine));
        assert!(access_of(&mine).unwrap().starts_with("D:"));
        std::fs::remove_dir(&mine).unwrap();
        assert!(is_trusted(std::path::Path::new(r"C:\ProgramData")));
        // Files count too: otherwise the record of the original settings would be moved aside
        assert!(is_trusted(std::path::Path::new(r"C:\Windows\win.ini")));
        assert!(!is_trusted(std::path::Path::new(r"C:\no such folder")));
    }
}
