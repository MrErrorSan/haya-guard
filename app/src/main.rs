#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Haya Guard's window. It changes nothing itself: every action is a request to the background service.
//!
//! `--uninstall` is what the uninstaller opens: it ends with exit code 0 only when removal was confirmed after the wait.
//! `--page N` opens a page. For testing: `--dark` or `--light` forces a theme, `--as-admin` shows what an administrator sees.
use haya_engine::client::{self, Client};
use haya_engine::config::{built_in_reminders, Link, Reminder as Saved};
use haya_engine::page;
use haya_engine::proto::{Refusal, Reply, Request, Settings, Toggle, Weaken};
use haya_engine::win::{
    install::{is_stopped, is_updating},
    pipe::is_elevated,
    program_dir,
};
use haya_ui::*;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TOGGLES: [Toggle; 2] = [Toggle::AskPrivate, Toggle::CloseBypass];
/// Where each switch shows its outcome.
const TOGGLE_PLACES: [&str; 2] = ["toggle-0", "toggle-1"];
/// "Repairing…" stays until the checks are on, but not longer than this.
const REPAIR_LIMIT: Duration = Duration::from_secs(180);

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// The list to show. Rows that stay the same are left alone, so that the keyboard focus stays where it is.
fn updated<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>) -> ModelRc<T> {
    if old.row_count() != new.len() || old.as_any().downcast_ref::<VecModel<T>>().is_none() {
        return model(new);
    }
    for (i, row) in new.into_iter().enumerate() {
        if old.row_data(i).as_ref() != Some(&row) {
            old.set_row_data(i, row);
        }
    }
    old
}

/// Shows the outcome under the form it belongs to.
fn say(app: &App, place: &str, r: Result<SharedString, Refusal>) {
    // What was typed stays until it was accepted. A site that stays blocked isn't kept in sight either.
    if matches!(r, Ok(_) | Err(Refusal::Adult)) {
        app.invoke_clear(place.into());
    }
    let (text, bad) = match r {
        Ok(t) => (t, false),
        Err(why) => (
            app.global::<Words>()
                .invoke_refusal(place.into(), format!("{why:?}").into()),
            true,
        ),
    };
    app.set_note_for(place.into());
    app.set_note(text);
    app.set_note_bad(bad);
}

/// Talks to the service off the interface thread, then shows the answer.
fn later<T: Send + 'static>(
    app: &Weak<App>,
    work: impl FnOnce() -> T + Send + 'static,
    show: impl FnOnce(&App, T) + Send + 'static,
) {
    let app = app.clone();
    std::thread::spawn(move || {
        let out = work();
        let _ = app.upgrade_in_event_loop(move |a| show(&a, out));
    });
}

fn show_settings(app: &App, s: Settings) {
    app.set_sites_added(s.blocked_count as i32);
    app.set_words_added(s.word_count as i32);
    app.set_has_code(s.has_code);
    app.set_toggles(updated(app.get_toggles(), vec![s.ask_private, s.close_bypass]));
    app.set_links(updated(
        app.get_links(),
        s.links
            .iter()
            .map(|l| Row {
                title: l.name.as_str().into(),
                detail: l.url.as_str().into(),
            })
            .collect(),
    ));
    app.set_today(of_the_day(&active(&s.hidden_reminders, &s.reminders)));
    let built_in = built_in_reminders().into_iter().map(|r| Reminder {
        on: !s.hidden_reminders.contains(&r.source),
        own: false,
        quote: quote(&r),
    });
    let own = s.reminders.iter().map(|r| Reminder {
        on: true,
        own: true,
        quote: quote(r),
    });
    app.set_reminders(updated(app.get_reminders(), own.chain(built_in).collect()));
    app.set_known(true);
}

fn load_settings(app: &Weak<App>) {
    later(
        app,
        || client::call(&Request::Settings).ok(),
        |a, r| {
            if let Some(Reply::Settings(s)) = r {
                show_settings(a, s);
            }
        },
    );
}

