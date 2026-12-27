//! Nothing on the screen may be cut off or written over.

use tete_core::{Evidence, Lang, Phrase, RecordKind, StartupApp};
use tete_ui::text::{compose, width};
use tete_ui::{Glyph, Key};

use super::{BOTH, Session, data};
use crate::Msg;
use crate::state::health::Issue;
use crate::words::{cleanup, drawings, startup};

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
            if screen == "4" {
                s.keys(" ");
                check(&s, &place("4, details"));
                s.keys(" ");
            }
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

/// The smallest window, and the smallest one with the details at the side.
const TIGHT: [(i32, i32); 2] = [(80, 24), (100, 28)];

/// Is this text there to the end, on as many rows as it takes?
fn shows(s: &Session, text: &str) -> bool {
    let words = |line: &str| compose(line).split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let wanted = words(text);
    s.app.written.iter().any(|(x, y, _)| {
        let below = s.app.written.iter().filter(|(at, row, _)| at == x && row >= y);
        let found: Vec<String> = below.flat_map(|(_, _, line)| words(line)).collect();
        found.starts_with(&wanted)
    })
}

fn at_details(lang: Lang, (w, h): (i32, i32), screen: &str) -> Session {
    let mut s = Session::settled(lang);
    s.resize(w, h);
    s.keys(screen);
    s
}

#[test]
fn the_details_of_a_startup_app_show_every_section() {
    for lang in BOTH {
        for size in TIGHT {
            let mut s = at_details(lang, size, "3");
            for _ in data::startup() {
                s.key(Key::Right);
                let id = s.app.state.startup.current(&s.app.state.settings.pins).unwrap().id.clone();
                let app: StartupApp = data::startup().into_iter().find(|app| app.id == id).unwrap();
                let place = format!("{id}, {}, {size:?}\n{}", lang.code(), s.text());
                let when = if app.enabled { startup::IF_OFF } else { startup::WHILE_OFF };
                for label in [startup::WHAT, when, startup::MAKER, startup::APPLIES_TO] {
                    assert!(shows(&s, label.get(lang)), "{label:?} is missing: {place}");
                }
                match &app.about {
                    Some(about) => assert!(shows(&s, about.get(lang)), "{place}"),
                    // The text sends the reader to the command. Beside the list
                    // there is only room for the start of a long path.
                    None if size.0 < 100 => assert!(shows(&s, &app.command), "{place}"),
                    None => assert!(shows(&s, startup::COMMAND.get(lang)), "{place}"),
                }
                s.key(Key::Left);
                s.key(Key::Down);
            }
        }
    }
}

#[test]
fn many_reasons_leave_room_for_what_happens_next() {
    for lang in BOTH {
        for size in TIGHT {
            for count in [1, 3, 8, 20] {
                let mut s = Session::new(lang);
                s.resize(size.0, size.1);
                let mut finding = data::findings().remove(0);
                let reason = |at| Evidence::yes(Phrase::same(format!("reason {at} of this finding")));
                finding.evidence = (0..count).map(reason).collect();
                let outcome = finding.outcome.clone();
                s.hear(Msg::Found(Box::new(finding)));
                s.finish(14);
                s.keys("2");
                s.key(Key::Home);
                s.key(Key::Down);
                s.key(Key::Right);
                let place = format!("{count} reasons, {}, {size:?}\n{}", lang.code(), s.text());
                assert!(shows(&s, cleanup::IF_CLEARED.get(lang)), "{place}");
                assert!(shows(&s, outcome.get(lang)), "{place}");
                let shown =
                    (0..count).filter(|at| shows(&s, &format!("reason {at} of this finding"))).count();
                assert!(shown > 0, "{place}");
                let rest = cleanup::more_reasons(lang, count - shown);
                assert_eq!(shows(&s, &rest), shown < count, "{place}");
            }
        }
    }
}

