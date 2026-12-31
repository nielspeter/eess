//! What a read was given of a path that had changed just before is asked for again, and a stamp alone never holds it (plan 1102;
//! ADR-010 part 5). The read's beginning and the clock of a check are given here, so nothing waits and no count rests on how
//! fast the machine is.
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{
    Answer, Asked, Door, Fingerprint, How, Kept, Listing, Question, Reading, Recorder, Seen, lock,
};
use crate::stamp::{Kind, Stamp};

/// A read that began at `began`. At [`UNIX_EPOCH`] every path there is changed after it, so each is young.
fn since(began: SystemTime) -> Reading {
    let kept = Mutex::new(Kept::since(began));
    Reading {
        recorder: Arc::new(Recorder { kept }),
    }
}

/// How many answers a check of `read` asked for again; `None` where the read does not hold.
fn checked(read: &Reading, at: SystemTime) -> Option<usize> {
    lock(&read.recorder.kept).check(|| at)
}

fn holds(read: &Reading) -> bool {
    checked(read, UNIX_EPOCH).is_some()
}

fn began(read: &Reading) -> SystemTime {
    lock(&read.recorder.kept).began
}

/// A folder of its own for the test `name`, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-kernel-young-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn modified(path: &Path) -> SystemTime {
    std::fs::symlink_metadata(path).unwrap().modified().unwrap()
}

fn set_back(path: &Path, modified: SystemTime) {
    let open = std::fs::File::open(path).unwrap();
    open.set_modified(modified).unwrap();
}

/// Gives the record of `path` the time of change that the disk has now, which a coarse clock would have left as it was, and
/// asserts that this is all that tells the two stamps apart. A link is made anew, so its inode and its other time are given too.
fn as_a_coarse_clock_would(read: &Reading, path: &Path, how: How) {
    let mut kept = lock(&read.recorder.kept);
    let mut asked = kept.asked.iter_mut();
    let (asked, known) = asked
        .find(|(asked, _)| asked.path == path && asked.how == how)
        .unwrap();
    let is = asked.stamp().unwrap();
    let was = known.stamp.as_mut().unwrap();
    was.changed = is.changed;
    if is.kind == Kind::Link {
        (was.inode, was.modified) = (is.inode, is.modified);
    }
    assert_eq!(*was, is, "{} is told by its stamp", path.display());
}

/// Each question a read asks of a path but what it is.
type Ask = fn(Door, &Path);

