//! Checking, clearing, undoing and deleting for good.

use tete_core::{Area, Group, Phrase, RecordState};
use tete_ui::Key;

use super::{BOTH, Session, data};
use crate::state::cleaning::Stage;
use crate::state::overlay::Kind;
use crate::{Cmd, Msg};

fn cleaned(asked: &[Cmd]) -> bool {
    asked.iter().any(|c| matches!(c, Cmd::Clean(_)))
}

fn purged(asked: &[Cmd]) -> bool {
    asked.iter().any(|c| matches!(c, Cmd::Purge(_)))
}

#[test]
fn it_loads_what_the_first_screen_needs() {
    let mut s = Session::new(BOTH[0]);
    assert_eq!(s.asked(), [Cmd::Scan { from: 0 }, Cmd::LoadStartup, Cmd::FindDrawings]);
}

#[test]
fn there_is_no_score_before_everything_was_checked() {
    for (lang, checking, halted, score) in [
        (BOTH[0], "Đang xem máy", "Chưa xem hết máy", "Máy cần chăm"),
        (BOTH[1], "Checking this PC", "Not fully checked", "Needs some care"),
    ] {
        let mut s = Session::new(lang);
        s.hear(Msg::Vitals(data::vitals(0)));
        s.scan(5);
        assert!(s.sees(checking) && !s.sees(score));
        s.key(Key::Esc);
        assert!(s.asked().contains(&Cmd::StopScan));
        s.key(Key::Esc);
        assert!(!s.asked().contains(&Cmd::StopScan), "once is enough");
        s.finish(4);
        assert!(s.sees(halted) && !s.sees(score));
        s.key(Key::Enter);
        assert_eq!(s.asked(), [Cmd::Scan { from: 4 }]);
        s.scan(Area::ALL.len());
        s.finish(Area::ALL.len());
        s.wait(3.0);
        assert!(s.sees(score), "{}", s.text());
    }
}

#[test]
fn clearing_needs_a_yes_and_can_be_undone() {
    for (lang, question, result, back) in [
        (BOTH[0], "Chuyển 4 mục vào Thùng rác?", "đang nằm trong Thùng rác", "Đã lấy lại 3 mục"),
        (BOTH[1], "Move 4 items to the Recycle Bin?", "is in the Recycle Bin", "Put back 3 items"),
    ] {
        let mut s = Session::settled(lang);
        s.key(Key::Enter);
        assert!(!cleaned(&s.asked()), "Health only shows the way");
        s.key(Key::Enter);
        s.wait(0.5);
        assert!(s.sees(question) && s.sees("10"), "{}", s.text());
        assert!(!cleaned(&s.asked()));
        s.key(Key::Enter);
        let moved = s.answer_clean(&["temp"]);
        assert_eq!(moved.len(), 3);
        assert!(moved.iter().all(|f| f.group == Group::Junk));
        assert!(s.sees(result) && s.sees(lang.pick("đang được dùng", "in use")), "{}", s.text());
        s.keys("u");
        assert_eq!(s.asked(), [Cmd::Undo(9)]);
        s.hear(Msg::Undone { record: 9, restored: 3, lost: 0 });
        s.wait(1.0);
        assert!(s.sees(back) && s.sees(lang.pick("Có 10,4 GB rác", "10.4 GB of junk")), "{}", s.text());
    }
}

#[test]
fn what_was_ticked_by_hand_comes_back_unticked() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.click_on("Edge cache");
    s.keys(" ");
    s.key(Key::Enter);
    s.key(Key::Enter);
    let moved = s.answer_clean(&[]);
    assert!(moved.iter().any(|f| f.id == "edge"));
    s.keys("u");
    s.hear(Msg::Undone { record: 9, restored: moved.len() as u32, lost: 0 });
    s.asked();

    // Choosing the junk again takes the junk, and not the cache that was
    // wanted back.
    s.key(Key::Home);
    s.keys(" ");
    s.key(Key::Enter);
    s.key(Key::Enter);
    let again = s.answer_clean(&[]);
    assert!(again.iter().all(|f| f.group == Group::Junk), "{again:?}");
    assert_eq!(again.len(), moved.len() - 1);
}

