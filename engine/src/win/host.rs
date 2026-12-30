//! Puts the guards in place, keeps them there and reports on them.
use super::firewall::Firewall;
use super::journal::Journal;
use super::{adapters, crypto, log, policy, process, program_dir, updates};
use crate::config::{Code, Config};
use crate::core::{Host, Opinions};
use crate::dns;
use crate::proto::{Guard, GuardState, Refusal, Updates};
use crate::rules::guards;
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

pub const WATCHER: &str = "haya-guard-watcher";
pub const TASK: &str = "Haya Guard Repair";

pub struct WinHost {
    dir: std::path::PathBuf,
    journal: Journal,
    firewall: Firewall,
    /// Index of the family filter in use.
    filter: usize,
    /// The network's own DNS servers, while no filter can be reached from it.
    fallback: Option<Vec<String>>,
    /// How many checks have passed since each session's watcher called. A frozen one never calls.
    quiet: HashMap<u32, u32>,
    repaired: Option<Instant>,
    config: Config,
    closed_apps: u32,
    failed: Vec<&'static str>,
    /// Starts only after the guards are in place.
    pub updating: Option<updates::Updating>,
}

impl WinHost {
    pub fn open(dir: &Path, config: &Config) -> io::Result<Self> {
        let mut journal = Journal::open(&dir.join("journal.json"))?;
        journal.lost = journal.is_empty() && policy::has_our_names();
        Ok(WinHost {
            dir: dir.into(),
            quiet: HashMap::new(),
            repaired: None,
            fallback: None,
            journal,
            firewall: Firewall::default(),
            filter: 0,
            config: config.clone(),
            closed_apps: 0,
            failed: vec![],
            updating: None,
        })
    }

    /// Brings every guard in line. A guard that fails doesn't stop the next one.
    pub fn apply(&mut self) {
        let family = &guards().family[self.filter];
        let mut wants = policy::browsers(&self.config);
        // A company's own proxy is the only way out of its network
        wants.retain(|w| {
            !(w.name == "ProxyMode" || w.path.ends_with(r"\Proxy"))
                || !policy::has_company_proxy(&self.journal, &w.path)
        });
        let names = policy::Names {
            family: &family.v4,
            local: adapters::local_names(&self.journal),
            all: match &self.fallback {
                Some(own) => Some(own.clone()),
                None => adapters::has_network_setting().then(|| family.v4.clone()),
            },
            exceptions: self.fallback.is_none(),
        };
        wants.extend(policy::name_rules(&self.config, &names));
        let results = [
            ("filter", adapters::apply(&mut self.journal, family)),
            ("browsers", self.journal.apply(&wants)),
            (
                "firewall",
                self.firewall.apply().map_err(|e| io::Error::other(e.message())),
            ),
        ];
        let mut failed = vec![];
        let mut names_changed = false;
        for (name, r) in results {
            match r {
                Ok(changed) => names_changed |= changed && name != "firewall",
                Err(e) => {
                    failed.push(name);
                    if !self.failed.contains(&name) {
                        log(&format!("{name}: {e}"));
                    }
                }
            }
        }
        self.failed = failed;
        if names_changed {
            policy::reload_names();
        }
        self.write_page();
    }

    fn write_page(&self) {
        let path = program_dir().join("page").join("data.js");
        let want = crate::page::data_js(&self.config);
        if path.parent().is_some_and(Path::exists) && std::fs::read_to_string(&path).ok().as_deref() != Some(&want) {
            if let Err(e) = std::fs::write(&path, want) {
                log(&format!("page: {e}"));
            }
        }
    }

    pub fn use_filter(&mut self, i: usize) {
        if i != self.filter {
            log(&format!("using filter {}", guards().family[i].id));
            self.filter = i;
            self.apply();
        }
    }

    /// Sign-in pages and some company networks let nothing out but their own DNS. Without it there would be no internet
    /// at all, so it is used until a filter answers again. The browser guards and the page check stay on meanwhile.
    pub fn use_network_dns(&mut self, servers: Option<Vec<String>>) {
        if servers != self.fallback {
            log(if servers.is_some() {
                "no filter can be reached from this network"
            } else {
                "the filter is back"
            });
            self.fallback = servers;
            self.apply();
        }
    }

    pub fn network_dns(&self) -> Vec<String> {
        adapters::network_dns(&self.journal)
    }

