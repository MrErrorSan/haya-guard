//! What the people using this PC chose. Kept by the service in an administrators-only file.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    #[serde(default)]
    pub ar: String,
    pub en: String,
    #[serde(rename = "ref")]
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub name: String,
    pub url: String,
}

/// The guardian's code, stretched with PBKDF2. Hex.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Code {
    pub salt: String,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub blocked: Vec<String>,
    pub allowed: Vec<String>,
    pub words: Vec<String>,
    pub ask_private: bool,
    pub close_bypass: bool,
    /// Sources of the built-in reminders that are switched off.
    pub hidden_reminders: Vec<String>,
    pub reminders: Vec<Reminder>,
    pub links: Vec<Link>,
    pub code: Option<Code>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            blocked: vec![],
            allowed: vec![],
            words: vec![],
            ask_private: true,
            close_bypass: true,
            hidden_reminders: vec![],
            reminders: vec![],
            links: vec![],
            code: None,
        }
    }
}

pub const FILE: &str = "config.json";
/// Made by setup before it replaces the programs.
pub const KEPT: &str = "config.previous.json";

impl Config {
    /// A missing file is a fresh start. A damaged one is an error, so that its choices aren't silently overwritten.
    pub fn load(path: &Path) -> std::io::Result<Config> {
        match std::fs::read(path) {
            Ok(b) => Ok(serde_json::from_slice(&b)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e),
        }
    }

    /// The settings in `dir`. When they can't be read, the copy that setup kept for an update that was interrupted: the
    /// defaults would lose the guardian code. The service deletes that copy as soon as an update is over.
    pub fn load_from(dir: &Path) -> std::io::Result<Config> {
        let path = dir.join(FILE);
        Config::load(&path).or_else(|e| {
            let kept = std::fs::read(dir.join(KEPT)).ok();
            let Some(c) = kept.and_then(|b| serde_json::from_slice::<Config>(&b).ok()) else {
                return Err(e);
            };
            // For a look
            let _ = std::fs::rename(&path, dir.join("config.damaged.json"));
            c.save(&path)?;
            Ok(c)
        })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        save_json(path, self)
    }
}

/// Writes beside the file and then swaps it in, so a power cut can't leave half a file.
pub fn save_json(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let file = std::fs::File::create(&tmp)?;
    serde_json::to_writer_pretty(&file, value)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

pub fn built_in_reminders() -> Vec<Reminder> {
    serde_json::from_str(include_str!("../../quotes.json").trim_start_matches('\u{feff}'))
        .expect("quotes.json is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this breaks, an update turns a check off or forgets someone's choices.
    #[test]
    fn missing_fields_keep_the_safe_default() {
        let c: Config = serde_json::from_str(r#"{"blocked":["a.example"]}"#).unwrap();
        assert!(c.ask_private && c.close_bypass);
        assert_eq!(c.blocked, ["a.example"]);
    }

    #[test]
    fn saves_loads_and_refuses_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("haya-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        let c = Config {
            words: vec!["casino".into()],
            ..Config::default()
        };
        c.save(&path).unwrap();
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), c);
        std::fs::write(&path, "{").unwrap();
        assert!(Config::load(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// If this breaks, a power cut during an update loses the guardian code, or a copy replaces settings that are fine.
    #[test]
    fn settings_that_cannot_be_read_come_from_the_kept_copy() {
        let dir = std::env::temp_dir().join(format!("haya-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let with = |word: &str| Config {
            words: vec![word.into()],
            code: Some(Code {
                salt: "s".into(),
                hash: word.into(),
            }),
            ..Config::default()
        };
        with("kept").save(&dir.join(KEPT)).unwrap();
        with("now").save(&dir.join(FILE)).unwrap();
        assert_eq!(Config::load_from(&dir).unwrap(), with("now"));
        // As a power cut can leave it
        std::fs::write(dir.join(FILE), [0; 64]).unwrap();
        assert_eq!(Config::load_from(&dir).unwrap(), with("kept"));
        assert_eq!(Config::load(&dir.join(FILE)).unwrap(), with("kept"));
        // Neither can be read: the caller decides
        std::fs::write(dir.join(FILE), "{").unwrap();
        std::fs::write(dir.join(KEPT), "{").unwrap();
        assert!(Config::load_from(&dir).is_err());
        std::fs::remove_file(dir.join(KEPT)).unwrap();
        assert!(Config::load_from(&dir).is_err());
        // Deleted settings are a fresh start, as ever: the copy is only for damage
        std::fs::remove_file(dir.join(FILE)).unwrap();
        with("kept").save(&dir.join(KEPT)).unwrap();
        assert_eq!(Config::load_from(&dir).unwrap(), Config::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_built_in_reminder_has_text_and_a_source() {
        let r = built_in_reminders();
        assert!(!r.is_empty() && r.iter().all(|r| !r.en.is_empty() && !r.source.is_empty()));
    }
}
