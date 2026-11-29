// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use zbus::zvariant::OwnedValue;

use super::*;

#[tokio::test]
async fn images_over_dbus() {
    let tmp = tempfile::tempdir().unwrap();
    let (_server, daemon) = connect_to(Storage::open(tmp.path()).unwrap()).await;
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 2);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255; 16]).unwrap();
    writer.finish().unwrap();
    let mut signals = daemon.receive_history_changed().await.unwrap();
    let id = daemon.add_image(&png).await.unwrap();
    next_signal(&mut signals).await;
    next_signal(&mut signals).await;
    daemon.add_item("text", "").await.unwrap();

    let items = daemon.list_items(0).await.unwrap();
    let fields: &HashMap<String, OwnedValue> = &items[1].1;
    assert_eq!(items[1].0, id);
    assert_eq!(
        String::try_from(fields["kind"].try_clone().unwrap()).unwrap(),
        "image"
    );
    let path = String::try_from(fields["image_path"].try_clone().unwrap()).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), png);
    let thumbnail = String::try_from(fields["thumbnail_path"].try_clone().unwrap()).unwrap();
    assert!(std::path::Path::new(&thumbnail).exists());
    assert_eq!(
        String::try_from(items[0].1["image_path"].try_clone().unwrap()).unwrap(),
        ""
    );

    assert_eq!(daemon.max_image_bytes().await.unwrap(), 10 * 1024 * 1024);
    daemon.set_max_image_bytes(1024 * 1024).await.unwrap();
    let not_png = daemon.add_image(b"not a png").await.unwrap_err();
    assert_eq!(
        error_name(&not_png),
        "org.winclip.Daemon1.Error.InvalidArgument"
    );
}