fn load_updates(app: &Weak<App>) {
    later(
        app,
        || client::call(&Request::Updates).ok(),
        |a, r| {
            // No answer during an update: what was shown stays
            if let Some(Reply::Updates(u)) = r {
                a.set_version(u.version.into());
                a.set_can_update(u.available);
                a.set_auto_update(u.automatic);
                a.set_update_state(format!("{:?}", u.state).into());
                a.set_update_other(u.other.into());
            }
        },
    );
}

fn load_status(app: &Weak<App>) {
    later(
        app,
        || client::call(&Request::Status).ok(),
        |a, r| {
            let Some(Reply::Status { guards, .. }) = r else {
                // Once is a restart or an update. What was shown stays, and what was set up stays in place.
                let missed = MISSED.get() + 1;
                MISSED.set(missed);
                a.set_unanswered(missed > 1);
                return;
            };
            MISSED.set(0);
            a.set_unanswered(false);
            let on: Vec<bool> = guards.iter().map(|g| g.on).collect();
            a.set_problems(on.iter().filter(|on| !**on).count() as i32);
            if a.get_problems() == 0 {
                a.set_repairing(false);
            }
            a.set_checks(updated(a.get_checks(), on));
            a.set_ready(true);
            // The service may have started after this window
            if !a.get_known() {
                load_settings(&a.as_weak());
            }
        },
    );
}

/// Sends a request that takes effect at once, says how it went, and reloads.
fn act(app: &Weak<App>, place: &'static str, r: Request, done: impl FnOnce(&Words) -> SharedString + Send + 'static) {
    let w = app.clone();
    later(
        app,
        move || client::tell(&r),
        move |a, out| {
            let text = done(&a.global::<Words>());
            say(a, place, out.map(|()| text));
            load_settings(&w);
            load_updates(&w);
        },
    );
}

/// A wait in progress. Dropping the connection cancels it in the service.
#[derive(Default)]
struct Asking {
    connection: Arc<Mutex<Option<Client>>>,
    what: Option<Weaken>,
    /// Where the outcome is shown.
    place: &'static str,
    timer: slint::Timer,
}

type Shared = Rc<RefCell<Asking>>;

fn cancel(s: &Shared) {
    let mut s = s.borrow_mut();
    s.timer.stop();
    s.what = None;
    s.connection = Arc::default();
}

fn count_down(app: &Weak<App>, s: &Shared, seconds: u32, at_zero: impl Fn(&App) + 'static) {
    let end = std::time::Instant::now() + Duration::from_secs(seconds as u64);
    if let Some(a) = app.upgrade() {
        a.set_left(seconds as i32);
    }
    let (app, me) = (app.clone(), Rc::downgrade(s));
    s.borrow()
        .timer
        .start(slint::TimerMode::Repeated, Duration::from_millis(250), move || {
            let Some(a) = app.upgrade() else { return };
            let left = end
                .saturating_duration_since(std::time::Instant::now())
                .as_secs_f32()
                .ceil() as i32;
            a.set_left(left);
            if a.get_view() == View::Wait {
                show_wait_quote(&a, (seconds as i32 - left) / 60);
            }
            if left == 0 {
                if let Some(s) = me.upgrade() {
                    s.borrow().timer.stop();
                }
                at_zero(&a);
            }
        });
}

/// During the long wait: another reminder each minute, from those that are switched on.
fn show_wait_quote(app: &App, minute: i32) {
    let mut on: Vec<Quote> = app.get_reminders().iter().filter(|r| r.on).map(|r| r.quote).collect();
    if on.is_empty() {
        on = built_in_reminders().iter().map(quote).collect();
    }
    let today = app.get_today();
    let first = on.iter().position(|q| *q == today).unwrap_or(0);
    let next = on[(first + 1 + minute as usize) % on.len()].clone();
    if app.get_wait_quote() != next {
        app.set_wait_quote(next);
    }
}

