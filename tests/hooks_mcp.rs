//! Acceptance criteria M3: hook observations, attach, MCP server (protocol of both eras).
//! The test with a real client (Claude Code) is in docs/dev/SPIKE-hooks.md.

use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn underpin(dir: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_underpin"))
        .args(args)
        .current_dir(dir)
        .env("UNDERPIN_AUTHOR", "test")
        .env_remove("CLAUDE_CODE_SESSION_ID")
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

fn j(dir: &Path, args: &[&str]) -> Value {
    let mut a = vec!["--json"];
    a.extend_from_slice(args);
    let (c, out, err) = underpin(dir, &a, "");
    assert_eq!(c, 0, "{args:?}: {err}");
    serde_json::from_str(out.trim()).unwrap()
}

fn ledger() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(underpin(d.path(), &["init"], "").0, 0);
    d
}

fn hook_input(dir: &Path, event: &str, command: &str, extra: Value) -> String {
    let mut p = json!({ "session_id": "session-1234567890", "cwd": dir, "hook_event_name": event, "tool_name": "Bash",
                        "tool_input": { "command": command }, "tool_use_id": "toolu_1" });
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    p.to_string()
}

#[test]
fn hook_records_observations_and_attach_makes_evidence() {
    let d = ledger();
    let ok = hook_input(
        d.path(),
        "PostToolUse",
        "cargo test",
        json!({ "tool_response": { "stdout": "ok", "stderr": "", "interrupted": false, "isImage": false } }),
    );
    let (c, out, _) = underpin(d.path(), &["hook"], &ok);
    assert_eq!(
        (c, out.as_str()),
        (0, ""),
        "without a result the hook writes nothing to stdout"
    );
    let fail = hook_input(
        d.path(),
        "PostToolUseFailure",
        "ls missing",
        json!({ "error": "Exit code 2\nls: missing: No such file", "is_interrupt": false }),
    );
    underpin(d.path(), &["hook"], &fail);
    let no_code = hook_input(
        d.path(),
        "PostToolUseFailure",
        "broken",
        json!({ "error": "spawn failed" }),
    );
    underpin(d.path(), &["hook"], &no_code);
    underpin(
        d.path(),
        &["hook"],
        &hook_input(
            d.path(),
            "PostToolUse",
            "underpin status",
            json!({ "tool_response": {} }),
        ),
    );
    let b = j(d.path(), &["observations"]);
    let exits: Vec<Value> = b
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["exit"].clone())
        .collect();
    assert_eq!(
        exits,
        vec![json!(0), json!(2), Value::Null],
        "underpin's own calls are not observed: {b}"
    );
    let a = format!("#{}", j(d.path(), &["claim", "tests pass"])["nr"]);
    assert_eq!(j(d.path(), &["attach", "@1", &a])["ok"], true);
    let n = format!("#{}", j(d.path(), &["claim", "file is missing"])["nr"]);
    assert_eq!(
        j(d.path(), &["attach", "@2", &n, "--exit", "nonzero"])["ok"],
        true
    );
    assert_eq!(
        j(d.path(), &["attach", "@3", &n])["ok"],
        false,
        "an unknown exit matches nothing"
    );
    // attach records with channel=hook, audit does not run it without an allowlist
    let log = std::fs::read_to_string(d.path().join(".underpin/log.jsonl")).unwrap();
    assert!(
        log.lines()
            .any(|l| l.contains("\"attach\"") && l.contains("\"channel\":\"hook\""))
    );
    assert_eq!(j(d.path(), &["audit", "--all", "--yes"])["checked"], 0);
    // fsck knows the new events
    assert_eq!(underpin(d.path(), &["fsck"], "").0, 0);
}

