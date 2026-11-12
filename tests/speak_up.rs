//! Acceptance v0.2b (docs/dev/SPEC-v0.2b.md): SessionStart, warning, audit hooks, output matching, init --claude.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Child process that is also killed when an assert fails (otherwise serve/watch keep running).
struct Child(std::process::Child);

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const BIN: &str = env!("CARGO_BIN_EXE_underpin");

/// Runs with its own HOME and CLAUDE_CONFIG_DIR (never the real ones).
struct Env {
    _t: tempfile::TempDir,
    home: PathBuf,
    config: PathBuf,
}

impl Env {
    fn new() -> Env {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let config = t.path().join("claude-config");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(home.join(".claude/settings.json"), "{\"global\": true}\n").unwrap();
        std::fs::write(config.join("settings.json"), "{\"config\": true}\n").unwrap();
        Env {
            _t: t,
            home,
            config,
        }
    }

    fn cmd(&self, dir: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(dir)
            .env("HOME", &self.home)
            .env("CLAUDE_CONFIG_DIR", &self.config)
            .env("UNDERPIN_AUTHOR", "test")
            .env_remove("UNDERPIN_NOW")
            .env_remove("UNDERPIN_ARCHIVE")
            .env_remove("CLAUDE_CODE_SESSION_ID");
        c
    }

    fn raw(&self, dir: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
        let mut c = self
            .cmd(dir, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into(),
            String::from_utf8_lossy(&o.stderr).into(),
        )
    }

    fn ok(&self, dir: &Path, args: &[&str]) -> String {
        let (c, out, err) = self.raw(dir, args, "");
        assert_eq!(c, 0, "{args:?}: {out}{err}");
        out
    }

    fn j(&self, dir: &Path, args: &[&str]) -> Value {
        let mut a = vec!["--json"];
        a.extend_from_slice(args);
        serde_json::from_str(self.ok(dir, &a).trim()).unwrap()
    }

    fn ledger(&self, name: &str) -> PathBuf {
        let d = self.home.join(name);
        std::fs::create_dir_all(&d).unwrap();
        self.ok(&d, &["init"]);
        d
    }

    fn global_unchanged(&self) {
        assert_eq!(
            std::fs::read_to_string(self.home.join(".claude/settings.json")).unwrap(),
            "{\"global\": true}\n"
        );
        assert_eq!(
            std::fs::read_to_string(self.config.join("settings.json")).unwrap(),
            "{\"config\": true}\n"
        );
        let n = |p: &Path| std::fs::read_dir(p).unwrap().count();
        assert_eq!((n(&self.home.join(".claude")), n(&self.config)), (1, 1));
    }
}

fn nr(v: &Value) -> String {
    format!("#{}", v["nr"])
}

fn log(d: &Path) -> Vec<u8> {
    std::fs::read(d.join(".underpin/log.jsonl")).unwrap()
}

fn color(u: &Env, d: &Path, r: &str) -> String {
    u.j(d, &["status", r])[0]["color"].as_str().unwrap().into()
}

fn session_start(u: &Env, d: &Path) -> String {
    let p = json!({ "session_id": "s-1234567890", "cwd": d, "hook_event_name": "SessionStart", "source": "startup" });
    let (c, out, err) = u.raw(d, &["hook"], &p.to_string());
    assert_eq!(c, 0, "{err}");
    if out.trim().is_empty() {
        return String::new();
    }
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .into()
}

/// The one line for the human (systemMessage) at session start, if any.
fn session_notice(u: &Env, d: &Path) -> Option<String> {
    let p = json!({ "session_id": "s-1234567890", "cwd": d, "hook_event_name": "SessionStart", "source": "startup" });
    let (_, out, _) = u.raw(d, &["hook"], &p.to_string());
    let v: Value = serde_json::from_str(out.trim()).ok()?;
    v["systemMessage"].as_str().map(String::from)
}

