//! Draws every state of the windows with made-up data, without opening one or asking the service.
//!
//! `cargo run --example preview -- <folder> [name filter]` writes .ppm pictures.
//! `SCALE=2` draws them larger, `SIZE=380x560` adds a size of its own, for the website.
use haya_engine::config::built_in_reminders;
use haya_ui::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, ModelRc, PhysicalSize, PlatformError, Rgb8Pixel, SharedString, VecModel};
use std::rc::Rc;
use std::time::{Duration, Instant};

thread_local! { static WINDOW: std::cell::RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { std::cell::RefCell::new(None) }; }

struct Paper(Instant);
impl Platform for Paper {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        WINDOW.set(Some(w.clone()));
        Ok(w)
    }
    fn duration_since_start(&self) -> Duration {
        self.0.elapsed()
    }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn draw(path: &std::path::Path, (w, h): (u32, u32), scale: f32, moving: bool) {
    let window = WINDOW.with(|x| x.borrow().clone()).unwrap();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    let (pw, ph) = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
    window.set_size(PhysicalSize::new(pw, ph));
    let mut px = vec![Rgb8Pixel::default(); (pw * ph) as usize];
    // Changes run in a few passes
    for _ in 0..if moving { 1 } else { 4 } {
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|r| {
            r.render(&mut px, pw as usize);
        });
    }
    let mut out = format!("P6\n{pw} {ph}\n255\n").into_bytes();
    out.extend(px.iter().flat_map(|p| [p.r, p.g, p.b]));
    std::fs::write(path, out).unwrap();
}

fn sample(app: &App) {
    let all = built_in_reminders();
    app.set_today(quote(&all[0]));
    app.set_checks(model(vec![true; 5]));
    app.set_ready(true);
    app.set_known(true);
    app.set_sites_added(3);
    app.set_words_added(2);
    app.set_toggles(model(vec![true, true]));
    app.set_version("0.1.5".into());
    app.set_can_update(true);
    app.set_auto_update(true);
    app.set_update_state("Latest".into());
    let list = all.iter().enumerate().map(|(i, r)| Reminder {
        quote: quote(r),
        on: i != 2,
        own: false,
    });
    app.set_reminders(model(list.collect()));
    let names = haya_engine::page::categories()
        .into_iter()
        .filter(|c| !c.copy)
        .map(|c| Row {
            title: c.title.into(),
            detail: c
                .links
                .iter()
                .map(|l| l.0.as_str())
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
        });
    app.set_alternatives(model(names.collect()));
}

type Set = fn(&App);
const STATES: &[(&str, Set)] = &[
    ("home", |_| {}),
    ("home-long", |a| a.set_today(quote(&built_in_reminders()[10]))),
    ("home-mid", |a| a.set_today(quote(&built_in_reminders()[5]))),
    ("home-english", |a| a.set_today(quote(&built_in_reminders()[9]))),
    ("home-checks", |a| a.set_show_checks(true)),
    ("home-checks-long", |a| {
        a.set_show_checks(true);
        a.set_today(quote(&built_in_reminders()[10]));
    }),
    ("home-checking", |a| a.set_ready(false)),
    ("home-one", |a| faults(a, &[3])),
    ("home-many", |a| faults(a, &[1, 2, 3])),
    ("home-repairing", |a| {
        faults(a, &[3]);
        a.set_repairing(true);
    }),
    ("home-silent", |a| a.set_unanswered(true)),
    ("sites", |a| a.set_page(1)),
    ("sites-bad", |a| {
        a.set_page(1);
        a.set_block_text("example,com".into());
        refused(a, "block", "NotValid");
    }),
    ("sites-stays", |a| {
        a.set_page(1);
        refused(a, "open", "Adult");
    }),
    ("reminders", |a| a.set_page(2)),
    ("reminders-last", |a| {
        a.set_page(2);
        a.set_reading(5);
        refused(a, "reminders", "LastReminder");
    }),
    ("reminders-long", |a| {
        a.set_page(2);
        a.set_reading(10);
    }),
    ("reminders-adding", |a| {
        a.set_page(2);
        a.set_adding(true);
    }),
    ("alternatives", |a| {
        a.set_page(3);
        a.set_links(model(vec![Row {
            title: "Wikipedia".into(),
            detail: "https://wikipedia.org/".into(),
        }]));
    }),
    ("settings", |a| a.set_page(4)),
    ("settings-code", |a| {
        a.set_page(4);
        a.set_has_code(true);
        a.set_update_state("Ready".into());
        a.set_update_other("0.1.6".into());
        a.set_toggles(model(vec![false, true]));
        a.set_note_for("toggle-0".into());
        a.set_note(a.global::<Words>().get_turned_off());
    }),
    ("settings-admin", |a| {
        a.set_page(4);
        a.set_is_admin(true);
        refused(a, "code", "NotValid");
    }),
    ("settings-silent", |a| {
        a.set_page(4);
        a.set_known(false);
        a.set_version("".into());
        a.set_unanswered(true);
    }),
    ("ask", |a| {
        a.set_ask_kind(1);
        a.set_left(10);
        a.set_view(View::Ask);
    }),
    ("ask-long", |a| {
        a.set_today(quote(&built_in_reminders()[10]));
        a.set_view(View::Ask);
    }),
    ("ask-code", |a| {
        a.set_ask_kind(2);
        a.set_need_code(true);
        a.set_view(View::Ask);
        refused(a, "ask", "WrongCode");
    }),
    ("leave", |a| a.set_view(View::Leave)),
    ("leave-updating", |a| {
        a.set_view(View::Leave);
        refused(a, "ask", "Updating");
    }),
    ("wait", |a| {
        a.set_left(134);
        a.set_wait_quote(quote(&built_in_reminders()[4]));
        a.set_view(View::Wait);
    }),
    ("removal-start", |a| {
        a.set_left(300);
        a.set_wait_quote(quote(&built_in_reminders()[5]));
        a.set_view(View::Wait);
    }),
    ("over", |a| a.set_view(View::Ready)),
];