/// An attached command is re-run the way Claude Code ran it: in bash (not sh, which is dash on Debian and Ubuntu),
/// with stdout and stderr in one stream and the output trimmed as the hook received it. `--output-same` then holds.
#[test]
fn attached_commands_rerun_like_the_harness_ran_them() {
    let d = ledger();
    let command = "printf 'a\\n'; printf 'warn\\n' >&2; [[ 1 == 1 ]]";
    std::fs::write(d.path().join(".underpin/allow"), format!("{command}\n")).unwrap();
    // As recorded from Claude Code 2.1.310: stderr merged into stdout, trailing newline removed, stderr empty
    let ok = hook_input(
        d.path(),
        "PostToolUse",
        command,
        json!({ "tool_response": { "stdout": "a\nwarn", "stderr": "", "interrupted": false, "isImage": false } }),
    );
    underpin(d.path(), &["hook"], &ok);
    j(d.path(), &["claim", "prints a and warns"]);
    let r = j(d.path(), &["attach", "@1", "#1", "--output-same"]);
    assert_eq!(r["ok"], true, "{r}");
    let show = j(d.path(), &["show", r["hash"].as_str().unwrap()]);
    assert_eq!(show["object"]["argv"][0], "bash", "{show}");
    assert_eq!(show["object"]["merged_output"], true, "{show}");
    let a = j(d.path(), &["audit", "--all", "--allowed-only"]);
    assert_eq!(
        (a["checked"].as_u64(), a["failed"].as_u64()),
        (Some(1), Some(0)),
        "{a}"
    );
    assert_eq!(j(d.path(), &["status", "#1"])[0]["color"], "green");
}

#[test]
fn hook_without_ledger_and_with_garbage_never_disturbs() {
    let d = tempfile::tempdir().unwrap();
    let (c, out, _) = underpin(
        d.path(),
        &["hook"],
        &hook_input(d.path(), "PostToolUse", "ls", json!({})),
    );
    assert_eq!((c, out.as_str()), (0, ""));
    let (c, out, _) = underpin(d.path(), &["hook"], "not json");
    assert_eq!((c, out.as_str()), (0, ""));
}

#[test]
fn stop_hook_reports_non_green_claims_of_the_session() {
    let d = ledger();
    j(
        d.path(),
        &[
            "--author",
            "claude:session-",
            "claim",
            "unsupported from this session",
        ],
    );
    j(d.path(), &["claim", "from someone else"]);
    let stop =
        json!({ "session_id": "session-1234567890", "cwd": d.path(), "hook_event_name": "Stop" })
            .to_string();
    let (c, out, _) = underpin(d.path(), &["hook"], &stop);
    assert_eq!(c, 0);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    let m = v["systemMessage"].as_str().unwrap();
    assert!(
        m.contains("unsupported from this session") && !m.contains("someone else"),
        "{m}"
    );
    // once the session's claim is green, the Stop hook says nothing
    j(
        d.path(),
        &["--author", "claude:session-", "run", "#1", "--", "true"],
    );
    assert_eq!(underpin(d.path(), &["hook"], &stop).1.trim(), "");
}

fn mcp(dir: &Path, messages: &[Value]) -> Vec<Value> {
    let input: String = messages.iter().map(|n| n.to_string() + "\n").collect();
    let (c, out, err) = underpin(dir, &["mcp"], &input);
    assert_eq!(c, 0, "{err}");
    out.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn meta() -> Value {
    json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} })
}

