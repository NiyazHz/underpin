//! Acceptance criteria M1 (docs/dev/SPEC-v0.1.md §4), against the built binary.

use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

struct Ledger(tempfile::TempDir);

impl Ledger {
    fn new() -> Ledger {
        let b = Ledger(tempfile::tempdir().unwrap());
        assert_eq!(b.raw(&["init"]).0, 0);
        b
    }
    fn path(&self) -> &Path {
        self.0.path()
    }
    fn raw(&self, args: &[&str]) -> (i32, String, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_underpin"))
            .args(args)
            .current_dir(self.path())
            .env("UNDERPIN_AUTHOR", "test")
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into(),
            String::from_utf8_lossy(&o.stderr).into(),
        )
    }
    fn j(&self, args: &[&str]) -> Value {
        let mut a = vec!["--json"];
        a.extend_from_slice(args);
        let (c, out, err) = self.raw(&a);
        assert_eq!(c, 0, "{args:?}: {err}");
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{args:?}: {e}: {out}"))
    }
    fn claim(&self, text: &str, on: &[&str]) -> String {
        let on = on.join(",");
        let mut a = vec!["claim", text];
        if !on.is_empty() {
            a.extend(["--on", &on]);
        }
        format!("#{}", self.j(&a)["nr"])
    }
    fn color(&self, r: &str) -> String {
        self.j(&["status", r])[0]["color"]
            .as_str()
            .unwrap()
            .to_string()
    }
    fn log_lines(&self) -> usize {
        std::fs::read_to_string(self.path().join(".underpin/log.jsonl"))
            .unwrap()
            .lines()
            .count()
    }
}

#[test]
fn init_twice_overwrites_nothing() {
    let b = Ledger::new();
    b.claim("x", &[]);
    let before = std::fs::read(b.path().join(".underpin/log.jsonl")).unwrap();
    assert_eq!(b.j(&["init"])["new"], false);
    assert_eq!(
        std::fs::read(b.path().join(".underpin/log.jsonl")).unwrap(),
        before
    );
}

#[test]
fn claim_content_addressed_and_premises_checked() {
    let b = Ledger::new();
    let a = b.j(&["claim", "same"]);
    let c = b.j(&["claim", "same"]);
    assert_eq!(a["hash"], c["hash"]);
    assert_eq!((a["nr"].as_u64(), c["nr"].as_u64()), (Some(1), Some(2)));
    assert_eq!(b.log_lines(), 2);
    let (code, _, err) = b.raw(&["claim", "y", "--on", "#9"]);
    assert_eq!(code, 1, "{err}");
    // The order of the premises does not change the hash
    let x = b.claim("x", &[]);
    let y = b.claim("y", &[]);
    let h1 = b.j(&["claim", "z", "--on", &format!("{x},{y}")])["hash"].clone();
    let h2 = b.j(&["claim", "z", "--on", &format!("{y},{x}")])["hash"].clone();
    assert_eq!(h1, h2);
}

#[test]
fn run_expected_exit_and_negative_claims() {
    let b = Ledger::new();
    let a = b.claim("true works", &[]);
    assert_eq!(b.color(&a), "grey");
    let r = b.j(&["run", &a, "--", "true"]);
    assert_eq!(r["ok"], true);
    assert_eq!(b.color(&a), "green");
    let f = b.claim("false works", &[]);
    assert_eq!(b.j(&["run", &f, "--", "false"])["ok"], false);
    assert_eq!(b.color(&f), "red");
    let n = b.claim("sh fails with 3", &[]);
    assert_eq!(
        b.j(&["run", &n, "--exit", "3", "--", "sh", "-c", "exit 3"])["ok"],
        true
    );
    let u = b.claim("ls on a missing file fails", &[]);
    assert_eq!(
        b.j(&["run", &u, "--exit", "nonzero", "--", "ls", "missing.txt"])["ok"],
        true
    );
    assert_eq!(b.color(&u), "green");
    // The check stores exit code and file hashes
    std::fs::write(b.path().join("d.txt"), "content").unwrap();
    let d = b.claim("with file", &[]);
    let ev = b.j(&["run", &d, "--files", "*.txt", "--", "true"]);
    let show = b.j(&["show", ev["hash"].as_str().unwrap()]);
    let p = &show["events"][1]["event"];
    assert_eq!(p["value"], "0");
    assert!(p["files"]["d.txt"].is_string(), "{show}");
    assert_eq!(show["object"]["expiry"], "files");
}

