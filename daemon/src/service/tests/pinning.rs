// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[tokio::test]
async fn pinning_over_dbus() {
    let (_server, daemon) = connect().await;
    let a = daemon.add_item("a", "").await.unwrap();
    daemon.add_item("b", "").await.unwrap();

    daemon.pin_item(a).await.unwrap();
    daemon.pin_item(a).await.unwrap();
    assert_eq!(daemon.get_pinned_ids().await.unwrap(), [a]);

    daemon.clear_history().await.unwrap();
    let history = daemon.get_history(0).await.unwrap();
    assert_eq!((history.len(), history[0].0), (1, a));

    daemon.unpin_item(a).await.unwrap();
    assert_eq!(daemon.get_pinned_ids().await.unwrap(), Vec::<u64>::new());

    let not_found = daemon.pin_item(a + 1).await.unwrap_err();
    assert_eq!(error_name(&not_found), "org.winclip.Daemon1.Error.NotFound");
}