fn faults(a: &App, bad: &[usize]) {
    a.set_checks(model((0..5).map(|i| !bad.contains(&i)).collect()));
    a.set_problems(bad.len() as i32);
}

fn refused(a: &App, place: &str, why: &str) {
    let text: SharedString = a.global::<Words>().invoke_refusal(place.into(), why.into());
    a.set_note_for(place.into());
    a.set_note(text);
    a.set_note_bad(true);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(args.first().expect("a folder to write to"));
    let only = args.get(1).cloned().unwrap_or_default();
    let scale: f32 = std::env::var("SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let mut sizes = vec![((920, 680), "wide"), ((640, 480), "small"), ((1600, 900), "large")];
    if let Some((w, h)) = std::env::var("SIZE").ok().as_deref().and_then(|s| s.split_once('x')) {
        sizes.push(((w.parse().unwrap(), h.parse().unwrap()), "own"));
    }
    slint::platform::set_platform(Box::new(Paper(Instant::now()))).unwrap();
    for (size, tag) in sizes {
        for dark in [false, true] {
            let end = format!("{tag}-{}.ppm", if dark { "dark" } else { "light" });
            for (name, set) in STATES {
                let file = format!("{name}-{end}");
                if !file.contains(&only) {
                    continue;
                }
                let app = App::new().unwrap();
                app.global::<Theme>().set_animate(false);
                app.invoke_force_theme(dark);
                sample(&app);
                set(&app);
                app.show().unwrap();
                draw(&dir.join(file), size, scale, false);
            }
            if tag == "large" {
                continue;
            }
            for (name, kind, left, i) in [
                ("prompt-private", PromptKind::PrivateWindow, 10, 3),
                ("prompt-page", PromptKind::PageClosed, 5, 0),
                ("prompt-app", PromptKind::AppClosed, 0, 9),
                ("prompt-long", PromptKind::PrivateWindow, 0, 10),
            ] {
                let file = format!("{name}-{end}");
                if !file.contains(&only) {
                    continue;
                }
                // A prompt has no switch for the theme; the window before it leaves the palette as it was set
                let p = Prompt::new().unwrap();
                p.global::<Theme>().set_animate(false);
                p.set_kind(kind);
                p.set_left(left);
                p.set_quote(quote(&built_in_reminders()[i]));
                p.show().unwrap();
                draw(
                    &dir.join(file),
                    if tag == "wide" { (1040, 660) } else { size },
                    scale,
                    false,
                );
            }
        }
    }
    // The lid on its way: from Home to a page, and back
    if "moving".contains(&only) {
        let app = App::new().unwrap();
        app.invoke_force_theme(false);
        sample(&app);
        app.show().unwrap();
        draw(&dir.join("moving-0.ppm"), (920, 680), 1.0, false);
        std::thread::sleep(Duration::from_millis(900));
        for (step, page) in [(1, 1), (5, 0)] {
            slint::platform::update_timers_and_animations();
            app.set_page(page);
            for i in 0..4 {
                draw(&dir.join(format!("moving-{}.ppm", step + i)), (920, 680), 1.0, true);
                std::thread::sleep(Duration::from_millis(230));
            }
        }
    }
}
