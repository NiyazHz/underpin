//! MCP server over stdio, hand-written (no async stack needed: one process, one request after another).
//!
//! Dual-era per specification 2026-07-28 (basic/versioning):
//! - modern: every request carries `_meta["io.modelcontextprotocol/protocolVersion"]` and `clientCapabilities`;
//!   `server/discover` is required; results carry `resultType`.
//! - legacy (≤ 2025-11-25): `initialize` handshake, then requests without `_meta`.
//!
//! No tool runs commands (SPEC §4). Command evidence only comes from hook observations (`attach`).

use crate::hook::{self, AttachArgs};
use crate::model::{Channel, Exit, Extractor};
use crate::ops::{self, Ctx, OutputSpec, Reply};
use crate::store::{Error, Result};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

pub const MODERN: &str = "2026-07-28";
pub const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPS: &str = "io.modelcontextprotocol/clientCapabilities";

/// Shown by clients in the agent's system prompt (legacy `initialize` and modern `server/discover`).
pub const INSTRUCTIONS: &str = "\
underpin is an append-only ledger of claims, their evidence and their premises. Record as you work, without being asked.
What to record: facts that later steps build on, such as test results, values from external sources, causes found \
while debugging, and decisions with their reasons. Record the claim with claim (premises in `on` as #n), then back it:
- a source: cite with quote or json_path;
- a command: run it with Bash, then observations and attach @n to #n;
- a conclusion from other claims: derive.
Time-bound values: put the date in the claim and cite a dated URL (a date, tag or commit instead of `latest` or `main`) \
with expiry never. Cite a `latest` URL only with a ttl (e.g. ttl:1d); it goes stale on purpose.
attach checks only the exit code of an observation (output_same also pins the output hash). To check what a command \
printed, run it via Bash as `underpin run #n --output-contains TEXT -- <command>` (or --output-regex). \
output_contains/output_regex on attach work only if the project keeps outputs.
Before building on a claim, call status. If a reply starts with WARNING, a premise is not green: \
re-check it first (why #n, then `underpin audit --stale`), then continue.
States: green verified, amber stale/at-risk, grey unsupported, red retracted/refuted. Green means backed and \
re-checkable, not true.";

pub struct Server {
    pub here: PathBuf,
    pub author: String,
    pub now: Option<String>,
    pub archive: Option<PathBuf>,
    /// Version from `initialize` if a legacy client is connected
    legacy: Option<String>,
}

impl Server {
    pub fn new(
        here: PathBuf,
        author: String,
        now: Option<String>,
        archive: Option<PathBuf>,
    ) -> Server {
        Server {
            here,
            author,
            now,
            archive,
            legacy: None,
        }
    }

    /// Reads lines from stdin until the input ends.
    pub fn run(&mut self) -> std::io::Result<()> {
        let stdin = std::io::stdin();
        let mut out = std::io::stdout().lock();
        // Optional trace for debugging: every message in both directions as one line
        let mut trace = std::env::var_os("UNDERPIN_MCP_TRACE").and_then(|p| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .ok()
        });
        if let Some(m) = trace.as_mut() {
            // Does the client's session ID arrive? (for author claude:<session>)
            let _ = writeln!(
                m,
                "# CLAUDE_CODE_SESSION_ID={:?}",
                std::env::var("CLAUDE_CODE_SESSION_ID").ok()
            );
        }
        for line in stdin.lock().lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            if let Some(m) = trace.as_mut() {
                let _ = writeln!(m, "-> {line}");
            }
            if let Some(reply) = guarded(&line, || self.handle(&line)) {
                writeln!(out, "{reply}")?;
                out.flush()?;
                if let Some(m) = trace.as_mut() {
                    let _ = writeln!(m, "<- {reply}");
                }
            }
        }
        Ok(())
    }

    /// One JSON-RPC message; `None` for notifications.
    pub fn handle(&mut self, line: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(error_reply(
                    Value::Null,
                    -32700,
                    &format!("Parse error: {e}"),
                    None,
                ));
            }
        };
        let id = msg.get("id").cloned();
        let method = msg["method"].as_str().unwrap_or("");
        let Some(id) = id.filter(|i| !i.is_null()) else {
            return None; // notification (notifications/initialized, cancelled, …): no reply
        };
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let meta = &params["_meta"];
        if method == "initialize" {
            let wanted = params["protocolVersion"].as_str().unwrap_or("");
            let v = if LEGACY.contains(&wanted) {
                wanted
            } else {
                LEGACY[0]
            };
            self.legacy = Some(v.to_string());
            return Some(json!({ "jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": v,
                "capabilities": { "tools": {} },
                "serverInfo": server_info(),
                "instructions": INSTRUCTIONS,
            }}));
        }
        let modern = match meta.get(META_VERSION).and_then(Value::as_str) {
            Some(MODERN) => {
                if meta.get(META_CAPS).is_none() {
                    return Some(error_reply(
                        id,
                        -32602,
                        "Invalid params: _meta clientCapabilities missing",
                        None,
                    ));
                }
                true
            }
            Some(v) => {
                let mut supported = vec![MODERN];
                supported.extend(LEGACY);
                return Some(error_reply(
                    id,
                    -32022,
                    "Unsupported protocol version",
                    Some(json!({ "supported": supported, "requested": v })),
                ));
            }
            None if self.legacy.is_some() => false,
            None => {
                return Some(error_reply(
                    id,
                    -32602,
                    &format!(
                        "Invalid params: _meta[\"{META_VERSION}\"] missing (or send initialize first)"
                    ),
                    None,
                ));
            }
        };
        let result = match method {
            "server/discover" if modern => Ok(json!({
                "supportedVersions": [MODERN],
                "capabilities": { "tools": {} },
                "instructions": INSTRUCTIONS,
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => Ok(self.call(&params)),
            _ => Err((-32601, format!("Method not found: {method}"))),
        };
        Some(match result {
            Ok(mut r) => {
                if modern {
                    r["resultType"] = json!("complete");
                    r["_meta"] = json!({ "io.modelcontextprotocol/serverInfo": server_info() });
                }
                json!({ "jsonrpc": "2.0", "id": id, "result": r })
            }
            Err((code, m)) => error_reply(id, code, &m, None),
        })
    }

    /// Tool errors are results with `isError`, not protocol errors.
    fn call(&self, params: &Value) -> Value {
        let name = params["name"].as_str().unwrap_or("");
        let args = params.get("arguments").cloned().unwrap_or(json!({}));
        match self.tool(name, &args) {
            Ok(a) => {
                let structured = if a.json.is_object() {
                    a.json.clone()
                } else {
                    json!({ "result": a.json })
                };
                json!({ "content": [{ "type": "text", "text": a.text }], "structuredContent": structured, "isError": a.code != 0 })
            }
            Err(Error(m)) => {
                json!({ "content": [{ "type": "text", "text": format!("underpin: {m}") }], "isError": true })
            }
        }
    }

    fn tool(&self, name: &str, a: &Value) -> Result<Reply> {
        let ctx = Ctx::open(
            &self.here,
            self.author.clone(),
            Channel::Mcp,
            self.now.clone(),
            self.archive.clone(),
        )?;
        let s = |k: &str| a[k].as_str().map(String::from);
        let required = |k: &str| s(k).ok_or_else(|| Error(format!("argument `{k}` missing")));
        let list = |k: &str| -> Vec<String> {
            a[k].as_array()
                .map(|v| {
                    v.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let checker = || ops::parse_checker(a["checker"].as_str().unwrap_or("unknown"));
        match name {
            "claim" => ops::claim(
                &ctx,
                required("text")?,
                &list("on"),
                s("topic"),
                a["strict"] == true,
            ),
            "cite" => {
                let x = match (s("quote"), s("json_path")) {
                    (Some(text), None) => Extractor::Quote { text },
                    (None, Some(path)) => {
                        let buckets: Vec<f64> = match &a["buckets"] {
                            Value::Null => vec![],
                            Value::Array(v) => v
                                .iter()
                                .map(|x| {
                                    x.as_f64().ok_or_else(|| {
                                        Error(format!("`buckets`: numbers only, not {x}"))
                                    })
                                })
                                .collect::<Result<_>>()?,
                            v => {
                                return Err(Error(format!(
                                    "`buckets`: a list of numbers, not {v}"
                                )));
                            }
                        };
                        Extractor::Json {
                            path,
                            buckets: (!buckets.is_empty()).then_some(buckets),
                            date_only: a["date_only"] == true,
                        }
                    }
                    _ => {
                        return Err(Error("give exactly one of `quote` or `json_path`".into()));
                    }
                };
                ops::cite(
                    &ctx,
                    &required("claim")?,
                    required("url")?,
                    x,
                    s("expiry"),
                    checker()?,
                )
            }
            "derive" => ops::derive(
                &ctx,
                &required("claim")?,
                required("rule")?,
                s("expiry"),
                a["strict"] == true,
            ),
            "observations" => {
                let limit = match &a["limit"] {
                    Value::Null => 20,
                    Value::Number(n) => whole_i32(n)
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(|| Error(format!("`limit`: a whole number ≥ 0, not {n}")))?,
                    v => return Err(Error(format!("`limit`: a whole number ≥ 0, not {v}"))),
                };
                hook::observations(&ctx, limit)
            }
            "attach" => {
                let exit = match &a["exit"] {
                    Value::Null => Exit::Code(0),
                    Value::Number(n) => Exit::Code(whole_i32(n).ok_or_else(|| {
                        Error(format!("`exit`: a whole number or \"nonzero\", not {n}"))
                    })?),
                    Value::String(t) => ops::parse_exit(t)?,
                    v => {
                        return Err(Error(format!(
                            "`exit`: a whole number or \"nonzero\", not {v}"
                        )));
                    }
                };
                let args = AttachArgs {
                    observation: required("observation")?,
                    claim: required("claim")?,
                    exit,
                    files: list("files"),
                    expiry: s("expiry"),
                    checker: checker()?,
                    output: OutputSpec::from_options(
                        s("output_contains"),
                        s("output_regex"),
                        a["output_same"] == true,
                    )?,
                };
                hook::attach(&ctx, args)
            }
            "retract" => ops::retract(&ctx, &required("object")?, required("reason")?),
            "status" => ops::status(&ctx, s("claim").as_deref()),
            "why" => ops::why(&ctx, &required("claim")?),
            _ => Err(Error(format!("unknown tool: {name}"))),
        }
    }
}

/// Runs the handler for one message; a panic becomes a JSON-RPC error (-32603) for this request instead of
/// ending the server. The panic message also goes to stderr (Rust's default hook).
fn guarded(line: &str, handle: impl FnOnce() -> Option<Value>) -> Option<Value> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(handle)) {
        Ok(reply) => reply,
        Err(p) => {
            let id = serde_json::from_str::<Value>(line)
                .ok()
                .and_then(|m| m.get("id").cloned())
                .filter(|i| !i.is_null())?;
            let what = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            Some(error_reply(
                id,
                -32603,
                &format!("Internal error (underpin panicked): {what}"),
                None,
            ))
        }
    }
}

/// An integer-valued JSON number (1 or 1.0) in the range of i32; `None` for 1.5, 1e10 and the like.
fn whole_i32(n: &serde_json::Number) -> Option<i32> {
    match n.as_i64() {
        Some(i) => i32::try_from(i).ok(),
        None => n
            .as_f64()
            .filter(|f| f.fract() == 0.0 && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(f))
            .map(|f| f as i32),
    }
}

fn server_info() -> Value {
    json!({ "name": "underpin", "version": env!("CARGO_PKG_VERSION") })
}

fn error_reply(id: Value, code: i64, m: &str, data: Option<Value>) -> Value {
    let mut e = json!({ "code": code, "message": m });
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": e })
}

fn tools() -> Value {
    let s = |d: &str| json!({ "type": "string", "description": d });
    let checker = json!({ "type": "string", "enum": ["self", "other", "unknown"], "description": "Who wrote the check? Only recorded." });
    let expiry = s("never | ttl:<n>[dhms] | until:<YYYY-MM-DD> | files (attach only)");
    let strict =
        json!({ "type": "boolean", "description": "do not record if a premise is not green" });
    json!([
        { "name": "claim", "description": "Record a claim. Returns #n.",
          "inputSchema": { "type": "object", "required": ["text"], "properties": {
            "text": s("The claim"), "on": { "type": "array", "items": { "type": "string" }, "description": "Premises as #n" }, "topic": s("Topic (free tag)"),
            "strict": strict } } },
        { "name": "cite", "description": "Fetch a source and record it as evidence. underpin fetches and extracts itself; rejected if the extractor does not apply. For values that change over time cite a dated URL (date, tag or commit in the URL) with expiry never; a `latest` URL only with a ttl.",
          "inputSchema": { "type": "object", "required": ["claim", "url"], "properties": {
            "claim": s("#n"), "url": s("http(s) URL"), "quote": s("verbatim quote in the content"),
            "json_path": s("JSON path such as .tag_name or .[0].commit.committer.date"),
            "buckets": { "type": "array", "items": { "type": "number" }, "description": "map a number to an interval, e.g. [1000,5000,20000]" },
            "date_only": { "type": "boolean", "description": "cut an ISO timestamp down to the date" },
            "expiry": expiry, "checker": checker } } },
        { "name": "derive", "description": "Record derivation evidence for a claim with premises.",
          "inputSchema": { "type": "object", "required": ["claim", "rule"], "properties": { "claim": s("#n"), "rule": s("Why does the claim follow from its premises?"), "expiry": s("default never; until:<YYYY-MM-DD> for claims that become false with time"),
            "strict": strict } } },
        { "name": "observations", "description": "Bash commands observed by the hook (newest last) as @n with exit code; outputs are not shown. Attach one to a claim with attach.",
          "inputSchema": { "type": "object", "properties": { "limit": { "type": "integer", "description": "default 20" } } } },
        { "name": "attach", "description": "Attach observation @n as command evidence to claim #n. Checks the exit code (default 0; for negative claims a number or \"nonzero\"). output_same pins the output hash. output_contains/output_regex need the project's output cache (init --keep-outputs); otherwise check output via Bash with `underpin run #n --output-contains TEXT -- <command>`.",
          "inputSchema": { "type": "object", "required": ["observation", "claim"], "properties": {
            "observation": s("@n"), "claim": s("#n"), "exit": { "type": ["integer", "string"], "description": "expected exit, default 0" },
            "files": { "type": "array", "items": { "type": "string" }, "description": "file patterns; the evidence goes stale when they change" },
            "output_contains": s("output (stdout + stderr) must contain this text"),
            "output_regex": s("output must match this pattern (^ and $ per line)"),
            "output_same": { "type": "boolean", "description": "output must stay the same (hash)" },
            "expiry": expiry, "checker": checker } } },
        { "name": "retract", "description": "Retract a claim or a piece of evidence. Reports all claims whose state changes.",
          "inputSchema": { "type": "object", "required": ["object", "reason"], "properties": { "object": s("#n"), "reason": s("Reason") } } },
        { "name": "status", "description": "States of all claims or of one claim.",
          "inputSchema": { "type": "object", "properties": { "claim": s("#n (optional)") } } },
        { "name": "why", "description": "Explains a state down to its cause.",
          "inputSchema": { "type": "object", "required": ["claim"], "properties": { "claim": s("#n") } } }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panicking_request_becomes_an_error_reply() {
        let r = guarded(r#"{"jsonrpc":"2.0","id":7,"method":"x"}"#, || {
            panic!("boom")
        })
        .unwrap();
        assert_eq!(r["id"], 7);
        assert_eq!(r["error"]["code"], -32603);
        assert!(
            r["error"]["message"].as_str().unwrap().contains("boom"),
            "{r}"
        );
        // a notification gets no reply, even if it panics
        assert_eq!(
            guarded(r#"{"jsonrpc":"2.0","method":"x"}"#, || panic!("boom")),
            None
        );
        assert_eq!(guarded("{}", || Some(json!(1))), Some(json!(1)));
    }
}
