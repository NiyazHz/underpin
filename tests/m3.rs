//! Akzeptanzkriterien M3: Hook-Beobachtungen, attach, MCP-Server (Protokoll beider Ären).
//! Der Test mit echtem Client (Claude Code) steht in docs/SPIKE-hooks.md.

use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn quipu(dir: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_quipu"))
        .args(args)
        .current_dir(dir)
        .env("QUIPU_AUTOR", "test")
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
    let (c, out, err) = quipu(dir, &a, "");
    assert_eq!(c, 0, "{args:?}: {err}");
    serde_json::from_str(out.trim()).unwrap()
}

fn buch() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(quipu(d.path(), &["init"], "").0, 0);
    d
}

fn hook_eingabe(dir: &Path, ereignis: &str, befehl: &str, extra: Value) -> String {
    let mut p = json!({ "session_id": "sitzung-1234567890", "cwd": dir, "hook_event_name": ereignis, "tool_name": "Bash",
                        "tool_input": { "command": befehl }, "tool_use_id": "toolu_1" });
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    p.to_string()
}

#[test]
fn hook_bucht_beobachtungen_und_attach_macht_belege() {
    let d = buch();
    let ok = hook_eingabe(
        d.path(),
        "PostToolUse",
        "cargo test",
        json!({ "tool_response": { "stdout": "ok", "stderr": "", "interrupted": false, "isImage": false } }),
    );
    let (c, out, _) = quipu(d.path(), &["hook"], &ok);
    assert_eq!(
        (c, out.as_str()),
        (0, ""),
        "Hook schreibt ohne Ergebnis nichts auf stdout"
    );
    let fehl = hook_eingabe(
        d.path(),
        "PostToolUseFailure",
        "ls fehlt",
        json!({ "error": "Exit code 2\nls: fehlt: No such file", "is_interrupt": false }),
    );
    quipu(d.path(), &["hook"], &fehl);
    let ohne_code = hook_eingabe(
        d.path(),
        "PostToolUseFailure",
        "kaputt",
        json!({ "error": "spawn failed" }),
    );
    quipu(d.path(), &["hook"], &ohne_code);
    quipu(
        d.path(),
        &["hook"],
        &hook_eingabe(
            d.path(),
            "PostToolUse",
            "quipu status",
            json!({ "tool_response": {} }),
        ),
    );
    let b = j(d.path(), &["beobachtungen"]);
    let exits: Vec<Value> = b
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["exit"].clone())
        .collect();
    assert_eq!(
        exits,
        vec![json!(0), json!(2), Value::Null],
        "eigene quipu-Aufrufe werden nicht beobachtet: {b}"
    );
    let a = format!("#{}", j(d.path(), &["claim", "Tests laufen"])["nr"]);
    assert_eq!(j(d.path(), &["attach", "@1", &a])["ok"], true);
    let n = format!("#{}", j(d.path(), &["claim", "Datei fehlt"])["nr"]);
    assert_eq!(
        j(d.path(), &["attach", "@2", &n, "--exit", "ungleich0"])["ok"],
        true
    );
    assert_eq!(
        j(d.path(), &["attach", "@3", &n])["ok"],
        false,
        "unbekannter Exit passt zu nichts"
    );
    // attach bucht mit erfasst_durch=hook, audit führt ohne Allowlist nicht aus
    let log = std::fs::read_to_string(d.path().join(".quipu/log.jsonl")).unwrap();
    assert!(
        log.lines()
            .any(|l| l.contains("\"anheften\"") && l.contains("\"erfasst_durch\":\"hook\""))
    );
    assert_eq!(j(d.path(), &["audit", "--alle", "--ja"])["geprueft"], 0);
    // fsck kennt die neuen Ereignisse
    assert_eq!(quipu(d.path(), &["fsck"], "").0, 0);
}

#[test]
fn hook_ohne_buch_und_mit_unsinn_stoert_nie() {
    let d = tempfile::tempdir().unwrap();
    let (c, out, _) = quipu(
        d.path(),
        &["hook"],
        &hook_eingabe(d.path(), "PostToolUse", "ls", json!({})),
    );
    assert_eq!((c, out.as_str()), (0, ""));
    let (c, out, _) = quipu(d.path(), &["hook"], "kein json");
    assert_eq!((c, out.as_str()), (0, ""));
}

#[test]
fn stop_hook_meldet_nicht_gruene_aussagen_der_sitzung() {
    let d = buch();
    j(
        d.path(),
        &[
            "--autor",
            "claude:sitzung-",
            "claim",
            "unbelegt aus dieser Sitzung",
        ],
    );
    j(d.path(), &["claim", "von jemand anderem"]);
    let stop =
        json!({ "session_id": "sitzung-1234567890", "cwd": d.path(), "hook_event_name": "Stop" })
            .to_string();
    let (c, out, _) = quipu(d.path(), &["hook"], &stop);
    assert_eq!(c, 0);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    let m = v["systemMessage"].as_str().unwrap();
    assert!(
        m.contains("unbelegt aus dieser Sitzung") && !m.contains("jemand anderem"),
        "{m}"
    );
}

fn mcp(dir: &Path, nachrichten: &[Value]) -> Vec<Value> {
    let eingabe: String = nachrichten.iter().map(|n| n.to_string() + "\n").collect();
    let (c, out, err) = quipu(dir, &["mcp"], &eingabe);
    assert_eq!(c, 0, "{err}");
    out.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn meta() -> Value {
    json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} })
}

#[test]
fn mcp_modern_discover_und_werkzeuge() {
    let d = buch();
    let r = mcp(
        d.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": { "_meta": meta() } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": { "_meta": meta() } }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "_meta": meta(), "name": "claim", "arguments": { "text": "über MCP" } } }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "_meta": meta(), "name": "status", "arguments": {} } }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "_meta": meta(), "name": "run", "arguments": {} } }),
            json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/list", "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "1900-01-01", "io.modelcontextprotocol/clientCapabilities": {} } } }),
            json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/list", "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } }),
        ],
    );
    assert_eq!(r.len(), 8, "Benachrichtigung ohne Antwort");
    assert_eq!(r[0]["result"]["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(r[0]["result"]["resultType"], "complete");
    let namen: Vec<&str> = r[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(
        !namen.contains(&"run"),
        "kein Werkzeug führt Befehle aus: {namen:?}"
    );
    assert_eq!(r[2]["result"]["isError"], false, "{}", r[2]);
    assert_eq!(r[2]["result"]["structuredContent"]["nr"], 1);
    assert_eq!(
        r[3]["result"]["structuredContent"]["ergebnis"][0]["farbe"],
        "grau"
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
        "ohne _meta und ohne initialize"
    );
    assert_eq!(r[7]["error"]["code"], -32602, "clientCapabilities fehlt");
    // Buchung über MCP trägt den Kanal mcp
    let log = std::fs::read_to_string(d.path().join(".quipu/log.jsonl")).unwrap();
    assert!(log.contains("\"erfasst_durch\":\"mcp\""));
}

#[test]
fn mcp_legacy_initialize() {
    let d = buch();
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
        "legacy ohne resultType"
    );
    assert_eq!(
        r[2]["result"]["protocolVersion"], "2025-11-25",
        "unbekannte Version ⇒ neueste Legacy-Version"
    );
    assert_eq!(r[3]["result"], json!({}));
}