    pub fn heard_from_watcher(&mut self, session: u32) {
        self.quiet.insert(session, 0);
    }

    pub fn filter(&self) -> usize {
        self.filter
    }

    /// Ends VPN and proxy programs.
    pub fn close_bypass_apps(&mut self) {
        if !self.config.close_bypass {
            return;
        }
        let closed = process::list()
            .into_iter()
            .filter(|p| crate::rules::is_bypass_app(&p.name) && process::end(p.pid))
            .count();
        if closed > 0 {
            self.closed_apps = self.closed_apps.wrapping_add(1);
        }
    }

    /// Restarts the watcher for everyone who is signed in and doesn't have one.
    pub fn keep_watcher(&mut self) {
        let exe = watcher_path();
        let running = process::running(&exe);
        let active = process::active_sessions();
        self.quiet.retain(|s, _| active.contains(s));
        for s in active {
            let quiet = self.quiet.entry(s).or_default();
            *quiet += 1;
            let here = running.iter().filter(|p| p.session == s);
            // Checks are 2 seconds apart, and a watcher calls every 10 seconds
            if *quiet > MAX_QUIET {
                here.for_each(|p| {
                    process::end(p.pid);
                });
            } else if here.count() > 0 {
                continue;
            }
            *quiet = 0;
            process::start_in(s, &exe);
        }
    }
}

const MAX_QUIET: u32 = 30;

pub fn watcher_path() -> std::path::PathBuf {
    program_dir().join(format!("{WATCHER}.exe"))
}

/// Asks every filter about a site. Takes seconds when one doesn't answer.
pub fn opinions(site: &str) -> Opinions {
    let g = guards();
    let ask = |servers: &'static [String]| {
        let site = site.to_string();
        std::thread::spawn(move || servers.iter().find_map(|s| dns::ask(s, &site, Duration::from_secs(2))))
    };
    let safety = ask(&g.exception.v4);
    let family: Vec<_> = g.family.iter().map(|r| ask(&r.v4)).collect();
    Opinions {
        safety: safety.join().ok().flatten(),
        family: family.into_iter().map(|t| t.join().ok().flatten()).collect(),
    }
}

impl Host for WinHost {
    fn status(&self) -> (Vec<GuardState>, u32) {
        let ok = |n| !self.failed.contains(&n);
        let watchers = process::running(&watcher_path());
        let watched = process::active_sessions()
            .iter()
            .all(|s| watchers.iter().any(|p| p.session == *s));
        let state = |guard, on| GuardState { guard, on };
        let guards = vec![
            state(
                Guard::Filter,
                ok("filter") && self.fallback.is_none() && adapters::all_filtered(),
            ),
            state(Guard::Browsers, ok("browsers")),
            state(Guard::Bypass, ok("firewall") && self.firewall.is_on()),
            state(Guard::Watcher, watched),
            state(Guard::Repair, super::install::task_exists()),
        ];
        (guards, self.closed_apps)
    }

    fn save(&mut self, c: &Config) -> bool {
        if let Err(e) = c.save(&self.dir.join("config.json")) {
            log(&format!("settings: {e}"));
            return false;
        }
        self.config = c.clone();
        self.apply();
        true
    }

    fn repair(&mut self) {
        // Anyone may ask, so asking again and again must not keep the guards busy
        if self.repaired.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            return;
        }
        self.repaired = Some(Instant::now());
        self.apply();
        super::install::ensure_task();
        self.keep_watcher();
    }

    fn opinions(&self, site: &str) -> Opinions {
        opinions(site)
    }

    fn new_code(&self, code: &str) -> Option<Code> {
        crypto::new_code(code)
    }

    fn code_matches(&self, code: &str, stored: &Code) -> bool {
        crypto::matches(code, stored)
    }

    fn updates(&self) -> Updates {
        self.updating.as_ref().map(|u| u.view()).unwrap_or_default()
    }

    fn check_for_update(&mut self) {
        if let Some(u) = &mut self.updating {
            u.check();
        }
    }

    fn update_now(&mut self) -> Result<(), Refusal> {
        self.updating.as_ref().ok_or(Refusal::NoChange)?.install()
    }

    fn set_auto_update(&mut self, on: bool) -> bool {
        self.updating.as_ref().map(|u| u.set_automatic(on)).is_some()
    }
}
