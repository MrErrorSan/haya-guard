//! The real request handling behind the real pipe, with guards that only pretend. Changes nothing on the PC.
//! For trying the window and the watcher: `rehearsal [seconds each wait is shortened by] [broken]`
use haya_engine::config::{Code, Config};
use haya_engine::core::{Core, Host, Opinions};
use haya_engine::dns::Answer;
use haya_engine::proto::{Guard::*, GuardState, Refusal, Request, UpdateState, Updates, PIPE};
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Pretend {
    broken: bool,
    updates: Updates,
}

impl Host for Pretend {
    fn status(&self) -> (Vec<GuardState>, u32) {
        let on = |guard| GuardState {
            guard,
            on: !(self.broken && guard == Filter),
        };
        ([Filter, Browsers, Bypass, Watcher, Repair].map(on).into(), 0)
    }
    fn save(&mut self, c: &Config) -> bool {
        // Only in a `page` folder beside this program, to try the page with the watcher
        let page = haya_engine::win::program_dir().join("page");
        !page.exists() || std::fs::write(page.join("data.js"), haya_engine::page::data_js(c)).is_ok()
    }
    fn repair(&mut self) {
        self.broken = false;
    }
    fn opinions(&self, _: &str) -> Opinions {
        Opinions {
            safety: Some(Answer::Open),
            family: vec![Some(Answer::Blocked), Some(Answer::Open)],
        }
    }
    fn new_code(&self, code: &str) -> Option<Code> {
        haya_engine::win::crypto::new_code(code)
    }
    fn code_matches(&self, code: &str, stored: &Code) -> bool {
        haya_engine::win::crypto::matches(code, stored)
    }
    fn updates(&self) -> Updates {
        self.updates.clone()
    }
    fn check_for_update(&mut self) {
        (self.updates.state, self.updates.other) = (UpdateState::Ready, "9.0.0".into());
    }
    fn update_now(&mut self) -> Result<(), Refusal> {
        self.updates.state = UpdateState::Failed;
        Ok(())
    }
    fn set_auto_update(&mut self, on: bool) -> bool {
        self.updates.automatic = on;
        true
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let skip = Duration::from_secs(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0));
    let mut guards = Pretend {
        broken: args.iter().any(|a| a == "broken"),
        updates: Updates {
            version: haya_engine::win::updates::VERSION.into(),
            available: true,
            automatic: true,
            ..Updates::default()
        },
    };
    guards.save(&Config::default());
    let core = Mutex::new(Core::new(Config::default(), guards));
    let e = haya_engine::win::pipe::serve(PIPE, move |s, r| {
        let now = Instant::now() + if r == Request::Confirm { skip } else { Duration::ZERO };
        s.admin |= matches!(r, Request::SetCode(_));
        core.lock().unwrap().handle(s, r, now).0
    });
    eprintln!("{e}");
}
