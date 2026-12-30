//! Looks at the browser window in front: its address and title. Nothing is stored, logged or sent.
use super::{process, program_dir};
use crate::config::Config;
use crate::dns::{self, Answer};
use crate::rules::{self, guards, Site};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindow, PostMessageW, WM_CLOSE,
};

/// What the watcher asks its owner to show.
pub trait Screens {
    /// The tab couldn't be turned into our page and was closed.
    fn reminder(&mut self, browser: isize);
    /// Returns true to continue in the private window.
    fn ask_private(&mut self, browser: isize) -> bool;
}

fn front() -> isize {
    // SAFETY: no arguments.
    unsafe { GetForegroundWindow() as isize }
}

fn title_of(h: isize) -> String {
    let mut buf = [0u16; 1024];
    // SAFETY: the buffer is passed with its length.
    let n = unsafe { GetWindowTextW(h as _, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn press(keys: &[u16]) {
    let input = |k: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let all: Vec<INPUT> = keys
        .iter()
        .map(|k| input(*k, false))
        .chain(keys.iter().rev().map(|k| input(*k, true)))
        .collect();
    // SAFETY: the list is passed with its length and element size.
    unsafe { SendInput(all.len() as u32, all.as_ptr(), size_of::<INPUT>() as i32) };
}

/// The address bars found so far, by window.
struct Bars {
    ui: IUIAutomation,
    known: HashMap<isize, IUIAutomationElement>,
}

impl Bars {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: COM is initialised on this thread first.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            Ok(Bars {
                ui: CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?,
                known: HashMap::new(),
            })
        }
    }

    fn bar(&mut self, h: isize) -> windows::core::Result<IUIAutomationElement> {
        if let Some(b) = self.known.get(&h) {
            return Ok(b.clone());
        }
        if self.known.len() > 50 {
            self.known.clear();
        }
        // SAFETY: COM calls on live objects. The first edit field of a browser window is its address bar.
        let b = unsafe {
            let edit = self
                .ui
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0))?;
            self.ui
                .ElementFromHandle(HWND(h as _))?
                .FindFirst(TreeScope_Descendants, &edit)?
        };
        self.known.insert(h, b.clone());
        Ok(b)
    }

    fn value(b: &IUIAutomationElement) -> windows::core::Result<IUIAutomationValuePattern> {
        // SAFETY: COM calls on a live object.
        unsafe { b.GetCurrentPattern(UIA_ValuePatternId)?.cast() }
    }

    /// A private window opened straight on a page says so only with a button in its toolbar. Only the toolbar around the
    /// address bar is searched, never the page.
    fn has_private_button(&mut self, h: isize) -> windows::core::Result<bool> {
        let mut up = self.bar(h)?;
        // SAFETY: COM calls on live objects.
        unsafe {
            let walker = self.ui.ControlViewWalker()?;
            for _ in 0..5 {
                up = walker.GetParentElement(&up)?;
                if up.CurrentControlType()? == UIA_ToolBarControlTypeId {
                    let button = self.ui.CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_ButtonControlTypeId.0),
                    )?;
                    let all = up.FindAll(TreeScope_Descendants, &button)?;
                    let name = |i| all.GetElement(i).and_then(|b| b.CurrentName());
                    return Ok(
                        (0..all.Length()?).any(|i| name(i).is_ok_and(|n| rules::is_private_button(&n.to_string())))
                    );
                }
            }
        }
        Ok(false)
    }

    /// Empty while someone is typing in the address bar.
    fn address(&mut self, h: isize) -> String {
        let read = |s: &mut Self| -> windows::core::Result<String> {
            let b = s.bar(h)?;
            // SAFETY: COM calls on a live object.
            unsafe {
                if b.CurrentHasKeyboardFocus()?.as_bool() {
                    return Ok(String::new());
                }
                Ok(Self::value(&b)?.CurrentValue()?.to_string())
            }
        };
        read(self).unwrap_or_else(|_| {
            self.known.remove(&h);
            String::new()
        })
    }

    fn go(&mut self, h: isize, url: &str) -> windows::core::Result<()> {
        let b = self.bar(h)?;
        // SAFETY: COM calls on a live object.
        unsafe {
            b.SetFocus()?;
            Self::value(&b)?.SetValue(&url.into())
        }
    }
}

