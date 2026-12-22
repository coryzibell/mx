//! `add`, `add-batch` and `update --title` reject a blank title and a title
//! with control characters, and write nothing.

use serial_test::serial;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

mod common;

const MX: &str = env!("CARGO_BIN_EXE_mx");
const BAD_TITLES: [&str; 4] = ["", "   ", "Tea\norder", "Tea\torder"];

fn mx(dir: &TempDir, args: &[&str]) -> Output {
    let mut cmd = Command::new(MX);
    common::isolate(&mut cmd, dir.path());
    cmd.args(args)
        .env("MX_CURRENT_AGENT", "alice")
        .stdin(Stdio::null())
        .output()
        .expect("failed to run mx")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn titles(dir: &TempDir) -> Vec<String> {
    let out = mx(dir, &["memory", "list", "--category", "insight", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let entries: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).expect("list --json");
    entries
        .iter()
        .map(|e| e["title"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn add(dir: &TempDir, title: &str) -> Output {
    mx(
        dir,
        &[
            "memory",
            "add",
            "--category",
            "insight",
            "--title",
            title,
            "--content",
            "two oolong, one assam",
            "--no-embed",
            "--no-auto-anchor",
        ],
    )
}

#[test]
#[serial]
fn add_rejects_bad_titles() {
    let dir = TempDir::new().unwrap();
    for title in BAD_TITLES {
        let out = add(&dir, title);
        assert!(!out.status.success(), "{title:?}: {}", text(&out));
        assert!(text(&out).contains("title"), "{}", text(&out));
    }
    assert_eq!(titles(&dir), Vec::<String>::new());
}

#[test]
#[serial]
fn add_batch_rejects_bad_titles_and_keeps_the_good_lines() {
    let dir = TempDir::new().unwrap();
    let lines: String = BAD_TITLES
        .iter()
        .chain(["Tea order"].iter())
        .map(|t| {
            let line = serde_json::json!({"category": "insight", "title": t, "content": "assam"});
            format!("{line}\n")
        })
        .collect();
    let file = dir.path().join("batch.jsonl");
    std::fs::write(&file, lines).unwrap();

    let out = mx(
        &dir,
        &[
            "memory",
            "add-batch",
            "--file",
            file.to_str().unwrap(),
            "--no-embed",
        ],
    );
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("1 added"), "{}", text(&out));
    assert!(text(&out).contains("4 failed"), "{}", text(&out));
    assert_eq!(titles(&dir), ["Tea order"]);
}

#[test]
#[serial]
fn update_rejects_bad_titles() {
    let dir = TempDir::new().unwrap();
    let added = add(&dir, "Tea order");
    assert!(added.status.success(), "{}", text(&added));
    let stdout = String::from_utf8_lossy(&added.stdout).into_owned();
    let id = stdout
        .lines()
        .find_map(|l| l.strip_prefix("Added entry: "))
        .expect("added id")
        .to_string();

    for title in BAD_TITLES {
        let out = mx(&dir, &["memory", "update", &id, "--title", title]);
        assert!(!out.status.success(), "{title:?}: {}", text(&out));
        assert!(text(&out).contains("title"), "{}", text(&out));
    }
    assert_eq!(titles(&dir), ["Tea order"]);
}
