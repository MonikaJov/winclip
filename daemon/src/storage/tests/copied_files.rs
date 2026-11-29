// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn uris(list: &[&str]) -> Vec<String> {
    list.iter().map(|&u| u.to_owned()).collect()
}

#[test]
fn files_are_stored_with_their_uris_and_readable_paths() {
    let mut s = storage();
    let files = uris(&["file:///home/u/a%20b.txt", "file:///tmp/%D0%B6.pdf"]);
    let id = s.add_files(&files).unwrap();
    s.add_item("text", None).unwrap();

    let items = s.list_items(0).unwrap();
    assert_eq!(items[1].summary.id, id);
    assert_eq!(items[1].kind, ItemKind::Files);
    assert_eq!(items[1].uris, files);
    assert_eq!(items[1].summary.preview, "/home/u/a b.txt\n/tmp/ж.pdf");
    assert_eq!((items[0].kind, items[0].uris.len()), (ItemKind::Text, 0));
    assert_eq!(s.get_item(id).unwrap().text, "/home/u/a b.txt\n/tmp/ж.pdf");
}

#[test]
fn copying_the_same_files_again_moves_them_to_the_top() {
    let mut s = storage();
    let files = uris(&["file:///tmp/a"]);
    let id = s.add_files(&files).unwrap();
    let path_as_text = s.add_item("/tmp/a", None).unwrap();
    assert_ne!(path_as_text, id);

    assert_eq!(s.add_files(&files).unwrap(), id);
    assert_eq!(s.list_items(0).unwrap().len(), 2);
    assert_eq!(s.list_items(0).unwrap()[0].summary.id, id);
}

#[test]
fn only_local_file_uris_are_accepted() {
    let mut s = storage();
    for bad in [
        vec![],
        uris(&["http://example.com/a"]),
        uris(&["/tmp/a"]),
        uris(&["file:///tmp/a\nfile:///tmp/b"]),
        uris(&["file:///tmp/%zz"]),
        uris(&["file:///tmp/%4"]),
        uris(&["file:///tmp/ok", "sftp://host/a"]),
    ] {
        assert!(matches!(s.add_files(&bad), Err(Error::InvalidArgument(_))));
    }
    assert_eq!(s.list_items(0).unwrap(), Vec::new());
}

#[test]
fn file_lists_count_toward_the_size_limit() {
    let mut s = storage();
    s.set_max_item_bytes(1024).unwrap();
    let long = format!("file:///tmp/{}", "a".repeat(600));
    assert!(matches!(
        s.add_files(&uris(&[&long])),
        Err(Error::TooLarge { .. })
    ));
}