#[test]
fn a_drawing_can_be_looked_at_without_a_mouse() {
    for lang in BOTH {
        let mut s = Session::settled(lang);
        s.resize(80, 24);
        s.keys("4");
        assert!(s.sees(&format!("Space {}", crate::words::DETAILS.get(lang))), "{}", s.text());
        s.keys(" ");
        assert!(shows(&s, drawings::FOLDER.get(lang)), "{}", s.text());
        s.key(Key::Left);
        assert!(!shows(&s, drawings::FOLDER.get(lang)), "{}", s.text());
        let shelf = s.app.state.drawings.shelf;
        s.key(Key::Right);
        assert_ne!(s.app.state.drawings.shelf, shelf);
        // Inside a search it is a letter like any other.
        s.keys("/a b");
        assert_eq!(s.app.state.drawings.query, "a b");
    }
}

#[test]
fn the_smallest_window_says_in_full_what_waits_in_the_bin() {
    for lang in BOTH {
        let mut s = Session::settled(lang);
        s.resize(80, 24);
        s.keys("2");
        s.key(Key::Home);
        s.keys("a");
        s.key(Key::Enter);
        s.key(Key::Enter);
        s.answer_clean(&[]);
        s.key(Key::Esc);
        s.keys("1");
        s.wait(6.0);
        let bytes = s.app.state.journal.waiting_bytes();
        assert!(bytes > 10 << 30);
        let (title, detail) = crate::words::health::issue(lang, &Issue::Waiting(bytes));
        assert!(s.sees(&title) && s.sees(&detail), "{title:?}\n{}", s.text());
        check_whole(&s, "waiting");
    }
}

#[test]
fn every_line_of_a_long_log_can_be_reached_in_the_smallest_window() {
    const RECORDS: u64 = 60;
    for lang in BOTH {
        let mut s = Session::settled(lang);
        s.resize(80, 24);
        let mut records = Vec::new();
        for at in 0..RECORDS {
            let mut record = data::journal().remove(1);
            record.id = RECORDS - at;
            record.kind = RecordKind::Pinned { name: format!("app {at}."), pinned: true };
            records.push(record);
        }
        s.hear(Msg::Journal(records));
        s.keys("n");
        s.wait(0.5);
        for at in 0..RECORDS {
            assert!(s.sees(&format!("app {at}.")), "{at}\n{}", s.text());
            check(&s, "long log");
            s.key(Key::Down);
        }
    }
}

#[test]
fn a_group_is_explained_to_the_end() {
    for lang in BOTH {
        for size in TIGHT {
            let mut s = at_details(lang, size, "2");
            for group in tete_core::Group::ALL {
                s.app.state.cleanup.cursor = crate::state::cleanup::Cursor::Head(group);
                s.app.state.details = true;
                s.frame();
                let about = cleanup::group(group);
                let place = format!("{group:?}, {}, {size:?}\n{}", lang.code(), s.text());
                assert!(shows(&s, about.closing.get(lang)), "{place}");
                for (_, reason) in &about.reasons {
                    assert!(shows(&s, reason.get(lang)), "{place}");
                }
            }
        }
    }
}

#[test]
fn a_long_name_does_not_push_out_the_warning_about_an_old_drawing() {
    let long = "Đồ án bê tông cốt thép 2 - nhà 5 tầng ".repeat(4);
    for lang in BOTH {
        for size in TIGHT {
            for (name, backups) in [("short", 0), ("short", 7), (long.as_str(), 0), (long.as_str(), 7)] {
                let mut s = Session::new(lang);
                s.resize(size.0, size.1);
                let mut files = data::drawings();
                let old = files.iter_mut().find(|file| file.release == Some(2024)).unwrap();
                (old.name, old.backups) = (format!("{name}.rvt"), backups);
                s.hear(Msg::Drawings(files));
                s.keys("4 ");
                while s.app.state.drawings.current().unwrap().file.release != Some(2024) {
                    s.key(Key::Down);
                }
                let place = format!("{name}, {backups}, {}, {size:?}\n{}", lang.code(), s.text());
                assert!(shows(&s, &drawings::outgrown(lang, 2024, 2027)), "{place}");
                assert!(shows(&s, drawings::FOLDER.get(lang)), "{place}");
                assert_eq!(shows(&s, &drawings::backups(lang, backups)), backups > 0, "{place}");
            }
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
