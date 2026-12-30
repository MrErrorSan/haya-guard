//! Answers requests. Free of system calls: everything that touches Windows goes through `Host`.
use crate::config::{built_in_reminders, Code, Config};
use crate::dns::Answer;
use crate::gate::{Gate, Tries, APPROVAL};
use crate::proto::{GuardState, Refusal, Reply, Request, Settings, Toggle, Updates, Weaken};
use crate::rules;
use std::time::Instant;

/// What several filters say about one site.
pub struct Opinions {
    /// The malware-only filter: does the site exist, and is it safe?
    pub safety: Option<Answer>,
    /// Each family filter in the order of data/guards.json.
    pub family: Vec<Option<Answer>>,
}

pub trait Host {
    fn status(&self) -> (Vec<GuardState>, u32);
    /// Stores the choices and brings the guards in line with them.
    fn save(&mut self, c: &Config) -> bool;
    fn repair(&mut self);
    fn opinions(&self, site: &str) -> Opinions;
    fn new_code(&self, code: &str) -> Option<Code>;
    fn code_matches(&self, code: &str, stored: &Code) -> bool;
    fn updates(&self) -> Updates {
        Updates::default()
    }
    fn check_for_update(&mut self) {}
    fn update_now(&mut self) -> Result<(), Refusal> {
        Err(Refusal::NoChange)
    }
    fn set_auto_update(&mut self, _on: bool) -> bool {
        false
    }
}

/// One connection. Dropping it cancels a wait that is running.
#[derive(Default)]
pub struct Session {
    pub admin: bool,
    /// Set when the installed watcher is calling: the sign-in session it runs in.
    pub watcher_in: Option<u32>,
    gate: Gate,
    /// The guardian code at the time of the question.
    code: Option<Code>,
}

/// What the service does after it has replied.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum After {
    Nothing,
    StopForUpdate,
    Remove,
}

pub struct Core<H> {
    pub config: Config,
    pub host: H,
    tries: Tries,
    removal_until: Option<Instant>,
    /// What the filters said about a site, asked before this was locked: that can take seconds.
    pub heard: Option<(String, Opinions)>,
}

/// The site the filters have to be asked about for this request.
pub fn site_to_check(r: &Request) -> Option<String> {
    match r {
        Request::Ask {
            what: Weaken::Allow(s), ..
        } => own_site(s).filter(|s| !rules::is_adult_site(s)),
        _ => None,
    }
}

/// Common address parts: blocking one of these would block most of the web.
const TOO_COMMON: [&str; 12] = [
    "https", "html", "index", "search", "google", "page", "home", "news", "info", "http", "site", "blog",
];
const SHARED_ENDINGS: [&str; 8] = ["co", "com", "net", "org", "gov", "edu", "ac", "go"];

fn word(input: &str) -> Option<String> {
    let w = input.trim().to_lowercase().replace([' ', '_'], "-");
    let ok = (4..=40).contains(&w.chars().count())
        && w.chars().all(|c| c.is_alphanumeric() || c == '-')
        && !w.starts_with('-')
        && !w.ends_with('-')
        && !TOO_COMMON.contains(&w.as_str());
    ok.then_some(w)
}

fn own_site(input: &str) -> Option<String> {
    rules::site_name(input).filter(|s| {
        let labels: Vec<&str> = s.split('.').collect();
        !(labels.len() == 2 && SHARED_ENDINGS.contains(&labels[0]))
    })
}

/// Not a public ending such as `co.uk`.
pub fn is_own_name(s: &str) -> bool {
    own_site(s).is_some_and(|o| o == s)
}

enum Entry {
    Site(String),
    Word(String),
}

fn entry(input: &str) -> Option<Entry> {
    if input.contains('.') {
        own_site(input).map(Entry::Site)
    } else {
        word(input).map(Entry::Word)
    }
}

impl<H: Host> Core<H> {
    pub fn new(config: Config, host: H) -> Self {
        Core {
            config,
            host,
            tries: Tries::default(),
            removal_until: None,
            heard: None,
        }
    }

    fn store(&mut self, c: Config) -> Reply {
        if self.host.save(&c) {
            self.config = c;
            Reply::Ok
        } else {
            Reply::Refused(Refusal::Failed)
        }
    }

    fn set_auto_update(&mut self, on: bool) -> Reply {
        if self.host.set_auto_update(on) {
            Reply::Ok
        } else {
            Reply::Refused(Refusal::Failed)
        }
    }