thread_local! {
    /// The interface thread's own state, reachable from answers that arrive from other threads.
    static ASKING: Shared = Shared::default();
    /// How many times in a row the service didn't answer.
    static MISSED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static REPAIR: slint::Timer = slint::Timer::default();
}

fn asking() -> Shared {
    ASKING.with(Rc::clone)
}

/// Asks the service to start the wait. Shows the question, the code field, or why it can't be done.
fn ask(app: &Weak<App>, what: Weaken, code: Option<String>, place: &'static str, kind: i32) {
    let s = asking();
    if code.is_none() {
        cancel(&s);
    }
    s.borrow_mut().what = Some(what.clone());
    s.borrow_mut().place = place;
    let (slot, w) = (s.borrow().connection.clone(), app.clone());
    if let Some(a) = app.upgrade() {
        a.set_busy(true);
        a.set_note("".into());
    }
    let work = move || -> std::io::Result<Reply> {
        let mut slot = slot.lock().unwrap();
        if slot.is_none() {
            *slot = Some(Client::connect()?);
        }
        slot.as_mut().unwrap().call(&Request::Ask { what, code })
    };
    later(app, work, move |a, r| {
        a.set_busy(false);
        let refused = |why| {
            let here = if a.get_view() == View::Main { place } else { "ask" };
            say(a, here, Err(why));
        };
        match r {
            Ok(Reply::Wait(n)) => {
                a.set_need_code(false);
                if a.get_view() == View::Leave {
                    a.set_view(View::Wait);
                    count_down(&w, &asking(), n, |a| a.set_view(View::Ready));
                } else {
                    a.set_ask_kind(kind);
                    a.set_view(View::Ask);
                    count_down(&w, &asking(), n, |_| {});
                }
            }
            Ok(Reply::Refused(Refusal::CodeNeeded)) => {
                a.set_need_code(true);
                if a.get_view() == View::Main {
                    a.set_ask_kind(kind);
                    a.set_view(View::Ask);
                }
            }
            Ok(Reply::Refused(why)) => refused(why),
            _ => refused(Refusal::Failed),
        }
    });
}