#[test]
fn deleting_for_good_has_its_own_question_with_the_safe_answer_first() {
    for (lang, question, warning) in [
        (BOTH[0], "Xóa hẳn 4 mục này?", "Không lấy lại được nữa"),
        (BOTH[1], "Delete 4 items for good?", "This cannot be undone"),
    ] {
        let mut s = Session::settled(lang);
        s.keys("2");
        s.key(Key::Enter);
        s.key(Key::Enter);
        s.answer_clean(&[]);
        s.keys("x");
        s.wait(0.5);
        assert!(s.sees(question) && s.sees(warning) && s.sees("10"), "{}", s.text());
        s.key(Key::Enter);
        assert!(!purged(&s.asked()), "Enter alone must not delete");
        s.keys("x");
        s.key(Key::Right);
        s.key(Key::Enter);
        assert_eq!(s.asked(), [Cmd::Purge(9)]);
        s.hear(Msg::Purged { record: 9, bytes: 10 << 30, failed: 0 });
        s.wait(1.0);
        assert!(s.sees(lang.pick("Đã xóa hẳn", "deleted for good")), "{}", s.text());
    }
}

#[test]
fn deleting_later_concerns_only_open_records() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2x");
    assert!(purged(&s.asked()).eq(&false) && s.sees("Nothing of ours"));
    let all = data::findings();
    s.hear(Msg::Journal(vec![
        data::recycled(4, &[&all[0]], RecordState::Open),
        data::recycled(3, &[&all[1]], RecordState::Undone),
        data::recycled(2, &[&all[2]], RecordState::Open),
        data::recycled(1, &[&all[3]], RecordState::Final),
    ]));
    s.keys("x");
    s.key(Key::Right);
    s.key(Key::Enter);
    assert_eq!(s.asked(), [Cmd::Purge(4), Cmd::Purge(2)]);
}

#[test]
fn closing_a_running_dialog_stops_it_and_the_result_still_arrives() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.click(0, 0, false);
    assert!(!s.asked().contains(&Cmd::StopClean), "a stray click changes nothing");
    s.key(Key::Esc);
    assert_eq!(s.asked(), [Cmd::StopClean]);
    s.hear(Msg::CleanFinished { moved: Vec::new(), kept: Vec::new(), bytes: 0, record: None });
    assert!(s.sees("Stopped. Nothing was moved"));
}

#[test]
fn a_failure_ends_the_waiting() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.hear(Msg::Failed(tete_core::Phrase::same("The bin is not available")));
    s.wait(0.5);
    assert!(s.sees("The bin is not available") && !s.sees("Moving to the Recycle Bin"), "{}", s.text());
}

#[test]
fn nothing_can_be_cleared_while_the_scan_runs() {
    let mut s = Session::new(BOTH[1]);
    s.scan(8);
    s.keys("2");
    s.key(Key::Enter);
    s.key(Key::Enter);
    assert!(!cleaned(&s.asked()) && s.sees("Wait for the check to finish"));
}

#[test]
fn what_is_on_hold_cannot_be_ticked_and_says_why() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::End);
    s.keys(" ");
    assert!(s.sees("leaves this group alone"));
    s.key(Key::Right);
    s.key(Key::End);
    s.click_on("Brave cache");
    s.keys(" ");
    assert!(s.sees("Brave cache: Brave is open"), "{}", s.text());
    s.key(Key::Enter);
    s.key(Key::Enter);
    let asked = s.asked();
    let Some(Cmd::Clean(findings)) = asked.first() else { panic!("{asked:?}") };
    assert!(findings.iter().all(|f| f.selectable() && f.group == Group::Junk));
}