#[test]
fn mcp_modern_discover_and_tools() {
    let d = ledger();
    let r = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": { "_meta": meta() } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": { "_meta": meta() } }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "_meta": meta(), "name": "claim", "arguments": { "text": "via MCP" } } }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "_meta": meta(), "name": "status", "arguments": {} } }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "_meta": meta(), "name": "run", "arguments": {} } }),
            json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/list", "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "1900-01-01", "io.modelcontextprotocol/clientCapabilities": {} } } }),
            json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/list", "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } }),
        ],
    );
    assert_eq!(r.len(), 8, "notification without reply");
    assert_eq!(r[0]["result"]["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(r[0]["result"]["resultType"], "complete");
    let names: Vec<&str> = r[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(!names.contains(&"run"), "no tool runs commands: {names:?}");
    assert_eq!(r[2]["result"]["isError"], false, "{}", r[2]);
    assert_eq!(r[2]["result"]["structuredContent"]["nr"], 1);
    assert_eq!(
        r[3]["result"]["structuredContent"]["result"][0]["color"],
        "grey"
    );
    assert_eq!(r[4]["result"]["isError"], true);
    assert_eq!(r[5]["error"]["code"], -32022);
    assert!(
        r[5]["error"]["data"]["supported"]
            .as_array()
            .unwrap()
            .contains(&json!("2025-11-25"))
    );
    assert_eq!(
        r[6]["error"]["code"], -32602,
        "without _meta and without initialize"
    );
    assert_eq!(r[7]["error"]["code"], -32602, "clientCapabilities missing");
    // A record via MCP carries the channel mcp
    let log = std::fs::read_to_string(d.path().join(".underpin/log.jsonl")).unwrap();
    assert!(log.contains("\"channel\":\"mcp\""));
}

#[test]
fn mcp_cite_refuses_local_addresses() {
    let d = ledger();
    j(d.path(), &["claim", "x"]);
    let r = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "_meta": meta(), "name": "cite", "arguments": { "claim": "#1", "url": "http://127.0.0.1:9/", "quote": "x" } } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "_meta": meta(), "name": "cite", "arguments": { "claim": "#1", "url": "http://169.254.169.254/latest", "quote": "x" } } }),
        ],
    );
    for x in &r {
        assert_eq!(x["result"]["isError"], true, "{x}");
        assert!(x.to_string().contains("local or link-local"), "{x}");
    }
}

/// An address of this machine that is not loopback (the route to a documentation address; no packet is sent).
fn non_loopback_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
}

/// Answers every request on `addr` with `response`; counts the requests.
fn raw_server(
    addr: &str,
    response: String,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::Read;
    let l = std::net::TcpListener::bind(addr).unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h = hits.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { break };
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let _ = s.write_all(response.as_bytes());
        }
    });
    (url, hits)
}

/// The guard applies to every hop: a public-looking address that redirects to 127.0.0.1 is refused,
/// and the local server is never contacted.
#[test]
fn mcp_cite_refuses_a_redirect_to_a_local_address() {
    let Some(ip) = non_loopback_ip() else {
        eprintln!("skipped: this machine has no non-loopback address");
        return;
    };
    let body = "secret local page";
    let (local, local_hits) = raw_server(
        "127.0.0.1:0",
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    );
    let (public, _) = raw_server(
        &format!("{ip}:0").replace("::", "[::]"),
        format!(
            "HTTP/1.1 302 Found\r\nLocation: {local}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ),
    );
    let d = ledger();
    j(d.path(), &["claim", "x"]);
    let r = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "_meta": meta(), "name": "cite", "arguments": { "claim": "#1", "url": format!("{public}/"), "quote": body } } }),
        ],
    );
    assert_eq!(r[0]["result"]["isError"], true, "{}", r[0]);
    assert!(r[0].to_string().contains("local or link-local"), "{}", r[0]);
    assert_eq!(
        local_hits.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the local server was contacted"
    );
    // The CLI follows the same redirect (the human chose the URL)
    let (c, out, err) = underpin(
        d.path(),
        &["cite", "#1", &format!("{public}/"), "--quote", body],
        "",
    );
    assert_eq!(c, 0, "{out}{err}");
}

/// A bad expiry (multibyte, overflow, impossible date) is a tool error; the server keeps answering.
#[test]
fn mcp_bad_expiry_is_a_tool_error_and_the_server_stays_up() {
    let d = ledger();
    j(d.path(), &["claim", "A"]);
    j(d.path(), &["claim", "B", "--on", "#1"]);
    let call = |id: u32, expiry: &str| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "_meta": meta(), "name": "derive", "arguments": { "claim": "#2", "rule": "r", "expiry": expiry } } });
    let r = mcp(
        d.path(),
        &[
            call(1, "ttl:5é"),
            call(2, "ttl:9223372036854775807d"),
            call(3, "until:2026-02-31"),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "_meta": meta(), "name": "status", "arguments": {} } }),
        ],
    );
    assert_eq!(r.len(), 4);
    for x in &r[..3] {
        assert_eq!(x["result"]["isError"], true, "{x}");
        assert!(x.to_string().contains("invalid expiry"), "{x}");
    }
    assert_eq!(r[3]["result"]["isError"], false);
}

