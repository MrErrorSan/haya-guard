//! What the window, the watcher and the service say to each other: one JSON object per line over a named pipe.
//! Making protection stronger is one request. Making it weaker is `Ask`, a wait the service keeps, then `Confirm` on the
//! same connection. Closing the connection cancels.
use crate::config::{Config, Link, Reminder};
use serde::{Deserialize, Serialize};

pub const PIPE: &str = r"\\.\pipe\HayaGuard";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Toggle {
    AskPrivate,
    CloseBypass,
    AutoUpdate,
}

/// Everything that makes protection weaker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weaken {
    /// Open a site that was blocked by mistake. An 18+ site is always refused.
    Allow(String),
    Unblock(String),
    TurnOff(Toggle),
    RemoveCode,
    Uninstall,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    Status,
    /// Settings for the window. The 18+ lists are never sent.
    Settings,
    /// Settings for the watcher.
    Rules,
    Repair,
    /// A site or a word.
    Block(String),
    TurnOn(Toggle),
    SetReminder {
        source: String,
        on: bool,
    },
    AddReminder(Reminder),
    RemoveReminder(String),
    AddLink(Link),
    RemoveLink(String),
    SetCode(String),
    Ask {
        what: Weaken,
        code: Option<String>,
    },
    Confirm,
    /// How updating goes, for the window.
    Updates,
    /// None of these carries an address, a file or a version: the service decides what it trusts.
    CheckForUpdate,
    UpdateNow,
    /// Which version answers. It answers only after its settings and its record were read and the guards applied once.
    Version,
    /// Setup only (administrator): stop for an update and keep the protection in place.
    StopForUpdate,
    /// Setup only (administrator): undo everything. Works only after an approved `Weaken::Uninstall`.
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Guard {
    /// The filtering DNS on every network.
    Filter,
    /// Browser rules and SafeSearch.
    Browsers,
    /// Other DNS servers, VPN apps and VPN sites.
    Bypass,
    /// Checks the page in front, private windows included.
    Watcher,
    /// The second scheduled check that restarts the service.
    Repair,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuardState {
    pub guard: Guard,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Not a site name or a usable word.
    NotValid,
    /// 18+, so it stays blocked.
    Adult,
    /// Already open or already in that state: nothing to do.
    NoChange,
    /// Couldn't check the site, for example without internet.
    CannotCheck,
    CodeNeeded,
    WrongCode,
    /// Too many wrong codes: try again later.
    TryLater,
    TooSoon,
    /// The wait was over long ago, or a code was set since: ask again.
    Expired,
    NotAsked,
    NotAllowed,
    LastReminder,
    /// Not while an update is running.
    Updating,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub blocked_count: usize,
    pub allowed_count: usize,
    pub word_count: usize,
    pub ask_private: bool,
    pub close_bypass: bool,
    pub has_code: bool,
    pub hidden_reminders: Vec<String>,
    pub reminders: Vec<Reminder>,
    pub links: Vec<Link>,
}

impl From<&Config> for Settings {
    fn from(c: &Config) -> Self {
        Settings {
            blocked_count: c.blocked.len(),
            allowed_count: c.allowed.len(),
            word_count: c.words.len(),
            ask_private: c.ask_private,
            close_bypass: c.close_bypass,
            has_code: c.code.is_some(),
            hidden_reminders: c.hidden_reminders.clone(),
            reminders: c.reminders.clone(),
            links: c.links.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    #[default]
    Unknown,
    Checking,
    Latest,
    /// Installed at the next start, or by `UpdateNow`.
    Ready,
    Updated,
    Failed,
    /// The last check got no answer.
    NoAnswer,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Updates {
    /// The version that runs.
    pub version: String,
    /// This copy can update itself.
    pub available: bool,
    pub automatic: bool,
    pub state: UpdateState,
    /// The version that is ready, or that failed.
    pub other: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Ok,
    Status {
        guards: Vec<GuardState>,
        /// Goes up each time a bypass app is closed, so the watcher can show a reminder.
        closed_apps: u32,
    },
    Settings(Settings),
    /// The code's hash is left out.
    Rules(Config),
    /// The wait has started: `Confirm` works after this many seconds.
    Wait(u32),
    Updates(Updates),
    Version(String),
    Refused(Refusal),
}
