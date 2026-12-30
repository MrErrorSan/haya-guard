//! Presses keys in the window, without showing it: the questions must keep things as they are unless someone really decides.
use haya_ui::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, ModelRc, PhysicalSize, PlatformError, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

thread_local! { static WINDOW: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) }; }

struct Paper;
impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        WINDOW.set(Some(w.clone()));
        Ok(w)
    }
}

#[test]
fn keys_and_questions() {
    slint::platform::set_platform(Box::new(Paper)).unwrap();
    let app = App::new().unwrap();
    let _ = app.window().size(); // makes the window
    let window = WINDOW.take().unwrap();
    app.global::<Theme>().set_animate(false);
    app.set_checks(ModelRc::new(VecModel::from(vec![true; 5])));
    app.set_toggles(ModelRc::new(VecModel::from(vec![true; 2])));
    app.set_ready(true);
    app.set_known(true);
    app.show().unwrap();
    window.set_size(PhysicalSize::new(920, 680));
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));

    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let note = |s: &str| {
        let (log, s) = (log.clone(), s.to_string());
        move || log.borrow_mut().push(s.clone())
    };
    app.on_keep(note("keep"));
    app.on_confirm(note("confirm"));
    app.on_leave({
        let l = log.clone();
        move |c| l.borrow_mut().push(format!("leave {c}"))
    });
    app.on_give_code({
        let l = log.clone();
        move |c| l.borrow_mut().push(format!("code {c}"))
    });
    app.on_block({
        let l = log.clone();
        move |t| l.borrow_mut().push(format!("block {t}"))
    });
    let settle = || {
        for _ in 0..3 {
            slint::platform::update_timers_and_animations();
        }
    };
    let press = |t: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: t.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: t });
        settle();
    };
    let key = |k: Key| press(k.into());
    let took = || std::mem::take(&mut *log.borrow_mut());
    settle();

    // The pages come first, as one stop for Tab, and the arrow keys move between them
    key(Key::RightArrow);
    assert_eq!(app.get_page(), 1);
    // An empty field sends nothing. A refused one keeps what was typed, an accepted one is cleared.
    key(Key::Tab);
    key(Key::Return);
    assert!(took().is_empty());
    press("game".into());
    key(Key::Return);
    assert_eq!(took(), ["block game"]);
    assert_eq!(app.get_block_text(), "game");
    app.invoke_clear("block".into());
    assert_eq!(app.get_block_text(), "");

    // A question starts on the keeping button, and Escape keeps too
    app.set_left(10);
    app.set_view(View::Ask);
    settle();
    key(Key::Return);
    key(Key::Escape);
    assert_eq!(took(), ["keep", "keep"]);
    // While it counts there is nothing else to reach: Tab comes back to the keeping button
    key(Key::Tab);
    key(Key::Return);
    assert_eq!(took(), ["keep"]);
    app.set_left(0);
    settle();
    key(Key::Tab);
    key(Key::Return);
    assert_eq!(took(), ["confirm"]);

    // With a guardian code, nothing goes on without one
    app.set_view(View::Leave);
    app.set_need_code(true);
    settle();
    key(Key::Tab);
    key(Key::Return);
    assert!(!took().iter().any(|s| s.starts_with("leave")));
    app.set_view(View::Main);
    settle();
    app.set_view(View::Leave);
    settle();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    key(Key::Backtab);
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    press("river".into());
    key(Key::Return);
    assert_eq!(took(), ["leave river"]);

    // During the wait there is only keeping
    app.set_need_code(false);
    app.set_view(View::Wait);
    settle();
    for _ in 0..3 {
        key(Key::Tab);
        key(Key::Return);
    }
    assert!(took().iter().all(|s| s == "keep"));
    // When it is over, the first key press still keeps
    app.set_view(View::Ready);
    settle();
    key(Key::Return);
    assert_eq!(took(), ["keep"]);

    // The uninstaller's window opens on its question, with the keeping button first
    let leaving = App::new().unwrap();
    leaving.set_view(View::Leave);
    leaving.on_keep(note("keep"));
    leaving.on_leave({
        let l = log.clone();
        move |_| l.borrow_mut().push("leave".into())
    });
    leaving.show().unwrap();
    let window = WINDOW.take().unwrap();
    window.set_size(PhysicalSize::new(920, 680));
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    settle();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    assert_eq!(took(), ["keep"]);
}
