//! `--private` on a fact (`--type`) write must store a private row, keep it
//! private across later writes, and keep it out of other agents' output.
//!
//! Drives the real binary against an isolated embedded store.

use serial_test::serial;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

mod common;

const MX: &str = env!("CARGO_BIN_EXE_mx");
const BODY: &str = "Tea order: two oolong, one assam, and do not mention the surprise";

fn mx(dir: &TempDir, agent: &str, args: &[&str]) -> Output {
    let mut cmd = Command::new(MX);
    common::isolate(&mut cmd, dir.path());
    cmd.args(args)
        .env("MX_CURRENT_AGENT", agent)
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

fn ok(out: Output) -> String {
    assert!(out.status.success(), "mx failed: {}", text(&out));
    text(&out)
}

/// The `kn-...` id on an "Added fact:" line.
fn added_id(output: &str) -> String {
    let line = output
        .lines()
        .find(|l| l.contains("Added fact: "))
        .unwrap_or_else(|| panic!("no 'Added fact' line in: {output}"));
    line.split("Added fact: ")
        .nth(1)
        .unwrap()
        .trim()
        .to_string()
}

fn add_fact(dir: &TempDir, agent: &str, extra: &[&str]) -> Output {
    let mut args = vec![
        "memory",
        "add",
        "--type",
        "decision",
        "--content",
        BODY,
        "--no-embed",
    ];
    args.extend_from_slice(extra);
    mx(dir, agent, &args)
}

fn add_batch(dir: &TempDir, agent: &str, line: serde_json::Value) -> Output {
    let file = dir.path().join("batch.jsonl");
    std::fs::write(&file, format!("{line}\n")).unwrap();
    mx(
        dir,
        agent,
        &[
            "memory",
            "add-batch",
            "--file",
            file.to_str().unwrap(),
            "--no-embed",
        ],
    )
}

/// `(visibility, owner)` as `agent` sees the row; `None` when it can't.
fn seen_by(dir: &TempDir, agent: &str, id: &str) -> Option<(String, String)> {
    let out = mx(dir, agent, &["memory", "show", id, "--json"]);
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("show --json");
    Some((
        v["visibility"].as_str().unwrap_or_default().to_string(),
        v["owner"].as_str().unwrap_or_default().to_string(),
    ))
}

fn private_to(owner: &str) -> Option<(String, String)> {
    Some(("private".to_string(), owner.to_string()))
}

#[test]
#[serial]
fn private_flags_store_a_private_fact_owned_by_the_bare_agent_id() {
    for flags in [&["--private"][..], &["--visibility", "private"][..]] {
        let dir = TempDir::new().unwrap();
        let id = added_id(&ok(add_fact(&dir, "alice", flags)));
        assert_eq!(
            seen_by(&dir, "alice", &id),
            private_to("alice"),
            "{flags:?}"
        );
        assert_eq!(seen_by(&dir, "bob", &id), None, "{flags:?}");
    }
}

#[test]
#[serial]
fn owner_is_honoured_on_a_private_fact() {
    let dir = TempDir::new().unwrap();
    let id = added_id(&ok(add_fact(
        &dir,
        "alice",
        &["--private", "--owner", "bob"],
    )));
    assert_eq!(seen_by(&dir, "bob", &id), private_to("bob"));
    assert_eq!(seen_by(&dir, "alice", &id), None);
}

#[test]
#[serial]
fn public_fact_owner_format_is_unchanged() {
    let dir = TempDir::new().unwrap();
    let id = added_id(&ok(add_fact(&dir, "alice", &[])));
    assert_eq!(
        seen_by(&dir, "bob", &id),
        Some(("public".to_string(), "agent:alice".to_string()))
    );
}

#[test]
#[serial]
fn add_batch_stores_a_private_fact_as_private() {
    for line in [
        serde_json::json!({"type": "decision", "content": BODY, "private": true}),
        serde_json::json!({"type": "decision", "content": BODY, "visibility": "private"}),
    ] {
        let dir = TempDir::new().unwrap();
        let id = added_id(&ok(add_batch(&dir, "alice", line.clone())));
        assert_eq!(seen_by(&dir, "alice", &id), private_to("alice"), "{line}");
        assert_eq!(seen_by(&dir, "bob", &id), None, "{line}");
    }

    let dir = TempDir::new().unwrap();
    let line = serde_json::json!(
        {"type": "decision", "content": BODY, "private": true, "owner": "bob"}
    );
    let id = added_id(&ok(add_batch(&dir, "alice", line)));
    assert_eq!(seen_by(&dir, "bob", &id), private_to("bob"));
}

/// A malformed privacy field must not quietly fall back to public.
#[test]
#[serial]
fn add_batch_rejects_a_privacy_field_it_cannot_read() {
    for (field, value) in [
        ("private", serde_json::json!("true")),
        ("visibility", serde_json::json!("Private")),
    ] {
        for mut line in [
            serde_json::json!({"type": "decision", "content": BODY}),
            serde_json::json!({"category": "insight", "title": "Tea order", "content": BODY}),
        ] {
            let dir = TempDir::new().unwrap();
            line[field] = value.clone();
            let out = add_batch(&dir, "alice", line.clone());
            assert!(!out.status.success(), "{line} was accepted: {}", text(&out));
            assert!(text(&out).contains("0 added"), "{}", text(&out));
        }
    }
}

#[test]
#[serial]
fn public_fact_write_does_not_publish_a_private_row() {
    let dir = TempDir::new().unwrap();
    let id = added_id(&ok(add_fact(&dir, "alice", &["--private"])));

    for writer in ["alice", "bob"] {
        let single = add_fact(&dir, writer, &[]);
        assert!(!single.status.success(), "{writer}: {}", text(&single));
        assert!(text(&single).contains("private"), "{}", text(&single));
        assert!(
            !text(&single).contains("alice"),
            "{writer}: {}",
            text(&single)
        );

        let batch = add_batch(
            &dir,
            writer,
            serde_json::json!({"type": "decision", "content": BODY}),
        );
        assert!(!batch.status.success(), "{writer}: {}", text(&batch));
        assert!(text(&batch).contains("private"), "{}", text(&batch));

        assert_eq!(seen_by(&dir, "alice", &id), private_to("alice"), "{writer}");
    }
}

#[test]
#[serial]
fn private_fact_write_does_not_take_over_another_owners_row() {
    let dir = TempDir::new().unwrap();
    let id = added_id(&ok(add_fact(&dir, "alice", &["--private"])));

    let out = add_fact(&dir, "bob", &["--private"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert_eq!(seen_by(&dir, "alice", &id), private_to("alice"));

    // The owner can still write it again.
    ok(add_fact(&dir, "alice", &["--private"]));
}

/// `recent`, `wake-fetch` and `open-threads` print entry bodies.
#[test]
#[serial]
fn fact_listings_hide_other_agents_private_entries() {
    let dir = TempDir::new().unwrap();
    ok(mx(
        &dir,
        "alice",
        &[
            "memory",
            "add",
            "--type",
            "thread_opened",
            "--content",
            BODY,
            "--private",
            "--no-embed",
        ],
    ));

    for args in [
        &["memory", "recent"][..],
        &["memory", "recent", "--all-types", "--json"][..],
        &["memory", "wake-fetch"][..],
        &["memory", "open-threads"][..],
        &["memory", "open-threads", "--json"][..],
    ] {
        let owner = ok(mx(&dir, "alice", args));
        assert!(owner.contains("Tea order"), "{args:?} for owner: {owner}");
        for other in ["bob", ""] {
            let out = ok(mx(&dir, other, args));
            assert!(!out.contains("Tea order"), "{args:?} for {other:?}: {out}");
        }
    }
}

/// A fact's title is its opening text, so a maintenance report must not print one
/// the caller cannot see. The entry here has an anchor that points nowhere.
#[test]
#[serial]
fn sweep_ghosts_hides_other_agents_private_titles() {
    let dir = TempDir::new().unwrap();
    ok(mx(
        &dir,
        "alice",
        &[
            "memory",
            "add",
            "--category",
            "insight",
            "--title",
            "Tea order",
            "--content",
            BODY,
            "--anchors",
            "kn-aaaa0001",
            "--private",
            "--no-embed",
            "--no-auto-anchor",
        ],
    ));

    for args in [
        &["memory", "sweep-ghosts", "--dry-run"][..],
        &["memory", "sweep-ghosts", "--dry-run", "--json"][..],
    ] {
        let owner = ok(mx(&dir, "alice", args));
        assert!(owner.contains("Tea order"), "{args:?} for owner: {owner}");
        for other in ["bob", ""] {
            let out = ok(mx(&dir, other, args));
            assert!(!out.contains("Tea order"), "{args:?} for {other:?}: {out}");
            assert!(out.contains("(title hidden)"), "{args:?}: {out}");
        }
    }
}

#[test]
#[serial]
fn owner_is_honoured_on_a_public_fact() {
    let carol = Some(("public".to_string(), "carol".to_string()));

    let dir = TempDir::new().unwrap();
    let id = added_id(&ok(add_fact(&dir, "alice", &["--owner", "carol"])));
    assert_eq!(seen_by(&dir, "bob", &id), carol);

    let dir = TempDir::new().unwrap();
    let line = serde_json::json!({"type": "decision", "content": BODY, "owner": "carol"});
    let id = added_id(&ok(add_batch(&dir, "alice", line)));
    assert_eq!(seen_by(&dir, "bob", &id), carol);
}