/// Minimal HTTP server for exactly as many requests as responses are given.
fn server(responses: Vec<&'static str>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for body in responses {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[test]
fn cite_quote_and_json_extractor() {
    let b = Ledger::new();
    let url = server(vec![
        "<p>Version   1.2 is   current</p>",
        "nothing",
        r#"{"stargazers_count": 12345, "tag_name": "v2"}"#,
    ]);
    let a = b.claim("version 1.2 is current", &[]);
    let r = b.j(&["cite", &a, &url, "--quote", "Version 1.2 is current"]);
    assert_eq!(r["ok"], true);
    assert_eq!(b.color(&a), "green");
    let before = b.log_lines();
    let (code, _, err) = b.raw(&["cite", &a, &url, "--quote", "missing"]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(
        b.log_lines(),
        before,
        "a rejected quote must not record anything"
    );
    let s = b.claim("5k to 20k stars", &[]);
    let r = b.j(&[
        "cite",
        &s,
        &url,
        "--json-path",
        ".stargazers_count",
        "--buckets",
        "1000,5000,20000",
    ]);
    let show = b.j(&["show", r["hash"].as_str().unwrap()]);
    assert_eq!(show["object"]["expected"], "5000..20000");
    let (code, _, _) = b.raw(&["cite", &s, "file:///etc/passwd", "--quote", "root"]);
    assert_eq!(code, 1);
}

/// Matchers that hold for any content are rejected: an empty quote, empty output text, a regex that matches
/// the empty string. Nothing is recorded, nothing is fetched or run.
#[test]
fn matchers_that_match_anything_are_rejected() {
    let b = Ledger::new();
    let url = server(vec!["any page at all"; 3]);
    let a = b.claim("A", &[]);
    let before = b.log_lines();
    for q in ["", " ", " \n\t "] {
        let (code, _, err) = b.raw(&["cite", &a, &url, "--quote", q]);
        assert_eq!(code, 1, "{q:?}: {err}");
        assert!(err.contains("empty"), "{q:?}: {err}");
    }
    for (flag, v) in [
        ("--output-contains", " "),
        ("--output-contains", ""),
        ("--output-regex", ""),
        ("--output-regex", ".*"),
        ("--output-regex", "^"),
        ("--output-regex", "x?"),
    ] {
        let (code, _, err) = b.raw(&["run", &a, flag, v, "--", "true"]);
        assert_eq!(code, 1, "{flag} {v:?}: {err}");
    }
    assert_eq!(b.log_lines(), before, "nothing recorded");
    assert_eq!(b.color(&a), "grey");
    // what still works
    b.j(&["run", &a, "--output-regex", "^ok$", "--", "echo", "ok"]);
    assert_eq!(b.color(&a), "green");
}

#[test]
fn derive_needs_premises() {
    let b = Ledger::new();
    let a = b.claim("base", &[]);
    assert_eq!(b.raw(&["derive", &a, "--rule", "r"]).0, 1);
    let c = b.claim("conclusion", &[&a]);
    b.j(&["derive", &c, "--rule", "follows from base"]);
    assert_eq!(
        b.color(&c),
        "amber",
        "unsupported premise ⇒ conclusion at risk"
    );
    b.j(&["run", &a, "--", "true"]);
    assert_eq!(b.color(&c), "green");
}

#[test]
fn retraction_cascade_changes_only_dependents() {
    let b = Ledger::new();
    let a = b.claim("A", &[]);
    b.j(&["run", &a, "--", "true"]);
    let bb = b.claim("B", &[&a]);
    b.j(&["derive", &bb, "--rule", "from A"]);
    let c = b.claim("C", &[&bb]);
    b.j(&["derive", &c, "--rule", "from B"]);
    let d = b.claim("D independent", &[]);
    b.j(&["run", &d, "--", "true"]);
    for x in [&a, &bb, &c, &d] {
        assert_eq!(b.color(x), "green");
    }
    let r = b.j(&["retract", &a, "--reason", "test"]);
    let changed: Vec<String> = r["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| format!("#{}", g["nr"]))
        .collect();
    assert_eq!(changed, vec![a.clone(), bb.clone(), c.clone()]);
    assert_eq!(b.color(&a), "red");
    assert_eq!(b.color(&bb), "amber");
    assert_eq!(b.color(&c), "amber");
    assert_eq!(b.color(&d), "green");
}

#[test]
fn retracting_wrong_evidence() {
    let b = Ledger::new();
    let a = b.claim("A", &[]);
    b.j(&["run", &a, "--", "true"]);
    let wrong = b.j(&["run", &a, "--", "false"]);
    assert_eq!(
        b.color(&a),
        "red",
        "and rule: one failed piece of evidence makes it red"
    );
    b.j(&[
        "retract",
        wrong["hash"].as_str().unwrap(),
        "--reason",
        "wrong command",
    ]);
    assert_eq!(b.color(&a), "green");
}

/// A retraction applies to what was recorded before it: the same evidence recorded again counts again
/// (in status, why and the audit plan), and so does a claim recorded again.
#[test]
fn recording_again_after_a_retraction_counts_again() {
    let b = Ledger::new();
    let a = b.claim("A", &[]);
    let c = b.claim("C", &[&a]);
    b.j(&["run", &a, "--", "true"]);
    b.j(&["derive", &c, "--rule", "from A"]);
    b.j(&["retract", "#3", "--reason", "wrong run"]);
    assert_eq!(b.color(&a), "grey");
    assert_eq!(b.color(&c), "amber");
    let again = b.j(&["run", &a, "--", "true"]);
    assert_eq!(again["nr"], 5, "same content, new record");
    assert_eq!(again["claim"]["color"], "green", "{again}");
    assert_eq!(b.color(&a), "green");
    assert_eq!(b.color(&c), "green", "the cascade agrees");
    let why = b.raw(&["why", &a]).1;
    assert!(!why.contains("retracted"), "{why}");
    let plan = b.j(&["audit", "--all", "--dry-run"]);
    assert_eq!(plan["evidence"].as_array().unwrap().len(), 1, "{plan}");
    // Retracting again applies again; so does recording a retracted claim again
    b.j(&["retract", "#5", "--reason", "again"]);
    assert_eq!(b.color(&a), "grey");
    b.j(&["retract", &a, "--reason", "claim withdrawn"]);
    assert_eq!(b.color(&a), "red");
    b.claim("A", &[]);
    assert_eq!(
        b.color(&a),
        "grey",
        "claim counts again, its evidence stays retracted"
    );
}

/// A crash during a write can leave an incomplete last line. The ledger stays usable (warning), fsck reports the
/// line, and the next write moves it aside and starts on a clean line. A complete last line without its newline is kept.
#[test]
fn incomplete_last_log_line_after_a_crash() {
    let b = Ledger::new();
    let a = b.claim("A", &[]);
    b.j(&["run", &a, "--", "true"]);
    let log = b.path().join(".underpin/log.jsonl");
    let good = std::fs::read(&log).unwrap();
    // cut inside a multibyte character, as an interrupted write may
    let mut bad = good.clone();
    bad.extend_from_slice("{\"prev\":\"ab\",\"text\":\"\u{e9}".as_bytes());
    bad.pop();
    std::fs::write(&log, &bad).unwrap();
    let (c, out, err) = b.raw(&["status"]);
    assert_eq!(c, 0, "{err}");
    assert!(out.contains("green"), "{out}");
    assert!(err.contains("incomplete"), "{err}");
    let (c, out, _) = b.raw(&["fsck"]);
    assert_eq!(c, 1);
    assert!(out.contains("incomplete last line"), "{out}");
    let c2 = b.claim("B", &[]);
    assert_eq!(c2, "#3");
    assert_eq!(b.raw(&["fsck"]).0, 0, "{}", b.raw(&["fsck"]).1);
    assert!(b.raw(&["status"]).2.is_empty());
    let aside = std::fs::read(b.path().join(".underpin/log.incomplete")).unwrap();
    assert_eq!(aside, bad[good.len()..]);
    // complete last line without newline
    let mut s = std::fs::read(&log).unwrap();
    assert_eq!(s.pop(), Some(b'\n'));
    std::fs::write(&log, &s).unwrap();
    assert_eq!(b.color(&c2), "grey");
    b.claim("C", &[]);
    assert_eq!(b.raw(&["fsck"]).0, 0);
    assert_eq!(b.log_lines(), 5);
}

#[test]
fn fsck_detects_flipped_byte() {
    for target in ["object", "log"] {
        let b = Ledger::new();
        let a = b.claim("A", &[]);
        b.j(&["run", &a, "--", "true"]);
        assert_eq!(b.raw(&["fsck"]).0, 0);
        let p = if target == "log" {
            b.path().join(".underpin/log.jsonl")
        } else {
            let d = std::fs::read_dir(b.path().join(".underpin/objects"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap();
            d.path()
        };
        let mut bytes = std::fs::read(&p).unwrap();
        bytes[5] ^= 0x01;
        std::fs::write(&p, bytes).unwrap();
        let (code, out, _) = b.raw(&["fsck"]);
        assert_eq!(code, 1, "{target}: {out}");
        assert!(
            out.contains(if target == "log" {
                "log.jsonl line"
            } else {
                "object"
            }),
            "{target}: {out}"
        );
    }
}

/// `show` and `log` print text unless --json is given, with channels in lowercase as everywhere else; every option of
/// derive, retract, attach and graph has a description in --help.
#[test]
fn show_log_and_help_are_for_people() {
    let b = Ledger::new();
    let a = b.claim("A", &[]);
    b.j(&["run", &a, "--", "true"]);
    let (c, show, _) = b.raw(&["show", "#2"]);
    assert_eq!(c, 0);
    assert!(serde_json::from_str::<Value>(&show).is_err(), "{show}");
    assert!(
        show.starts_with("evidence #2 ") && show.contains("for #1 ") && show.contains(" cli "),
        "{show}"
    );
    assert_eq!(
        b.j(&["show", "#2"])["object"]["claim"]
            .as_str()
            .map(|h| h.len()),
        Some(64)
    );
    let log = b.raw(&["log"]).1;
    assert!(log.contains(" cli ") && !log.contains("Cli"), "{log}");
    for (cmd, opts) in [
        ("derive", &["--rule"][..]),
        ("retract", &["--reason"]),
        ("graph", &["--dot", "--html"]),
        ("attach", &["--exit", "--expiry", "--checker"]),
    ] {
        let help = b.raw(&[cmd, "--help"]).1;
        for o in opts {
            let line = help
                .lines()
                .find(|l| l.trim_start().starts_with(o))
                .unwrap();
            let words = line.split_whitespace().count();
            assert!(words > 2, "{cmd} {o} has no description: {line}");
        }
    }
}
