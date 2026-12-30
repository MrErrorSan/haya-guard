//! Joins the updater (updater/README.md) to the service: what it is told, and what the window sees of it.
use super::{data_dir, install};
use crate::proto::{Refusal, UpdateState, Updates};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use updater::{Banner, Check, Config, Updater, View};

pub const VERSION: &str = env!("HAYA_VERSION");
/// In update.json, and in the name that every setup of ours holds while it runs.
const APP: &str = "HayaGuard";

fn config() -> Config {
    let keys = option_env!("HAYA_TEST_KEY").unwrap_or(include_str!("../../update-keys.txt"));
    Config {
        app: APP,
        repo: "MrErrorSan/haya-guard",
        // The AppId in packaging/windows/HayaGuard.iss
        app_id: "{5B0B8E0C-6A57-4E57-9C53-0B5B4E3A7D21}",
        version: VERSION,
        keys: keys
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect(),
        state: data_dir().join("updates.json"),
        downloads: data_dir().join("update"),
        // A setup that someone started by hand may still be at work
        may_install: || !install::is_updating().unwrap_or(false),
        // Test builds only: scripts/release.ps1 refuses them
        test_feed: option_env!("HAYA_TEST_FEED"),
    }
}

pub struct Updating {
    updater: Updater,
    view: Arc<Mutex<View>>,
    asked: Option<Instant>,
}

impl Updating {
    /// Only after the guards were applied. An update that is ready is installed now, if the setup can reach this service
    /// (`answers`): it has to ask it to stop. The setup runs on the updater's own thread, so nothing here waits for it.
    pub fn start(answers: bool) -> Self {
        let started = updater::start_service(config());
        let view = Arc::new(Mutex::new(started.view().clone()));
        let ready = matches!(started.view().banner, Banner::Ready(_));
        let seen = view.clone();
        let updater = started.run(move |v| *seen.lock().unwrap() = v);
        if ready && answers {
            updater.restart();
        }
        Updating {
            updater,
            view,
            asked: None,
        }
    }

    pub fn view(&self) -> Updates {
        shown(&self.view.lock().unwrap())
    }

    /// Anyone may ask, so asking again and again must not keep the service busy.
    pub fn check(&mut self) {
        let busy = self.view.lock().unwrap().check == Check::Checking;
        if busy || self.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            return;
        }
        self.asked = Some(Instant::now());
        self.updater.check_without_retry();
    }

    pub fn install(&self) -> Result<(), Refusal> {
        let ready = matches!(self.view.lock().unwrap().banner, Banner::Ready(_));
        let busy = install::is_updating().unwrap_or(false) || updater::mutex_exists(&format!("{APP}.Setup"));
        can_install(ready, busy)?;
        self.updater.restart();
        Ok(())
    }

    pub fn set_automatic(&self, on: bool) {
        self.updater.set_automatic(on);
        self.view.lock().unwrap().automatic = on;
    }
}

/// `busy`: the updater would leave the update for later without a word, so say it here.
fn can_install(ready: bool, busy: bool) -> Result<(), Refusal> {
    match (ready, busy) {
        (false, _) => Err(Refusal::NoChange),
        (true, true) => Err(Refusal::Updating),
        (true, false) => Ok(()),
    }
}

fn shown(v: &View) -> Updates {
    let state = match (&v.banner, v.check) {
        (_, Check::Checking) => UpdateState::Checking,
        (Banner::Ready(_), _) => UpdateState::Ready,
        (_, Check::Failed) => UpdateState::NoAnswer,
        (_, Check::UpToDate) => UpdateState::Latest,
        (Banner::Updated(_), _) => UpdateState::Updated,
        (Banner::Failed(_), _) => UpdateState::Failed,
        (Banner::None, Check::Idle) => UpdateState::Unknown,
    };
    let other = match &v.banner {
        Banner::Ready(v) | Banner::Failed(v) => v.clone(),
        _ => String::new(),
    };
    Updates {
        version: VERSION.into(),
        available: v.installed,
        automatic: v.automatic,
        state,
        other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this breaks, the setup takes a good version for a wrong one, or an older release counts as newer.
    #[test]
    fn the_service_has_the_version_of_the_app() {
        assert!(include_str!("../../../app/Cargo.toml").contains(&format!("\nversion = \"{VERSION}\"")));
        assert!(updater::manifest::Version::parse(VERSION).is_some());
    }

    /// If this breaks, the updater looks up another app's record and Haya Guard never updates.
    #[test]
    fn the_names_are_those_of_the_setup() {
        let setup = include_str!("../../../packaging/windows/HayaGuard.iss");
        let c = config();
        assert!(setup.contains(&format!("AppId={{{}", c.app_id)));
        assert!(setup.contains(&format!("SetupMutex={0}.Setup,Global\\{0}.Setup", c.app)));
    }

    /// If this breaks, the window says "Updating" and nothing happens.
    #[test]
    fn update_now_is_refused_while_a_setup_runs() {
        assert_eq!(can_install(true, false), Ok(()));
        assert_eq!(can_install(true, true), Err(Refusal::Updating));
        assert_eq!(can_install(false, true), Err(Refusal::NoChange));
    }

    /// If this breaks, the window offers an update that isn't there, or hides that one failed.
    #[test]
    fn the_window_sees_how_it_went() {
        let see = |banner, check| {
            let u = shown(&View {
                banner,
                check,
                ..View::default()
            });
            (u.state, u.other)
        };
        let v = || "9.0.0".to_string();
        assert_eq!(see(Banner::Ready(v()), Check::Idle), (UpdateState::Ready, v()));
        assert_eq!(see(Banner::Ready(v()), Check::Checking).0, UpdateState::Checking);
        assert_eq!(see(Banner::Failed(v()), Check::Idle), (UpdateState::Failed, v()));
        assert_eq!(see(Banner::None, Check::Failed).0, UpdateState::NoAnswer);
        assert_eq!(see(Banner::None, Check::UpToDate).0, UpdateState::Latest);
    }
}