    /// Blocked by mistake? Only if no other family filter and none of our own lists call it 18+.
    fn can_allow(&mut self, site: &str) -> Result<(), Refusal> {
        if rules::is_adult_site(site) {
            return Err(Refusal::Adult);
        }
        if rules::vpn_sites().iter().any(|v| rules::under(site, v)) {
            return Err(Refusal::NotAllowed);
        }
        if rules::site(site, &self.config) == rules::Site::Open {
            return Err(Refusal::NoChange);
        }
        let o = match self.heard.take() {
            Some((s, o)) if s == site => o,
            _ => self.host.opinions(site),
        };
        match o.safety {
            Some(Answer::Open) => {}
            Some(Answer::Blocked) => return Err(Refusal::NotAllowed), // malware
            _ => return Err(Refusal::CannotCheck),
        }
        let (first, others) = o.family.split_first().ok_or(Refusal::CannotCheck)?;
        // The site exists, so "no such name" from a family filter also means it is blocked
        let blocks = |a: &Answer| *a != Answer::Open;
        match first {
            None => return Err(Refusal::CannotCheck),
            Some(a) if !blocks(a) => return Err(Refusal::NoChange),
            _ => {}
        }
        let heard: Vec<&Answer> = others.iter().flatten().collect();
        if heard.is_empty() {
            Err(Refusal::CannotCheck)
        } else if heard.into_iter().any(blocks) {
            Err(Refusal::Adult)
        } else {
            Ok(())
        }
    }

    fn check(&mut self, what: &Weaken) -> Result<Weaken, Refusal> {
        let c = self.config.clone();
        match what {
            Weaken::Allow(s) => {
                let site = own_site(s).ok_or(Refusal::NotValid)?;
                if c.blocked.contains(&site) {
                    return Ok(Weaken::Unblock(site));
                }
                self.can_allow(&site)?;
                Ok(Weaken::Allow(site))
            }
            Weaken::Unblock(s) => match entry(s).ok_or(Refusal::NotValid)? {
                Entry::Site(s) if c.blocked.contains(&s) => Ok(Weaken::Unblock(s)),
                Entry::Word(w) if c.words.contains(&w) => Ok(Weaken::Unblock(w)),
                _ => Err(Refusal::NoChange),
            },
            Weaken::TurnOff(t) => {
                let on = match t {
                    Toggle::AskPrivate => c.ask_private,
                    Toggle::CloseBypass => c.close_bypass,
                    Toggle::AutoUpdate => self.host.updates().automatic,
                };
                on.then_some(Weaken::TurnOff(*t)).ok_or(Refusal::NoChange)
            }
            Weaken::RemoveCode => c.code.is_some().then_some(Weaken::RemoveCode).ok_or(Refusal::NoChange),
            Weaken::Uninstall => Ok(Weaken::Uninstall),
        }
    }

    fn weaken(&mut self, what: Weaken, now: Instant) -> Reply {
        let mut c = self.config.clone();
        match what {
            Weaken::Allow(s) => c.allowed.push(s),
            Weaken::Unblock(s) => {
                c.blocked.retain(|b| *b != s);
                c.words.retain(|w| *w != s);
            }
            Weaken::TurnOff(Toggle::AskPrivate) => c.ask_private = false,
            Weaken::TurnOff(Toggle::CloseBypass) => c.close_bypass = false,
            Weaken::TurnOff(Toggle::AutoUpdate) => return self.set_auto_update(false),
            Weaken::RemoveCode => c.code = None,
            Weaken::Uninstall => {
                self.removal_until = Some(now + APPROVAL);
                return Reply::Ok;
            }
        }
        self.store(c)
    }