/// The false green that bug 0831 feared, through the real door: something else in the place of what was read, and a stamp that
/// says nothing of it. The read does not hold, for each question; with the first thing there again, it does.
#[test]
fn another_answer_behind_the_same_stamp_ends_the_read_and_the_first_one_holds_it() {
    let dir = folder("answers");
    let texts = |text: &'static str| move |path: &Path| std::fs::write(path, text).unwrap();
    let link = |to: &'static str| {
        move |path: &Path| {
            let _ = std::fs::remove_file(path);
            std::os::unix::fs::symlink(to, path).unwrap();
        }
    };
    // A folder that holds one entry of that name, a file or a folder.
    let entry = |name: &'static str, is_file: bool| {
        move |path: &Path| {
            let _ = std::fs::create_dir(path);
            for held in std::fs::read_dir(path).unwrap().flatten() {
                let held = held.path();
                if held.is_dir() {
                    std::fs::remove_dir(held).unwrap();
                } else {
                    std::fs::remove_file(held).unwrap();
                }
            }
            if is_file {
                std::fs::write(path.join(name), "").unwrap();
            } else {
                std::fs::create_dir(path.join(name)).unwrap();
            }
        }
    };
    type Put = Box<dyn Fn(&Path)>;
    let cases: [(&str, How, Ask, Put, Put, bool); 8] = [
        (
            "text",
            How::Follow,
            |door, at| drop(door.read(at)),
            Box::new(texts("a = 1\n")),
            Box::new(texts("a = 2\n")),
            true,
        ),
        (
            "string",
            How::Follow,
            |door, at| drop(door.read_to_string(at)),
            Box::new(texts("a = 1\n")),
            Box::new(texts("a = 2\n")),
            true,
        ),
        (
            "begins",
            How::Follow,
            |door, at| drop(door.begins(at, 3)),
            Box::new(texts("#!a\nb")),
            Box::new(texts("#!b\nb")),
            true,
        ),
        // What stands behind what was read is no part of the answer.
        (
            "behind",
            How::Follow,
            |door, at| drop(door.begins(at, 3)),
            Box::new(texts("#!a\nb")),
            Box::new(texts("#!a\nc")),
            false,
        ),
        (
            "list",
            How::Listed,
            |door, at| drop(door.list(at)),
            Box::new(entry("a", true)),
            Box::new(entry("b", true)),
            true,
        ),
        (
            "kinds",
            How::Listed,
            |door, at| drop(door.list(at)),
            Box::new(entry("a", true)),
            Box::new(entry("a", false)),
            true,
        ),
        (
            "paths",
            How::Listed,
            |door, at| drop(door.read_dir(at)),
            Box::new(entry("a", true)),
            Box::new(entry("b", true)),
            true,
        ),
        (
            "link",
            How::Unfollowed,
            |door, at| drop(door.read_link(at)),
            Box::new(link("a")),
            Box::new(link("b")),
            true,
        ),
    ];
    for (name, how, ask, first, other, told) in cases {
        let path = dir.join(name);
        first(&path);
        let was = modified(&path);
        let read = since(UNIX_EPOCH);
        ask(read.door(), &path);
        assert_eq!(checked(&read, UNIX_EPOCH), Some(1), "{name}: as it was");
        let put = |thing: &Put| {
            thing(&path);
            if how != How::Unfollowed {
                set_back(&path, was);
            }
            as_a_coarse_clock_would(&read, &path, how);
        };
        put(&other);
        assert_eq!(holds(&read), !told, "{name}: another in its place");
        assert_eq!(
            read.fingerprint().holds(),
            !told,
            "{name}: what is kept of the read"
        );
        put(&first);
        assert!(holds(&read), "{name}: the first again");
        assert!(
            read.fingerprint().holds(),
            "{name}: what is kept of the read, the first again"
        );
    }
    // The real path of a file that two folders hold as one: only the link on the way to it is another.
    for held in ["one", "two"] {
        std::fs::create_dir(dir.join(held)).unwrap();
    }
    std::fs::write(dir.join("one/f"), "").unwrap();
    std::fs::hard_link(dir.join("one/f"), dir.join("two/f")).unwrap();
    link("one")(&dir.join("way"));
    let read = since(UNIX_EPOCH);
    assert_eq!(
        read.door().canonicalize(&dir.join("way/f")).unwrap(),
        dir.join("one/f")
    );
    assert_eq!(checked(&read, UNIX_EPOCH), Some(1));
    link("two")(&dir.join("way"));
    assert!(!holds(&read), "another real path");
    link("one")(&dir.join("way"));
    assert!(holds(&read), "the first real path");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An error is an answer too.
