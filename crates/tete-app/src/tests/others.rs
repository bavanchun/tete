//! Startup, drawings, the log, languages and the mouse.

use std::sync::Arc;

use tete_core::Lang;
use tete_ui::Key;

use super::{BOTH, Session, data};
use crate::{Cmd, Input, Msg, Options, Settings};

#[test]
fn a_startup_entry_is_switched_and_switched_back() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("3");
    s.click_on("Zalo");
    s.keys(" ");
    let set = |enabled| Cmd::SetStartup { id: "run/Zalo".into(), name: "Zalo".into(), enabled };
    assert_eq!(s.asked(), [set(false)]);
    assert!(s.sees("4 apps start with the PC") && s.sees("U to undo"), "{}", s.text());
    let mut journal = data::journal();
    journal[0] = tete_core::Record {
        kind: tete_core::RecordKind::Startup { id: "run/Zalo".into(), name: "Zalo".into(), enabled: false },
        ..journal[0].clone()
    };
    s.hear(Msg::Journal(journal));
    s.keys("u");
    assert_eq!(s.asked(), [Cmd::Undo(6)]);
    s.hear(Msg::Undone { record: 6, restored: 1, lost: 0 });
    assert!(s.sees("5 apps start with the PC") && s.sees("back as it was"), "{}", s.text());
}

#[test]
fn a_pin_protects_until_it_is_taken_off() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("3");
    s.click_on("UniKey");
    s.keys(" ");
    assert!(s.asked().is_empty() && s.sees("UniKey is pinned"));
    s.keys("p");
    let asked = s.asked();
    assert!(asked.contains(&Cmd::LogPin { name: "UniKey".into(), pinned: false }), "{asked:?}");
    assert!(asked.iter().any(|c| matches!(c, Cmd::Save(x) if x.pins == ["run/Windows Security"])));
    s.keys(" ");
    assert!(matches!(&s.asked()[..], [Cmd::SetStartup { enabled: false, .. }]));
}

/// Two entries called UniKey, `run/UniKey` first, with these pinned.
fn twins(pinned: &[&str]) -> Session {
    let mut s = Session::settled(BOTH[1]);
    let mut apps = data::startup();
    let twin = apps.iter().find(|a| a.id == "run/UniKey").cloned();
    apps.extend(twin.map(|a| tete_core::StartupApp { id: "task/UniKey".into(), ..a }));
    s.hear(Msg::Startup(apps));
    s.app.state.settings.pins = pinned.iter().map(ToString::to_string).collect();
    s.hear(Msg::Journal(data::journal()));
    s.asked();
    s
}

#[test]
fn a_pin_is_undone_on_the_entry_that_has_it_among_namesakes() {
    let mut s = twins(&["task/UniKey"]);
    s.keys("u");
    assert_eq!(s.asked(), [Cmd::Undo(6)]);
    s.hear(Msg::Undone { record: 6, restored: 1, lost: 0 });
    assert!(s.app.state.settings.pins.is_empty(), "{:?}", s.app.state.settings.pins);
}

#[test]
fn a_pin_that_could_mean_two_entries_is_left_for_the_user() {
    let mut s = twins(&["run/UniKey", "task/UniKey"]);
    s.keys("u");
    assert!(s.asked().is_empty());
    assert!(s.sees("Several entries are named UniKey"), "{}", s.text());
    assert_eq!(s.app.state.settings.pins, ["run/UniKey", "task/UniKey"]);
}

#[test]
fn an_entry_of_the_whole_pc_opens_the_system_page() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("3");
    s.click_on("Autodesk Access");
    s.keys(" ");
    assert!(matches!(&s.asked()[..], [Cmd::OpenUri(_)]));
    assert!(s.sees("belongs to the whole PC") && s.sees("5 apps start"), "{}", s.text());
    s.app.input(Input::Focus(false), s.now);
    s.app.input(Input::Focus(true), s.now);
    s.frame();
    assert_eq!(s.asked(), [Cmd::LoadStartup], "it may have been changed over there");
}

