//! Acceptance criteria M2: expiry, audit (safety, dry run), replay mode, why.

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};
use underpin::model::{Channel, Exit, Origin};
use underpin::ops::{self, Ctx, RunArgs};

struct Ledger(tempfile::TempDir);

impl Ledger {
    fn new(replay: bool) -> Ledger {
        let b = Ledger(tempfile::tempdir().unwrap());
        let mut a = vec!["init"];
        if replay {
            a.push("--replay");
        }
        assert_eq!(b.raw(&a).0, 0);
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
            .env_remove("UNDERPIN_NOW")
            .env_remove("UNDERPIN_ARCHIVE")
            .stdin(Stdio::null())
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
    fn color(&self, r: &str, extra: &[&str]) -> String {
        let mut a = extra.to_vec();
        a.extend(["status", r]);
        self.j(&a)[0]["color"].as_str().unwrap().to_string()
    }
    fn log_lines(&self) -> usize {
        std::fs::read_to_string(self.path().join(".underpin/log.jsonl"))
            .unwrap()
            .lines()
            .count()
    }
    /// Archive: (url, from, content)
    fn archive(&self, entries: &[(&str, &str, &str)]) -> String {
        let d = self.path().join("archive");
        std::fs::create_dir_all(&d).unwrap();
        let mut idx = String::new();
        for (i, (url, from, content)) in entries.iter().enumerate() {
            std::fs::write(d.join(format!("{i}.json")), content).unwrap();
            idx.push_str(&format!(
                "{{\"url\":\"{url}\",\"from\":\"{from}\",\"file\":\"{i}.json\"}}\n"
            ));
        }
        std::fs::write(d.join("index.jsonl"), idx).unwrap();
        d.to_string_lossy().into()
    }
}

const U: &str = "https://api.example.org/repos/o/r/releases/latest";

#[test]
fn ttl_audit_and_cascade_in_replay() {
    let b = Ledger::new(true);
    let ar = b.archive(&[
        (U, "2026-01-01", r#"{"tag_name":"v1"}"#),
        (U, "2026-01-20", r#"{"tag_name":"v2"}"#),
    ]);
    let t0 = ["--archive", &ar, "--now", "2026-01-02"];
    let mut a = t0.to_vec();
    a.extend(["claim", "latest release is v1"]);
    let r = b.j(&a);
    let fact = format!("#{}", r["nr"]);
    let mut a = t0.to_vec();
    a.extend([
        "cite",
        &fact,
        U,
        "--json-path",
        ".tag_name",
        "--expiry",
        "ttl:14d",
    ]);
    b.j(&a);
    let mut a = t0.to_vec();
    a.extend(["claim", "project has v1", "--on", &fact]);
    let concl = format!("#{}", b.j(&a)["nr"]);
    let mut a = t0.to_vec();
    a.extend(["derive", &concl, "--rule", "from the release"]);
    b.j(&a);
    assert_eq!(b.color(&fact, &["--now", "2026-01-15"]), "green");
    // Stale after 14 days, conclusion at risk
    assert_eq!(b.color(&fact, &["--now", "2026-01-16T00:00:01Z"]), "amber");
    assert_eq!(b.color(&concl, &["--now", "2026-01-16T00:00:01Z"]), "amber");
    // audit on the 17th: archive still returns v1 ⇒ green, expiry restarts from the last successful check
    let r = b.j(&["--archive", &ar, "--now", "2026-01-17", "audit"]);
    assert_eq!(r["checked"], 1);
    assert_eq!(b.color(&concl, &["--now", "2026-01-17"]), "green");
    assert_eq!(
        b.color(&fact, &["--now", "2026-01-30"]),
        "green",
        "ttl counts from the last successful check"
    );
    // audit after expiry with a changed value ⇒ refuted, conclusion at risk
    let r = b.j(&["--archive", &ar, "--now", "2026-02-01", "audit"]);
    assert!(
        r["evidence"][0]["result"]
            .as_str()
            .unwrap()
            .contains("FAIL"),
        "{r}"
    );
    assert_eq!(b.color(&fact, &["--now", "2026-02-01"]), "red");
    assert_eq!(b.color(&concl, &["--now", "2026-02-01"]), "amber");
    // why of the conclusion leads down to the failed check with its value
    let (_, w, _) = b.raw(&["--now", "2026-02-01", "why", &concl]);
    assert!(
        w.contains("FAILED") && w.contains("\"v2\"") && w.contains("depends on"),
        "{w}"
    );
}

#[test]
fn until_expires_with_time() {
    let b = Ledger::new(true);
    let ar = b.archive(&[(U, "2026-01-01", r#"{"tag_name":"v1"}"#)]);
    let a = format!(
        "#{}",
        b.j(&["--archive", &ar, "--now", "2026-01-01", "claim", "active"])["nr"]
    );
    b.j(&[
        "--archive",
        &ar,
        "--now",
        "2026-01-01",
        "cite",
        &a,
        U,
        "--json-path",
        ".tag_name",
        "--expiry",
        "until:2026-01-31",
    ]);
    assert_eq!(b.color(&a, &["--now", "2026-01-30"]), "green");
    assert_eq!(b.color(&a, &["--now", "2026-01-31"]), "amber");
    b.j(&["--archive", &ar, "--now", "2026-02-01", "audit"]);
    assert_eq!(
        b.color(&a, &["--now", "2026-02-01"]),
        "amber",
        "until is absolute, a check does not lift it"
    );
}

#[test]
fn files_expiry_and_allowlist() {
    let b = Ledger::new(false);
    std::fs::write(b.path().join("a.txt"), "one").unwrap();
    let a = format!("#{}", b.j(&["claim", "a.txt has content"])["nr"]);
    b.j(&["run", &a, "--files", "a.txt", "--", "test", "-s", "a.txt"]);
    assert_eq!(b.color(&a, &[]), "green");
    std::fs::write(b.path().join("a.txt"), "two").unwrap();
    assert_eq!(b.color(&a, &[]), "amber");
    let (_, w, _) = b.raw(&["why", &a]);
    assert!(w.contains("changed since") && w.contains(": a.txt"), "{w}");
    // Without a terminal, without --yes, without an allowlist: not run
    let n = b.log_lines();
    let r = b.j(&["audit"]);
    assert_eq!(r["checked"], 0, "{r}");
    assert_eq!(b.log_lines(), n);
    // Dry run: nothing run, nothing recorded
    let r = b.j(&["audit", "--dry-run", "--yes"]);
    assert_eq!(r["checked"], 0);
    assert_eq!(b.log_lines(), n);
    // The allowlist allows the command
    std::fs::write(b.path().join(".underpin/allow"), "# comment\ntest -s *\n").unwrap();
    let r = b.j(&["audit"]);
    assert_eq!(r["checked"], 1, "{r}");
    assert_eq!(b.color(&a, &[]), "green", "new file hashes stored");
    // --yes confirms CLI evidence
    std::fs::write(b.path().join(".underpin/allow"), "").unwrap();
    std::fs::write(b.path().join("a.txt"), "three").unwrap();
    assert_eq!(b.j(&["audit", "--yes"])["checked"], 1);
    assert_eq!(b.color(&a, &[]), "green");
}

#[test]
fn files_with_comma_and_without_match() {
    let b = Ledger::new(false);
    std::fs::write(b.path().join("a.txt"), "one").unwrap();
    std::fs::write(b.path().join("b.txt"), "one").unwrap();
    let a = format!("#{}", b.j(&["claim", "a and b have content"])["nr"]);
    b.j(&["run", &a, "--files", "a.txt,b.txt", "--", "true"]);
    std::fs::write(b.path().join("b.txt"), "two").unwrap();
    assert_eq!(
        b.color(&a, &[]),
        "amber",
        "the second pattern after the comma counts"
    );
    // A pattern without matches would never expire: rejected when recording
    let c = format!("#{}", b.j(&["claim", "c"])["nr"]);
    let (code, _, err) = b.raw(&["run", &c, "--files", "missing.txt", "--", "true"]);
    assert_ne!(code, 0);
    assert!(err.contains("matches no file"), "{err}");
}

#[test]
fn hook_evidence_only_with_allowlist() {
    let b = Ledger::new(false);
    std::fs::write(b.path().join("a.txt"), "one").unwrap();
    let a = format!("#{}", b.j(&["claim", "backed by the hook"])["nr"]);
    let ctx = Ctx::open(b.path(), "hook".into(), Channel::Hook, None, None).unwrap();
    let args = RunArgs {
        claim: a.clone(),
        exit: Exit::Code(0),
        files: vec!["a.txt".into()],
        expiry: None,
        checker: Origin::Unknown,
        cwd: ".".into(),
        argv: vec!["true".into()],
        output: None,
    };
    ops::run(&ctx, args).unwrap();
    std::fs::write(b.path().join("a.txt"), "two").unwrap();
    let r = b.j(&["audit", "--yes"]);
    assert_eq!(
        r["checked"], 0,
        "--yes does not apply to hook evidence: {r}"
    );
    assert!(
        r["evidence"][0]["result"]
            .as_str()
            .unwrap()
            .contains("mcp/hook")
    );
    std::fs::write(b.path().join(".underpin/allow"), "true\n").unwrap();
    assert_eq!(b.j(&["audit"])["checked"], 1);
}

#[test]
fn time_only_in_replay_ledger_and_never_backwards() {
    let b = Ledger::new(false);
    assert_eq!(b.raw(&["--now", "2026-01-01", "status"]).0, 1);
    let r = Ledger::new(true);
    r.j(&["--now", "2026-01-10", "claim", "x"]);
    assert_eq!(r.raw(&["--now", "2026-01-05", "claim", "y"]).0, 1);
}

/// A bad expiry is an error (exit 1), not a panic, on every command that takes one.
#[test]
fn bad_expiry_is_an_error_not_a_panic() {
    let b = Ledger::new(false);
    b.j(&["claim", "A"]);
    b.j(&["claim", "B", "--on", "#1"]);
    for v in ["ttl:5é", "ttl:9223372036854775807d", "until:2026-02-31"] {
        for args in [
            vec!["run", "#1", "--expiry", v, "--", "true"],
            vec!["derive", "#2", "--rule", "r", "--expiry", v],
        ] {
            let (c, _, err) = b.raw(&args);
            assert_eq!(c, 1, "{args:?}: {err}");
            assert!(err.contains("invalid expiry"), "{args:?}: {err}");
            assert!(!err.contains("panicked"), "{args:?}: {err}");
        }
    }
    assert_eq!(b.log_lines(), 2, "nothing recorded");
}

/// Only the listed files affect file evidence: an unreadable directory or a broken symlink elsewhere changes
/// nothing, and `audit --strict` runs. A listed file that cannot be read counts as changed.
#[test]
fn unreadable_paths_that_are_not_listed_do_not_matter() {
    use std::os::unix::fs::PermissionsExt;
    let b = Ledger::new(false);
    std::fs::write(b.path().join("a.txt"), "x").unwrap();
    std::fs::write(b.path().join(".underpin/allow"), "true\n").unwrap();
    b.j(&["claim", "A"]);
    b.j(&["run", "#1", "--files", "a.txt", "--", "true"]);
    b.j(&["claim", "B"]);
    b.j(&["run", "#3", "--files", "*.txt", "--", "true"]);
    let secret = b.path().join("secret");
    std::fs::create_dir(&secret).unwrap();
    std::fs::write(secret.join("hidden.txt"), "x").unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = std::fs::read_dir(&secret).is_err(); // not as root
    std::os::unix::fs::symlink("nowhere", b.path().join("broken")).unwrap();
    if unreadable {
        assert_eq!(b.color("#1", &[]), "green");
        assert_eq!(
            b.color("#3", &[]),
            "green",
            "*.txt does not reach into secret/"
        );
        let (c, out, err) = b.raw(&["audit", "--allowed-only", "--strict"]);
        assert_eq!(c, 0, "{out}{err}");
    }
    // A listed path that cannot be read: rejected when recording, counts as changed afterwards
    std::os::unix::fs::symlink("nowhere", b.path().join("b.txt")).unwrap();
    let (c, _, err) = b.raw(&["run", "#1", "--files", "b.txt", "--", "true"]);
    assert_eq!(c, 1);
    assert!(
        err.contains("b.txt") && err.contains("cannot be read"),
        "{err}"
    );
    assert_eq!(b.color("#1", &[]), "green");
    assert_eq!(b.color("#3", &[]), "amber");
    let why = b.raw(&["why", "#3"]).1;
    assert!(why.contains("b.txt"), "{why}");
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A command that runs longer than the timeout is killed with everything it started; the check counts as
/// "could not run", not as failed. With --strict the audit then exits 1 (could not run completely).
#[test]
fn audit_timeout_kills_the_command_and_does_not_refute() {
    let b = Ledger::new(false);
    std::fs::write(b.path().join("slow.sh"), "true\n").unwrap();
    b.j(&["claim", "A"]);
    b.j(&["run", "#1", "--", "sh", "slow.sh"]);
    // now slow, with a background child that would keep the output pipe open
    std::fs::write(b.path().join("slow.sh"), "sleep 30 &\nsleep 30\n").unwrap();
    let started = std::time::Instant::now();
    let (c, out, err) = b.raw(&["audit", "--all", "--yes", "--timeout", "1s"]);
    assert!(
        started.elapsed().as_secs() < 10,
        "took {:?}",
        started.elapsed()
    );
    assert_eq!(c, 0, "{out}{err}");
    assert!(out.contains("timed out after 1s"), "{out}");
    assert!(out.contains("0 checked, 0 failed"), "{out}");
    assert_eq!(b.color("#1", &[]), "green", "not refuted");
    let (c, out, _) = b.raw(&["audit", "--all", "--yes", "--strict", "--timeout", "1s"]);
    assert_eq!(c, 1, "{out}");
    // the timeout also comes from the environment (git hook, watch)
    let o = Command::new(env!("CARGO_BIN_EXE_underpin"))
        .args(["audit", "--all", "--yes"])
        .current_dir(b.path())
        .env("UNDERPIN_AUDIT_TIMEOUT", "1s")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains("timed out after 1s"));
    // 0s: no timeout
    std::fs::write(b.path().join("slow.sh"), "sleep 1\n").unwrap();
    let (c, out, _) = b.raw(&["audit", "--all", "--yes", "--timeout", "0s"]);
    assert_eq!(c, 0);
    assert!(out.contains("1 checked, 0 failed"), "{out}");
    let (c, _, err) = b.raw(&["audit", "--timeout", "soon"]);
    assert_eq!(c, 1);
    assert!(err.contains("--timeout"), "{err}");
}
