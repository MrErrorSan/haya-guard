//! haya-guard-service.exe: the background service, and the commands setup runs. Windows starts it without arguments.
#[cfg(windows)]
fn main() {
    use haya_engine::win::{install, log, service};
    let command = std::env::args().nth(1);
    // Setup says so when it starts the service itself, at the end of an update
    let by_setup = std::env::args().nth(2).as_deref() == Some("--by-setup");
    if install::must_wait(command.as_deref(), by_setup, install::is_updating().unwrap_or(false)) {
        std::process::exit(install::UPDATE_RUNS);
    }
    let result = match command.as_deref() {
        None => service::run().map_err(Into::into),
        Some("--install") => install::install(),
        Some("--ensure") => install::ensure(by_setup),
        Some("--repair-later") => install::repair_later(std::env::args_os().nth(2)),
        Some("--stop-for-update") => install::stop_for_update(),
        Some("--remove") => install::remove(),
        Some("--status") => haya_engine::client::call(&haya_engine::proto::Request::Status)
            .map(|r| println!("{}", serde_json::to_string(&r).unwrap_or_default()))
            .map_err(Into::into),
        Some(_) => Err("unknown command".into()),
    };
    if let Err(e) = result {
        let text = format!("{}: {e}", command.as_deref().unwrap_or("service"));
        eprintln!("{text}");
        log(&text);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {}
