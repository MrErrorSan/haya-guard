#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Runs quietly for each signed-in person: looks at the page in front and shows the reminder. The service starts it.
use haya_engine::client;
use haya_engine::config::Config;
use haya_engine::proto::{Reply, Request};
use haya_engine::win::watcher::{front_browser, on_change, Screens, Watcher};
use haya_ui::*;
use slint::ComponentHandle;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Shows one prompt over `browser` (or in the middle of the screen) and waits for the answer.
fn prompt(c: &Config, kind: PromptKind, browser: Option<isize>, seconds: i32) -> bool {
    let (tx, rx) = channel::<bool>();
    let (shown_tx, shown_rx) = channel::<isize>();
    let quote = any(c);
    let opened = slint::invoke_from_event_loop(move || {
        let Ok(p) = Prompt::new() else { return };
        follow_animation_setting(&p);
        p.set_kind(kind);
        p.set_quote(quote);
        p.set_left(seconds);
        p.on_done(move |answer| {
            let _ = tx.send(answer);
        });
        if p.show().is_err() {
            return;
        }
        let timer = slint::Timer::default();
        let weak = p.as_weak();
        let end = Instant::now() + Duration::from_secs(seconds as u64);
        let mut told = false;
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
            let Some(p) = weak.upgrade() else { return };
            p.set_left(end.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as i32);
            if !told {
                if let Some(h) = handle(p.window()) {
                    told = shown_tx.send(h).is_ok();
                }
            }
        });
        // Both live until `close_prompt`
        PROMPT.with(|slot| *slot.borrow_mut() = Some((p, timer)));
    });
    if opened.is_err() {
        return false;
    }
    let mut window = None;
    let mut place = (0, 0, 0, 0);
    let started = Instant::now();
    let answer = loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(a) => break a,
            Err(RecvTimeoutError::Disconnected) => break false,
            Err(RecvTimeoutError::Timeout) => {}
        }
        // A message nobody answers goes away by itself. A question stays, and no other browser window can be used instead.
        let limit = match kind {
            PromptKind::AppClosed => 10,
            PromptKind::PageClosed => 30,
            PromptKind::PrivateWindow => u64::MAX,
        };
        if started.elapsed().as_secs() >= limit {
            break false;
        }
        if let Some(other) = front_browser().filter(|b| browser.is_some_and(|mine| mine != *b)) {
            // SAFETY: a window handle, possibly already gone.
            unsafe { ShowWindowAsync(other as _, SW_MINIMIZE) };
        }
        let fresh = window.is_none();
        window = window.or_else(|| shown_rx.try_recv().ok());
        let Some(h) = window else { continue };
        // SAFETY: window handles, possibly already gone, and a plain out-parameter.
        unsafe {
            if let Some(b) = browser {
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(b as _, &mut r) == 0 {
                    break false; // the browser was closed
                }
                // Stay exactly on top of the browser window, wherever it goes
                let now = if IsIconic(b as _) != 0 {
                    // Minimised: the question stays in sight, in the middle of the screen
                    let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                    (w / 4, h / 6, w / 2, h * 2 / 3)
                } else {
                    (r.left, r.top, r.right - r.left, r.bottom - r.top)
                };
                if now != place {
                    place = now;
                    SetWindowPos(h as _, HWND_TOPMOST, now.0, now.1, now.2, now.3, SWP_NOACTIVATE);
                }
            }
            if fresh {
                SetForegroundWindow(h as _);
            }
        }
    };
    let _ = slint::invoke_from_event_loop(|| {
        PROMPT.with(|slot| {
            if let Some((p, _)) = slot.borrow_mut().take() {
                let _ = p.hide();
            }
        })
    });
    answer
}

thread_local! {
    static PROMPT: std::cell::RefCell<Option<(Prompt, slint::Timer)>> = const { std::cell::RefCell::new(None) };
}

struct Prompts<'a>(&'a Config);

impl Screens for Prompts<'_> {
    fn reminder(&mut self, browser: isize) {
        prompt(self.0, PromptKind::PageClosed, Some(browser), 5);
    }
    fn ask_private(&mut self, browser: isize) -> bool {
        prompt(self.0, PromptKind::PrivateWindow, Some(browser), 10)
    }
}

fn watch() {
    let Ok(mut watcher) = Watcher::new() else {
        std::process::exit(1); // the service starts a new one
    };
    let (wake, woken) = channel();
    on_change(move || {
        let _ = wake.send(());
    });
    let mut config = Config::default();
    let mut closed = None;
    let mut told: Option<Instant> = None;
    let mut asked: Option<Instant> = None;
    loop {
        // A change wakes this at once; without one it still looks every second
        let _ = woken.recv_timeout(Duration::from_secs(1));
        while woken.try_recv().is_ok() {}
        if asked.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            asked = Some(Instant::now());
            // Without the service, the last known choices stay in force
            if let Ok(Reply::Rules(c)) = client::call(&Request::Rules) {
                config = c;
            }
            if let Ok(Reply::Status { closed_apps, .. }) = client::call(&Request::Status) {
                // Some of these apps start again by themselves: say it once, not every time
                let quiet = told.is_none_or(|t: Instant| t.elapsed() > Duration::from_secs(300));
                if quiet && closed.is_some_and(|n| n != closed_apps) {
                    told = Some(Instant::now());
                    prompt(&config, PromptKind::AppClosed, None, 5);
                }
                closed = Some(closed_apps);
            }
        }
        watcher.look(&config, &mut Prompts(&config));
        std::thread::sleep(Duration::from_millis(120));
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // Sets up the interface on this thread before the other one asks for a prompt
    slint::BackendSelector::new().select()?;
    // The service starts a new watcher when this one stops calling, also while a question is open
    std::thread::spawn(|| loop {
        let _ = client::call(&Request::Rules);
        std::thread::sleep(Duration::from_secs(10));
    });
    std::thread::spawn(|| {
        if std::panic::catch_unwind(watch).is_err() {
            std::process::exit(1);
        }
    });
    slint::run_event_loop_until_quit()
}
