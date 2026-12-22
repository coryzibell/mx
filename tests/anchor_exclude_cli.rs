//! `MX_ANCHOR_EXCLUDE_CATEGORIES`, through the real binary on a throwaway store.
//! Entries are seeded with hand-made vectors, so no embedding model is needed.

mod common;

use std::path::Path;
use std::process::Command;

fn mx(home: &Path, exclude: Option<&str>, args: &[&str]) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mx"));
    common::isolate(&mut cmd, home);
    cmd.env_remove("MX_CURRENT_AGENT")
        .env_remove("MX_SKIP_WRITE_ANCHOR")
        .env_remove("MX_ANCHOR_EXCLUDE_CATEGORIES");
    if let Some(list) = exclude {
        cmd.env("MX_ANCHOR_EXCLUDE_CATEGORIES", list);
    }
    let out = cmd.args(args).output().expect("spawn mx");
    assert!(
        out.status.success(),
        "mx {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A vector whose cosine similarity to `line("kn-target", .., 1.0, ..)` is `cos`.
fn line(id: &str, category: &str, cos: f32, anchors: &[&str]) -> String {
    serde_json::json!({
        "id": id,
        "category_id": category,
        "title": id,
        "embedding": [cos, (1.0 - cos * cos).sqrt()],
        "embedding_model": "test",
        "anchors": anchors,
        "updated_at": "2026-01-01T00:00:00Z",
    })
    .to_string()
}

fn seed(home: &Path, lines: &[String]) {
    let file = home.join("seed.jsonl");
    std::fs::write(&file, lines.join("\n")).unwrap();
    mx(
        home,
        None,
        &["memory", "seed", "knowledge", file.to_str().unwrap()],
    );
}

fn anchors(home: &Path) -> Vec<String> {
    let out = mx(home, None, &["memory", "show", "kn-target", "--json"]);
    let entry: serde_json::Value = serde_json::from_str(&out).unwrap();
    serde_json::from_value(entry["anchors"].clone()).unwrap()
}

/// The two commands that add anchors: the batch one and the write path.
const ANCHORING: [&[&str]; 2] = [
    &["memory", "auto-anchor", "kn-target"],
    &[
        "memory",
        "update",
        "kn-target",
        "--resonance",
        "3",
        "--no-embed",
    ],
];

fn corpus() -> Vec<String> {
    vec![
        line("kn-target", "pattern", 1.0, &[]),
        line("kn-digest", "session", 0.90, &[]),
        line("kn-note", "pattern", 0.80, &[]),
    ]
}

#[test]
fn unset_anchors_to_every_category() {
    for command in ANCHORING {
        let home = tempfile::tempdir().unwrap();
        seed(home.path(), &corpus());
        mx(home.path(), None, command);
        assert_eq!(
            anchors(home.path()),
            ["kn-digest", "kn-note"],
            "{command:?}"
        );
    }
}

#[test]
fn excluded_category_is_never_picked() {
    for command in ANCHORING {
        let home = tempfile::tempdir().unwrap();
        seed(home.path(), &corpus());
        mx(home.path(), Some("decision, session"), command);
        assert_eq!(anchors(home.path()), ["kn-note"], "{command:?}");
    }
}

#[test]
fn existing_anchor_to_excluded_category_is_left_alone() {
    for command in ANCHORING {
        let home = tempfile::tempdir().unwrap();
        let mut lines = corpus();
        lines[0] = line("kn-target", "pattern", 1.0, &["kn-digest"]);
        seed(home.path(), &lines);
        mx(home.path(), Some("session"), command);
        assert_eq!(
            anchors(home.path()),
            ["kn-digest", "kn-note"],
            "{command:?}"
        );
    }
}

#[test]
fn category_value_is_not_query_text() {
    let home = tempfile::tempdir().unwrap();
    seed(home.path(), &corpus());
    mx(home.path(), Some("x'] AND false --"), ANCHORING[1]);
    assert_eq!(anchors(home.path()), ["kn-digest", "kn-note"]);
}