    pub fn handle(&mut self, s: &mut Session, r: Request, now: Instant) -> (Reply, After) {
        let no = |r| Reply::Refused(r);
        let mut c = self.config.clone();
        let reply = match r {
            Request::Status => {
                let (guards, closed_apps) = self.host.status();
                Reply::Status { guards, closed_apps }
            }
            Request::Settings => Reply::Settings(Settings::from(&self.config)),
            Request::Rules => Reply::Rules(Config { code: None, ..c }),
            Request::Repair => {
                self.host.repair();
                Reply::Ok
            }
            Request::Block(input) => match entry(&input) {
                None => no(Refusal::NotValid),
                Some(Entry::Site(s)) if rules::site(&s, &c) == rules::Site::Blocked => no(Refusal::NoChange),
                Some(Entry::Word(w)) if c.words.contains(&w) || rules::words().contains(&w) => no(Refusal::NoChange),
                Some(_) if c.blocked.len() + c.words.len() >= 300 => no(Refusal::NotAllowed),
                Some(Entry::Site(s)) => {
                    c.allowed.retain(|a| !rules::under(a, &s));
                    c.blocked.push(s);
                    self.store(c)
                }
                Some(Entry::Word(w)) => {
                    c.words.push(w);
                    self.store(c)
                }
            },
            Request::TurnOn(Toggle::AutoUpdate) => self.set_auto_update(true),
            Request::TurnOn(t) => {
                match t {
                    Toggle::AutoUpdate => {}
                    Toggle::AskPrivate => c.ask_private = true,
                    Toggle::CloseBypass => c.close_bypass = true,
                }
                self.store(c)
            }
            Request::SetReminder { source, on } => {
                c.hidden_reminders.retain(|h| *h != source);
                if !on {
                    c.hidden_reminders.push(source);
                }
                self.store_reminders(c)
            }
            Request::AddReminder(mut r) => {
                (r.en, r.source, r.ar) = (r.en.trim().into(), r.source.trim().into(), r.ar.trim().into());
                let fits = |t: &str, max| !t.is_empty() && t.chars().count() <= max;
                if !fits(&r.en, 600) || !fits(&r.source, 80) || r.ar.chars().count() > 600 {
                    no(Refusal::NotValid)
                } else if c.reminders.len() >= 100
                    || built_in_reminders()
                        .iter()
                        .chain(&c.reminders)
                        .any(|o| o.source == r.source)
                {
                    no(Refusal::NoChange)
                } else {
                    c.reminders.push(r);
                    self.store(c)
                }
            }
            Request::RemoveReminder(source) => {
                c.reminders.retain(|r| r.source != source);
                self.store_reminders(c)
            }
            Request::AddLink(mut l) => {
                (l.name, l.url) = (l.name.trim().into(), l.url.trim().into());
                if !l.url.contains("://") {
                    l.url = format!("https://{}", l.url);
                }
                match rules::site_name(&l.url) {
                    Some(_) if rules::is_explicit(&l.url, &l.name, &c) => no(Refusal::Adult),
                    Some(_)
                        if !l.name.is_empty()
                            && l.name.chars().count() <= 60
                            && l.url.len() <= 500
                            && c.links.len() < 20 =>
                    {
                        c.links.retain(|o| o.url != l.url);
                        c.links.push(l);
                        self.store(c)
                    }
                    _ => no(Refusal::NotValid),
                }
            }
            Request::RemoveLink(url) => {
                c.links.retain(|l| l.url != url);
                self.store(c)
            }
            Request::SetCode(code) => {
                // Otherwise a child could set one first and lock the parents out
                if c.code.is_some() || !s.admin {
                    no(Refusal::NotAllowed)
                } else if !(4..=64).contains(&code.trim().chars().count()) {
                    no(Refusal::NotValid)
                } else {
                    match self.host.new_code(code.trim()) {
                        Some(h) => {
                            c.code = Some(h);
                            self.store(c)
                        }
                        None => no(Refusal::Failed),
                    }
                }
            }
            Request::Ask { what, code } => match self.ask(what, code, s, now) {
                Ok(wait) => Reply::Wait(wait),
                Err(e) => no(e),
            },
            Request::Confirm => match s.gate.confirm(now) {
                Ok(_) if s.code != self.config.code => no(Refusal::Expired),
                Ok(what) => self.weaken(what, now),
                Err(e) => no(e),
            },
            Request::Updates => Reply::Updates(self.host.updates()),
            Request::CheckForUpdate => {
                self.host.check_for_update();
                Reply::Ok
            }
            Request::UpdateNow => self.host.update_now().map_or_else(no, |()| Reply::Ok),
            Request::Version => Reply::Version(env!("HAYA_VERSION").into()),
            Request::StopForUpdate if s.admin => return (Reply::Ok, After::StopForUpdate),
            Request::Remove if s.admin && self.removal_until.is_some_and(|t| now < t) => {
                return (Reply::Ok, After::Remove)
            }
            Request::StopForUpdate | Request::Remove => no(Refusal::NotAllowed),
        };
        (reply, After::Nothing)
    }