/// Ledger with green (#1), red/refuted (#3), grey (#5), retracted (#6), stale (#7), at-risk (#9).
fn mixed_ledger(u: &Env) -> PathBuf {
    let d = u.ledger("mixed");
    std::fs::write(d.join("a.txt"), "one").unwrap();
    let green = nr(&u.j(&d, &["claim", "always true"]));
    u.ok(&d, &["run", &green, "--", "true"]);
    let red = nr(&u.j(&d, &["claim", "backed wrongly"]));
    u.ok(&d, &["run", &red, "--", "false"]);
    u.j(&d, &["claim", "grey without evidence"]);
    let st = nr(&u.j(&d, &["claim", "withdrawn"]));
    u.ok(&d, &["retract", &st, "--reason", "whatever"]);
    let f = nr(&u.j(&d, &["claim", "a.txt is not empty"]));
    u.ok(
        &d,
        &["run", &f, "--files", "a.txt", "--", "test", "-s", "a.txt"],
    );
    let g = nr(&u.j(&d, &["claim", "follows from a.txt", "--on", &f]));
    u.ok(&d, &["derive", &g, "--rule", "follows"]);
    std::fs::write(d.join("a.txt"), "two").unwrap();
    assert_eq!(
        [&green, &red, &st, &f, &g].map(|s| s.as_str()),
        ["#1", "#3", "#6", "#7", "#9"]
    );
    d
}

// ---------- 1 SessionStart ----------

#[test]
fn session_start_shows_red_stale_at_risk() {
    let u = Env::new();
    let d = mixed_ledger(&u);
    let t = session_start(&u, &d);
    let z: Vec<&str> = t.lines().collect();
    assert_eq!(z.len(), 5, "{t}");
    assert!(
        z[0].starts_with("underpin: 1 refuted, 1 stale, 1 at-risk"),
        "{t}"
    );
    assert!(z[1].starts_with("#3 red [refuted]"), "{t}");
    assert!(z[2].starts_with("#7 amber [stale]"), "{t}");
    assert!(z[3].starts_with("#9 amber [at-risk]"), "{t}");
    assert!(
        z[4].contains("underpin why") && z[4].contains("underpin audit"),
        "{t}"
    );
    assert!(!t.contains("grey without") && !t.contains("withdrawn") && !t.contains("always true"));
    assert_eq!(
        session_notice(&u, &d).as_deref(),
        Some("underpin: 1 refuted, 1 stale, 1 at risk – run `underpin status`")
    );
}

#[test]
fn session_start_limited_and_empty_when_green() {
    let u = Env::new();
    let d = u.ledger("many");
    std::fs::write(d.join("a.txt"), "one").unwrap();
    u.ok(&d, &["claim", "base"]);
    u.ok(
        &d,
        &["run", "#1", "--files", "a.txt", "--", "test", "-s", "a.txt"],
    );
    let long = "x".repeat(300);
    for i in 0..100 {
        u.ok(
            &d,
            &["claim", &format!("conclusion {i} {long}"), "--on", "#1"],
        );
    }
    assert_eq!(session_start(&u, &d), "", "all grey/green: empty");
    assert_eq!(session_notice(&u, &d), None);
    std::fs::write(d.join("a.txt"), "two").unwrap();
    let t = session_start(&u, &d);
    assert!(t.lines().count() <= 15, "{t}");
    assert!(
        t.chars().count() <= 2000,
        "{} characters",
        t.chars().count()
    );
    assert!(
        t.contains("1 stale, 100 at-risk") && t.contains("… and 89 more"),
        "{t}"
    );
    assert_eq!(
        session_notice(&u, &d).as_deref(),
        Some("underpin: 1 stale, 100 at risk – run `underpin status`"),
        "zero counts are left out"
    );

    let g = u.ledger("green");
    u.ok(&g, &["claim", "x"]);
    u.ok(&g, &["run", "#1", "--", "true"]);
    assert_eq!(session_start(&u, &g), "");
    let empty = u.home.join("no-ledger");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(session_start(&u, &empty), "");
}

// ---------- 2 Warning ----------