/// Recording a retracted claim again makes it count again (documented), but not silently: the reply names who retracted
/// it, when and why. Once it counts again, recording it once more needs no warning.
#[test]
fn reclaiming_a_retracted_claim_warns_who_retracted_it() {
    let d = ledger();
    j(d.path(), &["claim", "A"]);
    j(
        d.path(),
        &[
            "--author",
            "reviewer",
            "retract",
            "#1",
            "--reason",
            "reviewer: wrong",
        ],
    );
    let call = |id: u32| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "_meta": meta(), "name": "claim", "arguments": { "text": "A" } } });
    let r = mcp(d.path(), &[call(1), call(2)]);
    let first = r[0]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        first.starts_with("WARNING: #1 was retracted on ")
            && first.contains("by reviewer: reviewer: wrong")
            && first.contains("same content as #1"),
        "{first}"
    );
    let second = r[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(!second.contains("WARNING"), "{second}");
    let cli = j(d.path(), &["claim", "B"]);
    assert!(cli.get("revives_retracted").is_none(), "{cli}");
    j(d.path(), &["retract", "#4", "--reason", "gone"]);
    let cli = j(d.path(), &["claim", "B"]);
    assert_eq!(cli["revives_retracted"]["reason"], "gone", "{cli}");
}

/// An empty or whitespace-only claim text is an error, on the command line and over MCP; nothing is recorded.
#[test]
fn empty_claim_text_is_rejected() {
    let d = ledger();
    for text in ["", "  \n\t"] {
        let (c, _, err) = underpin(d.path(), &["claim", text], "");
        assert_ne!(c, 0);
        assert!(err.contains("empty"), "{err}");
    }
    let r = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "_meta": meta(), "name": "claim", "arguments": { "text": " " } } }),
        ],
    );
    assert_eq!(r[0]["result"]["isError"], true, "{}", r[0]);
    assert_eq!(j(d.path(), &["status"]), json!([]));
}

/// `exit` as a JSON number: integer-valued numbers (1, 1.0) are that code; anything else is an error, never a silent 0.
#[test]
fn mcp_attach_exit_numbers() {
    let d = ledger();
    j(d.path(), &["claim", "the build fails"]);
    let fail = hook_input(
        d.path(),
        "PostToolUseFailure",
        "make",
        json!({ "error": "Exit code 1\nmake: *** error", "is_interrupt": false }),
    );
    underpin(d.path(), &["hook"], &fail);
    let attach = |id: u32, exit: Value| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "_meta": meta(), "name": "attach", "arguments": { "observation": "@1", "claim": "#1", "exit": exit } } });
    let r = mcp(
        d.path(),
        &[
            attach(1, json!(1.0)),
            attach(2, json!(1)),
            attach(3, json!("nonzero")),
            attach(4, json!(1.5)),
            attach(5, json!(true)),
            attach(6, json!(4294967297u64)),
            attach(7, json!([1])),
        ],
    );
    for x in &r[..3] {
        assert_eq!(x["result"]["isError"], false, "{x}");
        assert_eq!(x["result"]["structuredContent"]["ok"], true, "{x}");
    }
    for x in &r[3..] {
        assert_eq!(x["result"]["isError"], true, "{x}");
        assert!(x.to_string().contains("exit"), "{x}");
    }
}

#[test]
fn mcp_legacy_initialize() {
    let d = ledger();
    let r = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "initialize", "params": { "protocolVersion": "2099-01-01" } }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "ping" }),
        ],
    );
    assert_eq!(r[0]["result"]["protocolVersion"], "2025-06-18");
    assert!(r[1]["result"]["tools"].is_array());
    assert!(
        r[1]["result"].get("resultType").is_none(),
        "legacy without resultType"
    );
    assert_eq!(
        r[2]["result"]["protocolVersion"], "2025-11-25",
        "unknown version ⇒ newest legacy version"
    );
    assert_eq!(r[3]["result"], json!({}));
}

