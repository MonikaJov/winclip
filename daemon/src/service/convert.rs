// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use zbus::zvariant::Value;

use crate::storage::{ItemDetails, ItemKind, ItemSummary};

pub(super) type Summary = (u64, String, bool, i64);
pub(super) type Details = (u64, HashMap<&'static str, Value<'static>>);

pub(super) fn to_summaries(items: Vec<ItemSummary>) -> Vec<Summary> {
    items
        .into_iter()
        .map(|i| (i.id, i.preview, i.has_html, i.copied_at))
        .collect()
}

pub(super) fn to_details(item: ItemDetails) -> Details {
    let kind = match item.kind {
        ItemKind::Text => "text",
        ItemKind::Files => "files",
        ItemKind::Image => "image",
    };
    let path_text = |path: Option<std::path::PathBuf>| {
        path.map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let fields = HashMap::from([
        ("preview", Value::from(item.summary.preview)),
        ("has_html", Value::from(item.summary.has_html)),
        ("copied_at", Value::from(item.summary.copied_at)),
        ("pinned", Value::from(item.pinned)),
        ("kind", Value::from(kind)),
        ("uris", Value::from(item.uris)),
        ("image_path", Value::from(path_text(item.image))),
        ("thumbnail_path", Value::from(path_text(item.thumbnail))),
    ]);
    (item.summary.id, fields)
}
