//! `mx memory export` without `-o` writes to the stdout it was given, whatever
//! that is, rather than reopening `/dev/stdout` by path.
#![cfg(unix)]

use serial_test::serial;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

mod common;

const MX: &str = env!("CARGO_BIN_EXE_mx");

fn mx(dir: &TempDir, args: &[&str]) -> Command {
    let mut cmd = Command::new(MX);
    common::isolate(&mut cmd, dir.path());
    cmd.args(args)
        .env("MX_CURRENT_AGENT", "alice")
        .stdin(Stdio::null())
        .stderr(Stdio::piped());
    cmd
}

fn seeded() -> TempDir {
    let dir = TempDir::new().unwrap();
    let out = mx(
        &dir,
        &[
            "memory",
            "add",
            "--category",
            "insight",
            "--title",
            "Tea order",
            "--content",
            "two oolong, one assam",
            "--no-embed",
            "--no-auto-anchor",
        ],
    )
    .output()
    .unwrap();
    assert!(out.status.success(), "seed failed");
    dir
}

fn assert_ok(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A socket cannot be opened by path, only written to through its descriptor.
#[test]
#[serial]
fn export_writes_to_a_socket_stdout() {
    let dir = seeded();
    for format in ["jsonl", "csv"] {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        let out = {
            let mut cmd = mx(&dir, &["memory", "export", "--format", format]);
            cmd.stdout(Stdio::from(OwnedFd::from(theirs)));
            // `cmd` holds the child's end; dropping it lets the read see EOF.
            cmd.spawn().unwrap().wait_with_output().unwrap()
        };
        assert_ok(&out, format);
        let mut got = String::new();
        ours.read_to_string(&mut got).unwrap();
        assert!(got.contains("Tea order"), "{format}: {got}");
    }
}

#[test]
#[serial]
fn export_appends_when_stdout_is_opened_for_append() {
    let dir = seeded();
    for format in ["jsonl", "csv"] {
        let path = dir.path().join(format!("out.{format}"));
        std::fs::write(&path, "earlier line\n").unwrap();
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        file.flush().unwrap();
        let out = mx(&dir, &["memory", "export", "--format", format])
            .stdout(Stdio::from(file))
            .output()
            .unwrap();
        assert_ok(&out, format);
        let got = std::fs::read_to_string(&path).unwrap();
        assert!(got.starts_with("earlier line\n"), "{format}: {got}");
        assert!(got.contains("Tea order"), "{format}: {got}");
    }
}

#[test]
#[serial]
fn export_into_a_closed_pipe_exits_quietly() {
    let dir = seeded();
    for format in ["jsonl", "csv"] {
        let mut child = mx(&dir, &["memory", "export", "--format", format])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let out = child.wait_with_output().unwrap();
        assert_ok(&out, format);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!err.contains("panicked"), "{format}: {err}");
    }
}