#[test]
fn a_preview_is_asked_for_once_the_cursor_rests() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("4");
    s.key(Key::Down);
    s.key(Key::Down);
    assert!(s.asked().is_empty(), "not while the cursor moves");
    s.wait(0.2);
    let asked = s.asked();
    let [Cmd::Preview { path, width, height, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert!(path.to_string_lossy().contains("Mặt bằng móng"));
    let sketch = Some(Arc::new(data::sketch(*width, *height)));
    s.hear(Msg::Preview { path: path.clone(), sketch });
    s.wait(1.0);
    assert!(s.canvas.picture().is_some());
    s.keys("?");
    assert!(s.canvas.picture().is_none(), "a picture must not cover a dialog");
    s.key(Key::Esc);
    s.key(Key::Up);
    s.wait(0.2);
    s.asked();
    s.key(Key::Down);
    s.wait(0.2);
    assert!(s.asked().is_empty() && s.canvas.picture().is_some(), "the first one is remembered");
}

#[test]
fn the_search_ignores_marks_and_takes_every_letter() {
    let mut s = Session::settled(BOTH[0]);
    s.keys("4/mong");
    assert!(s.sees("Mặt bằng móng") && !s.sees("Khung trục"), "{}", s.text());
    s.keys("q");
    assert!(s.asked().iter().all(|c| *c != Cmd::Quit) && s.sees("Không có bản vẽ nào khớp"));
    s.key(Key::Esc);
    assert!(s.sees("Khung trục"));
}

#[test]
fn an_older_revit_file_comes_with_a_warning() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("4");
    s.wait(1.0);
    s.asked();
    let open = |s: &mut Session| s.asked().into_iter().filter(|c| matches!(c, Cmd::Open(_))).count();
    s.key(Key::Enter);
    assert_eq!(open(&mut s), 1, "made with the newest one");
    let (x, y) = s.find("Nhóm 4").unwrap();
    s.click(x, y, false);
    assert_eq!(open(&mut s), 0);
    s.click(x, y, true);
    s.wait(0.3);
    s.asked();
    assert!(s.sees("Open a Revit 2024 file in Revit 2027?"));
    s.key(Key::Enter);
    assert_eq!(open(&mut s), 0);
    s.key(Key::Enter);
    s.key(Key::Right);
    s.key(Key::Enter);
    assert_eq!(open(&mut s), 1);
}

#[test]
fn the_log_undoes_the_selected_line() {
    let mut s = Session::settled(BOTH[1]);
    s.hear(Msg::Journal(data::journal()));
    s.keys("n");
    s.key(Key::Down);
    s.keys("u");
    assert!(s.asked().is_empty(), "that one was undone before");
    s.key(Key::End);
    s.keys("uu");
    assert_eq!(s.asked(), [Cmd::Undo(1)]);
}

#[test]
fn the_language_changes_at_once_everywhere() {
    let mut s = Session::settled(BOTH[0]);
    s.keys("2");
    s.key(Key::Enter);
    s.wait(0.3);
    assert!(s.sees("Chuyển 4 mục vào Thùng rác?"));
    s.keys("l");
    assert!(s.sees("Move 4 items to the Recycle Bin?"));
    assert!(matches!(&s.asked()[..], [Cmd::Save(Settings { lang: Lang::En, .. })]));
}

#[test]
fn everything_in_the_footer_can_be_clicked() {
    let mut s = Session::settled(BOTH[1]);
    s.click_on("Cleanup");
    s.click_on("tick caches too");
    s.click_on("clear 8 items");
    s.wait(0.3);
    assert!(s.sees("Move 8 items"));
    s.click_on("Go back");
    s.click_on("Startup");
    s.click_on("quit");
    assert_eq!(s.asked(), [Cmd::Quit]);
}

#[test]
fn a_click_reaches_the_dialog_and_nothing_below_it() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::Enter);
    s.wait(0.5);
    s.click_on("Move 4 items");
    assert!(s.sees("Move 4 items"), "the title does nothing");
    s.click(1, 1, false);
    assert!(!s.sees("Move 4 items"), "next to the dialog closes it");
    assert!(s.asked().is_empty());
}

#[test]
fn without_people_and_without_motion_it_sleeps() {
    let mut s = Session::settled(BOTH[0]);
    for screen in ["2", "3", "4", "?"] {
        s.keys(screen);
        s.wait(10.0);
        assert_eq!(s.app.wake(), None, "screen {screen}");
    }
    s.key(Key::Esc);
    s.keys("1");
    s.wait(1.0);
    assert!(s.app.wake().is_some(), "the water moves");
    s.wait(25.0);
    assert_eq!(s.app.wake(), None, "nobody has been here for a while");
    s.key(Key::Down);
    assert!(s.app.wake().is_some());
    s.app.input(Input::Focus(false), s.now);
    s.wait(8.0);
    assert_eq!(s.app.wake(), None, "nobody looks");
}

#[test]
fn still_and_calm_sceneries_do_not_move() {
    let still = Settings { still: true, ..Settings::default() };
    for options in
        [Options { settings: still, ..Options::default() }, Options { calm: true, ..Options::default() }]
    {
        let mut s = Session::with(options);
        s.learn();
        assert_eq!(s.app.wake(), None);
    }
}

#[test]
fn a_key_shows_in_the_very_next_frame() {
    let mut s = Session::settled(BOTH[1]);
    let before = s.text();
    s.key(Key::Down);
    assert_ne!(before, s.text());
    s.keys("2");
    assert!(s.sees("Definitely junk"));
}