#[test]
fn a_selection_survives_another_scan() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.click_on("Old NVIDIA");
    s.keys(" ");
    s.click_on("Edge cache");
    s.keys(" r");
    assert_eq!(s.asked(), [Cmd::Scan { from: 0 }, Cmd::LoadStartup, Cmd::FindDrawings]);
    s.scan(14);
    s.finish(14);
    s.key(Key::Enter);
    s.key(Key::Enter);
    let asked = s.asked();
    let Some(Cmd::Clean(findings)) = asked.first() else { panic!("{asked:?}") };
    let ids: Vec<&str> = findings.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["temp", "dumps", "edge", "journals"]);
}

#[test]
fn findings_arrive_without_moving_the_cursor() {
    let mut s = Session::new(BOTH[1]);
    s.keys("2");
    s.scan(3);
    s.click_on("Edge cache");
    s.scan(14);
    let current = |line: &str| line.contains("▌   □ Edge cache");
    assert!(s.text().lines().any(current), "{}", s.text());
}

#[test]
fn an_app_is_removed_by_the_system_after_a_question() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::End);
    s.click_on("Red Dead");
    s.key(Key::Enter);
    s.wait(0.3);
    assert!(s.sees("Remove Red Dead Redemption 2?"));
    s.key(Key::Enter);
    assert!(s.asked().is_empty(), "the safe answer is the first one");
    s.key(Key::Enter);
    s.key(Key::Right);
    s.key(Key::Enter);
    assert_eq!(s.asked(), [Cmd::OpenUri("ms-settings:appsfeatures")]);
}

pub fn dialog_stage(s: &Session) -> Option<&Stage> {
    match s.app.state.overlay.as_ref().map(|o| &o.kind) {
        Some(Kind::Cleaning(cleaning)) => Some(&cleaning.stage),
        _ => None,
    }
}

#[test]
fn in_flight_dialogs_cannot_be_dismissed_early() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.key(Key::Esc);
    s.key(Key::Esc);
    assert!(matches!(dialog_stage(&s), Some(Stage::Running { stopping: true, .. })));

    s.answer_clean(&[]);
    s.keys("u");
    s.key(Key::Esc);
    assert!(matches!(dialog_stage(&s), Some(Stage::Undoing(_))));

    s.hear(Msg::Undone { record: 9, restored: 4, lost: 0 });
    // What came back has to be chosen again.
    s.keys("2 ");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.answer_clean(&[]);
    s.keys("x");
    s.key(Key::Right);
    s.key(Key::Enter);
    s.key(Key::Esc);
    assert!(matches!(dialog_stage(&s), Some(Stage::Purging { .. })));
}

#[test]
fn a_partially_moved_finding_is_counted_and_unticked() {
    let mut s = Session::settled(BOTH[1]);
    s.keys("2");
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.hear(Msg::CleanFinished {
        moved: Vec::new(),
        kept: vec![("temp".into(), Phrase::same("in use"))],
        bytes: 1024,
        record: Some(9),
    });
    s.wait(1.0);
    assert!(!s.sees("Nothing could be moved"), "{}", s.text());
    assert!(!s.sees("Everything is where it was"), "{}", s.text());
    assert!(!s.app.state.cleanup.is_ticked("temp"));
    s.keys("x");
    s.wait(0.5);
    assert!(!s.sees("Delete 0 items for good?"), "{}", s.text());
    assert!(s.sees("Delete 1 item for good?"), "{}", s.text());
}

#[test]
fn a_failed_record_in_a_multi_record_purge_keeps_the_dialog_open() {
    let mut s = Session::settled(BOTH[1]);
    let all = data::findings();
    s.hear(Msg::Journal(vec![
        data::recycled(4, &[&all[0]], RecordState::Open),
        data::recycled(2, &[&all[1]], RecordState::Open),
    ]));
    s.keys("2x");
    s.key(Key::Right);
    s.key(Key::Enter);
    assert_eq!(s.asked(), [Cmd::Purge(4), Cmd::Purge(2)]);
    s.hear(Msg::Failed(Phrase::same("no journal")));
    assert!(matches!(dialog_stage(&s), Some(Stage::Purging { .. })));
}
