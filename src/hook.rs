//! Claude Code hooks and observations: the harness reports executed Bash commands, underpin records them as
//! `observation`; `attach` turns one into command evidence. See docs/dev/SPIKE-hooks.md.

use crate::check::{self, Fetch};
use crate::eval::Color;
use crate::model::{Channel, Event, Exit, Hash, Object, Origin, Payload, hash_bytes};
use crate::ops::{
    Ctx, OutputSpec, Reply, claim_json, claim_line, claim_ref, parse_expiry, record_nr, rejected,
    states,
};
use crate::store::{self, Error, Ledger, Result};
use crate::time;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn author_from_session(session: Option<&str>) -> String {
    match session {
        Some(s) => format!("claude:{}", s.chars().take(8).collect::<String>()),
        None => "claude".into(),
    }
}

/// Handles a hook input (SessionStart, PostToolUse, PostToolUseFailure, Stop). Optionally returns JSON for stdout.
/// Without a ledger in cwd nothing happens.
pub fn hook(payload: &Value) -> Result<Option<Value>> {
    let cwd = match payload["cwd"].as_str() {
        Some(c) => PathBuf::from(c),
        None => std::env::current_dir()?,
    };
    let Some(root) = store::find_root(&cwd) else {
        return Ok(None);
    };
    let session = payload["session_id"].as_str().map(String::from);
    let event = payload["hook_event_name"].as_str().unwrap_or("");
    if event == "Stop" {
        return stop_report(&root, session.as_deref());
    }
    if event == "SessionStart" {
        let b = Ledger::open(&root)?;
        return Ok(session_start(&b, time::now_secs()).map(|s| {
            let mut v = json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": s.context } });
            // additionalContext reaches only the agent; the human sees systemMessage
            if let Some(n) = s.notice {
                v["systemMessage"] = json!(n);
            }
            v
        }));
    }
    if payload["tool_name"] != "Bash" || !matches!(event, "PostToolUse" | "PostToolUseFailure") {
        return Ok(None);
    }
    let command = payload["tool_input"]["command"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if command.trim().is_empty() || command.trim_start().starts_with("underpin ") {
        return Ok(None);
    }
    let background = payload["tool_input"]["run_in_background"] == true;
    let (exit, output, text) = if event == "PostToolUse" {
        // Success ⇒ exit 0 (the response itself carries no exit code)
        let r = &payload["tool_response"];
        let (out, err) = (
            r["stdout"].as_str().unwrap_or(""),
            r["stderr"].as_str().unwrap_or(""),
        );
        let mut all = out.as_bytes().to_vec();
        all.push(0);
        all.extend_from_slice(err.as_bytes());
        let interrupted = r["interrupted"] == true;
        (
            (!background && !interrupted).then_some(0),
            hash_bytes(&all),
            check::output_text(out.as_bytes(), err.as_bytes()),
        )
    } else {
        // First line "Exit code N"; if it is missing, the shell was not started
        let error = payload["error"].as_str().unwrap_or("");
        let code = error
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("Exit code "))
            .and_then(|n| n.trim().parse().ok());
        // For matching without the line "Exit code N"
        let rest = error.split_once('\n').map(|(_, r)| r).unwrap_or("");
        (
            if payload["is_interrupt"] == true {
                None
            } else {
                code
            },
            hash_bytes(error.as_bytes()),
            rest.to_string(),
        )
    };
    // Only after consent (config keep_outputs); errors while storing do not disturb the observation
    if store::config(&root).is_ok_and(|k| k.keep_outputs)
        && let Err(e) = check::keep_output(&root, &output, &text)
    {
        eprintln!("underpin: output not stored: {e}");
    }
    let rel = cwd
        .strip_prefix(&root)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let cwd = if rel.is_empty() { ".".into() } else { rel };
    let ctx = Ctx {
        root: root.clone(),
        author: author_from_session(session.as_deref()),
        channel: Channel::Hook,
        now: time::now_secs(),
        time_set: false,
        fetch: Fetch::Net,
    };
    let (_l, mut b) = store::lock(&root)?;
    ctx.append(
        &mut b,
        vec![Event::Observation {
            command,
            cwd,
            exit,
            output,
            session,
        }],
    )?;
    Ok(None)
}

pub const SUMMARY_LINES: usize = 15;

/// What the SessionStart hook reports.
pub struct Start {
    /// for the agent (additionalContext)
    pub context: String,
    /// one line for the human (systemMessage), only if there are refuted, stale or at-risk claims
    pub notice: Option<String>,
}