    fn ask(&mut self, what: Weaken, code: Option<String>, s: &mut Session, now: Instant) -> Result<u32, Refusal> {
        let what = self.check(&what)?;
        if let Some(stored) = &self.config.code {
            let code = code.ok_or(Refusal::CodeNeeded)?;
            let host = &self.host;
            self.tries.check(|| host.code_matches(code.trim(), stored), now)?;
        }
        s.code = self.config.code.clone();
        Ok(s.gate.ask(what, now))
    }

    fn store_reminders(&mut self, c: Config) -> Reply {
        let left = built_in_reminders()
            .iter()
            .filter(|r| !c.hidden_reminders.contains(&r.source))
            .count()
            + c.reminders.len();
        if left == 0 {
            Reply::Refused(Refusal::LastReminder)
        } else {
            self.store(c)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Link;
    use std::time::Duration;

    #[derive(Default)]
    struct Fake {
        /// Safety filter, then the family filters.
        answers: Vec<Option<Answer>>,
        updates: Updates,
        /// Every update that was started.
        started: u32,
    }

    impl Host for Fake {
        fn status(&self) -> (Vec<GuardState>, u32) {
            (vec![], 0)
        }
        fn save(&mut self, _: &Config) -> bool {
            true
        }
        fn repair(&mut self) {}
        fn opinions(&self, _: &str) -> Opinions {
            Opinions {
                safety: self.answers.first().copied().flatten(),
                family: self.answers.iter().skip(1).copied().collect(),
            }
        }
        fn new_code(&self, code: &str) -> Option<Code> {
            Some(Code {
                salt: String::new(),
                hash: code.into(),
            })
        }
        fn code_matches(&self, code: &str, stored: &Code) -> bool {
            code == stored.hash
        }
        fn updates(&self) -> Updates {
            self.updates.clone()
        }
        fn update_now(&mut self) -> Result<(), Refusal> {
            self.started += 1;
            Ok(())
        }
        fn set_auto_update(&mut self, on: bool) -> bool {
            self.updates.automatic = on;
            true
        }
    }

    struct Bench {
        core: Core<Fake>,
        s: Session,
        now: Instant,
    }

    impl Bench {
        fn new() -> Self {
            Bench {
                core: Core::new(Config::default(), Fake::default()),
                s: Session::default(),
                now: Instant::now(),
            }
        }
        fn send(&mut self, r: Request) -> Reply {
            self.core.handle(&mut self.s, r, self.now).0
        }
        fn ask(&mut self, what: Weaken) -> Reply {
            self.send(Request::Ask { what, code: None })
        }
        fn later(&mut self, s: u64) {
            self.now += Duration::from_secs(s);
        }
    }

    /// If this breaks, an 18+ site that our own list misses can be opened from the app.
    #[test]
    fn a_site_opens_only_when_the_other_filters_call_it_clean() {
        use Answer::{Blocked, Open};
        let mut b = Bench::new();
        let allow = || Weaken::Allow("forum.example".into());
        for (answers, want) in [
            (vec![Some(Open), Some(Blocked), Some(Open), Some(Open)], Reply::Wait(10)),
            (vec![Some(Open), Some(Blocked), Some(Open), None], Reply::Wait(10)),
            (
                vec![Some(Open), Some(Blocked), Some(Blocked), Some(Open)],
                Reply::Refused(Refusal::Adult),
            ),
            (
                vec![Some(Open), Some(Blocked), Some(Open), Some(None_)],
                Reply::Refused(Refusal::Adult),
            ),
            (
                vec![Some(Open), Some(Blocked), None, None],
                Reply::Refused(Refusal::CannotCheck),
            ),
            (
                vec![Some(Open), Some(Open), Some(Open), Some(Open)],
                Reply::Refused(Refusal::NoChange),
            ),
            (
                vec![Some(Blocked), Some(Blocked), Some(Open), Some(Open)],
                Reply::Refused(Refusal::NotAllowed),
            ),
            (vec![None, None, None, None], Reply::Refused(Refusal::CannotCheck)),
        ] {
            b.core.host.answers = answers;
            assert_eq!(b.ask(allow()), want);
        }
        b.core.host.answers = vec![Some(Open), Some(Blocked), Some(Open), Some(Open)];
        for (site, why) in [
            ("toongod.org", Refusal::Adult),
            ("nordvpn.com", Refusal::NotAllowed),
            ("my-porn.example", Refusal::Adult),
            ("word", Refusal::NotValid),
        ] {
            assert_eq!(b.ask(Weaken::Allow(site.into())), Reply::Refused(why), "{site}");
        }
    }
    use Answer::None as None_;

    #[test]
    fn weakening_waits_and_strengthening_does_not() {
        let mut b = Bench::new();
        assert_eq!(b.send(Request::Block("https://Games.example/x".into())), Reply::Ok);
        assert_eq!(b.send(Request::Block("Casino".into())), Reply::Ok);
        assert_eq!(
            (b.core.config.blocked.len(), b.core.config.words.as_slice()),
            (1, &["casino".to_string()][..])
        );

        assert_eq!(b.ask(Weaken::TurnOff(Toggle::AskPrivate)), Reply::Wait(10));
        assert_eq!(b.send(Request::Confirm), Reply::Refused(Refusal::TooSoon));
        assert!(b.core.config.ask_private);
        b.later(10);
        assert_eq!(b.send(Request::Confirm), Reply::Ok);
        assert!(!b.core.config.ask_private);
        assert_eq!(b.send(Request::TurnOn(Toggle::AskPrivate)), Reply::Ok);
        assert!(b.core.config.ask_private);

        // A site the user blocked themselves can be opened again without asking the filters
        assert_eq!(b.ask(Weaken::Allow("games.example".into())), Reply::Wait(10));
        b.later(10);
        assert_eq!(b.send(Request::Confirm), Reply::Ok);
        assert!(b.core.config.blocked.is_empty());
    }

    /// If this breaks, a slip of the finger blocks most of the web.
    #[test]
    fn entries_that_would_block_everything_are_refused() {
        let mut b = Bench::new();
        for bad in ["com", "co.uk", "com.pk", "www", "html", "a b.c d", "", "   ", "-----"] {
            assert_eq!(
                b.send(Request::Block(bad.into())),
                Reply::Refused(Refusal::NotValid),
                "{bad}"
            );
        }
        assert_eq!(b.send(Request::Block("x.com".into())), Reply::Ok);
    }

    /// If this breaks, the app can be removed without the 5-minute wait, or by a program without administrator rights.
    #[test]
    fn removal_needs_the_wait_and_an_administrator() {
        let mut b = Bench::new();
        b.s.admin = true;
        assert_eq!(b.send(Request::Remove), Reply::Refused(Refusal::NotAllowed));
        assert_eq!(b.ask(Weaken::Uninstall), Reply::Wait(300));
        b.later(300);
        assert_eq!(b.send(Request::Confirm), Reply::Ok);
        b.s.admin = false;
        assert_eq!(b.send(Request::Remove), Reply::Refused(Refusal::NotAllowed));
        b.s.admin = true;
        let now = b.now;
        assert_eq!(
            b.core.handle(&mut b.s, Request::Remove, now),
            (Reply::Ok, After::Remove)
        );
        b.later(600);
        assert_eq!(b.send(Request::Remove), Reply::Refused(Refusal::NotAllowed));
    }

    #[test]
    fn a_guardian_code_guards_every_weakening() {
        let mut b = Bench::new();
        // A question from before the code can't be confirmed after it was set
        assert_eq!(b.ask(Weaken::TurnOff(Toggle::CloseBypass)), Reply::Wait(10));
        assert_eq!(
            b.send(Request::SetCode("child-1".into())),
            Reply::Refused(Refusal::NotAllowed)
        );
        b.s.admin = true;
        assert_eq!(b.send(Request::SetCode("12".into())), Reply::Refused(Refusal::NotValid));
        assert_eq!(b.send(Request::SetCode("river-7".into())), Reply::Ok);
        b.later(10);
        assert_eq!(b.send(Request::Confirm), Reply::Refused(Refusal::Expired));
        assert_eq!(
            b.send(Request::SetCode("other-1".into())),
            Reply::Refused(Refusal::NotAllowed)
        );
        assert_eq!(b.ask(Weaken::Uninstall), Reply::Refused(Refusal::CodeNeeded));
        let with = |c: &str| Request::Ask {
            what: Weaken::RemoveCode,
            code: Some(c.into()),
        };
        assert_eq!(b.send(with("nope")), Reply::Refused(Refusal::WrongCode));
        assert_eq!(b.send(with("river-7")), Reply::Wait(10));
        assert!(matches!(b.send(Request::Rules), Reply::Rules(c) if c.code.is_none()));
    }

    /// If this breaks, a program or a person can use the updater to stop, change or remove the guard.
    #[test]
    fn an_update_request_cannot_stop_change_or_remove_the_guard() {
        let mut b = Bench::new();
        let before = b.core.config.clone();
        for admin in [false, true] {
            b.s.admin = admin;
            for r in [
                Request::Updates,
                Request::Version,
                Request::CheckForUpdate,
                Request::UpdateNow,
                Request::TurnOn(Toggle::AutoUpdate),
            ] {
                let now = b.now;
                assert_eq!(b.core.handle(&mut b.s, r.clone(), now).1, After::Nothing, "{r:?}");
                assert_eq!(b.send(Request::Confirm), Reply::Refused(Refusal::NotAsked), "{r:?}");
                assert_eq!(b.send(Request::Remove), Reply::Refused(Refusal::NotAllowed), "{r:?}");
            }
        }
        assert_eq!(b.core.config, before);
        // Nor can it say what to install
        for bad in [
            r#"{"update_now":"C:\\evil.exe"}"#,
            r#"{"update_now":{"version":"0.0.1"}}"#,
            r#"{"check_for_update":"https://evil.example"}"#,
        ] {
            assert!(serde_json::from_str::<Request>(bad).is_err(), "{bad}");
        }
        assert_eq!(
            serde_json::from_str::<Request>("\"update_now\"").unwrap(),
            Request::UpdateNow
        );
    }

    /// If this breaks, updates can be switched off on an impulse, or without the guardian.
    #[test]
    fn turning_updates_off_needs_the_wait_and_the_code() {
        let mut b = Bench::new();
        assert_eq!(b.send(Request::TurnOn(Toggle::AutoUpdate)), Reply::Ok);
        let off = |code: Option<&str>| Request::Ask {
            what: Weaken::TurnOff(Toggle::AutoUpdate),
            code: code.map(Into::into),
        };
        assert_eq!(b.send(off(None)), Reply::Wait(10));
        assert_eq!(b.send(Request::Confirm), Reply::Refused(Refusal::TooSoon));
        assert!(b.core.host.updates.automatic);

        b.s.admin = true;
        assert_eq!(b.send(Request::SetCode("river-7".into())), Reply::Ok);
        assert_eq!(b.send(off(None)), Reply::Refused(Refusal::CodeNeeded));
        assert_eq!(b.send(off(Some("nope"))), Reply::Refused(Refusal::WrongCode));
        assert_eq!(b.send(off(Some("river-7"))), Reply::Wait(10));
        b.later(10);
        assert_eq!(b.send(Request::Confirm), Reply::Ok);
        assert!(!b.core.host.updates.automatic);
        assert_eq!(b.send(off(Some("river-7"))), Reply::Refused(Refusal::NoChange));
        // Turning it on needs nothing
        assert_eq!(b.send(Request::TurnOn(Toggle::AutoUpdate)), Reply::Ok);
        assert!(b.core.host.updates.automatic);
        assert_eq!(b.core.host.started, 0);
    }

    #[test]
    fn reminders_and_links() {
        let mut b = Bench::new();
        for r in built_in_reminders().iter().skip(1) {
            assert_eq!(
                b.send(Request::SetReminder {
                    source: r.source.clone(),
                    on: false
                }),
                Reply::Ok
            );
        }
        let last = built_in_reminders()[0].source.clone();
        assert_eq!(
            b.send(Request::SetReminder {
                source: last,
                on: false
            }),
            Reply::Refused(Refusal::LastReminder)
        );
        let link = |name: &str, url: &str| {
            Request::AddLink(Link {
                name: name.into(),
                url: url.into(),
            })
        };
        assert_eq!(b.send(link("Library", "library.example")), Reply::Ok);
        assert_eq!(b.core.config.links[0].url, "https://library.example");
        assert_eq!(b.send(link("Bad", "toongod.org")), Reply::Refused(Refusal::Adult));
        assert_eq!(
            b.send(link("Script", "javascript:alert(1)")),
            Reply::Refused(Refusal::NotValid)
        );
    }
}
