// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite_migration::Migrations;

use super::*;

#[test]
fn pinned_items_are_exempt_from_every_limit() {
    let (mut s, time) = storage_with_clock();
    s.set_max_items(2).unwrap();
    let big = s.add_item(&"b".repeat(2000), None).unwrap();
    let old = s.add_item("old", None).unwrap();
    s.pin_item(big).unwrap();
    s.pin_item(old).unwrap();
    for t in ["1", "2", "3"] {
        s.add_item(t, None).unwrap();
    }
    assert_eq!(previews(&s.get_history(0).unwrap())[..3], ["3", "2", "old"]);

    time.store(T0 + 2 * SECONDS_PER_DAY, Ordering::SeqCst);
    s.add_item("new", None).unwrap();
    s.set_max_age_days(1).unwrap();
    s.set_max_item_bytes(1024).unwrap();

    let history = s.get_history(0).unwrap();
    assert_eq!(previews(&history)[..2], ["new", "old"]);
    assert_eq!(history.len(), 3);
    assert_eq!(s.pinned_ids().unwrap(), [old, big]);
}

#[test]
fn clear_keeps_pinned_items_but_delete_removes_them() {
    let mut s = storage();
    let a = s.add_item("a", None).unwrap();
    s.add_item("b", None).unwrap();
    s.pin_item(a).unwrap();

    assert_eq!(s.clear_history().unwrap(), 1);
    assert_eq!(previews(&s.get_history(0).unwrap()), ["a"]);

    s.delete_item(a).unwrap();
    assert_eq!(s.get_history(0).unwrap(), Vec::new());
    assert_eq!(s.pinned_ids().unwrap(), Vec::<u64>::new());
}

#[test]
fn copying_a_pinned_item_again_keeps_it_pinned() {
    let mut s = storage();
    let a = s.add_item("a", None).unwrap();
    s.pin_item(a).unwrap();
    s.add_item("b", None).unwrap();
    assert_eq!(s.add_item("a", None).unwrap(), a);
    assert_eq!(previews(&s.get_history(0).unwrap()), ["a", "b"]);
    assert_eq!(s.pinned_ids().unwrap(), [a]);
}

#[test]
fn pin_and_unpin_report_whether_anything_changed() {
    let mut s = storage();
    let a = s.add_item("a", None).unwrap();
    assert!(s.pin_item(a).unwrap());
    assert!(!s.pin_item(a).unwrap());
    assert!(s.unpin_item(a).unwrap());
    assert!(!s.unpin_item(a).unwrap());
    assert!(matches!(s.pin_item(a + 1), Err(Error::NotFound)));
    assert!(matches!(s.unpin_item(0), Err(Error::NotFound)));
}

#[test]
fn unpinning_applies_the_limits_right_away() {
    let mut s = storage();
    s.set_max_items(2).unwrap();
    let a = s.add_item("a", None).unwrap();
    s.pin_item(a).unwrap();
    s.add_item("b", None).unwrap();
    s.add_item("c", None).unwrap();
    s.unpin_item(a).unwrap();
    assert_eq!(previews(&s.get_history(0).unwrap()), ["c", "b"]);
}

#[test]
fn upgrading_keeps_existing_items_unpinned() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("winclip");
    fs::create_dir(&dir).unwrap();
    let mut conn = Connection::open(dir.join(DB_FILE_NAME)).unwrap();
    Migrations::from_slice(&MIGRATION_LIST[..1])
        .to_latest(&mut conn)
        .unwrap();
    conn.execute(
        "INSERT INTO items (seq, text, text_hash, copied_at) VALUES (1, 'kept', x'00', ?1)",
        [T0],
    )
    .unwrap();
    drop(conn);

    let s = Storage::open(&dir).unwrap();
    assert_eq!(previews(&s.get_history(0).unwrap()), ["kept"]);
    assert_eq!(s.pinned_ids().unwrap(), Vec::<u64>::new());
}
