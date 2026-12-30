//! The wait before protection gets weaker. One per connection, kept by the service, so the window can't shorten it.
use crate::proto::{Refusal, Weaken};
use std::time::{Duration, Instant};

pub const WAIT: Duration = Duration::from_secs(10);
pub const UNINSTALL_WAIT: Duration = Duration::from_secs(300);
/// How long a finished wait can still be confirmed. Without an end, it could be kept ready for a weak moment.
pub const READY: Duration = Duration::from_secs(120);
pub const UNINSTALL_READY: Duration = Duration::from_secs(600);
/// How long an approved uninstall stays approved.
pub const APPROVAL: Duration = Duration::from_secs(600);

pub fn wait_for(what: &Weaken) -> Duration {
    match what {
        Weaken::Uninstall => UNINSTALL_WAIT,
        _ => WAIT,
    }
}

#[derive(Default)]
pub struct Gate(Option<(Weaken, Instant)>);

impl Gate {
    /// Starts (or restarts) the wait and returns its length in seconds.
    pub fn ask(&mut self, what: Weaken, now: Instant) -> u32 {
        let wait = wait_for(&what);
        self.0 = Some((what, now + wait));
        wait.as_secs() as u32
    }

    /// What may go ahead. A confirmation counts once.
    pub fn confirm(&mut self, now: Instant) -> Result<Weaken, Refusal> {
        match &self.0 {
            None => Err(Refusal::NotAsked),
            Some((_, ready)) if now < *ready => Err(Refusal::TooSoon),
            Some((what, ready)) => {
                let what = what.clone();
                let end = *ready
                    + if what == Weaken::Uninstall {
                        UNINSTALL_READY
                    } else {
                        READY
                    };
                self.0 = None;
                if now < end {
                    Ok(what)
                } else {
                    Err(Refusal::Expired)
                }
            }
        }
    }
}

/// Slows down guessing the guardian's code: after 5 wrong tries, 15 minutes of refusals.
#[derive(Default)]
pub struct Tries {
    wrong: u32,
    until: Option<Instant>,
}

impl Tries {
    pub fn check(&mut self, right: impl FnOnce() -> bool, now: Instant) -> Result<(), Refusal> {
        if self.until.is_some_and(|t| now < t) {
            return Err(Refusal::TryLater);
        }
        if right() {
            *self = Tries::default();
            return Ok(());
        }
        self.wrong += 1;
        if self.wrong >= 5 {
            *self = Tries {
                wrong: 0,
                until: Some(now + Duration::from_secs(900)),
            };
        }
        Err(Refusal::WrongCode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this breaks, protection can be removed without the wait.
    #[test]
    fn nothing_gets_weaker_before_the_wait_is_over() {
        let t = Instant::now();
        let mut g = Gate::default();
        assert_eq!(g.confirm(t), Err(Refusal::NotAsked));
        assert_eq!(g.ask(Weaken::Uninstall, t), 300);
        assert_eq!(g.confirm(t + Duration::from_secs(299)), Err(Refusal::TooSoon));
        // A short request must not inherit time already waited, nor pass on its short wait to an uninstall
        assert_eq!(g.ask(Weaken::RemoveCode, t + Duration::from_secs(299)), 10);
        assert_eq!(g.confirm(t + Duration::from_secs(300)), Err(Refusal::TooSoon));
        assert_eq!(g.confirm(t + Duration::from_secs(309)), Ok(Weaken::RemoveCode));
        assert_eq!(g.confirm(t + Duration::from_secs(310)), Err(Refusal::NotAsked));
    }

    #[test]
    fn a_finished_wait_cannot_be_kept_for_later() {
        let t = Instant::now();
        let mut g = Gate::default();
        g.ask(Weaken::RemoveCode, t);
        assert_eq!(g.confirm(t + WAIT + READY), Err(Refusal::Expired));
        assert_eq!(g.confirm(t + WAIT + READY), Err(Refusal::NotAsked));
    }

    #[test]
    fn code_guesses_are_limited() {
        let t = Instant::now();
        let mut tries = Tries::default();
        for _ in 0..5 {
            assert_eq!(tries.check(|| false, t), Err(Refusal::WrongCode));
        }
        assert_eq!(tries.check(|| true, t), Err(Refusal::TryLater));
        assert_eq!(tries.check(|| true, t + Duration::from_secs(900)), Ok(()));
    }
}
