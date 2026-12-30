//! What the window and the watcher share: the interface files, the reminder of the day and a few Windows calls.
slint::include_modules!();

use haya_engine::config::{built_in_reminders, Config, Reminder as Saved};
use slint::ComponentHandle;

pub fn quote(r: &Saved) -> Quote {
    // A normal space left at the end of a wrapped line pushes the first Arabic letter out of the box.
    // This one moves to the next line instead.
    let arabic = r.ar.replace(' ', "\u{200b}\u{a0}");
    Quote {
        arabic: arabic.into(),
        english: r.en.as_str().into(),
        source: r.source.as_str().into(),
    }
}

/// Every reminder that is switched on.
pub fn active(hidden: &[String], own: &[Saved]) -> Vec<Saved> {
    let mut all: Vec<Saved> = built_in_reminders()
        .into_iter()
        .filter(|r| !hidden.contains(&r.source))
        .collect();
    all.extend(own.iter().cloned());
    all
}

fn seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The same reminder all day.
pub fn of_the_day(all: &[Saved]) -> Quote {
    all.get((seconds() / 86_400) as usize % all.len().max(1))
        .map(quote)
        .unwrap_or_default()
}

/// A different one each time.
pub fn any(c: &Config) -> Quote {
    let all = active(&c.hidden_reminders, &c.reminders);
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_micros() as usize);
    all.get(n % all.len().max(1)).map(quote).unwrap_or_default()
}

/// Follows the Windows setting "Animation effects".
pub fn follow_animation_setting<'a, T: ComponentHandle>(ui: &'a T)
where
    Theme<'a>: slint::Global<'a, T>,
{
    let mut on: i32 = 1;
    // SAFETY: the out-parameter is the BOOL this action writes.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0);
    }
    ui.global::<Theme>().set_animate(on != 0);
}

/// The window handle, once the window is shown.
pub fn handle(w: &slint::Window) -> Option<isize> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    w.with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    })
    .flatten()
}

/// Opens a program. `admin` asks Windows for administrator rights first. False when it didn't open, or the person said no.
pub fn open(path: &std::path::Path, arguments: &str, admin: bool) -> bool {
    use haya_engine::win::wide;
    let (verb, file, args) = (
        wide(if admin { "runas" } else { "open" }),
        wide(&path.to_string_lossy()),
        wide(arguments),
    );
    // SAFETY: NUL-terminated strings that outlive the call.
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}
