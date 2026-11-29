// SPDX-License-Identifier: GPL-3.0-or-later

use zbus::zvariant::OwnedValue;

use super::*;

fn field<T: TryFrom<OwnedValue>>(
    fields: &std::collections::HashMap<String, OwnedValue>,
    key: &str,
) -> T {
    T::try_from(fields[key].try_clone().unwrap())
        .unwrap_or_else(|_| panic!("{key} has the wrong type"))
}

#[tokio::test]
async fn files_and_details_over_dbus() {
    let (_server, daemon) = connect().await;
    let mut signals = daemon.receive_history_changed().await.unwrap();
    let files = daemon.add_files(&["file:///tmp/a%20b"]).await.unwrap();
    next_signal(&mut signals).await;
    let text = daemon.add_item("text", "<b>text</b>").await.unwrap();
    daemon.pin_item(text).await.unwrap();

    let items = daemon.list_items(0).await.unwrap();
    assert_eq!((items[0].0, items[1].0), (text, files));
    let (_, text_fields) = &items[0];
    assert_eq!(field::<String>(text_fields, "kind"), "text");
    assert!(field::<bool>(text_fields, "pinned"));
    assert!(field::<bool>(text_fields, "has_html"));

    let (_, file_fields) = &items[1];
    assert_eq!(field::<String>(file_fields, "kind"), "files");
    assert_eq!(field::<String>(file_fields, "preview"), "/tmp/a b");
    assert_eq!(
        field::<Vec<String>>(file_fields, "uris"),
        ["file:///tmp/a%20b"]
    );
    assert!(!field::<bool>(file_fields, "pinned"));

    let bad = daemon.add_files(&["http://example.com"]).await.unwrap_err();
    assert_eq!(
        error_name(&bad),
        "org.winclip.Daemon1.Error.InvalidArgument"
    );
}
