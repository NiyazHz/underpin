//! audit: re-checks due evidence; the allowlist for commands.

use super::*;
use crate::model::Extractor;

/// `.underpin/allow`: one rule per line, tokens separated by whitespace. If a rule ends with `*`,
/// a matching prefix of argv suffices. `#` starts a comment. Arguments containing whitespace cannot be allowed.
/// Observed shell commands (`sh -c X`) are compared with the words of X. Prefix rules (`*`)
/// then only apply if X contains no shell metacharacters; otherwise only exact equality.
pub fn allowed(root: &Path, argv: &[String]) -> bool {
    let Ok(s) = std::fs::read_to_string(root.join(store::DIR).join("allow")) else {
        return false;
    };
    const META: &str = ";&|<>$`()\\\n'\"*?~{}[]#!";
    let (argv, prefix_ok): (Vec<String>, bool) = match argv {
        [sh, c, x] if sh == "sh" && c == "-c" => (
            x.split_whitespace().map(String::from).collect(),
            !x.contains(|ch: char| META.contains(ch)),
        ),
        _ => (argv.to_vec(), true),
    };
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .any(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            match t.split_last() {
                Some((&"*", head)) => {
                    prefix_ok
                        && argv.len() >= head.len()
                        && head.iter().zip(&argv).all(|(a, b)| *a == b)
                }
                _ => t.len() == argv.len() && t.iter().zip(&argv).all(|(a, b)| *a == b),
            }
        })
}

pub struct AuditArgs {
    pub all: bool,
    pub dry_run: bool,
    pub yes: bool,
    /// only commands from `.underpin/allow`, never ask (git hook, watch)
    pub allowed_only: bool,
    /// do not fetch sources
    pub offline: bool,
    /// exit code 3 if a check fails in this run
    pub strict: bool,
}

/// A piece of evidence that is due, as planned under the lock.
struct Due {
    hash: Hash,
    nr: usize,
    channel: Channel,
    payload: Payload,
    /// why it is due (`None` with `--all` for evidence that is not)
    reason: Option<String>,
}

/// `confirm(command)`: asks per command (only for evidence recorded via the CLI); returns false without a terminal.
///
/// The lock is held only to read and plan, and again to append the results. Commands and fetches run without
/// it, so the hooks of a working agent do not wait for a long test run. Entries appended in between are no
/// problem: the log is append-only and each check names the evidence it checked.
pub fn audit(ctx: &Ctx, a: AuditArgs, confirm: &mut dyn FnMut(&str) -> bool) -> Result<Reply> {
    let plan = due(&store::read(&ctx.root)?, ctx.now, a.all);
    let (mut ev, mut reports, mut lines) = (vec![], vec![], vec![]);
    for d in plan {
        let (result, check) = match &d.payload {
            Payload::Source { .. } if a.dry_run => ("dry run: would fetch".to_string(), None),
            Payload::Source { .. } if a.offline => ("not fetched (--offline)".to_string(), None),
            Payload::Source {
                url,
                extractor,
                expected,
            } => check_source(ctx, &d.hash, url, extractor, expected),
            Payload::Command { .. } => check_command(ctx, &a, &d, confirm)?,
            Payload::Derivation { .. } => unreachable!(),
        };
        let checked = check.is_some();
        lines.push(format!(
            "evidence #{} {}: {result}{}",
            d.nr,
            &d.hash[..8],
            d.reason
                .as_ref()
                .map(|g| format!("  ({g})"))
                .unwrap_or_default()
        ));
        reports.push(json!({ "nr": d.nr, "hash": d.hash, "result": result, "checked": checked, "expiry": d.reason }));
        ev.extend(check);
    }
    let n_checked = ev.len();
    let n_failed = ev
        .iter()
        .filter(|e| matches!(e, Event::Check { ok: false, .. }))
        .count();
    // Lock again and reopen: the state changes are those of this audit's checks on the current log
    let (_l, mut b) = store::lock(&ctx.root)?;
    let before = states(&b, ctx.now);
    if !ev.is_empty() {
        ctx.append(&mut b, ev)?;
    }
    let after = states(&b, ctx.now);
    let (t, j) = changes(&b, &before, &after);
    Ok(Reply {
        code: if a.strict && n_failed > 0 {
            crate::watch::CODE_FAILED
        } else {
            0
        },
        text: format!(
            "{} evidence considered, {n_checked} checked, {n_failed} failed.\n{}\nState changes ({}):\n{}",
            lines.len(),
            lines.join("\n"),
            t.len(),
            t.join("\n")
        ),
        json: json!({ "evidence": reports, "checked": n_checked, "failed": n_failed, "changed": j }),
    })
}