/// Summary at session start: red (refuted), stale and at-risk claims, at most 15 lines.
/// Retracted and grey claims are left out (retracting is a decision, not an alarm). `None` if there is nothing to report.
pub fn session_start(b: &Ledger, now: i64) -> Option<Start> {
    use crate::eval::Red;
    let z = states(b, now);
    let rank = |s: &crate::eval::State| match () {
        _ if s.red == Some(Red::Refuted) => Some(0),
        _ if s.red.is_some() => None,
        _ if s.stale => Some(1),
        _ if s.at_risk => Some(2),
        _ => None,
    };
    let mut list: Vec<(usize, usize, &Hash)> = z
        .iter()
        .filter_map(|(h, s)| Some((rank(s)?, b.number(h).unwrap_or(0), h)))
        .collect();
    if list.is_empty() {
        // Commands were observed but nothing was recorded: one line, gone with the first claim
        let seen = b.observations.len();
        return (z.is_empty() && seen > 0).then(|| Start {
            context: format!(
                "underpin: {seen} commands observed, no claims recorded yet. Record facts you build on with the underpin MCP tools (claim, cite, attach, derive)."
            ),
            notice: None,
        });
    }
    list.sort();
    let count = |r| list.iter().filter(|x| x.0 == r).count();
    let mut t = vec![format!(
        "underpin: {} refuted, {} stale, {} at-risk (of {} claims). Do not build on them unchecked.",
        count(0),
        count(1),
        count(2),
        z.len()
    )];
    // Header + entries + footer ≤ 15; if not everything fits, a line "… and N more" replaces the last entry
    let room = SUMMARY_LINES - 2;
    let show = if list.len() <= room {
        list.len()
    } else {
        room - 1
    };
    for (_, nr, h) in &list[..show] {
        let s = &z[*h];
        let text = crate::ops::text_of(b, h);
        let short: String = text.chars().take(90).collect();
        let short = if short.len() < text.len() {
            format!("{short}…")
        } else {
            short
        };
        t.push(format!(
            "#{nr} {} [{}] {short}",
            s.color().name(),
            s.describe()
        ));
    }
    if show < list.len() {
        t.push(format!(
            "… and {} more (underpin status)",
            list.len() - show
        ));
    }
    t.push("Reasons: underpin why #n · re-check: underpin audit".into());
    let counts: Vec<String> = [(0, "refuted"), (1, "stale"), (2, "at risk")]
        .iter()
        .filter(|(r, _)| count(*r) > 0)
        .map(|(r, name)| format!("{} {name}", count(*r)))
        .collect();
    Some(Start {
        context: t.join("\n"),
        notice: Some(format!(
            "underpin: {} – run `underpin status`",
            counts.join(", ")
        )),
    })
}

/// Stop hook (end of each agent turn; not on /exit): the claims this session recorded that are not green,
/// as a notice for the human (does not block). Nothing if there are none.
fn stop_report(root: &Path, session: Option<&str>) -> Result<Option<Value>> {
    if session.is_none() {
        return Ok(None);
    }
    let author = author_from_session(session);
    let b = Ledger::open(root)?;
    let z = states(&b, time::now_secs());
    let mut open: Vec<&Hash> = b
        .entries
        .iter()
        .filter(|l| l.author == author)
        .filter_map(|l| match &l.event {
            Event::Record { object, .. }
                if z.get(object).is_some_and(|s| s.color() != Color::Green) =>
            {
                Some(object)
            }
            _ => None,
        })
        .collect();
    open.sort_by_key(|h| b.number(h));
    open.dedup();
    if open.is_empty() {
        return Ok(None);
    }
    let list: Vec<String> = open.iter().map(|h| claim_line(&b, h, &z[*h])).collect();
    Ok(Some(json!({
        "systemMessage": format!(
            "underpin: {} claim(s) recorded in this session are not green:\n{}\nReasons: underpin why #n",
            list.len(),
            list.join("\n")
        )
    })))
}

pub fn observations(ctx: &Ctx, limit: usize) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let start = b.observations.len().saturating_sub(limit);
    let (mut t, mut j) = (vec![], vec![]);
    for (i, &zi) in b.observations.iter().enumerate().skip(start) {
        let z = &b.entries[zi];
        if let Event::Observation {
            command, cwd, exit, ..
        } = &z.event
        {
            let ex = exit.map(|c| c.to_string()).unwrap_or("?".into());
            t.push(format!(
                "@{:<4} exit={ex:<3} {}  ({cwd})  {command}",
                i + 1,
                z.time
            ));
            j.push(json!({ "id": format!("@{}", i + 1), "time": z.time, "command": command, "cwd": cwd, "exit": exit }));
        }
    }
    Ok(Reply {
        code: 0,
        text: t.join("\n"),
        json: json!(j),
    })
}