#[test]
fn mcp_instructions_in_both_protocol_variants() {
    let d = ledger();
    let modern = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": { "_meta": meta() } }),
        ],
    );
    let legacy = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } }),
        ],
    );
    let m = modern[0]["result"]["instructions"].as_str().unwrap();
    assert_eq!(legacy[0]["result"]["instructions"].as_str(), Some(m));
    assert!(m.lines().count() <= 15, "{m}");
    for part in [
        "without being asked",
        "dated URL",
        "only with a ttl",
        "attach checks only the exit code",
        "underpin run #n --output-contains",
        "call status",
        "WARNING",
    ] {
        assert!(m.contains(part), "missing {part:?}: {m}");
    }
}

#[test]
fn session_start_hints_when_commands_but_no_claims() {
    let d = ledger();
    let start = json!({ "session_id": "session-1234567890", "cwd": d.path(), "hook_event_name": "SessionStart", "source": "startup" }).to_string();
    assert_eq!(
        underpin(d.path(), &["hook"], &start).1.trim(),
        "",
        "empty ledger: silent"
    );
    for c in ["ls", "cargo test"] {
        let p = hook_input(
            d.path(),
            "PostToolUse",
            c,
            json!({ "tool_response": { "stdout": "ok", "stderr": "" } }),
        );
        underpin(d.path(), &["hook"], &p);
    }
    let out = underpin(d.path(), &["hook"], &start).1;
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    let t = v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert_eq!(t.lines().count(), 1, "{t}");
    assert!(
        t.contains("2 commands observed, no claims recorded yet"),
        "{t}"
    );
    assert!(
        v.get("systemMessage").is_none(),
        "a hint for the agent, nothing for the human"
    );
    j(d.path(), &["claim", "x"]);
    assert_eq!(
        underpin(d.path(), &["hook"], &start).1.trim(),
        "",
        "gone with the first claim"
    );
}

#[test]
fn hook_does_not_wait_for_a_slow_audit() {
    let d = ledger();
    // fast when recorded, slow (3 s) once the file `slow` exists
    std::fs::write(
        d.path().join("check.sh"),
        "if [ -f slow ]; then touch started; sleep 3; fi\n",
    )
    .unwrap();
    j(d.path(), &["claim", "The check passes"]);
    j(d.path(), &["run", "#1", "--", "sh", "check.sh"]);
    std::fs::write(d.path().join("slow"), "").unwrap();
    let audit = Command::new(env!("CARGO_BIN_EXE_underpin"))
        .args(["audit", "--all", "--yes"])
        .current_dir(d.path())
        .env("UNDERPIN_AUTHOR", "test")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let t = std::time::Instant::now();
    while !d.path().join("started").exists() {
        assert!(
            t.elapsed().as_secs() < 10,
            "the audit did not start the check"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let t = std::time::Instant::now();
    let input = hook_input(
        d.path(),
        "PostToolUse",
        "cargo build",
        json!({ "tool_response": { "stdout": "", "stderr": "", "interrupted": false, "isImage": false } }),
    );
    assert_eq!(underpin(d.path(), &["hook"], &input).0, 0);
    let waited = t.elapsed();
    assert!(
        waited.as_millis() < 1500,
        "the hook waited {waited:?} for the audit"
    );
    let o = audit.wait_with_output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("1 checked, 0 failed"), "{out}");
    // the check comes after the observation that was appended while it ran; the log stays consistent
    let log = j(d.path(), &["log"]);
    let kinds: Vec<&str> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|z| z["event"]["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["record", "record", "check", "observation", "check"],
        "{log}"
    );
    let times: Vec<&str> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|z| z["time"].as_str().unwrap())
        .collect();
    assert!(times.is_sorted(), "times in log order: {times:?}");
    assert_eq!(underpin(d.path(), &["fsck"], "").0, 0);
}