/// The title bar is part of the lid. Windows 10 keeps its own colours.
fn olive_title_bar() -> Result<(), slint::PlatformError> {
    use slint::winit_030::winit::platform::windows::{Color, WindowAttributesExtWindows};
    let (lid, on_lid) = (Color::from_rgb(0x42, 0x4D, 0x1E), Color::from_rgb(0xF4, 0xF3, 0xC4));
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(move |a| {
            a.with_title_background_color(Some(lid))
                .with_title_text_color(on_lid)
                .with_border_color(Some(lid))
        })
        .select()
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let uninstalling = has("--uninstall");

    olive_title_bar()?;
    let app = App::new()?;
    follow_animation_setting(&app);
    if has("--dark") || has("--light") {
        app.invoke_force_theme(has("--dark"));
    }
    if let Some(p) = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)) {
        app.set_page(p.parse().unwrap_or(0));
    }
    app.set_is_admin(is_elevated(std::process::id()) || has("--as-admin"));
    if uninstalling {
        app.set_view(View::Leave);
    }
    let names = |c: page::Category| Row {
        title: c.title.into(),
        detail: c
            .links
            .iter()
            .map(|l| l.0.as_str())
            .collect::<Vec<_>>()
            .join(", ")
            .into(),
    };
    app.set_alternatives(model(
        page::categories().into_iter().filter(|c| !c.copy).map(names).collect(),
    ));
    app.set_today(of_the_day(&built_in_reminders()));

    let w = app.as_weak();
    load_settings(&w);
    load_updates(&w);
    let confirmed = Rc::new(std::cell::Cell::new(false));

    app.on_repair({
        let w = w.clone();
        move || {
            later(
                &w,
                || client::tell(&Request::Repair),
                |a, r| {
                    // Without an answer the service itself is gone: start it again. False when the person said no.
                    if r.is_err() && !open(&program_dir().join("haya-guard-service.exe"), "--ensure", true) {
                        a.set_repairing(false);
                        return;
                    }
                    let w = a.as_weak();
                    REPAIR.with(|t| {
                        t.start(slint::TimerMode::SingleShot, REPAIR_LIMIT, move || {
                            if let Some(a) = w.upgrade() {
                                a.set_repairing(false);
                            }
                        })
                    });
                },
            );
        }
    });
    app.on_block({
        let w = w.clone();
        move |t| act(&w, "block", Request::Block(t.into()), |t| t.get_blocked())
    });
    app.on_open_site({
        let w = w.clone();
        move |t| {
            let what = if t.contains('.') {
                Weaken::Allow(t.into())
            } else {
                Weaken::Unblock(t.into())
            };
            ask(&w, what, None, "open", 0);
        }
    });
    app.on_toggle({
        let w = w.clone();
        move |i| {
            let (t, place) = (TOGGLES[i as usize], TOGGLE_PLACES[i as usize]);
            let on = w
                .upgrade()
                .is_some_and(|a| a.get_toggles().row_data(i as usize) == Some(true));
            if on {
                ask(&w, Weaken::TurnOff(t), None, place, 1 + i);
            } else {
                act(&w, place, Request::TurnOn(t), |_| "".into());
            }
        }
    });
    app.on_toggle_updates({
        let w = w.clone();
        move || {
            if w.upgrade().is_some_and(|a| a.get_auto_update()) {
                ask(&w, Weaken::TurnOff(Toggle::AutoUpdate), None, "updates", 4);
            } else {
                act(&w, "updates", Request::TurnOn(Toggle::AutoUpdate), |_| "".into());
            }
        }
    });
    app.on_check_now({
        let w = w.clone();
        move || act(&w, "updates-now", Request::CheckForUpdate, |_| "".into())
    });
    app.on_update_now({
        let w = w.clone();
        move || act(&w, "updates-now", Request::UpdateNow, |t| t.get_update_started())
    });
    app.on_set_reminder({
        let w = w.clone();
        move |source, on| {
            act(
                &w,
                "reminders",
                Request::SetReminder {
                    source: source.into(),
                    on,
                },
                |_| "".into(),
            )
        }
    });
    app.on_add_reminder({
        let w = w.clone();
        move |text, source| {
            // Arabic goes in its own line, with the right font and direction
            let arabic =
                text.chars().filter(|c| ('\u{600}'..='\u{6FF}').contains(c)).count() * 2 > text.chars().count();
            let (ar, en) = if arabic {
                (text.to_string(), source.to_string())
            } else {
                (String::new(), text.to_string())
            };
            act(
                &w,
                "add-reminder",
                Request::AddReminder(Saved {
                    ar,
                    en,
                    source: source.into(),
                }),
                |t| t.get_added_note(),
            );
        }
    });
    app.on_remove_reminder({
        let w = w.clone();
        move |s| act(&w, "reminders", Request::RemoveReminder(s.into()), |_| "".into())
    });
    app.on_add_link({
        let w = w.clone();
        move |name, url| {
            act(
                &w,
                "links",
                Request::AddLink(Link {
                    name: name.into(),
                    url: url.into(),
                }),
                |t| t.get_added_note(),
            )
        }
    });
    app.on_remove_link({
        let w = w.clone();
        move |url| act(&w, "links", Request::RemoveLink(url.into()), |_| "".into())
    });
    app.on_set_code({
        let w = w.clone();
        move |c| act(&w, "code", Request::SetCode(c.into()), |t| t.get_code_saved())
    });
    app.on_start_code(|| {
        // The same page again, now as administrator
        if std::env::current_exe().is_ok_and(|exe| open(&exe, "--page 4", true)) {
            let _ = slint::quit_event_loop();
        }
    });
    app.on_remove_code({
        let w = w.clone();
        move || ask(&w, Weaken::RemoveCode, None, "code", 3)
    });
    app.on_give_code({
        let w = w.clone();
        move |code| {
            let s = asking();
            let (what, place) = (s.borrow().what.clone(), s.borrow().place);
            let kind = w.upgrade().map_or(0, |a| a.get_ask_kind());
            if let Some(what) = what {
                ask(&w, what, Some(code.into()), place, kind);
            }
        }
    });
    app.on_leave({
        let w = w.clone();
        move |code| {
            let code = (!code.is_empty()).then(|| code.to_string());
            let gone = client::call(&Request::Status).is_err() && is_stopped();
            // Stopped for an update isn't broken. Not being allowed to look counts as an update: only the uninstaller's
            // answer matters, and it may look.
            if gone && is_updating().unwrap_or(true) {
                if let Some(a) = w.upgrade() {
                    say(&a, "ask", Err(Refusal::Updating));
                }
            } else if gone {
                // A broken install must still be removable, after the same wait
                if let Some(a) = w.upgrade() {
                    a.set_view(View::Wait);
                }
                count_down(&w, &asking(), haya_engine::gate::UNINSTALL_WAIT.as_secs() as u32, |a| {
                    a.set_view(View::Ready)
                });
            } else {
                ask(&w, Weaken::Uninstall, code, "ask", 0);
            }
        }
    });
    app.on_confirm({
        let (w, confirmed) = (w.clone(), confirmed.clone());
        move || {
            let s = asking();
            let (slot, place, what) = (s.borrow().connection.clone(), s.borrow().place, s.borrow().what.clone());
            let reply = match slot.lock().unwrap().as_mut() {
                Some(c) => c.call(&Request::Confirm),
                None if uninstalling => Ok(Reply::Ok), // the wait was kept here, see on_leave
                None => Err(std::io::ErrorKind::NotConnected.into()),
            };
            let out = match reply {
                Ok(Reply::Ok) => Ok(()),
                Ok(Reply::Refused(why)) => Err(why),
                _ => Err(Refusal::Failed),
            };
            let Some(a) = w.upgrade() else { return };
            if uninstalling {
                match out {
                    Ok(()) => {
                        confirmed.set(true);
                        let _ = slint::quit_event_loop();
                    }
                    Err(why) => {
                        cancel(&s);
                        a.set_view(View::Leave);
                        say(&a, "ask", Err(why));
                    }
                }
                return;
            }
            cancel(&s);
            a.set_view(View::Main);
            let words = a.global::<Words>();
            let text = match what {
                Some(Weaken::TurnOff(_)) => words.get_turned_off(),
                Some(Weaken::RemoveCode) => words.get_code_removed(),
                _ => words.get_opened(),
            };
            say(&a, place, out.map(|()| text));
            load_settings(&w);
            load_updates(&w);
        }
    });
    app.on_keep({
        let w = w.clone();
        move || {
            cancel(&asking());
            if uninstalling {
                let _ = slint::quit_event_loop();
            } else if let Some(a) = w.upgrade() {
                a.set_need_code(false);
                a.set_note("".into());
                a.set_view(View::Main);
            }
        }
    });
    app.on_uninstall(|| {
        let _ = open(&program_dir().join("unins000.exe"), "", false);
    });

    // The first check runs just after the window shows, so the lid is seen lowering
    let first = w.clone();
    slint::Timer::single_shot(Duration::from_millis(500), move || load_status(&first));
    let timer = slint::Timer::default();
    let again = w.clone();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(4), move || {
        load_status(&again);
        load_updates(&again);
    });

    app.run()?;
    cancel(&asking());
    if uninstalling && !confirmed.get() {
        std::process::exit(1);
    }
    Ok(())
}
