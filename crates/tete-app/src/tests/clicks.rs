//! Clicks that come before anybody could have read the question.

use tete_core::Lang;
use tete_ui::Key;

use super::flows::dialog_stage;
use super::{BOTH, Session};
use crate::Cmd;
use crate::state::cleaning::Stage;

const SIZES: [(i32, i32); 4] = [(80, 24), (100, 28), (120, 30), (240, 60)];

/// Everything lies in the bin and the result is on the screen.
fn moved(lang: Lang, (w, h): (i32, i32)) -> Session {
    let mut s = Session::settled(lang);
    s.resize(w, h);
    s.keys("2");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.answer_clean(&[]);
    s
}

/// The first and the last cell of this text.
fn ends(s: &Session, text: &str) -> [(i32, i32); 2] {
    let (x, y) = s.find(text).unwrap_or_else(|| panic!("{text} is not on the screen:\n{}", s.text()));
    [(x, y), (x + tete_ui::text::width(text) - 1, y)]
}

fn delete(lang: Lang) -> &'static str {
    lang.pick("X Xóa hẳn", "X Delete for good")
}

fn delete_now(lang: Lang) -> &'static str {
    lang.pick("Xóa hẳn, không lấy lại", "Delete, no way back")
}

fn purged(asked: &[Cmd]) -> bool {
    asked.iter().any(|c| matches!(c, Cmd::Purge(_)))
}

#[test]
fn clicking_twice_on_delete_for_good_only_asks() {
    for lang in BOTH {
        for size in SIZES {
            for end in 0..2 {
                for (pause, double) in [(0.05, true), (0.3, true), (0.45, false), (0.9, false), (5.0, false)]
                {
                    let mut s = moved(lang, size);
                    let (x, y) = ends(&s, delete(lang))[end];
                    s.click(x, y, false);
                    assert!(matches!(dialog_stage(&s), Some(Stage::Sure { .. })));
                    s.now += pause;
                    s.click(x, y, double);
                    let place = format!("{}, {size:?}, {x}, {pause} s\n{}", lang.code(), s.text());
                    assert!(!purged(&s.asked()), "{place}");
                    assert!(matches!(dialog_stage(&s), Some(Stage::Sure { .. })), "{place}");
                }
            }
        }
    }
}

#[test]
fn a_click_deletes_only_after_the_question_could_be_read() {
    for lang in BOTH {
        for size in SIZES {
            let mut s = moved(lang, size);
            s.keys("x");
            let [(x, y), _] = ends(&s, delete_now(lang));
            for double in [false, true, false] {
                s.click(x, y, double);
                s.now += 0.1;
            }
            assert!(!purged(&s.asked()), "{}", s.text());
            s.now += 0.3;
            s.click(x, y, false);
            assert_eq!(s.asked(), [Cmd::Purge(9)]);
        }
    }
}

#[test]
fn a_question_that_was_not_on_the_screen_could_not_be_read() {
    let mut s = moved(BOTH[1], (80, 24));
    s.keys("x");
    let [(x, y), _] = ends(&s, delete_now(BOTH[1]));
    s.resize(50, 12);
    s.wait(5.0);
    s.resize(80, 24);
    s.click(x, y, false);
    assert!(!purged(&s.asked()), "{}", s.text());
}

#[test]
fn the_keyboard_answers_the_last_question_at_once() {
    let mut s = moved(BOTH[1], (80, 24));
    s.keys("x");
    s.key(Key::Right);
    s.key(Key::Enter);
    assert_eq!(s.asked(), [Cmd::Purge(9)]);
}

#[test]
fn a_click_opens_the_uninstaller_only_after_the_question_could_be_read() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::End);
    s.click_on("Red Dead");
    s.key(Key::Enter);
    s.wait(0.1);
    let [(x, y), _] = ends(&s, "Open the uninstaller");
    s.click(x, y, true);
    assert!(s.asked().is_empty(), "{}", s.text());
    s.now += 0.5;
    s.click(x, y, false);
    assert_eq!(s.asked(), [Cmd::OpenUri("ms-settings:appsfeatures")]);
}

#[test]
fn a_double_click_on_clear_moves_nothing() {
    for lang in BOTH {
        for size in SIZES {
            let mut s = Session::settled(lang);
            s.resize(size.0, size.1);
            s.keys("2");
            let [(x, y), _] = ends(&s, lang.pick("dọn 4 mục", "clear 4 items"));
            s.click(x, y, false);
            assert!(matches!(dialog_stage(&s), Some(Stage::Ask(_))));
            s.now += 0.3;
            s.click(x, y, true);
            assert!(!s.asked().iter().any(|c| matches!(c, Cmd::Clean(_))), "{size:?}\n{}", s.text());
        }
    }
}
