// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn png(size: usize) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.resize(size, 7);
    data
}

fn image_files(tmp: &tempfile::TempDir) -> usize {
    fs::read_dir(tmp.path().join("images")).map_or(0, Iterator::count)
}

#[test]
fn images_are_saved_as_private_files() {
    let (mut s, tmp) = storage_with_images();
    let data = png(100);
    let id = s.add_image(&data).unwrap();

    let items = s.list_items(0).unwrap();
    assert_eq!((items[0].summary.id, items[0].kind), (id, ItemKind::Image));
    let path = items[0].image.clone().unwrap();
    assert_eq!(fs::read(&path).unwrap(), data);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&tmp.path().join("images")), 0o700);

    assert_eq!(s.add_image(&data).unwrap(), id);
    assert_eq!(s.list_items(0).unwrap().len(), 1);
    assert_eq!(image_files(&tmp), 1);
}

#[test]
fn only_pngs_within_the_image_limit_are_accepted() {
    let (mut s, tmp) = storage_with_images();
    assert_eq!(s.max_image_bytes().unwrap(), 10 * 1024 * 1024);
    assert!(matches!(
        s.add_image(b"GIF89a not a png"),
        Err(Error::InvalidArgument(_))
    ));
    s.set_max_image_bytes(1024 * 1024).unwrap();
    assert!(matches!(
        s.add_image(&png(1024 * 1024 + 1)),
        Err(Error::TooLarge { .. })
    ));
    assert!(matches!(
        s.set_max_image_bytes(1024 * 1024 - 1),
        Err(Error::InvalidArgument(_))
    ));
    assert_eq!(image_files(&tmp), 0);
}

#[test]
fn image_files_are_removed_with_their_items() {
    let (mut s, tmp) = storage_with_images();
    let deleted = s.add_image(&png(100)).unwrap();
    s.delete_item(deleted).unwrap();
    assert_eq!(image_files(&tmp), 0);

    let pinned = s.add_image(&png(200)).unwrap();
    s.pin_item(pinned).unwrap();
    s.add_image(&png(300)).unwrap();
    s.clear_history().unwrap();
    assert_eq!(image_files(&tmp), 1);

    s.set_max_items(1).unwrap();
    s.add_image(&png(400)).unwrap();
    s.add_item("text", None).unwrap();
    assert_eq!(
        image_files(&tmp),
        1,
        "the trimmed image's file is gone, the pinned one stays"
    );

    s.add_image(&png(2 * 1024 * 1024)).unwrap();
    s.set_max_image_bytes(1024 * 1024).unwrap();
    assert_eq!(image_files(&tmp), 1);
}

#[test]
fn leftover_image_files_are_removed_on_open() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("winclip");
    let mut s = Storage::open(&dir).unwrap();
    s.add_image(&png(100)).unwrap();
    drop(s);
    fs::write(dir.join(format!("images/{}.png", "b".repeat(64))), b"x").unwrap();
    fs::write(dir.join(format!("images/{}.png.tmp", "c".repeat(64))), b"x").unwrap();

    let foreign = dir.join("images/notes.txt");
    fs::write(&foreign, b"not WinClip's").unwrap();
    fs::create_dir(dir.join("images/folder")).unwrap();

    Storage::open(&dir).unwrap();
    assert_eq!(fs::read_dir(dir.join("images")).unwrap().count(), 3);
    assert!(foreign.exists());
}

#[test]
fn a_linked_images_folder_is_never_used() {
    let tmp = tempfile::tempdir().unwrap();
    let elsewhere = tmp.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let outside = elsewhere.join(format!("{}.png", "a".repeat(64)));
    fs::write(&outside, b"x").unwrap();
    let dir = tmp.path().join("winclip");
    fs::create_dir(&dir).unwrap();
    std::os::unix::fs::symlink(&elsewhere, dir.join("images")).unwrap();

    let mut s = Storage::open(&dir).unwrap();
    assert!(outside.exists());
    assert!(matches!(s.add_image(&png(100)), Err(Error::Io(_))));
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 1);
}

#[test]
fn an_existing_images_folder_is_made_private() {
    let (mut s, tmp) = storage_with_images();
    let images = tmp.path().join("images");
    fs::create_dir(&images).unwrap();
    fs::set_permissions(&images, Permissions::from_mode(0o755)).unwrap();
    s.add_image(&png(100)).unwrap();
    assert_eq!(mode(&images), 0o700);
}