fn page_url(category: &str) -> String {
    let path = program_dir()
        .join("page")
        .join("blocked.html")
        .to_string_lossy()
        .replace('\\', "/")
        .replace(' ', "%20");
    format!("file:///{path}?c={category}")
}

/// Browsers show a file's address without `file:///`.
fn is_our_page(address: &str) -> bool {
    let ours = page_url("");
    let short = |a: &str| a.trim_start_matches("file:///").to_lowercase();
    short(address).starts_with(&short(&ours))
}

/// The page's own title starts with this.
pub const PAGE_TITLE: &str = "Haya Guard";

struct Verdicts(HashMap<String, (bool, Instant)>);

impl Verdicts {
    fn blocked(&mut self, host: &str, c: &Config) -> bool {
        match rules::site(host, c) {
            Site::Blocked => return true,
            Site::Open => return false,
            Site::Unknown => {}
        }
        if let Some((b, until)) = self.0.get(host) {
            if Instant::now() < *until {
                return *b;
            }
        }
        let g = guards();
        let ask = |r: &rules::Resolver| dns::ask(&r.v4[0], host, Duration::from_secs(1));
        // No reply is never remembered as "open": ask again next time
        let Some(family) = g.family.iter().find_map(ask) else {
            return false;
        };
        // Blocked by the malware-only filter too? Then it isn't about 18+.
        let b = family == Answer::Blocked && ask(&g.exception) != Some(Answer::Blocked);
        if self.0.len() > 500 {
            self.0.clear();
        }
        self.0.insert(
            host.into(),
            (b, Instant::now() + Duration::from_secs(if b { 600 } else { 30 })),
        );
        b
    }
}

pub struct Watcher {
    bars: Bars,
    verdicts: Verdicts,
    /// Private windows the person chose to go on with.
    asked: Vec<isize>,
    /// Windows whose toolbar was looked at and that aren't private. A window never changes from one to the other.
    ordinary: Vec<isize>,
    /// The window that shows our page, and the addresses it took the place of. In memory only.
    ours: Option<isize>,
    replaced: Vec<String>,
}

impl Watcher {
    pub fn new() -> windows::core::Result<Self> {
        Ok(Watcher {
            bars: Bars::new()?,
            verdicts: Verdicts(HashMap::new()),
            asked: vec![],
            ordinary: vec![],
            ours: None,
            replaced: vec![],
        })
    }

    /// One look at the window in front.
    pub fn look(&mut self, c: &Config, screens: &mut dyn Screens) {
        let Some(h) = front_browser() else { return };
        let title = title_of(h);
        if c.ask_private && !self.asked.contains(&h) && self.is_private(h, &title) {
            // SAFETY: only asks whether the handles are still windows.
            self.asked.retain(|w| unsafe { IsWindow(*w as _) != 0 });
            if screens.ask_private(h) {
                self.asked.push(h);
            } else {
                // SAFETY: posts a close request to a window handle.
                unsafe { PostMessageW(h as _, WM_CLOSE, 0, 0) };
            }
            return;
        }
        let address = self.bars.address(h);
        let explicit = rules::is_explicit(&address, &title, c)
            || rules::failed_host(&title).is_some_and(|host| self.verdicts.blocked(&host, c));
        if !explicit {
            // By address, never by title: any site can call itself Haya Guard
            if is_our_page(&address) {
                self.ours = Some(h);
            } else if self.ours == Some(h) && !address.is_empty() {
                // (Empty while someone types: that says nothing yet)
                self.ours = None;
            }
        } else if front() == h {
            // "Back" on our page leads to the blocked one again. Go on to the page before it, or nobody gets out.
            if self.ours == Some(h) && self.replaced.contains(&address) && self.back(h, &address) {
                return;
            }
            if self.replaced.len() >= 50 {
                self.replaced.clear();
            }
            self.replaced.push(address.clone());
            self.replace(h, &crate::page::category(&address, &title), screens);
        }
    }

