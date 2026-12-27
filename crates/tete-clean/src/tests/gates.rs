//! One reason to refuse at a time. Everything else about the target is fine,
//! which `a_good_target_goes` proves.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use tete_core::host::{Folders, InstalledApp, Launch, Need, Process, Reference};
use tete_core::{Action, Companion, Drive, Finding, Group, Host, Identity};
use tete_platform::host::SystemHost;

use super::world::{Denied, FakeHost, OWNER, World, age, junction, needs, process, set_times};
use crate::plain::literal;
use crate::tree::Tree;
use crate::{Cleaner, KeptReason};

/// A world with one folder that may go, and the finding for it.
fn good(name: &str) -> (World, PathBuf, Finding) {
    let world = World::new(name);
    world.file(r"junk\sub\a.tmp");
    world.file(r"junk\b.tmp");
    let folder = world.root.join("junk");
    let finding = world.finding(&[&folder]);
    (world, folder, finding)
}

#[test]
fn a_good_target_goes() {
    let (world, folder, finding) = good("good");
    world.accepts(&finding);
    assert_eq!(world.trash.moved(), [folder]);
}

#[test]
fn a_held_finding_stays() {
    let (world, _, mut finding) = good("hold");
    finding.group = Group::Hold;
    world.refuses(&finding, KeptReason::NotOffered);
}

#[test]
fn only_what_is_meant_for_the_bin_goes_there() {
    let (world, _, mut finding) = good("action");
    finding.action = Action::Report;
    world.refuses(&finding, KeptReason::NotOffered);
    finding.action = Action::OpenUri("ms-settings:storagesense");
    world.refuses(&finding, KeptReason::NotOffered);
    finding.action = Action::Recycle;
    finding.targets.clear();
    world.refuses(&finding, KeptReason::NotOffered);
}

#[test]
fn the_root_and_what_lies_outside_stay() {
    let (world, folder, mut finding) = good("scope");
    finding.targets[0].root = folder.clone();
    world.refuses(&finding, KeptReason::OutsideRoot);
    finding.targets[0].root = folder.join("sub");
    world.refuses(&finding, KeptReason::OutsideRoot);
    // A longer name with the same beginning is another folder.
    finding.targets[0].root = world.root.join("jun");
    world.refuses(&finding, KeptReason::OutsideRoot);
    finding.targets[0].root = folder.ancestors().last().unwrap().to_path_buf();
    world.refuses(&finding, KeptReason::OutsideRoot);
}

#[test]
fn one_bad_target_spoils_the_finding() {
    let (world, folder, mut finding) = good("spoiled");
    let mut outside = finding.targets[0].clone();
    outside.path = world.scratch.path().join("elsewhere");
    finding.targets.push(outside);
    world.refuses(&finding, KeptReason::OutsideRoot);
    assert!(folder.exists());
}

