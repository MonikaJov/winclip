// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite_migration::Migrations;

use super::*;

#[test]
fn migrations_are_valid() {
    MIGRATIONS.validate().unwrap();
}

#[test]
fn newer_schema_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("winclip");
    Storage::open(&dir).unwrap();
    Connection::open(dir.join(DB_FILE_NAME))
        .unwrap()
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(matches!(
        Storage::open(&dir),
        Err(Error::UnsupportedSchema(v)) if v == SCHEMA_VERSION + 1
    ));
}

#[test]
fn upgrading_from_0_1_keeps_items_as_unpinned_text() {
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
    let items = s.list_items(0).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].summary.preview, "kept");
    assert_eq!((items[0].pinned, items[0].kind), (false, ItemKind::Text));
}
