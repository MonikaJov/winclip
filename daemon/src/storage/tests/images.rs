// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn encode_png(width: u32, height: u32) -> Vec<u8> {
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    let pixels = vec![200u8; usize::try_from(width * height * 3).unwrap()];
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    data
}

// A real 4×2 picture, padded after its end marker so each size is a different image.
fn png(size: usize) -> Vec<u8> {
    let mut data = encode_png(4, 2);
    data.resize(size, 0);
    data
}

fn add_with_thumbnail(s: &mut Storage, png: &[u8]) -> u64 {
    let added = s.add_image(png).unwrap();
    assert!(s.finish_image(png, make_thumbnail(png)).unwrap());
    added.id
}

fn image_files(tmp: &tempfile::TempDir) -> usize {
    fs::read_dir(tmp.path().join("images")).map_or(0, Iterator::count)
}

#[test]
fn images_are_saved_as_private_files() {
    let (mut s, tmp) = storage_with_images();
    let data = png(100);
    let id = add_with_thumbnail(&mut s, &data);

    let items = s.list_items(0).unwrap();
    assert_eq!((items[0].summary.id, items[0].kind), (id, ItemKind::Image));
    let path = items[0].image.clone().unwrap();
    assert_eq!(fs::read(&path).unwrap(), data);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&tmp.path().join("images")), 0o700);

    let again = s.add_image(&data).unwrap();
    assert_eq!((again.id, again.needs_thumbnail), (id, false));
    assert_eq!(s.list_items(0).unwrap().len(), 1);
    assert_eq!(image_files(&tmp), 2, "the image and its thumbnail");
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
    let deleted = add_with_thumbnail(&mut s, &png(100));
    s.delete_item(deleted).unwrap();
    assert_eq!(image_files(&tmp), 0);

    let pinned = add_with_thumbnail(&mut s, &png(200));
    s.pin_item(pinned).unwrap();
    add_with_thumbnail(&mut s, &png(300));
    s.clear_history().unwrap();
    assert_eq!(image_files(&tmp), 2);

    s.set_max_items(1).unwrap();
    add_with_thumbnail(&mut s, &png(400));
    s.add_item("text", None).unwrap();
    assert_eq!(
        image_files(&tmp),
        2,
        "only the pinned image and its thumbnail stay"
    );

    add_with_thumbnail(&mut s, &png(2 * 1024 * 1024));
    s.set_max_image_bytes(1024 * 1024).unwrap();
    assert_eq!(image_files(&tmp), 2);
}

#[test]
fn leftover_image_files_are_removed_on_open() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("winclip");
    let mut s = Storage::open(&dir).unwrap();
    add_with_thumbnail(&mut s, &png(100));
    drop(s);
    fs::write(dir.join(format!("images/{}.png", "b".repeat(64))), b"x").unwrap();
    fs::write(dir.join(format!("images/{}.png.tmp", "c".repeat(64))), b"x").unwrap();

    let foreign = dir.join("images/notes.txt");
    fs::write(&foreign, b"not WinClip's").unwrap();
    fs::create_dir(dir.join("images/folder")).unwrap();

    Storage::open(&dir).unwrap();
    assert_eq!(fs::read_dir(dir.join("images")).unwrap().count(), 4);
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

#[test]
fn thumbnails_fit_the_picture_into_a_square() {
    let (mut s, _tmp) = storage_with_images();
    add_with_thumbnail(&mut s, &encode_png(400, 100));
    let thumbnail = s.list_items(0).unwrap()[0].thumbnail.clone().unwrap();

    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(thumbnail).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgba).unwrap();
    assert_eq!((info.width, info.height), (128, 128));
    let alpha = |x: usize, y: usize| rgba[(y * 128 + x) * 4 + 3];
    assert_eq!(alpha(64, 0), 0, "empty space above a wide picture");
    assert_eq!(alpha(64, 64), 255, "the picture in the middle");
    assert_eq!(rgba[(64 * 128 + 64) * 4], 200);
}

#[test]
fn a_png_that_cant_be_decoded_is_removed_again() {
    let (mut s, tmp) = storage_with_images();
    let mut broken = encode_png(4, 2);
    broken.truncate(30);
    s.add_image(&broken).unwrap();
    assert!(s.finish_image(&broken, make_thumbnail(&broken)).unwrap());
    assert_eq!(s.list_items(0).unwrap(), Vec::new());
    assert_eq!(image_files(&tmp), 0);
}

#[test]
fn images_saved_without_a_thumbnail_are_found_again() {
    let (mut s, _tmp) = storage_with_images();
    let data = png(100);
    s.add_image(&data).unwrap();
    let pending = s.images_without_thumbnails().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(fs::read(&pending[0]).unwrap(), data);
    assert!(s.list_items(0).unwrap()[0].thumbnail.is_none());

    s.finish_image(&data, make_thumbnail(&data)).unwrap();
    assert_eq!(
        s.images_without_thumbnails().unwrap(),
        Vec::<std::path::PathBuf>::new()
    );
}

#[test]
fn a_picture_too_big_to_shrink_keeps_its_placeholder() {
    let (mut s, _tmp) = storage_with_images();
    let data = png(100);
    let added = s.add_image(&data).unwrap();
    let too_big = Err(Error::TooLarge { size: 1, max: 0 });
    assert!(!s.finish_image(&data, too_big).unwrap());
    assert_eq!(s.list_items(0).unwrap().len(), 1);
    assert!(!thumbnail_exists(&added.path));

    s.finish_image(&data, make_thumbnail(&data)).unwrap();
    assert!(thumbnail_exists(&added.path));
}

#[test]
fn thumbnails_are_found_next_to_their_image() {
    let tmp = tempfile::tempdir().unwrap();
    let image = tmp.path().join(format!("{}.png", "a".repeat(64)));
    assert!(!thumbnail_exists(&image));
    fs::write(
        tmp.path().join(format!("{}.thumb.png", "a".repeat(64))),
        b"x",
    )
    .unwrap();
    assert!(thumbnail_exists(&image));
    assert!(!thumbnail_exists(&tmp.path().join("notes.txt")));
}