#[test]
fn odd_paths_stay() {
    let (world, folder, finding) = good("odd");
    let with = |path: String| {
        let mut finding = finding.clone();
        finding.targets[0].path = PathBuf::from(path);
        finding
    };
    let plain = folder.display();
    for path in [
        format!(r"{plain}\..\junk"),
        format!(r"{plain}\.\sub"),
        format!(r"{plain}\"),
        format!("{plain}."),
        format!("{plain}/sub"),
        format!(r"{plain}\sub:stream"),
        format!(r"\\?\{plain}"),
    ] {
        world.refuses(&with(path), KeptReason::OddPath);
    }
}

/// The root decides what lies inside it, so it has to be as clear.
#[test]
fn an_odd_root_stops_as_well() {
    let (world, _, mut finding) = good("odd-root");
    let plain = world.root.display().to_string();
    for root in [format!(r"{plain}\."), format!(r"{plain}\"), format!("{plain}/"), format!(r"\\?\{plain}")] {
        finding.targets[0].root = PathBuf::from(root);
        world.refuses(&finding, KeptReason::OddPath);
    }
    finding.targets[0].root = PathBuf::from(plain);
    world.accepts(&finding);
}

#[test]
fn long_paths_stay() {
    let world = World::new("long");
    let deep = format!(r"junk\{}\{}\a.tmp", "x".repeat(100), "y".repeat(100));
    let file = world.file(&deep);
    let folder = world.root.join("junk");
    world.refuses(&world.finding(&[&file]), KeptReason::PathTooLong);
    world.refuses(&world.finding(&[&folder]), KeptReason::PathTooLong);
}

#[test]
fn protected_places_stay() {
    let world = World::new("protected");
    let mut finding = world.finding(&[&world.file(r"x\.git\config")]);
    world.refuses(&finding, KeptReason::Protected);

    // Even when the rule claims a root above the synced folder.
    let home = world.host.folders_home();
    let synced = home.join(r"OneDrive\plan.txt");
    fs::create_dir_all(synced.parent().unwrap()).unwrap();
    fs::write(&synced, "mine").unwrap();
    finding.targets = vec![world.target(&synced)];
    finding.targets[0].root = home.parent().unwrap().to_path_buf();
    finding.guard.min_age_days = 0;
    world.refuses(&finding, KeptReason::Protected);
    // And its parent.
    finding.targets[0].path = home;
    world.refuses(&finding, KeptReason::Protected);
}

#[test]
fn something_protected_inside_holds_everything() {
    let world = World::new("protected-inside");
    world.file(r"junk\a.tmp");
    world.file(r"junk\deep\Login Data");
    let folder = world.root.join("junk");
    world.refuses(&world.finding(&[&folder]), KeptReason::Protected);
}

#[test]
fn without_the_list_nothing_goes() {
    let (world, _, finding) = good("no-list");
    world.host.set().folders.documents = None;
    world.refuses(&finding, KeptReason::Unknown);
}

/// A cloud service was set up, or a folder of the user moved, while the run
/// was at work.
#[test]
fn the_list_is_asked_for_again_right_before_the_move() {
    const AFTER_THE_FIRST_LOOK: u32 = 2;
    type Change = fn(&mut Folders, PathBuf);
    let changes: [(Change, KeptReason); 3] = [
        (|folders, place| folders.synced.push(place), KeptReason::Protected),
        (|folders, place| folders.documents = Some(place.join("inside")), KeptReason::Protected),
        (|folders, _| folders.documents = None, KeptReason::Unknown),
    ];
    for (change, reason) in changes {
        let (world, folder, finding) = good("list-again");
        let (host, place) = (world.host.clone(), folder.clone());
        let hook = Box::new(move || change(&mut host.set().folders, place));
        world.host.set().at_question.insert(AFTER_THE_FIRST_LOOK, hook);
        world.refuses(&finding, reason);
    }
}

#[test]
fn only_fixed_drives_count() {
    let (world, _, finding) = good("drive");
    world.host.set().drives.clear();
    world.refuses(&finding, KeptReason::NotLocal);
}

/// The folder lies below a fixed drive, but on something mounted into it.
#[test]
fn what_is_mounted_into_a_fixed_drive_does_not_count() {
    let (world, folder, finding) = good("mounted");
    let drive = folder.ancestors().last().unwrap().to_path_buf();
    let Identity { volume, file } = SystemHost.identity(&drive).unwrap();
    let other = Identity { volume: volume.wrapping_add(1), file };
    for answer in [Some(other), None] {
        world.host.set().identity.insert(drive.clone(), answer);
        world.refuses(&finding, KeptReason::NotLocal);
    }
    world.host.set().identity.clear();
    world.accepts(&finding);
}

/// Same name, same size, same times: only the identity gives it away.
#[test]
fn a_twin_inside_is_noticed_at_the_last_moment() {
    let (world, folder, finding) = good("twin");
    let inside = folder.join("b.tmp");
    let twin = world.scratch.path().join("twin.tmp");
    fs::write(&twin, "9876543210").unwrap();
    let times = |path: &Path| {
        let meta = fs::symlink_metadata(path).unwrap();
        (meta.created().unwrap(), meta.modified().unwrap())
    };
    let (file_times, folder_times) = (times(&inside), times(&folder));
    let (at, above) = (inside.clone(), folder.clone());
    let hook = Box::new(move || {
        fs::remove_file(&at).unwrap();
        fs::rename(&twin, &at).unwrap();
        set_times(&at, file_times.0, file_times.1);
        set_times(&above, folder_times.0, folder_times.1);
    });
    world.host.set().at_question.insert(3, hook);
    let report = world.run(&[finding]);
    assert_eq!(times(&inside), file_times);
    assert_eq!(report.outcomes[0].kept.first().map(|k| k.reason), Some(KeptReason::Changed));
    assert_eq!(fs::read_to_string(&inside).unwrap(), "9876543210");
}

#[test]
fn what_is_gone_is_reported_as_missing() {
    let (world, folder, finding) = good("missing");
    fs::remove_dir_all(folder).unwrap();
    world.refuses(&finding, KeptReason::Missing);
}

#[test]
fn a_swapped_folder_stays() {
    let (world, folder, finding) = good("swapped");
    fs::rename(&folder, world.root.join("old")).unwrap();
    world.file(r"junk\b.tmp");
    world.refuses(&finding, KeptReason::Replaced);
}

#[test]
fn a_target_without_identity_stays() {
    let (world, folder, finding) = good("identity");
    world.host.set().identity.insert(folder, None);
    world.refuses(&finding, KeptReason::Unknown);
}

/// The drive is checked first and asks for the identity too, so it is the
/// second question that decides whether this is the scanned folder.
#[test]
fn a_target_whose_identity_gets_lost_after_the_drive_check_stays() {
    let (world, folder, finding) = good("identity-lost");
    world.host.set().identity_lost_at.insert(folder.clone(), 2);
    world.refuses(&finding, KeptReason::Unknown);
    assert!(!world.host.set().identity_lost_at.contains_key(&folder), "nobody asked twice");
    world.accepts(&finding);
}

#[test]
fn a_junction_stays_and_so_does_what_it_points_to() {
    let (world, folder, _) = good("junction");
    let link = world.root.join("link");
    junction(&link, &folder);
    world.settle_down();
    world.refuses(&world.finding(&[&link]), KeptReason::Detour);
    // Something behind a link on the way.
    let through = link.join("b.tmp");
    world.refuses(&world.finding(&[&through]), KeptReason::Detour);
}

#[test]
fn a_junction_inside_holds_everything() {
    let (world, folder, _) = good("junction-inside");
    let precious = world.scratch.path().join("precious");
    fs::create_dir(&precious).unwrap();
    fs::write(precious.join("a.txt"), "keep me").unwrap();
    junction(&folder.join("link"), &precious);
    world.settle_down();
    world.refuses(&world.finding(&[&folder]), KeptReason::Detour);
    assert!(precious.join("a.txt").exists());
}

#[test]
fn a_cloud_file_inside_holds_everything() {
    let (world, folder, finding) = good("cloud");
    let inside = folder.join("b.tmp");
    world.host.set().detour.insert(inside.clone(), Some(true));
    world.refuses(&finding, KeptReason::Detour);
    world.host.set().detour.insert(inside, None);
    world.refuses(&finding, KeptReason::Unknown);
}

#[test]
fn a_folder_above_that_cannot_be_checked_stops() {
    let (world, _, finding) = good("above");
    let above = world.root.parent().unwrap().to_path_buf();
    world.host.set().detour.insert(above.clone(), None);
    world.refuses(&finding, KeptReason::Unknown);
    world.host.set().detour.insert(above, Some(true));
    world.refuses(&finding, KeptReason::Detour);
}

/// Another way to write the same path: here through a junction that the host
/// fails to recognise, as it would be with a short name.
#[test]
fn a_path_that_is_spelled_differently_on_disk_stays() {
    let (world, folder, _) = good("spelling");
    let link = world.root.join("SHORT~1");
    junction(&link, &folder);
    world.settle_down();
    let path = link.join("b.tmp");
    world.host.set().detour.insert(link, Some(false));
    world.refuses(&world.finding(&[&path]), KeptReason::Detour);
}

/// Capitals make no difference on this disk, and hide nothing.
#[test]
fn a_name_in_other_capitals_is_the_same_name() {
    let (world, _, _) = good("capitals");
    let shouted = world.root.join("JUNK");
    let finding = world.finding(&[&shouted]);
    assert!(finding.targets[0].files > 0);
    world.accepts(&finding);
    assert!(!shouted.exists());
}

/// The second name that Windows gives to long names. Not every drive has them.
#[test]
fn a_short_name_made_by_windows_stays() {
    let world = World::new("short-name");
    let file = world.file(r"a very long folder name\b.tmp");
    let folder = file.parent().unwrap();
    let ask = format!("for %I in (\"{}\") do @echo %~snxI", folder.display());
    let mut shell = std::process::Command::new("cmd");
    let answer = std::os::windows::process::CommandExt::raw_arg(shell.arg("/d").arg("/c"), ask).output();
    let short = String::from_utf8(answer.unwrap().stdout).unwrap().trim().to_owned();
    if !short.contains('~') {
        return;
    }
    let other_way = world.root.join(short);
    assert_eq!(SystemHost.identity(&other_way), SystemHost.identity(folder));
    world.refuses(&world.finding(&[&other_way]), KeptReason::Detour);
    world.refuses(&world.finding(&[&other_way.join("b.tmp")]), KeptReason::Detour);
    // A file that has to stay is not taken by such a name either.
    let mut finding = world.finding(&[&world.file("copy.tmp")]);
    let not_older_than = SystemTime::UNIX_EPOCH;
    let main = |path| Some(Companion::NewerMain { path, not_older_than });
    finding.targets[0].companion = main(other_way.join("b.tmp"));
    world.refuses(&finding, KeptReason::Detour);
    finding.targets[0].companion = main(file.clone());
    world.accepts(&finding);
    world.accepts(&world.finding(&[folder]));
}

#[test]
fn an_open_owner_stops() {
    let (world, _, finding) = good("owner");
    let set = |list| world.host.set().processes = list;
    set(Some(vec![process("OWNER.exe", None)]));
    world.refuses(&finding, KeptReason::OwnerOpen(OWNER));
    set(None);
    world.refuses(&finding, KeptReason::Unknown);
}

#[test]
fn a_running_installer_stops() {
    let (world, _, finding) = good("installer");
    for (busy, reason) in [(Some(true), KeptReason::InstallerBusy), (None, KeptReason::Unknown)] {
        world.host.set().installer_busy = busy;
        world.refuses(&finding, reason);
    }
}

#[test]
fn a_reference_stops() {
    let (world, folder, finding) = good("reference");
    for path in [
        folder.clone(),
        folder.join(r"sub\setup.msi"),
        PathBuf::from(folder.display().to_string().to_uppercase()),
        world.root.clone(),
    ] {
        world.host.set().references = Some(vec![needs(&path)]);
        world.refuses(&finding, KeptReason::Referenced);
    }
    world.host.set().references = None;
    world.refuses(&finding, KeptReason::Unknown);
}

/// Name, size and times are the same, so only its identity gives it away.
#[test]
fn a_file_inside_that_was_swapped_since_the_scan_stops() {
    let (world, folder, finding) = good("swapped");
    let file = folder.join("b.tmp");
    let scanned = fs::symlink_metadata(&file).unwrap();
    let other = world.scratch.path().join("other");
    fs::write(&other, "9876543210").unwrap();
    fs::rename(&other, &file).unwrap();
    set_times(&file, scanned.created().unwrap(), scanned.modified().unwrap());
    age(&folder, 30);
    let now = fs::symlink_metadata(&file).unwrap();
    assert_eq!((now.created().unwrap(), now.modified().unwrap(), now.len()), {
        (scanned.created().unwrap(), scanned.modified().unwrap(), scanned.len())
    });
    world.refuses(&finding, KeptReason::Changed);
}

/// Such a target is offered although an installer still points at it.
#[test]
fn a_repair_source_goes_until_something_else_needs_it() {
    let (world, folder, mut finding) = good("repairs");
    finding.guard.unreferenced = false;
    let repair = Reference { path: folder.clone(), need: Need::Repair };
    let inside = folder.join(r"sub\tool.exe");
    world.host.set().references = Some(vec![repair.clone(), needs(&inside)]);
    world.refuses(&finding, KeptReason::Referenced);
    world.host.set().references = None;
    world.refuses(&finding, KeptReason::Unknown);

    world.host.set().references = Some(vec![repair]);
    finding.guard.unreferenced = true;
    world.refuses(&finding, KeptReason::Referenced);
    finding.guard.unreferenced = false;
    world.accepts(&finding);
}

#[test]
fn a_program_running_from_inside_stops() {
    let (world, folder, _) = good("running");
    let file = world.file(r"junk\tool.exe");
    let finding = world.finding(&[&folder]);
    let set = |list| world.host.set().processes = Some(list);
    set(vec![process("tool.exe", file.to_str())]);
    world.refuses(&finding, KeptReason::InUse);
    // The system does not tell where it runs from, but the name fits.
    set(vec![process("tool.exe", None)]);
    world.refuses(&finding, KeptReason::InUse);
    // The same name, but certainly from elsewhere.
    set(vec![process("tool.exe", Some(r"X:\tool.exe"))]);
    world.accepts(&finding);
}

#[test]
fn an_open_file_inside_stops() {
    let (world, folder, finding) = good("open");
    let inside = folder.join(r"sub\a.tmp");
    let open = OpenOptions::new().read(true).share_mode(7).open(&inside);
    world.refuses(&finding, KeptReason::InUse);
    drop(open.unwrap());
    world.host.set().in_use.insert(inside, None);
    world.refuses(&finding, KeptReason::Unknown);
}

#[test]
fn young_files_stay_by_both_dates() {
    let (world, folder, _) = good("young");
    let inside = folder.join(r"sub\a.tmp");
    let now = SystemTime::now();
    let old = now - Duration::from_secs(90 * 86_400);
    let hour = Duration::from_secs(3_600);
    // Written lately, unpacked lately, and a clock that ran ahead.
    for (created, written) in [(old, now - hour), (now - hour, old), (old, now + 24 * hour)] {
        world.settle_down();
        set_times(&inside, created, written);
        world.refuses(&world.finding(&[&folder]), KeptReason::TooNew);
    }
    age(&inside, 6);
    world.refuses(&world.finding(&[&folder]), KeptReason::TooNew);
    age(&inside, 8);
    world.accepts(&world.finding(&[&folder]));
}

/// Unpacking old files leaves nothing new but the folders.
#[test]
fn a_young_folder_with_old_files_stays() {
    let (world, folder, _) = good("young-folder");
    let inside = folder.join("sub");
    let now = SystemTime::now();
    let old = now - Duration::from_secs(90 * 86_400);
    let hour = Duration::from_secs(3_600);
    for (created, written) in [(old, now - hour), (now - hour, old), (old, now + 24 * hour)] {
        for young in [&folder, &inside] {
            world.settle_down();
            set_times(young, created, written);
            world.refuses(&world.finding(&[&folder]), KeptReason::TooNew);
        }
    }
    world.settle_down();
    world.accepts(&world.finding(&[&folder]));
}

/// What the scanner said about size, number and age has to hold as well.
#[test]
fn more_or_younger_than_the_scan_said_stays() {
    let (world, _, finding) = good("more");
    let changes: [fn(&mut tete_core::Target); 3] = [
        |target| target.bytes -= 1,
        |target| target.files -= 1,
        |target| target.newest -= Duration::from_secs(1),
    ];
    for change in changes {
        let mut finding = finding.clone();
        change(&mut finding.targets[0]);
        world.refuses(&finding, KeptReason::Changed);
    }
    world.accepts(&finding);
}

#[test]
fn a_folder_of_which_the_system_does_not_say_which_it_is_stays() {
    let (world, folder, finding) = good("nameless");
    world.host.set().identity.insert(folder, None);
    world.refuses(&finding, KeptReason::Unknown);
    world.host.set().identity.clear();
    world.accepts(&finding);
}

#[test]
fn a_kept_copy_behind_a_detour_holds_the_target() {
    let world = World::new("companion-detour");
    let (copy, kept) = (world.file("copy.tmp"), world.file(r"k\kept.tmp"));
    let folder = world.root.join("k");
    let mut finding = world.finding(&[&copy]);
    let not_older_than = SystemTime::UNIX_EPOCH;
    finding.targets[0].companion = Some(Companion::NewerMain { path: kept, not_older_than });
    for (answer, reason) in [(Some(true), KeptReason::Detour), (None, KeptReason::Unknown)] {
        world.host.set().detour.insert(folder.clone(), answer);
        world.refuses(&finding, reason);
    }
    world.host.set().detour.clear();
    world.accepts(&finding);
}

/// Too much to look at in time counts as not looked at.
#[test]
fn a_tree_that_is_too_large_is_not_read_in_part() {
    let (world, folder, _) = good("too-large");
    let protected = crate::Protected::new(&world.host.folders()).unwrap();
    let read = |most, longest| Tree::read_within(&*world.host, &protected, &folder, most, longest);
    let long = Duration::from_secs(60);
    // Two files and the folder around one of them.
    assert_eq!(read(3, long).unwrap().files.len(), 2);
    assert_eq!(read(2, long).unwrap_err(), KeptReason::Incomplete);
    assert_eq!(read(3, Duration::ZERO).unwrap_err(), KeptReason::Incomplete);
}

#[test]
fn what_has_grown_or_changed_stays() {
    let (world, folder, finding) = good("grown");
    let inside = folder.join("b.tmp");

    // One more file, although it is empty and looks old.
    let late = world.file(r"junk\late.tmp");
    fs::write(&late, "").unwrap();
    world.settle_down();
    world.refuses(&finding, KeptReason::Changed);
    fs::remove_file(&late).unwrap();

    // One more byte.
    fs::write(&inside, "0123456789a").unwrap();
    world.settle_down();
    world.refuses(&finding, KeptReason::Changed);

    // The same size, but written since the scan.
    fs::write(&inside, "9876543210").unwrap();
    world.settle_down();
    age(&inside, 20);
    world.refuses(&finding, KeptReason::Changed);
}

#[test]
fn a_folder_that_cannot_be_read_holds_everything() {
    let (world, folder, finding) = good("unreadable");
    let closed = folder.join("sub");
    let _denied = Denied::new(&closed);
    assert!(fs::read_dir(&closed).is_err());
    world.refuses_unseen(&finding, KeptReason::Incomplete);
}

/// What the folder says about a file is outdated once the file was written
/// through its other name.
#[test]
fn growth_through_a_second_hard_link_is_noticed() {
    let (world, folder, finding) = good("hard-link");
    let elsewhere = world.scratch.path().join("other-name");
    fs::hard_link(folder.join("b.tmp"), &elsewhere).unwrap();
    fs::write(&elsewhere, "0123456789 and more").unwrap();
    age(&elsewhere, 30);
    age(&folder, 30);
    world.refuses(&finding, KeptReason::Changed);
}

#[test]
fn names_that_explorer_cannot_handle_hold_everything() {
    let world = World::new("dotted");
    world.file(r"junk\a.tmp");
    let folder = world.root.join("junk");
    fs::write(literal(&folder).join("dot."), "x").unwrap();
    world.settle_down();
    world.refuses(&world.finding(&[&folder]), KeptReason::OddPath);
    world.refuses(&world.finding(&[&folder.join("dot.")]), KeptReason::OddPath);
    fs::remove_file(literal(&folder).join("dot.")).unwrap();
}

#[test]
fn vietnamese_names_work_in_both_forms() {
    let world = World::new("names");
    let composed = world.file("B\u{1ea3}n v\u{1ebd} \u{111}\u{1ed3} \u{e1}n.tmp");
    let decomposed = world.file("Ba\u{309}n ve\u{303} \u{111}o\u{302}\u{300} a\u{301}n.tmp");
    let finding = world.finding(&[&composed, &decomposed]);
    assert_ne!(finding.targets[0].identity, finding.targets[1].identity);
    world.accepts(&finding);
    assert_eq!(world.trash.moved(), [composed, decomposed]);
}

#[test]
fn a_bin_that_is_full_off_or_silent_stops() {
    let (world, _, finding) = good("bin");
    for (room, reason) in
        [(Some(19), KeptReason::TrashFull), (Some(0), KeptReason::TrashFull), (None, KeptReason::Unknown)]
    {
        *world.trash.room.lock().unwrap() = room;
        world.refuses(&finding, reason);
    }
    *world.trash.room.lock().unwrap() = Some(20);
    world.accepts(&finding);
}

#[test]
fn an_empty_file_does_not_go_into_a_bin_that_is_off() {
    let world = World::new("empty");
    let file = world.file("empty.tmp");
    fs::write(&file, "").unwrap();
    world.settle_down();
    *world.trash.room.lock().unwrap() = Some(0);
    world.refuses(&world.finding(&[&file]), KeptReason::TrashFull);
}

/// Everything is fine while the target is checked. The hook runs once the
/// journal has been told, while the target is looked at for the last time.
#[test]
fn what_happens_at_the_last_moment_is_noticed() {
    const LAST_LOOK: u32 = 3;

    let (world, folder, finding) = good("last-moment-file");
    let late = folder.join("late.tmp");
    let hook = Box::new(move || fs::write(late, "").unwrap());
    world.host.set().at_question.insert(LAST_LOOK, hook);
    let report = world.run(&[finding]);
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Changed);
    assert!(folder.join("late.tmp").exists());

    let (world, folder, finding) = good("last-moment-owner");
    let host = world.host.clone();
    let hook = Box::new(move || {
        host.set().processes = Some(vec![process(OWNER, None)]);
    });
    world.host.set().at_question.insert(LAST_LOOK, hook);
    let report = world.run(&[finding]);
    let reason = report.outcomes[0].kept[0].reason;
    assert_eq!(reason, KeptReason::OwnerOpen(OWNER));
    assert!(folder.exists());
}

/// A file vanished between the two looks: less than agreed, but not the same.
#[test]
fn even_a_smaller_tree_is_a_change_at_the_last_moment() {
    let (world, folder, finding) = good("last-moment-less");
    let gone = folder.join(r"sub\a.tmp");
    let hook = Box::new(move || fs::remove_file(gone).unwrap());
    world.host.set().at_question.insert(3, hook);
    // The folder's own time changes with it, so let age not be the reason.
    let mut finding = finding;
    finding.guard.min_age_days = 0;
    let report = world.run(&[finding]);
    assert_eq!(report.outcomes[0].kept[0].reason, KeptReason::Changed);
    assert!(folder.exists());
}

#[test]
fn folders_above_cannot_be_swapped_during_the_move() {
    let world = World::new("held");
    let file = world.file(r"outer\inner\a.tmp");
    let finding = world.finding(&[&file]);
    let outer = world.root.join("outer");
    let (from, to) = (outer.clone(), world.root.join("moved"));
    let result = std::sync::Arc::new(std::sync::Mutex::new(None));
    let seen = result.clone();
    let hook = Box::new(move || *seen.lock().unwrap() = Some(fs::rename(from, to).is_err()));
    world.host.set().at_question.insert(3, hook);
    world.accepts(&finding);
    assert_eq!(*result.lock().unwrap(), Some(true));
    // Afterwards the folder is free again.
    fs::rename(&outer, world.root.join("moved")).unwrap();
}

#[test]
fn an_identity_from_another_drive_does_not_match() {
    let (world, _, mut finding) = good("volume");
    let Identity { volume, file } = finding.targets[0].identity;
    finding.targets[0].identity = Identity { volume: volume + 1, file };
    world.refuses(&finding, KeptReason::Replaced);
}

type InUseHook = Box<dyn FnOnce() + Send>;

struct OnFirstInUse {
    inner: Arc<FakeHost>,
    hook: Mutex<Option<InUseHook>>,
}

impl Host for OnFirstInUse {
    fn folders(&self) -> Folders {
        self.inner.folders()
    }
    fn drives(&self) -> Vec<Drive> {
        self.inner.drives()
    }
    fn processes(&self) -> Option<Vec<Process>> {
        self.inner.processes()
    }
    fn installed(&self) -> Option<Vec<InstalledApp>> {
        self.inner.installed()
    }
    fn references(&self) -> Option<Vec<Reference>> {
        self.inner.references()
    }
    fn launches(&self) -> Option<Vec<Launch>> {
        self.inner.launches()
    }
    fn installer_busy(&self) -> Option<bool> {
        self.inner.installer_busy()
    }
    fn identity(&self, path: &Path) -> Option<Identity> {
        self.inner.identity(path)
    }
    fn in_use(&self, file: &Path) -> Option<bool> {
        let hook = self.hook.lock().unwrap().take();
        if let Some(hook) = hook {
            hook();
        }
        self.inner.in_use(file)
    }
    fn detour(&self, path: &Path) -> Option<bool> {
        self.inner.detour(path)
    }
}

fn check_last_moment_with_default_memory(
    name: &str,
    expected: KeptReason,
    change: impl FnOnce(&FakeHost, &Path) + Send + 'static,
) {
    let world = World::new(name);
    let file = world.file("a.tmp");
    let finding = world.finding(&[&file]);
    let target = world.host.clone();
    let changed = file.clone();
    let host = Arc::new(OnFirstInUse {
        inner: world.host.clone(),
        hook: Mutex::new(Some(Box::new(move || change(&target, &changed)))),
    });
    let cleaner = Cleaner::new(host, world.trash.clone(), world.journal());
    let report = cleaner.recycle(&[finding], &AtomicBool::new(false), &mut |_| {});
    assert_eq!(report.items(), 0, "{name}");
    assert_eq!(report.outcomes[0].kept.first().map(|k| k.reason), Some(expected), "{name}");
    assert!(file.exists(), "{name}");
}

#[test]
fn owner_and_installer_at_the_last_moment_stop_with_default_memory() {
    check_last_moment_with_default_memory("mem-owner", KeptReason::OwnerOpen(OWNER), |host, _| {
        host.set().processes = Some(vec![process(OWNER, None)]);
    });
    check_last_moment_with_default_memory("mem-installer", KeptReason::InstallerBusy, |host, _| {
        host.set().installer_busy = Some(true);
    });
}

#[test]
fn reference_at_the_last_moment_stops_with_default_memory() {
    check_last_moment_with_default_memory("mem-reference", KeptReason::Referenced, |host, file| {
        host.set().references = Some(vec![needs(file)]);
    });
}

#[test]
fn a_broken_or_linked_companion_holds_the_target() {
    let world = World::new("companion");
    let copy = world.file("copy.tmp");
    let kept = world.file("kept.tmp");
    let kept_id = tete_platform::host::SystemHost.identity(&kept).unwrap();
    let link = world.root.join("link");
    junction(&link, &world.root);
    world.settle_down();
    let kept_mod = fs::symlink_metadata(&kept).unwrap().modified().unwrap();
    let mut finding = world.finding(&[&copy]);

    let unchanged = |path: PathBuf, identity| {
        Some(Companion::Unchanged { path, identity, bytes: 10, modified: kept_mod })
    };
    finding.targets[0].companion = unchanged(world.root.join("gone.tmp"), kept_id);
    world.refuses(&finding, KeptReason::Missing);

    finding.targets[0].companion = unchanged(copy.clone(), finding.targets[0].identity);
    world.refuses(&finding, KeptReason::Changed);

    finding.targets[0].companion = unchanged(kept.clone(), Identity { volume: 0, file: 0 });
    world.refuses(&finding, KeptReason::Changed);

    finding.targets[0].companion = unchanged(link.join("kept.tmp"), kept_id);
    world.refuses(&finding, KeptReason::Detour);

    world.host.set().identity.insert(kept.clone(), None);
    finding.targets[0].companion = unchanged(kept.clone(), kept_id);
    world.refuses(&finding, KeptReason::Unknown);
    world.host.set().identity.remove(&kept);

    let future = SystemTime::now() - Duration::from_secs(5 * 86_400);
    finding.targets[0].companion = Some(Companion::NewerMain { path: kept.clone(), not_older_than: future });
    world.refuses(&finding, KeptReason::Changed);

    finding.targets[0].companion =
        Some(Companion::NewerMain { path: link.join("kept.tmp"), not_older_than: kept_mod });
    world.refuses(&finding, KeptReason::Detour);

    OpenOptions::new().write(true).open(&kept).unwrap().set_len(0).unwrap();
    finding.targets[0].companion =
        Some(Companion::NewerMain { path: kept.clone(), not_older_than: kept_mod });
    world.refuses(&finding, KeptReason::Changed);

    fs::write(&kept, "0123456789").unwrap();
    age(&kept, 30);
    let kept_mod = fs::symlink_metadata(&kept).unwrap().modified().unwrap();
    finding.targets[0].companion =
        Some(Companion::Unchanged { path: kept, identity: kept_id, bytes: 10, modified: kept_mod });
    world.accepts(&finding);
}

/// Windows gives a folder with many names in it a size, so a size alone does
/// not make it a file.
#[test]
fn a_folder_in_place_of_the_main_file_holds_the_target() {
    const NAMES_THAT_GIVE_A_FOLDER_A_SIZE: usize = 300;
    let world = World::new("companion-folder");
    let copy = world.file("copy.tmp");
    let main = world.root.join("main.rvt");
    fs::create_dir(&main).unwrap();
    for at in 0..NAMES_THAT_GIVE_A_FOLDER_A_SIZE {
        fs::write(main.join(format!("a name that takes some room {at}")), "").unwrap();
    }
    assert!(fs::symlink_metadata(&main).unwrap().len() > 0);
    let not_older_than = SystemTime::UNIX_EPOCH;
    let mut finding = world.finding(&[&copy]);
    finding.targets[0].companion = Some(Companion::NewerMain { path: main.clone(), not_older_than });
    world.refuses(&finding, KeptReason::Changed);

    fs::remove_dir_all(&main).unwrap();
    fs::write(&main, "a drawing").unwrap();
    world.accepts(&finding);
}

#[test]
fn a_kept_copy_has_to_be_the_very_same_file() {
    let world = World::new("companion-same");
    let (copy, kept) = (world.file("copy.tmp"), world.file("kept.tmp"));
    let identity = SystemHost.identity(&kept).unwrap();
    let modified = fs::symlink_metadata(&kept).unwrap().modified().unwrap();
    let mut finding = world.finding(&[&copy]);
    let odd = PathBuf::from(format!(r"{}\.\kept.tmp", world.root.display()));
    let second = Duration::from_secs(1);
    for (path, bytes, modified, reason) in [
        (odd, 10, modified, KeptReason::OddPath),
        (kept.clone(), 11, modified, KeptReason::Changed),
        (kept.clone(), 10, modified - second, KeptReason::Changed),
        (kept.clone(), 10, modified + second, KeptReason::Changed),
    ] {
        finding.targets[0].companion = Some(Companion::Unchanged { path, identity, bytes, modified });
        world.refuses(&finding, reason);
    }
    finding.targets[0].companion = Some(Companion::Unchanged { path: kept, identity, bytes: 10, modified });
    world.accepts(&finding);
}

#[test]
fn a_self_main_or_non_local_companion_holds_the_target() {
    let world = World::new("companion-bounds");
    let copy = world.file(r"local\copy.tmp");
    let kept = world.file(r"remote\kept.tmp");
    let kept_id = tete_platform::host::SystemHost.identity(&kept).unwrap();
    let copy_mod = fs::symlink_metadata(&copy).unwrap().modified().unwrap();
    let kept_mod = fs::symlink_metadata(&kept).unwrap().modified().unwrap();
    let mut finding = world.finding(&[&copy]);

    finding.targets[0].companion =
        Some(Companion::NewerMain { path: copy.clone(), not_older_than: copy_mod });
    world.refuses(&finding, KeptReason::Changed);

    let local_drive = tete_core::Drive {
        name: "local".into(),
        root: world.root.join("local"),
        total: 1,
        free: 1,
        system: true,
    };
    world.host.set().drives = vec![local_drive];
    finding.targets[0].companion =
        Some(Companion::NewerMain { path: kept.clone(), not_older_than: kept_mod });
    world.refuses(&finding, KeptReason::NotLocal);

    finding.targets[0].companion =
        Some(Companion::Unchanged { path: kept, identity: kept_id, bytes: 10, modified: kept_mod });
    world.refuses(&finding, KeptReason::NotLocal);
}

#[test]
fn a_file_moved_into_a_directory_after_scan_is_kept() {
    let world = World::new("s4-moved-in");
    let big = world.file(r"junk\a.tmp");
    let small = world.file(r"junk\b.tmp");
    fs::write(&big, "01234567890123456789").unwrap();
    fs::write(&small, "0123456789").unwrap();
    let pdf = world.scratch.path().join("report.pdf");
    fs::write(&pdf, "012345678901234").unwrap();
    world.settle_down();
    age(&pdf, 40);

    let folder = world.root.join("junk");
    let mut finding = world.finding(&[&folder]);
    finding.guard.min_age_days = 0;

    fs::remove_file(&big).unwrap();
    let moved_pdf = folder.join("report.pdf");
    fs::rename(&pdf, &moved_pdf).unwrap();
    age(&folder, 30);
    world.refuses(&finding, KeptReason::Changed);
}

#[test]
fn a_same_count_and_size_swap_between_check_and_clear_is_noticed() {
    let world = World::new("s4-inplace-swap");
    let a = world.file(r"junk\a.tmp");
    let b = world.file(r"junk\b.tmp");
    let folder = world.root.join("junk");
    let mut finding = world.finding(&[&folder]);
    finding.guard.min_age_days = 0;
    let hook = Box::new(move || {
        fs::write(&a, "012345678901").unwrap();
        fs::write(&b, "01234567").unwrap();
        age(&a, 40);
        age(&b, 40);
    });
    world.host.set().at_question.insert(3, hook);
    let report = world.run(&[finding]);
    assert_eq!(report.items(), 0);
    assert_eq!(report.outcomes[0].kept.first().map(|k| k.reason), Some(KeptReason::Changed));
    assert!(folder.exists());
}