#[test]
fn warning_on_shaky_premises_cli() {
    let u = Env::new();
    let d = mixed_ledger(&u);
    let t = u.ok(&d, &["claim", "on green", "--on", "#1"]);
    assert!(!t.contains("WARNING"), "{t}");
    let t = u.ok(&d, &["claim", "on stale", "--on", "#7"]);
    assert!(
        t.starts_with("WARNING: builds on premises that are not green"),
        "{t}"
    );
    assert!(
        t.contains("#7")
            && t.contains("files changed since")
            && t.contains("Suggestion: re-check first"),
        "{t}"
    );
    assert!(t.contains("#12"), "recorded anyway: {t}");
    let v = u.j(&d, &["claim", "on red", "--on", "#3"]);
    assert!(v["warning"]["premises"][0]["nr"] == 3, "{v}");

    let before = log(&d);
    let (c, out, _) = u.raw(&d, &["claim", "strict", "--on", "#3", "--strict"], "");
    assert_eq!(c, 2, "{out}");
    assert!(
        out.contains("WARNING") && out.contains("nothing recorded"),
        "{out}"
    );
    assert_eq!(log(&d), before);

    // derive checks the premises of the claim (#11 on green, #12 on stale, #13 on red)
    let t = u.ok(&d, &["derive", "#12", "--rule", "r"]);
    assert!(t.starts_with("WARNING"), "{t}");
    let before = log(&d);
    let (c, _, _) = u.raw(&d, &["derive", "#13", "--rule", "r", "--strict"], "");
    assert_eq!(c, 2);
    assert_eq!(log(&d), before);
    let t = u.ok(&d, &["derive", "#11", "--rule", "r"]);
    assert!(!t.contains("WARNING"), "on green: {t}");
}

fn mcp(u: &Env, d: &Path, calls: &[(&str, Value)]) -> Vec<Value> {
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} });
    let input: String = calls
        .iter()
        .enumerate()
        .map(|(i, (n, a))| {
            json!({ "jsonrpc": "2.0", "id": i + 1, "method": "tools/call", "params": { "_meta": meta, "name": n, "arguments": a } })
                .to_string()
                + "\n"
        })
        .collect();
    let (c, out, err) = u.raw(d, &["mcp"], &input);
    assert_eq!(c, 0, "{err}");
    out.lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["result"].clone())
        .collect()
}

#[test]
fn warning_via_mcp() {
    let u = Env::new();
    let d = mixed_ledger(&u);
    let r = mcp(
        &u,
        &d,
        &[("claim", json!({ "text": "via MCP", "on": ["#7"] }))],
    );
    assert_eq!(r[0]["isError"], false);
    assert!(
        r[0]["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("WARNING"),
        "{}",
        r[0]
    );
    assert!(r[0]["structuredContent"]["warning"].is_object());
    let before = log(&d);
    let r = mcp(
        &u,
        &d,
        &[
            (
                "claim",
                json!({ "text": "strict", "on": ["#7"], "strict": true }),
            ),
            (
                "derive",
                json!({ "claim": "#9", "rule": "r", "strict": true }),
            ),
        ],
    );
    assert_eq!(
        (r[0]["isError"].clone(), r[1]["isError"].clone()),
        (json!(true), json!(true)),
        "{r:?}"
    );
    assert_eq!(log(&d), before);
}

// ---------- 3 audit hooks ----------

#[test]
fn audit_allowed_only_runs_nothing_foreign() {
    let u = Env::new();
    let d = u.ledger("allowed");
    std::fs::write(d.join("a.txt"), "one").unwrap();
    u.ok(&d, &["claim", "x"]);
    u.ok(
        &d,
        &[
            "run",
            "#1",
            "--files",
            "a.txt",
            "--",
            "sh",
            "-c",
            "touch trace",
        ],
    );
    std::fs::remove_file(d.join("trace")).unwrap();
    std::fs::write(d.join("a.txt"), "two").unwrap();
    let v = u.j(&d, &["audit", "--allowed-only"]);
    assert_eq!(v["checked"], 0, "{v}");
    assert!(
        v["evidence"][0]["result"]
            .as_str()
            .unwrap()
            .contains("--allowed-only")
    );
    assert!(!d.join("trace").exists());
    // The observed form `sh -c X` is compared with the words of X
    std::fs::write(d.join(".underpin/allow"), "touch *\n").unwrap();
    assert_eq!(u.j(&d, &["audit", "--allowed-only"])["checked"], 1);
    assert!(d.join("trace").exists());
}

fn git(d: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(d)
        .env("UNDERPIN", BIN)
        .env("UNDERPIN_AUTHOR", "test")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

/// Git repository with a ledger in `project/`; one piece of evidence checks via allowlist whether value.txt contains "30".
fn git_project(u: &Env) -> (PathBuf, PathBuf) {
    let repo = u.home.join("repo");
    let d = repo.join("project");
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(git(&repo, &["init", "-q"]).0, 0);
    u.ok(&d, &["init"]);
    std::fs::write(d.join("value.txt"), "30\n").unwrap();
    std::fs::write(d.join("check.sh"), "grep -qx 30 value.txt\n").unwrap();
    std::fs::write(d.join(".underpin/allow"), "sh check.sh\n").unwrap();
    u.ok(&d, &["claim", "the limit is 30"]);
    u.ok(
        &d,
        &["run", "#1", "--files", "value.txt", "--", "sh", "check.sh"],
    );
    assert_eq!(git(&repo, &["add", "-A"]).0, 0);
    assert_eq!(git(&repo, &["commit", "-qm", "start"]).0, 0);
    (repo, d)
}

#[test]
fn install_git_creates_replaces_own_leaves_foreign() {
    let u = Env::new();
    let (repo, d) = git_project(&u);
    let hook = repo.join(".git/hooks/pre-commit");
    let t = u.ok(&d, &["hooks", "install-git"]);
    assert!(t.contains("created"), "{t}");
    let s = std::fs::read_to_string(&hook).unwrap();
    assert!(
        s.contains("# underpin-pre-commit") && s.contains("'project'"),
        "{s}"
    );
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&hook).unwrap().permissions().mode() & 0o111,
        0o111
    );
    assert!(
        u.ok(&d, &["hooks", "install-git", "--block"])
            .contains("replaced")
    );
    std::fs::write(&hook, "#!/bin/sh\necho foreign\n").unwrap();
    let (c, _, err) = u.raw(&d, &["hooks", "install-git"], "");
    assert_eq!(c, 1);
    assert!(err.contains("not created by underpin"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&hook).unwrap(),
        "#!/bin/sh\necho foreign\n"
    );
    let outside = u.home.join("no-repo");
    std::fs::create_dir_all(&outside).unwrap();
    u.ok(&outside, &["init"]);
    let (c, _, err) = u.raw(&outside, &["hooks", "install-git"], "");
    assert!(c == 1 && err.contains("no git repository"), "{err}");
}

