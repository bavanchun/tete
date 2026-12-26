//! Nothing on the screen may be cut off or written over.

use tete_core::Lang;
use tete_ui::text::{compose, width};
use tete_ui::{Glyph, Key};

use super::{BOTH, Session, data};
use crate::Msg;

/// Everything that was written has to be on the screen, whole.
fn check(s: &Session, place: &str) {
    let area = s.canvas.area();
    for (x, y, line) in &s.app.written {
        let text = compose(line);
        let inside = *x >= 0 && (0..area.h).contains(y) && x + width(&text) <= area.w;
        assert!(inside, "{place}: {line:?} leaves the window at {x}, {y}");
        let mut at = *x;
        for c in text.chars() {
            let shown = s.canvas.cell(at, *y).map(|cell| cell.glyph);
            assert_eq!(shown, Some(Glyph::Char(c)), "{place}: {line:?} is written over\n{}", s.text());
            at += tete_ui::text::cells(c);
        }
    }
}

/// Texts that are always the same must fit, not just end with an ellipsis.
fn check_whole(s: &Session, place: &str) {
    check(s, place);
    for (_, _, line) in &s.app.written {
        assert!(!line.ends_with('…'), "{place}: {line:?}");
    }
}

fn tour(lang: Lang, (w, h): (i32, i32)) {
    let place = |name: &str| format!("{name}, {}, {w}x{h}", lang.code());
    let mut early = Session::new(lang);
    early.resize(w, h);
    for screen in ["1", "2", "3", "4"] {
        early.keys(screen);
        check(&early, &place("before anything is known"));
    }
    let mut s = Session::settled(lang);
    s.resize(w, h);
    s.wait(1.0);
    check_whole(&s, &place("health"));
    s.hear(Msg::Journal(data::journal()));
    for screen in ["1", "2", "3", "4"] {
        s.keys(screen);
        for _ in 0..34 {
            check(&s, &place(screen));
            s.key(Key::Right);
            check(&s, &place(&format!("{screen}, details")));
            s.key(Key::Left);
            s.key(Key::Down);
        }
        s.keys(" ");
        check(&s, &place(&format!("{screen}, message")));
        for overlay in ["n", "?"] {
            s.keys(overlay);
            s.wait(0.3);
            check(&s, &place(overlay));
            s.key(Key::Esc);
        }
    }
    s.keys("4/zz");
    check(&s, &place("search"));
    s.key(Key::Esc);
    s.keys("2");
    s.key(Key::Home);
    s.keys("a");
    s.key(Key::Enter);
    s.wait(0.5);
    check(&s, &place("question"));
    s.key(Key::Enter);
    s.wait(0.5);
    check(&s, &place("running"));
    s.answer_clean(&["temp", "edge"]);
    check(&s, &place("result"));
    s.keys("x");
    s.wait(0.5);
    check(&s, &place("last question"));
    s.key(Key::Right);
    s.key(Key::Enter);
    s.hear(Msg::Purged { record: 9, bytes: 1 << 30, failed: 3 });
    s.wait(1.0);
    check(&s, &place("deleted"));
}

#[test]
fn every_text_is_whole_at_every_size() {
    for lang in BOTH {
        for size in [(80, 24), (99, 27), (100, 28), (111, 29), (112, 30), (120, 30), (160, 45), (240, 60)] {
            tour(lang, size);
        }
    }
}

#[test]
fn long_names_end_with_an_ellipsis() {
    let long = "Một cái tên rất dài mà không ai muốn đọc hết ".repeat(6);
    for lang in BOTH {
        for size in [(80, 24), (120, 30)] {
            let mut s = Session::new(lang);
            s.resize(size.0, size.1);
            let mut machine = data::machine();
            (machine.name, machine.cpu, machine.gpu) = (long.clone(), long.clone(), Some(long.clone()));
            s.hear(Msg::Machine(machine));
            let mut vitals = data::vitals(0);
            vitals.top.iter_mut().for_each(|p| p.name.clone_from(&long));
            vitals.drives.iter_mut().for_each(|d| d.name.clone_from(&long));
            s.hear(Msg::Vitals(vitals));
            for mut finding in data::findings() {
                finding.name = tete_core::Phrase::same(long.as_str());
                finding.reason = tete_core::Phrase::same(long.as_str());
                finding.outcome = tete_core::Phrase::same(long.as_str());
                s.hear(Msg::Found(Box::new(finding)));
            }
            s.finish(14);
            let rename = |mut app: tete_core::StartupApp| {
                (app.name, app.publisher) = (long.clone(), long.clone());
                app
            };
            s.hear(Msg::Startup(data::startup().into_iter().map(rename).collect()));
            let rename = |mut file: tete_core::Drawing| {
                (file.name, file.folder) = (long.clone() + ".rvt", long.clone());
                file
            };
            s.hear(Msg::Drawings(data::drawings().into_iter().map(rename).collect()));
            for screen in ["1", "2", "3", "4"] {
                s.keys(screen);
                check(&s, screen);
                s.key(Key::Down);
                s.key(Key::Down);
                s.key(Key::Right);
                check(&s, screen);
                s.keys(" ");
                check(&s, screen);
            }
            s.keys("2");
            s.key(Key::Home);
            s.key(Key::Enter);
            s.wait(0.5);
            check(&s, "question");
        }
    }
}

#[test]
fn a_small_window_says_what_it_needs() {
    for (lang, words) in [(BOTH[0], "80×24"), (BOTH[1], "80×24")] {
        let mut s = Session::settled(lang);
        s.resize(50, 12);
        assert!(s.sees(words), "{}", s.text());
        s.keys("2 ");
        s.key(Key::Enter);
        assert!(s.asked().is_empty());
        for (w, h) in [(1, 1), (7, 2), (20, 5), (79, 24), (80, 23)] {
            s.resize(w, h);
        }
    }
}