#[test]
fn a_path_that_could_not_be_read_holds_while_it_cannot() {
    let dir = folder("errors");
    let file = dir.join("a.py");
    std::fs::write(&file, "").unwrap();
    let read = since(UNIX_EPOCH);
    assert!(read.door().read_link(&file).is_err(), "it is no link");
    assert_eq!(checked(&read, UNIX_EPOCH), Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A path is asked again until it is two seconds old, counted from the clock before a check that found each path as it was, and
/// no more after that. One that was settled when the read began is never asked again.
#[test]
fn the_comparing_ends_two_seconds_after_the_change() {
    let dir = folder("ends");
    for name in ["a.py", "b.py"] {
        std::fs::write(dir.join(name), "a = 1\n").unwrap();
    }
    let changed = Stamp::read(&dir.join("b.py")).unwrap().latest().unwrap();
    let after = |ms| changed + Duration::from_millis(ms);
    // It is 1.5 s old when the read begins, and older when it is asked: the beginning judges both what is recorded and what is
    // compared.
    let read = since(after(1500));
    for name in ["a.py", "b.py"] {
        assert!(read.door().read(&dir.join(name)).is_ok());
    }
    assert_eq!(checked(&read, after(1900)), Some(2), "in the window");
    assert_eq!(began(&read), after(1900), "every path was as it was");
    assert_eq!(
        checked(&read, after(2100)),
        Some(2),
        "counted from the check before"
    );
    assert_eq!(
        checked(&read, after(2200)),
        Some(0),
        "two seconds old by the last check"
    );
    assert_eq!(checked(&read, after(9000)), Some(0));
    let read = since(after(2000));
    assert!(read.door().read(&dir.join("a.py")).is_ok());
    assert_eq!(
        checked(&read, after(2000)),
        Some(0),
        "settled when the read began"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A path that nobody recorded an answer of is no evidence while it is young: one that a host stamped itself, and one whose
/// answer never came. Nor does the beginning move by such a check, nor by one in which a path is another.
#[test]
fn no_record_is_no_evidence_and_moves_no_beginning() {
    let dir = folder("records");
    let (file, other) = (dir.join("a.py"), dir.join("b.py"));
    std::fs::write(&file, "a = 1\n").unwrap();
    std::fs::write(&other, "b = 1\n").unwrap();
    let changed = Stamp::read(&other).unwrap().latest().unwrap();
    let (young, late) = (
        changed + Duration::from_secs(1),
        changed + Duration::from_secs(9),
    );

    let stamp = Stamp::read(&file);
    let host = Fingerprint::seen(young, false, [(file.clone(), Seen::Follow, stamp)]);
    assert_eq!(lock(&host.kept).check(|| late), None, "a host's own stamp");
    assert_eq!(lock(&host.kept).began, young);

    let read = since(young);
    assert!(
        read.recorder
            .note(&file, How::Follow, Question::Bytes)
            .is_some()
    );
    assert_eq!(checked(&read, late), None, "asked, and no answer recorded");
    assert_eq!(began(&read), young);

    let read = since(young);
    assert!(read.door().read(&file).is_ok() && read.door().read(&other).is_ok());
    std::fs::write(&other, "b = 1 + 1\n").unwrap();
    assert_eq!(checked(&read, late), None, "one path is another");
    assert_eq!(began(&read), young);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One clock judges what is recorded and what is compared: the read's beginning. By it a path is young here that by the clock of
/// the moment it is asked is long settled, and its answer is recorded, so the read holds.
#[test]
fn what_is_recorded_is_judged_by_the_reads_beginning() {
    let read = since(UNIX_EPOCH);
    assert!(
        read.door()
            .begins(&std::env::current_exe().unwrap(), 16)
            .is_ok()
    );
    assert_eq!(checked(&read, UNIX_EPOCH), Some(1));
}

/// Two answers that differ in any part give two digests: a path's end and the next one's beginning, whether a folder can be
/// searched, what kind of error, and an error from an answer with nothing in it.
#[test]
fn every_part_of_an_answer_is_in_its_digest() {
    let paths = |all: &[&str]| Answer::of(&Ok(all.iter().map(PathBuf::from).collect::<Vec<_>>()));
    assert_eq!(paths(&["ab", "c"]), paths(&["ab", "c"]));
    assert_ne!(paths(&["ab", "c"]), paths(&["a", "bc"]));
    let folder = |searchable| Answer::of(&Ok(Listing::of(Vec::new(), searchable)));
    assert_ne!(folder(true), folder(false));
    let error = |kind: ErrorKind| Answer::of(&Err::<Vec<u8>, _>(kind.into()));
    assert_ne!(
        error(ErrorKind::NotFound),
        error(ErrorKind::PermissionDenied)
    );
    assert_ne!(
        error(ErrorKind::NotFound),
        Answer::of(&Ok(b"NotFound".to_vec()))
    );
}

/// The clock is read before the comparing: what changes after that is young by it. So a change made while the clock is read is
/// one that the comparing sees.
#[test]
fn a_change_after_the_clock_was_read_is_compared() {
    let dir = folder("clock");
    let file = dir.join("a.py");
    std::fs::write(&file, "a = 1\n").unwrap();
    let read = since(UNIX_EPOCH);
    assert!(read.door().read(&file).is_ok());
    let clock = || {
        std::fs::write(&file, "a = 1 + 1\n").unwrap();
        SystemTime::now()
    };
    assert_eq!(lock(&read.recorder.kept).check(clock), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A read that met a change while it was made never holds, with every byte as it was at first: one question with two answers, a
/// path in two kinds, and two stamps of one path.
#[test]
fn a_read_that_met_a_change_never_holds() {
    let dir = folder("torn");
    let file = dir.join("a.py");
    std::fs::write(&file, "a = 1\n").unwrap();
    let was = modified(&file);
    // Read, then `other` in its place and read again, and `last` in it when the read is checked.
    let twice = |other: &str, last: &str| {
        std::fs::write(&file, "a = 1\n").unwrap();
        set_back(&file, was);
        let read = since(UNIX_EPOCH);
        assert!(read.door().read(&file).is_ok());
        std::fs::write(&file, other).unwrap();
        assert!(read.door().read(&file).is_ok());
        std::fs::write(&file, last).unwrap();
        set_back(&file, was);
        as_a_coarse_clock_would(&read, &file, How::Follow);
        holds(&read)
    };
    assert!(
        twice("a = 1\n", "a = 1\n"),
        "asked twice, and answered alike"
    );
    assert!(
        !twice("a = 2\n", "a = 1\n"),
        "answered in two ways, and the first is there"
    );
    assert!(
        !twice("a = 2\n", "a = 2\n"),
        "answered in two ways, and the second is there"
    );

    let place = dir.join("place");
    let read = since(UNIX_EPOCH);
    assert!(!read.door().exists(&place));
    std::fs::write(&place, "").unwrap();
    assert!(read.door().is_file(&place));
    std::fs::remove_file(&place).unwrap();
    assert!(!holds(&read), "absent, there, and absent again");

    let read = since(UNIX_EPOCH);
    assert!(read.door().is_file(&file));
    lock(&read.recorder.kept).torn = true;
    assert!(!holds(&read) && !read.fingerprint().holds(), "torn");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a path is, is in its stamp: a young one that was asked nothing else holds, with nothing asked again, and not once a
/// folder stands in its place. Asked of the path itself and of what it names alike.
#[test]
fn a_young_path_asked_only_what_it_is_holds_by_its_stamp() {
    let dir = folder("kinds");
    let file = dir.join("a.py");
    std::fs::write(&file, "a = 1\n").unwrap();
    let read = since(UNIX_EPOCH);
    assert_eq!(read.door().kind(&file).unwrap(), Kind::File);
    assert_eq!(read.door().own_kind(&file).unwrap(), Kind::File);
    assert!(read.door().is_file(&file) && !read.door().is_dir(&file) && read.door().exists(&file));
    assert_eq!(checked(&read, UNIX_EPOCH), Some(0), "held by the stamp");
    let known = |how| {
        let asked = Asked {
            path: file.clone(),
            how,
        };
        let kept = lock(&read.recorder.kept);
        kept.asked[&asked]
            .asked
            .iter()
            .map(|(question, _)| *question)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (known(How::Follow), known(How::Unfollowed)),
        (vec![Question::Kind], vec![Question::Kind])
    );
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert!(!holds(&read), "a folder in its place");
    std::fs::remove_dir_all(&dir).unwrap();
}