#[test]
fn pre_commit_reports_and_blocks_on_request() {
    let u = Env::new();
    let (repo, d) = git_project(&u);
    u.ok(&d, &["hooks", "install-git"]);
    std::fs::write(d.join("value.txt"), "50\n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "break, only reported"]);
    assert_eq!(c, 0, "{out}");
    assert!(
        out.contains("1 failed") && out.contains("committing anyway"),
        "{out}"
    );
    assert_eq!(color(&u, &d, "#1"), "red");

    u.ok(&d, &["hooks", "install-git", "--block"]);
    std::fs::write(d.join("value.txt"), "51\n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "break, blocked"]);
    assert_ne!(c, 0, "{out}");
    assert!(out.contains("commit aborted"), "{out}");
    assert_eq!(git(&repo, &["log", "--oneline"]).1.lines().count(), 2);

    std::fs::write(d.join("value.txt"), "30\n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "repaired"]);
    assert_eq!(c, 0, "{out}");
    assert_eq!(color(&u, &d, "#1"), "green");
}

/// The blocking hook fails closed: an audit that could not run (exit 1) or a missing binary blocks the commit too,
/// and the message names `git commit --no-verify`. The reporting hook lets the commit through.
#[test]
fn blocking_pre_commit_fails_closed() {
    let u = Env::new();
    let (repo, d) = git_project(&u);
    u.ok(&d, &["hooks", "install-git", "--block"]);
    let log = d.join(".underpin/log.jsonl");
    let good = std::fs::read_to_string(&log).unwrap();
    std::fs::write(&log, format!("damaged line\n{good}")).unwrap();
    std::fs::write(d.join("value.txt"), "30 \n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "audit cannot run"]);
    assert_ne!(c, 0, "{out}");
    assert!(
        out.contains("audit could not run") && out.contains("--no-verify"),
        "{out}"
    );
    let missing = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qam",
            "no binary",
        ])
        .current_dir(&repo)
        .env("UNDERPIN", "/nonexistent/underpin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&missing.stderr);
    assert!(!missing.status.success(), "{out}");
    assert!(out.contains("--no-verify"), "{out}");
    u.ok(&d, &["hooks", "install-git"]);
    let (c, out) = git(&repo, &["commit", "-qam", "reported only"]);
    assert_eq!(c, 0, "{out}");
    assert!(out.contains("audit could not run"), "{out}");
}

#[test]
fn watch_checks_after_file_change() {
    let u = Env::new();
    let (_repo, d) = git_project(&u);
    let mut child = Child(
        u.cmd(&d, &["watch", "--settle", "1s"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut out = BufReader::new(child.0.stdout.take().unwrap());
    let mut first = String::new();
    out.read_line(&mut first).unwrap();
    assert!(first.contains("1 file(s)"), "{first}");
    // Wait for watch's own report, not for the claim to turn red: the audit records its check before watch prints it.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in out.lines() {
            if tx.send(line.unwrap_or_default()).is_err() {
                break;
            }
        }
    });
    std::fs::write(d.join("value.txt"), "50\n").unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut rest = String::new();
    while !(rest.contains("change detected") && rest.contains("FAIL")) {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(line) => rest.push_str(&(line + "\n")),
            Err(_) => panic!("watch did not report the check: {rest}"),
        }
    }
    drop(child);
    assert_eq!(color(&u, &d, "#1"), "red");
}

// ---------- 4 Output matching ----------

#[test]
fn output_matching_catches_what_the_exit_misses() {
    let u = Env::new();
    let d = u.ledger("output");
    std::fs::write(d.join("value.txt"), "Total: 13.99\n").unwrap();
    let command = ["--", "cat", "value.txt"];
    let mut nrs = vec![];
    for (i, extra) in [
        vec![],
        vec!["--output-contains", "13.99"],
        vec!["--output-regex", r"^Total: 13\.99$"],
        vec!["--output-same"],
    ]
    .iter()
    .enumerate()
    {
        let a = nr(&u.j(&d, &["claim", &format!("prints 13.99 ({i})")]));
        let mut args = vec!["run", a.as_str(), "--files", "value.txt"];
        args.extend(extra.iter().copied());
        args.extend(command);
        assert_eq!(u.j(&d, &args)["ok"], true);
        nrs.push(a);
    }
    let w = u.ok(&d, &["why", &nrs[1]]);
    assert!(
        !w.contains("output contains"),
        "green: why only shows the success: {w}"
    );
    std::fs::write(d.join("value.txt"), "Total: 14.00\n").unwrap();
    let v = u.j(&d, &["audit", "--yes"]);
    assert_eq!(
        (v["checked"].clone(), v["failed"].clone()),
        (json!(4), json!(3)),
        "{v}"
    );
    let f: Vec<String> = nrs.iter().map(|n| color(&u, &d, n)).collect();
    assert_eq!(f, ["green", "red", "red", "red"]);
    let w = u.ok(&d, &["why", &nrs[1]]);
    assert!(
        w.contains("FAILED") && w.contains("output contains \"13.99\""),
        "{w}"
    );
    let a = u.ok(&d, &["audit", "--all", "--yes"]);
    assert!(a.contains("FAIL: output does not match"), "{a}");

    // The expectation does not hold when recording: rejected, nothing recorded
    let before = log(&d);
    for extra in [["--output-contains", "99.99"], ["--output-regex", "^13"]] {
        let mut args = vec!["run", "#1"];
        args.extend(extra);
        args.extend(command);
        let (c, out, _) = u.raw(&d, &args, "");
        assert_eq!(c, 2, "{out}");
        assert!(out.contains("rejected"));
    }
    let (c, _, err) = u.raw(&d, &["run", "#1", "--output-regex", "(", "--", "true"], "");
    assert!(c == 1 && err.contains("--output-regex"), "{err}");
    let (c, _, _) = u.raw(
        &d,
        &[
            "run",
            "#1",
            "--output-same",
            "--output-contains",
            "x",
            "--",
            "true",
        ],
        "",
    );
    assert_eq!(c, 1);
    assert_eq!(log(&d), before);
}

#[test]
fn objects_without_expectation_keep_their_format() {
    use underpin::model::{Exit, Object, Origin, Payload, canonical};
    let o = Object::Evidence {
        claim: "a".repeat(64),
        payload: Payload::Command {
            argv: vec!["true".into()],
            cwd: ".".into(),
            expected_exit: Exit::Code(0),
            files: vec![],
            output: None,
            merged_output: false,
        },
        expiry: "ttl:7d".into(),
        checker: Origin::Unknown,
    };
    // Same format as without output matching (keys sorted, no field `output`)
    let expected = format!(
        r#"{{"argv":["true"],"checker":"unknown","claim":"{}","cwd":".","expected_exit":{{"code":0}},"expiry":"ttl:7d","object":"evidence","type":"command"}}"#,
        "a".repeat(64)
    );
    assert_eq!(canonical(&o), expected);
}

fn bash_hook(u: &Env, d: &Path, command: &str, stdout: &str) {
    let p = json!({ "session_id": "s-1234567890", "cwd": d, "hook_event_name": "PostToolUse", "tool_name": "Bash",
        "tool_input": { "command": command }, "tool_response": { "stdout": stdout, "stderr": "", "interrupted": false } });
    assert_eq!(u.raw(d, &["hook"], &p.to_string()).0, 0);
}

fn all_files(d: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for e in std::fs::read_dir(d).unwrap().flatten() {
        if e.file_type().unwrap().is_dir() {
            v.extend(all_files(&e.path()));
        } else {
            v.push(e.path());
        }
    }
    v
}

#[test]
fn attach_without_consent_no_cache() {
    let u = Env::new();
    let d = u.ledger("no-consent");
    bash_hook(&u, &d, "python -m checkout 19.99 30", "13.99\n");
    assert!(
        !d.join(".underpin/cache").exists(),
        "nothing stored without consent"
    );
    u.ok(&d, &["claim", "prints 13.99"]);
    let (c, out, _) = u.raw(
        &d,
        &["attach", "@1", "#1", "--output-contains", "13.99"],
        "",
    );
    assert_eq!(c, 2, "{out}");
    assert!(out.contains("underpin run"), "{out}");
    // The hash is in the log: --output-same works without the cache
    assert_eq!(
        u.j(&d, &["attach", "@1", "#1", "--output-same"])["ok"],
        true
    );
}

#[test]
fn attach_with_consent_permissions_and_clear() {
    use std::os::unix::fs::PermissionsExt;
    let u = Env::new();
    let d = u.home.join("with-consent");
    std::fs::create_dir_all(&d).unwrap();
    u.ok(&d, &["init", "--claude", "--keep-outputs", "--yes"]);
    bash_hook(&u, &d, "python -m checkout 19.99 30", "13.99\n");
    let c = d.join(".underpin/cache/outputs");
    let files: Vec<PathBuf> = std::fs::read_dir(&c)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        (mode(&files[0]), mode(&c), mode(c.parent().unwrap())),
        (0o600, 0o700, 0o700)
    );
    assert_eq!(
        std::fs::read_to_string(d.join(".underpin/cache/.gitignore")).unwrap(),
        "*\n"
    );
    u.ok(&d, &["claim", "prints 13.99"]);
    let (code, out, _) = u.raw(
        &d,
        &["attach", "@1", "#1", "--output-contains", "14.00"],
        "",
    );
    assert_eq!(code, 2, "{out}");
    let v = u.j(&d, &["attach", "@1", "#1", "--output-regex", r"^13\.99$"]);
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(u.ok(&d, &["fsck"]).trim(), "ok");
    assert!(u.ok(&d, &["cache", "clear"]).contains("1 stored"));
    assert_eq!(std::fs::read_dir(&c).unwrap().count(), 0);
    // Failed observation: hash not comparable
    let p = json!({ "session_id": "s-1", "cwd": &d, "hook_event_name": "PostToolUseFailure", "tool_name": "Bash",
        "tool_input": { "command": "false" }, "error": "Exit code 1\n" });
    u.raw(&d, &["hook"], &p.to_string());
    let (code, out, _) = u.raw(
        &d,
        &["attach", "@2", "#1", "--exit", "1", "--output-same"],
        "",
    );
    assert!(code == 2 && out.contains("not comparable"), "{out}");
}

const SECRET: &str = "xyz-4711-secret";

#[test]
fn cache_never_via_serve_or_mcp() {
    let u = Env::new();
    let d = u.home.join("secret");
    std::fs::create_dir_all(&d).unwrap();
    u.ok(&d, &["init", "--claude", "--keep-outputs", "--yes"]);
    bash_hook(&u, &d, "cat token.txt", &format!("TOKEN={SECRET}\n"));
    u.ok(&d, &["claim", "the token is set"]);
    u.ok(&d, &["attach", "@1", "#1", "--output-regex", "^TOKEN="]);
    let cache = all_files(&d.join(".underpin/cache/outputs"));
    assert!(std::fs::read_to_string(&cache[0]).unwrap().contains(SECRET));
    let hash = cache[0].file_name().unwrap().to_string_lossy().to_string();

    // MCP: all tools
    let r = mcp(
        &u,
        &d,
        &[
            ("status", json!({})),
            ("why", json!({ "claim": "#1" })),
            ("observations", json!({})),
            ("claim", json!({ "text": "further", "on": ["#1"] })),
            ("derive", json!({ "claim": "#3", "rule": "r" })),
            (
                "attach",
                json!({ "observation": "@1", "claim": "#1", "output_regex": "^TOKEN=" }),
            ),
            (
                "attach",
                json!({ "observation": "@1", "claim": "#1", "output_contains": "not there" }),
            ),
            (
                "cite",
                json!({ "claim": "#1", "url": "file:///x", "quote": "x" }),
            ),
            ("retract", json!({ "object": "#3", "reason": "test" })),
        ],
    );
    assert_eq!(r.len(), 9);
    for x in &r {
        assert!(
            !x.to_string().contains(SECRET),
            "MCP returns the secret: {x}"
        );
    }
    for args in [
        vec!["show", "#2"],
        vec!["log"],
        vec!["graph", "--dot"],
        vec!["graph", "--html"],
        vec!["--json", "log"],
    ] {
        assert!(!u.ok(&d, &args).contains(SECRET), "{args:?}");
    }

    // serve: all endpoints and paths to the cache
    let mut child = Child(
        u.cmd(&d, &["serve", "--port", "0"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let port: u16 = line
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("port not found: {line}"));
    let get = |path: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut raw = vec![];
        s.read_to_end(&mut raw).unwrap();
        String::from_utf8_lossy(&raw).to_string()
    };
    let graph: Value =
        serde_json::from_str(get("/api/graph").split_once("\r\n\r\n").unwrap().1).unwrap();
    let mut paths: Vec<String> = [
        "/api/graph",
        "/api/graph?group=source",
        "/api/log?from=0",
        "/api/timeline",
    ]
    .map(String::from)
    .to_vec();
    for id in graph["nodes"]["hash"].as_array().unwrap() {
        let id = id.as_str().unwrap();
        paths.push(format!("/api/node?id={id}"));
        paths.push(format!("/api/focus?id={id}&depth=3"));
    }
    for p in [
        format!("/.underpin/cache/outputs/{hash}"),
        format!("/../.underpin/cache/outputs/{hash}"),
        format!("/%2e%2e/.underpin/cache/outputs/{hash}"),
        format!("/cache/outputs/{hash}"),
        format!("/{hash}"),
    ] {
        paths.push(p);
    }
    assert!(paths.len() > 8);
    let mut answers_200 = 0;
    for p in &paths {
        let r = get(p);
        assert!(!r.contains(SECRET), "serve returns the secret at {p}");
        answers_200 += r.starts_with("HTTP/1.1 200") as usize;
    }
    // The API paths really answer (the test is not empty); the cache paths only return the UI or 404
    assert!(
        answers_200 >= paths.len() - 5,
        "{answers_200} of {}",
        paths.len()
    );
}

// ---------- 5 init --claude ----------

fn read(p: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn init_claude_merges_and_never_touches_global() {
    let u = Env::new();
    let d = u.home.join("project");
    std::fs::create_dir_all(d.join(".claude")).unwrap();
    let old_settings = r#"{"permissions":{"allow":["Read"]},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo foreign"}]}]}}"#;
    let old_mcp = r#"{"mcpServers":{"other":{"command":"x"}}}"#;
    std::fs::write(d.join(".claude/settings.json"), old_settings).unwrap();
    std::fs::write(d.join(".mcp.json"), old_mcp).unwrap();

    let t = u.ok(&d, &["init", "--claude"]);
    assert!(
        t.contains("Nothing written") && t.contains("+ ") && t.contains("SessionStart"),
        "{t}"
    );
    assert!(!d.join(".underpin").exists());
    assert_eq!(
        std::fs::read_to_string(d.join(".claude/settings.json")).unwrap(),
        old_settings
    );
    assert_eq!(
        std::fs::read_to_string(d.join(".mcp.json")).unwrap(),
        old_mcp
    );

    u.ok(&d, &["init", "--claude", "--yes"]);
    assert!(d.join(".underpin/config.json").exists());
    let s = read(&d.join(".claude/settings.json"));
    assert_eq!(s["permissions"]["allow"], json!(["Read"]));
    assert_eq!(s["hooks"]["Stop"][0]["hooks"][0]["command"], "echo foreign");
    assert_eq!(
        s["hooks"]["Stop"][1]["hooks"][0]["command"],
        "underpin hook"
    );
    for e in ["SessionStart", "PostToolUse", "PostToolUseFailure"] {
        assert_eq!(
            s["hooks"][e][0]["hooks"][0]["command"], "underpin hook",
            "{e}"
        );
    }
    assert_eq!(s["hooks"]["PostToolUse"][0]["matcher"], "Bash");
    assert!(s["hooks"]["SessionStart"][0].get("matcher").is_none());
    let m = read(&d.join(".mcp.json"));
    assert_eq!(m["mcpServers"]["other"]["command"], "x");
    assert_eq!(
        m["mcpServers"]["underpin"],
        json!({ "type": "stdio", "command": "underpin", "args": ["mcp"] })
    );
    assert!(
        !read(&d.join(".underpin/config.json"))
            .as_object()
            .unwrap()
            .contains_key("keep_outputs")
    );

    let before = (
        std::fs::read(d.join(".claude/settings.json")).unwrap(),
        std::fs::read(d.join(".mcp.json")).unwrap(),
        log(&d),
    );
    let t = u.ok(&d, &["init", "--claude", "--yes"]);
    assert!(t.contains("nothing to do"), "{t}");
    assert_eq!(
        before,
        (
            std::fs::read(d.join(".claude/settings.json")).unwrap(),
            std::fs::read(d.join(".mcp.json")).unwrap(),
            log(&d)
        )
    );
    // --absolute registers this binary, but only where nothing is set yet
    let new = u.home.join("absolute");
    std::fs::create_dir_all(&new).unwrap();
    u.ok(&new, &["init", "--claude", "--absolute", "--yes"]);
    let bin = std::fs::canonicalize(BIN).unwrap();
    assert_eq!(
        read(&new.join(".mcp.json"))["mcpServers"]["underpin"]["command"],
        json!(bin)
    );
    u.global_unchanged();
}

#[test]
fn init_claude_rejects_global_targets() {
    let u = Env::new();
    // root = HOME
    let (c, _, err) = u.raw(&u.home, &["init", "--claude", "--yes"], "");
    assert!(c == 1 && err.contains("$HOME"), "{err}");
    assert!(!u.home.join(".underpin").exists() && !u.home.join(".mcp.json").exists());
    // root inside ~/.claude
    let inside = u.home.join(".claude/project");
    std::fs::create_dir_all(&inside).unwrap();
    let (c, _, err) = u.raw(&inside, &["init", "--claude", "--yes"], "");
    assert!(c == 1 && err.contains("global"), "{err}");
    std::fs::remove_dir(&inside).unwrap();
    // the project's .claude is CLAUDE_CONFIG_DIR
    let p = u.config.parent().unwrap().to_path_buf();
    let mut c = u.cmd(&p, &["init", "--claude", "--yes"]);
    c.env("CLAUDE_CONFIG_DIR", p.join(".claude"));
    std::fs::create_dir_all(p.join(".claude")).unwrap();
    let o = c.output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(std::fs::read_dir(p.join(".claude")).unwrap().count(), 0);
    // .claude is a link to the global configuration
    let v = u.home.join("link");
    std::fs::create_dir_all(&v).unwrap();
    std::os::unix::fs::symlink(u.home.join(".claude"), v.join(".claude")).unwrap();
    let (c, _, err) = u.raw(&v, &["init", "--claude", "--yes"], "");
    assert!(c == 1 && err.contains("global"), "{err}");
    // invalid JSON: nothing written
    let k = u.home.join("broken");
    std::fs::create_dir_all(&k).unwrap();
    std::fs::write(k.join(".mcp.json"), "{broken").unwrap();
    let (c, _, err) = u.raw(&k, &["init", "--claude", "--yes"], "");
    assert!(c == 1 && err.contains("not valid JSON"), "{err}");
    assert!(!k.join(".underpin").exists() && !k.join(".claude").exists());
    u.global_unchanged();
}
