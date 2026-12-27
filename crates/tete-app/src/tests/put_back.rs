//! What the user wanted back is not proposed for clearing again.

use tete_ui::Key;

use super::{BOTH, Session};
use crate::{Cmd, Msg};

/// Clears what is ticked and closes the dialog. Returns what was moved.
fn clear(s: &mut Session) -> Vec<String> {
    s.key(Key::Enter);
    s.key(Key::Enter);
    let moved = s.answer_clean(&[]).into_iter().map(|f| f.id).collect();
    s.key(Key::Esc);
    moved
}

fn put_back(s: &mut Session, count: usize) {
    s.keys("u");
    assert!(s.asked().contains(&Cmd::Undo(9)));
    s.hear(Msg::Undone { record: 9, restored: count as u32, lost: 0 });
}

fn ticked(s: &Session) -> usize {
    s.app.state.cleanup.chosen().len()
}

/// Junk, and a cache that was ticked by hand.
fn cleared_and_put_back() -> (Session, Vec<String>) {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.click_on("Edge cache");
    s.keys(" ");
    let moved = clear(&mut s);
    assert!(moved.len() > 1 && moved.iter().any(|id| id == "edge"));
    put_back(&mut s, moved.len());
    (s, moved)
}

#[test]
fn everything_that_was_put_back_is_unticked() {
    let (mut s, moved) = cleared_and_put_back();
    assert!(moved.iter().all(|id| s.app.state.cleanup.entry(id).is_some_and(|e| e.here())));
    assert_eq!(ticked(&s), 0);

    // Nothing goes until it is chosen again.
    s.key(Key::Enter);
    s.key(Key::Enter);
    assert!(!s.asked().iter().any(|c| matches!(c, Cmd::Clean(_))));
    s.click_on("Edge cache");
    s.keys(" ");
    assert_eq!(clear(&mut s), ["edge"]);
}

#[test]
fn another_scan_does_not_tick_what_was_put_back() {
    let (mut s, _) = cleared_and_put_back();
    s.keys("r");
    s.scan(14);
    s.finish(14);
    assert_eq!(ticked(&s), 0);
}

#[test]
fn what_a_scan_forgot_while_it_was_in_the_bin_comes_back_unticked() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    let moved = clear(&mut s);
    s.keys("r");
    s.finish(14);
    assert!(moved.iter().all(|id| s.app.state.cleanup.entry(id).is_none()));
    put_back(&mut s, moved.len());
    s.keys("r");
    s.scan(14);
    s.finish(14);
    assert_eq!(ticked(&s), 0);
}

#[test]
fn a_finding_that_grew_while_part_of_it_was_in_the_bin_is_unticked() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    let moved = clear(&mut s);
    s.keys("r");
    s.scan(14);
    s.finish(14);
    assert!(ticked(&s) > 0, "new junk is ticked like any other");
    put_back(&mut s, moved.len());
    assert_eq!(ticked(&s), 0);
}

#[test]
fn putting_something_back_leaves_other_ticks_alone() {
    let (mut s, moved) = cleared_and_put_back();
    s.click_on("Edge cache");
    s.keys(" ");
    s.app.state.cleanup.recycled(&moved[..1], 12);
    assert_ne!(moved[0], "edge");
    s.hear(Msg::Undone { record: 12, restored: 1, lost: 0 });
    let chosen: Vec<&str> = s.app.state.cleanup.chosen().iter().map(|e| e.finding.id.as_str()).collect();
    assert_eq!(chosen, ["edge"]);
}

#[test]
fn what_was_put_back_and_cleared_again_is_ordinary_junk() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    let moved = clear(&mut s);
    put_back(&mut s, moved.len());
    s.key(Key::Home);
    s.keys(" ");
    assert_eq!(clear(&mut s).len(), moved.len());
    s.keys("r");
    s.scan(14);
    s.finish(14);
    assert_eq!(ticked(&s), moved.len());
}
