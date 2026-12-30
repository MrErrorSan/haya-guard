//! Records every registry value before changing it, so that uninstalling puts each one back.
//! `apply` takes the full list of wanted values; anything it set earlier and that is no longer wanted is put back too.
use crate::config::save_json;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use winreg::enums::{RegType, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Data {
    kind: u32,
    bytes: Vec<u8>,
}

impl Data {
    pub fn number(n: u32) -> Self {
        Data {
            kind: 4,
            bytes: n.to_le_bytes().into(),
        }
    }
    fn utf16(kind: u32, s: &str) -> Self {
        Data {
            kind,
            bytes: s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        }
    }
    pub fn text(s: &str) -> Self {
        Self::utf16(1, &format!("{s}\0"))
    }
    pub fn texts(s: &str) -> Self {
        Self::utf16(7, &format!("{s}\0\0"))
    }
}

#[derive(Clone, Debug)]
pub struct Want {
    pub path: String,
    pub name: String,
    pub data: Data,
}

impl Want {
    pub fn new(path: impl Into<String>, name: impl Into<String>, data: Data) -> Self {
        Want {
            path: path.into(),
            name: name.into(),
            data,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub before: Option<Data>,
    pub ours: Data,
}

/// A network's own DNS servers before installing. Empty means "from the router".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Adapter {
    pub guid: String,
    pub v4: String,
    pub v6: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Content {
    values: Vec<Entry>,
    keys: Vec<String>,
    adapters: Vec<Adapter>,
}

pub struct Journal {
    root: RegKey,
    file: PathBuf,
    c: Content,
    /// Something in `c` isn't on disk yet. Nothing on the PC may be changed while this is true.
    unsaved: bool,
    /// An earlier record is gone, although our settings are there: a value equal to ours says nothing about the original.
    pub lost: bool,
}

impl Journal {
    pub fn open(file: &Path) -> io::Result<Self> {
        Self::open_in(RegKey::predef(HKEY_LOCAL_MACHINE), file)
    }

    /// A damaged journal is an error: starting a fresh one would record our own values as the PC's original state.
    pub fn open_in(root: RegKey, file: &Path) -> io::Result<Self> {
        let c = match std::fs::read(file) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Content::default(),
            Err(e) => return Err(e),
        };
        Ok(Journal {
            root,
            file: file.into(),
            c,
            unsaved: false,
            lost: false,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.c.values.is_empty() && self.c.adapters.is_empty()
    }

    /// Must succeed before each change. A failed attempt is tried again next time, never skipped.
    pub fn save(&mut self) -> io::Result<()> {
        if self.unsaved {
            save_json(&self.file, &self.c)?;
            self.unsaved = false;
        }
        Ok(())
    }

    pub fn read(&self, path: &str, name: &str) -> Option<Data> {
        let v = self.root.open_subkey(path).ok()?.get_raw_value(name).ok()?;
        Some(Data {
            kind: v.vtype as u32,
            bytes: v.bytes,
        })
    }

    fn write(&self, path: &str, name: &str, d: &Data) -> io::Result<()> {
        let (key, _) = self.root.create_subkey(path)?;
        let vtype = match d.kind {
            1 => RegType::REG_SZ,
            2 => RegType::REG_EXPAND_SZ,
            3 => RegType::REG_BINARY,
            4 => RegType::REG_DWORD,
            7 => RegType::REG_MULTI_SZ,
            11 => RegType::REG_QWORD,
            _ => RegType::REG_NONE,
        };
        key.set_raw_value(
            name,
            &RegValue {
                bytes: d.bytes.clone(),
                vtype,
            },
        )
    }

    fn delete(&self, path: &str, name: &str) -> io::Result<()> {
        match self
            .root
            .open_subkey_with_flags(path, KEY_READ | KEY_WRITE)
            .and_then(|k| k.delete_value(name))
        {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn note_new_keys(&mut self, path: &str) {
        let mut at = String::new();
        for part in path.split('\\') {
            if !at.is_empty() {
                at.push('\\');
            }
            at.push_str(part);
            if !self.c.keys.contains(&at) && self.root.open_subkey(&at).is_err() {
                self.c.keys.push(at.clone());
            }
        }
    }

    /// Returns true when something had to be changed.
    pub fn apply(&mut self, wants: &[Want]) -> io::Result<bool> {
        let same = |e: &Entry, w: &Want| e.path == w.path && e.name == w.name;
        let index: std::collections::HashMap<(&str, &str), &Want> =
            wants.iter().map(|w| ((w.path.as_str(), w.name.as_str()), w)).collect();
        let (keep, stale): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.c.values)
            .into_iter()
            .partition(|e| index.contains_key(&(e.path.as_str(), e.name.as_str())));
        self.c.values = keep;
        self.unsaved |= !stale.is_empty();
        for w in wants {
            match self.c.values.iter_mut().find(|e| same(e, w)) {
                Some(e) if e.ours == w.data => {}
                Some(e) => {
                    e.ours = w.data.clone();
                    self.unsaved = true;
                }
                None => {
                    self.note_new_keys(&w.path);
                    let before = self.read(&w.path, &w.name).filter(|d| !self.lost || *d != w.data);
                    self.c.values.push(Entry {
                        path: w.path.clone(),
                        name: w.name.clone(),
                        before,
                        ours: w.data.clone(),
                    });
                    self.unsaved = true;
                }
            }
        }
        // Put stale ones back before they leave the journal
        let mut changed = false;
        for e in &stale {
            if let Err(err) = self.put_back(e) {
                self.c.values.extend(stale.iter().cloned()); // still ours to put back
                return Err(err);
            }
            changed = true;
        }
        self.save()?;
        for w in wants {
            if self.read(&w.path, &w.name).as_ref() != Some(&w.data) {
                self.write(&w.path, &w.name, &w.data)?;
                changed = true;
            }
        }
        if !stale.is_empty() {
            self.drop_empty_keys(true);
        }
        Ok(changed)
    }

    /// Someone else's later change is left alone.
    fn put_back(&self, e: &Entry) -> io::Result<()> {
        if self.read(&e.path, &e.name).as_ref() != Some(&e.ours) {
            return Ok(());
        }
        match &e.before {
            Some(d) => self.write(&e.path, &e.name, d),
            None => self.delete(&e.path, &e.name),
        }
    }

    /// Removes keys that we created and that are empty now, deepest first.
    fn drop_empty_keys(&mut self, unused_only: bool) {
        let mut keys = self.c.keys.clone();
        keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
        for k in keys {
            if unused_only && self.c.values.iter().any(|v| v.path.starts_with(&k)) {
                continue;
            }
            let empty = self
                .root
                .open_subkey(&k)
                .is_ok_and(|key| key.enum_values().next().is_none() && key.enum_keys().next().is_none());
            if empty {
                let _ = self.root.delete_subkey(&k);
            }
        }
        let root = &self.root;
        self.c.keys.retain(|k| root.open_subkey(k).is_ok());
    }

    pub fn adapter(&self, guid: &str) -> Option<&Adapter> {
        self.c.adapters.iter().find(|a| a.guid == guid)
    }

    pub fn adapters(&self) -> &[Adapter] {
        &self.c.adapters
    }

    /// Saved before the caller changes the network.
    pub fn note_adapter(&mut self, a: Adapter) -> io::Result<()> {
        if self.adapter(&a.guid).is_none() {
            self.c.adapters.push(a);
            self.unsaved = true;
        }
        self.save()
    }

    /// Puts every registry value back. Values that fail stay in the journal, for another try.
    pub fn restore_values(&mut self) -> io::Result<()> {
        let mut last = Ok(());
        let mut left = vec![];
        for e in std::mem::take(&mut self.c.values) {
            if let Err(err) = self.put_back(&e) {
                last = Err(err);
                left.push(e);
            }
        }
        self.c.values = left;
        self.drop_empty_keys(false);
        self.unsaved = true;
        self.save()?;
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winreg::enums::HKEY_CURRENT_USER;

    /// A throwaway corner of the current user's registry.
    struct Bench {
        root: RegKey,
        name: String,
        file: PathBuf,
    }

    impl Bench {
        fn new(tag: &str) -> Self {
            let name = format!(r"Software\HayaGuardTest-{tag}-{}", std::process::id());
            let (root, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&name).unwrap();
            let file = std::env::temp_dir().join(format!("haya-journal-{tag}-{}.json", std::process::id()));
            Bench { root, name, file }
        }
        fn journal(&self) -> Journal {
            let root = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey_with_flags(&self.name, KEY_READ | KEY_WRITE)
                .unwrap();
            Journal::open_in(root, &self.file).unwrap()
        }
        fn dump(&self) -> String {
            fn walk(k: &RegKey, at: &str, out: &mut Vec<String>) {
                out.extend(k.enum_values().flatten().map(|(n, v)| format!("{at}:{n}={v:?}")));
                for s in k.enum_keys().flatten() {
                    out.push(format!("{at}\\{s}"));
                    walk(&k.open_subkey(&s).unwrap(), &format!("{at}\\{s}"), out);
                }
            }
            let mut out = vec![];
            walk(&self.root, "", &mut out);
            out.sort();
            out.join("\n")
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.name);
            let _ = std::fs::remove_file(&self.file);
        }
    }

    /// If this breaks, uninstalling leaves policies behind or wipes ones the PC already had.
    #[test]
    fn restores_the_exact_state_from_before() {
        let b = Bench::new("exact");
        let (k, _) = b.root.create_subkey(r"Policies\Browser").unwrap();
        k.set_value("Mode", &"auto").unwrap();
        k.set_value("Other", &7u32).unwrap();
        k.create_subkey("Block")
            .unwrap()
            .0
            .set_value("1", &"old.example")
            .unwrap();
        let before = b.dump();

        let mut wants = vec![
            Want::new(r"Policies\Browser", "Mode", Data::text("off")),
            Want::new(r"Policies\Browser", "Safe", Data::number(1)),
            Want::new(r"Policies\Browser\Block", "5001", Data::text("a.example")),
            Want::new(r"Policies\Browser\Block", "5002", Data::text("b.example")),
            Want::new(r"Policies\New\Deep\Rule", "Name", Data::texts(".c.example")),
        ];
        assert!(b.journal().apply(&wants).unwrap());
        assert!(!b.journal().apply(&wants).unwrap(), "a second run changes nothing");

        // Tampering is repaired, and must not be recorded as the original state
        k.set_value("Mode", &"secure").unwrap();
        b.root.delete_subkey_all(r"Policies\New").unwrap();
        assert!(b.journal().apply(&wants).unwrap());
        // A shorter list later on: the unused entry goes away
        wants.remove(3);
        assert!(b.journal().apply(&wants).unwrap());
        assert!(!b.dump().contains("5002"));

        b.journal().restore_values().unwrap();
        assert_eq!(b.dump(), before);
        assert!(b.journal().is_empty());
    }

    #[test]
    fn a_change_made_by_someone_else_survives_the_uninstall() {
        let b = Bench::new("other");
        b.journal().apply(&[Want::new("P", "Mode", Data::text("off"))]).unwrap();
        b.root
            .open_subkey_with_flags("P", KEY_WRITE)
            .unwrap()
            .set_value("Mode", &"company")
            .unwrap();
        b.journal().restore_values().unwrap();
        assert!(b.dump().contains("company"));
    }

    /// If this breaks, a full disk or a missing folder makes our own settings permanent.
    #[test]
    fn nothing_is_changed_without_a_saved_record() {
        let b = Bench::new("unsaved");
        let before = b.dump();
        let mut j = b.journal();
        j.file = b.file.join("no such folder").join("journal.json");
        let wants = [Want::new("P", "Mode", Data::text("off"))];
        assert!(j.apply(&wants).is_err() && j.apply(&wants).is_err());
        assert_eq!(b.dump(), before);
        j.file = b.file.clone();
        assert!(j.apply(&wants).unwrap());
        b.journal().restore_values().unwrap();
        assert_eq!(b.dump(), before);
    }

    #[test]
    fn our_own_values_are_not_the_original_after_a_lost_record() {
        let b = Bench::new("lost");
        let before = b.dump();
        let wants = [Want::new("P", "Mode", Data::text("off"))];
        b.journal().apply(&wants).unwrap();
        std::fs::remove_file(&b.file).unwrap();
        let mut j = b.journal();
        j.lost = true;
        j.apply(&wants).unwrap();
        j.restore_values().unwrap();
        assert!(!b.dump().contains("Mode"));
        let _ = b.root.delete_subkey("P");
        assert_eq!(b.dump(), before);
    }

    #[test]
    fn a_damaged_journal_is_never_replaced() {
        let b = Bench::new("damaged");
        std::fs::write(&b.file, "{oops").unwrap();
        assert!(Journal::open_in(RegKey::predef(HKEY_CURRENT_USER), &b.file).is_err());
    }
}