    fn is_private(&mut self, h: isize, title: &str) -> bool {
        if rules::is_private_title(title) {
            return true;
        }
        if self.ordinary.contains(&h) {
            return false;
        }
        match self.bars.has_private_button(h) {
            Ok(false) => {
                // SAFETY: only asks whether the handles are still windows.
                self.ordinary.retain(|w| unsafe { IsWindow(*w as _) != 0 });
                self.ordinary.push(h);
                false
            }
            Ok(true) => true,
            Err(_) => false, // still opening: look again next time
        }
    }

    /// One more step back. False when there is no page to go back to.
    fn back(&mut self, h: isize, from: &str) -> bool {
        press(&[VK_MENU, VK_LEFT]);
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(80));
            let now = self.bars.address(h);
            if !now.is_empty() && now != from {
                return true;
            }
        }
        false
    }

    /// Turns the tab into our page. If that fails, closes the tab and shows the reminder instead.
    fn replace(&mut self, h: isize, category: &str, screens: &mut dyn Screens) {
        if self.bars.go(h, &page_url(category)).is_ok() && front() == h {
            press(&[VK_RETURN]);
            for _ in 0..25 {
                std::thread::sleep(Duration::from_millis(80));
                if title_of(h).starts_with(PAGE_TITLE) {
                    self.ours = Some(h);
                    return;
                }
            }
        }
        self.bars.known.remove(&h);
        if front() == h {
            press(&[VK_CONTROL, b'W' as u16]);
        }
        screens.reminder(h);
    }
}

/// The browser window in front, if there is one.
pub fn front_browser() -> Option<isize> {
    let h = front();
    let mut pid = 0;
    // SAFETY: a window handle, possibly already gone, and a plain out-parameter.
    unsafe { GetWindowThreadProcessId(h as _, &mut pid) };
    let name = process::name_of(pid)?;
    guards().browsers.iter().any(|b| b.process == name).then_some(h)
}

/// Wakes the watcher when a window comes to the front or changes its title, so it reacts at once instead of each second.
pub fn on_change(wake: impl Fn() + Send + 'static) {
    use std::sync::OnceLock;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    static WAKE: OnceLock<std::sync::Mutex<Box<dyn Fn() + Send>>> = OnceLock::new();
    unsafe extern "system" fn hook(
        _: HWINEVENTHOOK,
        _: u32,
        h: windows_sys::Win32::Foundation::HWND,
        object: i32,
        _: i32,
        _: u32,
        _: u32,
    ) {
        if object == OBJID_WINDOW && h == GetForegroundWindow() {
            if let Some(w) = WAKE.get() {
                (w.lock().unwrap())();
            }
        }
    }
    let _ = WAKE.set(std::sync::Mutex::new(Box::new(wake)));
    std::thread::spawn(|| {
        // SAFETY: the hook runs on this thread, which keeps pumping messages for as long as the process lives.
        unsafe {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                Some(hook),
                0,
                0,
                flags,
            );
            SetWinEventHook(
                EVENT_OBJECT_NAMECHANGE,
                EVENT_OBJECT_NAMECHANGE,
                std::ptr::null_mut(),
                Some(hook),
                0,
                0,
                flags,
            );
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&m);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If this breaks, "Back" traps people on our page again, or a site can pass itself off as our page.
    #[test]
    fn knows_our_page_by_its_address_only() {
        let url = page_url("general");
        assert!(is_our_page(&url) && is_our_page(url.trim_start_matches("file:///")));
        for other in ["", "example.com/blocked.html?c=general", "https://example.com/page/blocked.html?c="] {
            assert!(!is_our_page(other), "{other}");
        }
    }
}