/// The evidence to check, in log order: stale evidence (all active evidence with `all`), without
/// derivations and without anything retracted or backing a retracted claim.
fn due(b: &Ledger, now: i64, all: bool) -> Vec<Due> {
    let retracted: HashSet<&Hash> = b
        .entries
        .iter()
        .filter_map(|z| match &z.event {
            Event::Retract { object, .. } => Some(object),
            _ => None,
        })
        .collect();
    let vf = Expiry::new(b, now);
    let last = eval::last_checks(b);
    let mut seen = HashSet::new();
    let mut plan = vec![];
    for z in &b.entries {
        let Event::Record { object, .. } = &z.event else {
            continue;
        };
        if !seen.insert(object) || retracted.contains(object) {
            continue;
        }
        let Object::Evidence { claim, payload, .. } = &b.objects[object] else {
            continue;
        };
        if retracted.contains(claim) || matches!(payload, Payload::Derivation { .. }) {
            continue;
        }
        // Also due: failed file evidence whose files changed since the failure
        // (otherwise a repair would go unnoticed if the files do not return to the last success)
        let reason = vf
            .reason(object)
            .or_else(|| match (payload, last.get(object)) {
                (Payload::Command { files, .. }, Some(&(i, false))) if !files.is_empty() => {
                    match &b.entries[i].event {
                        Event::Check { files: old, .. } if *old != vf.hashes(files) => {
                            Some(format!(
                                "files changed since the failed check on {}",
                                b.entries[i].time
                            ))
                        }
                        _ => None,
                    }
                }
                _ => None,
            });
        if all || reason.is_some() {
            plan.push(Due {
                hash: object.clone(),
                nr: b.number(object).unwrap_or(0),
                channel: z.channel,
                payload: payload.clone(),
                reason,
            });
        }
    }
    plan
}

/// Fetches the source; a failed fetch does not count as a check.
fn check_source(
    ctx: &Ctx,
    h: &Hash,
    url: &str,
    extractor: &Extractor,
    expected: &str,
) -> (String, Option<Event>) {
    match ctx.fetch.get(url) {
        Err(Error(m)) => (format!("fetch failed, not counted: {m}"), None),
        Ok(content) => {
            let value = check::extract(extractor, &content).unwrap_or(None);
            let good = value.as_deref() == Some(expected);
            let t = if good {
                "ok".into()
            } else {
                format!(
                    "FAIL: expected {expected}, found {}",
                    value.as_deref().unwrap_or("nothing")
                )
            };
            (
                t,
                Some(Event::Check {
                    evidence: h.clone(),
                    ok: good,
                    value,
                    files: Default::default(),
                    content: Some(hash_bytes(&content)),
                }),
            )
        }
    }
}

/// Runs the command if the allowlist or a confirmation permits it (never with `--dry-run`).
fn check_command(
    ctx: &Ctx,
    a: &AuditArgs,
    d: &Due,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Result<(String, Option<Event>)> {
    let Payload::Command {
        argv,
        cwd,
        expected_exit,
        files,
        output,
    } = &d.payload
    else {
        unreachable!()
    };
    let command = argv.join(" ");
    let listed = allowed(&ctx.root, argv);
    let may_ask = d.channel == Channel::Cli && !a.allowed_only;
    if a.dry_run {
        let how = if listed {
            "allowlist"
        } else if may_ask {
            "after confirmation"
        } else {
            "only with allowlist (evidence from mcp/hook)"
        };
        return Ok((format!("dry run: would run ({how}): {command}"), None));
    }
    if !(listed || may_ask && (a.yes || confirm(&command))) {
        let why = if may_ask {
            "not confirmed"
        } else if a.allowed_only {
            "not in .underpin/allow (--allowed-only)"
        } else {
            "evidence from mcp/hook, not in .underpin/allow"
        };
        return Ok((format!("not run ({why}): {command}"), None));
    }
    let run = match check::command(&ctx.root, cwd, argv) {
        Err(Error(m)) => {
            return Ok((
                format!("FAIL: could not start: {m}"),
                Some(Event::Check {
                    evidence: d.hash.clone(),
                    ok: false,
                    value: None,
                    files: Default::default(),
                    content: None,
                }),
            ));
        }
        Ok(run) => run,
    };
    let exit_ok = expected_exit.matches(run.exit);
    let output_ok = output
        .as_ref()
        .is_none_or(|e| check::output_matches(e, Some(&run.text()), &run.output));
    let good = exit_ok && output_ok;
    let value = run.exit.map(|c| c.to_string());
    let t = if good {
        "ok".into()
    } else if !exit_ok {
        format!("FAIL: exit {}", value.as_deref().unwrap_or("?"))
    } else {
        format!(
            "FAIL: output does not match (expected: {})",
            output.as_ref().map(|e| e.to_string()).unwrap_or_default()
        )
    };
    let hashes = check::file_hashes(&ctx.root, files)?;
    Ok((
        t,
        Some(Event::Check {
            evidence: d.hash.clone(),
            ok: good,
            value,
            files: hashes,
            content: Some(run.output),
        }),
    ))
}