pub struct AttachArgs {
    pub observation: String,
    pub claim: String,
    pub exit: Exit,
    pub files: Vec<String>,
    pub expiry: Option<String>,
    pub checker: Origin,
    pub output: Option<OutputSpec>,
}

/// Attaches an observation as command evidence. The record counts as `channel=hook` no matter
/// which channel attaches it: the harness ran the command, not underpin. File hashes are taken
/// when attaching, not at the time of the observation.
pub fn attach(ctx: &Ctx, a: AttachArgs) -> Result<Reply> {
    let expiry = parse_expiry(a.expiry.as_deref().unwrap_or(if a.files.is_empty() {
        "ttl:7d"
    } else {
        "files"
    }))?;
    let (_l, mut b) = store::lock(&ctx.root)?;
    let n: usize = a
        .observation
        .trim_start_matches('@')
        .parse()
        .map_err(|_| Error(format!("give the observation as @n, not {}", a.observation)))?;
    let zi = *b
        .observations
        .get(n.wrapping_sub(1))
        .ok_or_else(|| Error(format!("unknown observation @{n}")))?;
    let Event::Observation {
        command,
        cwd,
        exit,
        output,
        ..
    } = b.entries[zi].event.clone()
    else {
        unreachable!()
    };
    let entry_hash = b.entry_hashes[zi].clone();
    let claim = claim_ref(&b, &a.claim)?;
    let expectation = a.output.as_ref().map(|w| w.expectation(&output));
    if let Some(e) = &expectation {
        if exit != Some(0) && matches!(a.output, Some(OutputSpec::Same)) {
            return Ok(rejected(
                format!(
                    "@{n} did not end with exit 0; its output hash is not comparable (use underpin run)"
                ),
                "output not comparable",
            ));
        }
        let text = match a.output {
            Some(OutputSpec::Same) => None,
            _ => match check::read_output(&ctx.root, &output) {
                Some(t) => Some(t),
                None => {
                    return Ok(rejected(
                        format!(
                            "output of @{n} is not available (output cache off or evicted); attach checks only the exit code here. \
To check the output, run: underpin run {} --output-contains TEXT -- <command>",
                            a.claim
                        ),
                        "output not available",
                    ));
                }
            },
        };
        if !check::output_matches(e, text.as_deref(), std::slice::from_ref(&output)) {
            return Ok(rejected(
                format!("{e} does not hold for @{n}"),
                "output does not match",
            ));
        }
    }
    let hashes = check::file_hashes_for_record(&ctx.root, &a.files)?;
    let good = a.exit.matches(exit);
    let evidence = Object::Evidence {
        claim: claim.clone(),
        // Claude Code ran it in bash; the audit re-runs it there, capturing the output as Claude Code reported it
        payload: Payload::Command {
            argv: vec!["bash".into(), "-c".into(), command],
            cwd,
            expected_exit: a.exit,
            files: a.files,
            output: expectation,
            merged_output: true,
        },
        expiry,
        checker: a.checker,
    };
    let hook_ctx = Ctx {
        root: ctx.root.clone(),
        author: ctx.author.clone(),
        channel: Channel::Hook,
        now: ctx.now,
        time_set: ctx.time_set,
        fetch: Fetch::Net,
    };
    let (h, e) = b.store(evidence, 0)?;
    let nr = record_nr(&e);
    let ev = vec![
        e,
        Event::Attach {
            observation: entry_hash,
            evidence: h.clone(),
        },
        Event::Check {
            evidence: h.clone(),
            ok: good,
            value: exit.map(|c| c.to_string()),
            files: hashes,
            content: Some(output),
        },
    ];
    hook_ctx.append(&mut b, ev)?;
    let z = states(&b, ctx.now)[&claim];
    let pr = if good {
        "matches"
    } else {
        "does NOT match the expected exit"
    };
    Ok(Reply {
        code: 0,
        text: format!(
            "evidence #{nr} {} from @{n}: exit {pr}\n{}",
            &h[..8],
            claim_line(&b, &claim, &z)
        ),
        json: json!({ "nr": nr, "hash": h, "ok": good, "claim": claim_json(&b, &claim, &z) }),
    })
}
