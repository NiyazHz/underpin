//! The commands as library functions. The CLI (main.rs) and the MCP server call the same functions.

use crate::check::{self, Fetch};
use crate::eval::{self, Color, Red, State};
use crate::expiry::Expiry;
use crate::model::{
    Channel, Entry, Event, Exit, Extractor, Hash, Object, Origin, OutputExpectation, Payload,
    hash_bytes,
};
use crate::store::{self, Error, Ledger, Result, err};
use crate::time;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Ctx {
    pub root: PathBuf,
    pub author: String,
    pub channel: Channel,
    pub now: i64,
    /// The time was set explicitly (only allowed in a replay ledger)
    pub time_set: bool,
    pub fetch: Fetch,
}

/// Result of a command: exit code (0 ok, 1 error, 2 rejected), text and JSON.
pub struct Reply {
    pub code: u8,
    pub text: String,
    pub json: Value,
}

fn ok(text: impl Into<String>, json: Value) -> Result<Reply> {
    Ok(Reply {
        code: 0,
        text: text.into(),
        json,
    })
}

impl Ctx {
    /// Finds the ledger and checks that a set time and an archive only occur in a replay ledger.
    pub fn open(
        here: &Path,
        author: String,
        channel: Channel,
        now: Option<String>,
        archive: Option<PathBuf>,
    ) -> Result<Ctx> {
        let root =
            store::find_root(here).ok_or_else(|| Error("no ledger found (quipu init)".into()))?;
        let replay = store::config(&root)?.replay;
        if (now.is_some() || archive.is_some()) && !replay {
            return err(
                "--now and --archive are only allowed in a replay ledger (quipu init --replay)",
            );
        }
        let time_set = now.is_some();
        let now = match now {
            Some(t) => time::parse(&t).ok_or_else(|| Error(format!("--now: invalid time {t}")))?,
            None => time::now_secs(),
        };
        let fetch = match archive {
            Some(dir) => Fetch::Archive { dir, now },
            None => Fetch::Net,
        };
        Ok(Ctx {
            root,
            author,
            channel,
            now,
            time_set,
            fetch,
        })
    }

    fn time(&self) -> String {
        time::format(self.now)
    }

    pub(crate) fn append(&self, b: &mut Ledger, ev: Vec<Event>) -> Result<()> {
        if self.time_set
            && let Some(last) = b.entries.last().and_then(|z| time::parse(&z.time))
            && self.now < last
        {
            return err(format!(
                "--now {} is before the last entry {}",
                self.time(),
                time::format(last)
            ));
        }
        b.append(&self.author, self.channel, &self.time(), ev)
    }
}

pub fn states(b: &Ledger, now: i64) -> HashMap<Hash, State> {
    let vf = Expiry::new(b, now);
    eval::evaluate(&eval::input(b, |h| vf.reason(h).is_some()))
}

pub(crate) fn record_nr(e: &Event) -> u64 {
    match e {
        Event::Record { nr, .. } => *nr,
        _ => unreachable!("store returns a record"),
    }
}

pub fn text_of(b: &Ledger, h: &str) -> String {
    match &b.objects[h] {
        Object::Claim { text, .. } => text.clone(),
        Object::Evidence { payload, .. } => match payload {
            Payload::Command { argv, .. } => format!("command: {}", argv.join(" ")),
            Payload::Source { url, .. } => format!("source: {url}"),
            Payload::Derivation { rule } => format!("derivation: {rule}"),
        },
    }
}

pub(crate) fn claim_json(b: &Ledger, h: &str, z: &State) -> Value {
    json!({ "nr": b.number(h), "hash": h, "text": text_of(b, h), "color": z.color(), "state": z })
}

pub(crate) fn claim_line(b: &Ledger, h: &str, z: &State) -> String {
    format!(
        "#{:<4} {:<5} {}  [{}]  {}",
        b.number(h).unwrap_or(0),
        z.color().name(),
        &h[..8],
        z.describe(),
        text_of(b, h)
    )
}

pub(crate) fn claim_ref(b: &Ledger, r: &str) -> Result<Hash> {
    let h = b.resolve(r.trim())?;
    match b.objects[&h] {
        Object::Claim { .. } => Ok(h),
        _ => err(format!("{r} is not a claim")),
    }
}

pub fn parse_expiry(v: &str) -> Result<String> {
    let ok = match v.split_once(':') {
        None => v == "never" || v == "files",
        Some(("ttl", d)) => time::duration(d).is_some(),
        Some(("until", t)) => time::parse(t).is_some(),
        _ => false,
    };
    if ok {
        Ok(v.to_string())
    } else {
        err(format!(
            "invalid expiry: {v} (never, files, ttl:<n>[dhms], until:<date>)"
        ))
    }
}

pub fn parse_checker(s: &str) -> Result<Origin> {
    match s {
        "self" => Ok(Origin::Own),
        "other" => Ok(Origin::Other),
        "unknown" => Ok(Origin::Unknown),
        _ => err(format!("checker: self, other or unknown, not {s}")),
    }
}

pub fn parse_exit(s: &str) -> Result<Exit> {
    match s {
        "nonzero" => Ok(Exit::Nonzero),
        n => Ok(Exit::Code(n.parse().map_err(|_| {
            Error(format!("exit: a number or nonzero, not {n}"))
        })?)),
    }
}

/// Output expectation as given when recording. `Same` becomes a hash only after the run.
pub enum OutputSpec {
    Contains(String),
    Regex(String),
    Same,
}

impl OutputSpec {
    pub fn from_options(
        contains: Option<String>,
        regex: Option<String>,
        same: bool,
    ) -> Result<Option<OutputSpec>> {
        let w = match (contains, regex, same) {
            (None, None, false) => return Ok(None),
            (Some(t), None, false) => OutputSpec::Contains(t),
            (None, Some(m), false) => OutputSpec::Regex(m),
            (None, None, true) => OutputSpec::Same,
            _ => {
                return err("at most one output expectation (contains, regex or same)");
            }
        };
        check::validate_expectation(&w.expectation(""))?;
        Ok(Some(w))
    }

    pub fn expectation(&self, hash: &str) -> OutputExpectation {
        match self {
            OutputSpec::Contains(text) => OutputExpectation::Contains { text: text.clone() },
            OutputSpec::Regex(pattern) => OutputExpectation::Regex {
                pattern: pattern.clone(),
            },
            OutputSpec::Same => OutputExpectation::Same {
                hash: hash.to_string(),
            },
        }
    }
}

pub(crate) fn rejected(text: String, reason: &str) -> Reply {
    Reply {
        code: 2,
        text: format!("rejected: {text}"),
        json: json!({ "rejected": true, "reason": reason }),
    }
}

/// Warning when premises are not green: per premise its line and reasons as in `why`.
pub(crate) fn premise_warning(b: &Ledger, now: i64, premises: &[Hash]) -> Option<(String, Value)> {
    let z = states(b, now);
    let shaky: Vec<&Hash> = premises
        .iter()
        .filter(|g| z.get(*g).is_some_and(|s| s.color() != Color::Green))
        .collect();
    if shaky.is_empty() {
        return None;
    }
    let vf = Expiry::new(b, now);
    let mut t = vec!["WARNING: builds on premises that are not green".to_string()];
    let mut j = vec![];
    for g in &shaky {
        let mut lines = vec![];
        let w = why_node(b, &z, &vf, g, 0, &mut HashSet::new(), &mut lines);
        let more = lines.len().saturating_sub(7);
        lines.truncate(7);
        if more > 0 {
            lines.push(format!(
                "  … {more} more lines (quipu why #{})",
                b.number(g).unwrap_or(0)
            ));
        }
        t.extend(lines.into_iter().map(|l| format!("  {l}")));
        j.push(w);
    }
    t.push("Suggestion: re-check first (quipu audit), then record again.".into());
    Some((
        t.join("\n"),
        json!({ "premises": j, "suggestion": "re-check first (quipu audit), then record again" }),
    ))
}

/// Puts the warning in front of the reply; `strict`: reject instead (nothing recorded).
fn with_warning(
    w: Option<(String, Value)>,
    strict: bool,
    record: impl FnOnce() -> Result<Reply>,
) -> Result<Reply> {
    match w {
        None => record(),
        Some((t, j)) if strict => Ok(Reply {
            code: 2,
            text: format!("{t}\nrejected (--strict): nothing recorded"),
            json: json!({ "rejected": true, "reason": "premises not green", "warning": j }),
        }),
        Some((t, j)) => {
            let mut a = record()?;
            a.text = format!("{t}\n{}", a.text);
            if a.json.is_object() {
                a.json["warning"] = j;
            }
            Ok(a)
        }
    }
}

pub fn claim(
    ctx: &Ctx,
    text: String,
    on: &[String],
    topic: Option<String>,
    strict: bool,
) -> Result<Reply> {
    let (_l, b) = store::lock(&ctx.root)?;
    let mut depends_on = on
        .iter()
        .map(|r| claim_ref(&b, r))
        .collect::<Result<Vec<_>>>()?;
    depends_on.sort();
    depends_on.dedup();
    let w = premise_warning(&b, ctx.now, &depends_on);
    with_warning(w, strict, || record_claim(ctx, b, text, topic, depends_on))
}

fn record_claim(
    ctx: &Ctx,
    mut b: Ledger,
    text: String,
    topic: Option<String>,
    depends_on: Vec<Hash>,
) -> Result<Reply> {
    let (h, e) = b.store(
        Object::Claim {
            text,
            topic,
            depends_on,
        },
        0,
    )?;
    let nr = record_nr(&e);
    ctx.append(&mut b, vec![e])?;
    let z = states(&b, ctx.now)[&h];
    let mut j = claim_json(&b, &h, &z);
    j["nr"] = json!(nr);
    let first = b
        .number(&h)
        .filter(|&n| n as u64 != nr)
        .map(|n| format!(" (same content as #{n})"))
        .unwrap_or_default();
    ok(format!("#{nr}{first}\n{}", claim_line(&b, &h, &z)), j)
}

/// Records evidence plus an optional first check and reports the state of the claim.
fn record_evidence(
    ctx: &Ctx,
    mut b: Ledger,
    evidence: Object,
    check: Option<Event>,
) -> Result<Reply> {
    let Object::Evidence { claim, .. } = &evidence else {
        unreachable!()
    };
    let claim = claim.clone();
    let (h, e) = b.store(evidence, 0)?;
    let nr = record_nr(&e);
    let mut ev = vec![e];
    let mut checked = None;
    if let Some(Event::Check {
        ok,
        value,
        files,
        content,
        ..
    }) = check
    {
        checked = Some(ok);
        ev.push(Event::Check {
            evidence: h.clone(),
            ok,
            value,
            files,
            content,
        });
    }
    ctx.append(&mut b, ev)?;
    let z = states(&b, ctx.now)[&claim];
    let pr = match checked {
        Some(true) => "check passed",
        Some(false) => "check FAILED",
        None => "derivation, no check of its own",
    };
    ok(
        format!(
            "evidence #{nr} {}: {pr}\n{}",
            &h[..8],
            claim_line(&b, &claim, &z)
        ),
        json!({ "nr": nr, "hash": h, "ok": checked, "claim": claim_json(&b, &claim, &z) }),
    )
}

pub struct RunArgs {
    pub claim: String,
    pub exit: Exit,
    pub files: Vec<String>,
    pub expiry: Option<String>,
    pub checker: Origin,
    /// relative to the root
    pub cwd: String,
    pub argv: Vec<String>,
    pub output: Option<OutputSpec>,
}

/// The command's output (stdout, stderr) is returned so the CLI can show it.
pub fn run(ctx: &Ctx, a: RunArgs) -> Result<(Reply, Vec<u8>)> {
    let expiry = parse_expiry(a.expiry.as_deref().unwrap_or(if a.files.is_empty() {
        "ttl:7d"
    } else {
        "files"
    }))?;
    if expiry == "files" && a.files.is_empty() {
        return err("expiry `files` needs --files");
    }
    let (_l, b) = store::lock(&ctx.root)?;
    let claim = claim_ref(&b, &a.claim)?;
    let run = check::command(&ctx.root, &a.cwd, &a.argv)?;
    let hashes = check::file_hashes_for_record(&ctx.root, &a.files)?;
    let ok = a.exit.matches(run.exit);
    let mut output = run.stdout.clone();
    output.extend_from_slice(&run.stderr);
    let expectation = a.output.as_ref().map(|w| w.expectation(&run.output));
    if let Some(e) = &expectation
        && !check::output_matches(e, Some(&run.text()), &run.output)
    {
        return Ok((
            rejected(
                format!("{e} does not hold even when recording"),
                "output does not match",
            ),
            output,
        ));
    }
    let evidence = Object::Evidence {
        claim,
        payload: Payload::Command {
            argv: a.argv,
            cwd: a.cwd,
            expected_exit: a.exit,
            files: a.files,
            output: expectation,
        },
        expiry,
        checker: a.checker,
    };
    let p = Event::Check {
        evidence: String::new(),
        ok,
        value: run.exit.map(|c| c.to_string()),
        files: hashes,
        content: Some(run.output),
    };
    Ok((record_evidence(ctx, b, evidence, Some(p))?, output))
}

pub fn cite(
    ctx: &Ctx,
    claim: &str,
    url: String,
    x: Extractor,
    expiry: Option<String>,
    checker: Origin,
) -> Result<Reply> {
    let expiry = parse_expiry(expiry.as_deref().unwrap_or("ttl:30d"))?;
    if expiry == "files" {
        return err("expiry `files` only applies to command evidence");
    }
    if ctx.channel == Channel::Mcp && check::local_host(&url) {
        return err(format!(
            "cite via MCP does not fetch local or link-local addresses: {url} (use the CLI)"
        ));
    }
    let (_l, b) = store::lock(&ctx.root)?;
    let a = claim_ref(&b, claim)?;
    let content = ctx.fetch.get(&url)?;
    let Some(value) = check::extract(&x, &content)? else {
        return Ok(Reply {
            code: 2,
            text: format!("rejected: extractor does not apply (quote or path missing in {url})"),
            json: json!({ "rejected": true, "reason": "extractor does not apply" }),
        });
    };
    let evidence = Object::Evidence {
        claim: a,
        payload: Payload::Source {
            url,
            extractor: x,
            expected: value.clone(),
        },
        expiry,
        checker,
    };
    let content = Some(hash_bytes(&content));
    let p = Event::Check {
        evidence: String::new(),
        ok: true,
        value: Some(value),
        files: Default::default(),
        content,
    };
    record_evidence(ctx, b, evidence, Some(p))
}

/// Expiry of a derivation: default `never` (follows the premises), `until:` for claims that become false with time.
pub fn derive(
    ctx: &Ctx,
    claim: &str,
    rule: String,
    expiry: Option<String>,
    strict: bool,
) -> Result<Reply> {
    let expiry = parse_expiry(expiry.as_deref().unwrap_or("never"))?;
    if expiry == "files" {
        return err("expiry `files` only applies to command evidence");
    }
    let (_l, b) = store::lock(&ctx.root)?;
    let a = claim_ref(&b, claim)?;
    let premises = match &b.objects[&a] {
        Object::Claim { depends_on, .. } => depends_on.clone(),
        _ => vec![],
    };
    if premises.is_empty() {
        return err(format!(
            "{claim} has no premises (claim --on); derivation not possible"
        ));
    }
    let w = premise_warning(&b, ctx.now, &premises);
    let evidence = Object::Evidence {
        claim: a,
        payload: Payload::Derivation { rule },
        expiry,
        checker: Origin::Unknown,
    };
    with_warning(w, strict, || record_evidence(ctx, b, evidence, None))
}

/// Reports all claims whose state changed between before and after.
fn changes(
    b: &Ledger,
    before: &HashMap<Hash, State>,
    after: &HashMap<Hash, State>,
) -> (Vec<String>, Vec<Value>) {
    let mut g: Vec<&Hash> = after
        .keys()
        .filter(|k| before.get(*k) != after.get(*k))
        .collect();
    g.sort_by_key(|k| b.number(k));
    (
        g.iter().map(|k| claim_line(b, k, &after[*k])).collect(),
        g.iter().map(|k| claim_json(b, k, &after[*k])).collect(),
    )
}

pub fn retract(ctx: &Ctx, object: &str, reason: String) -> Result<Reply> {
    let (_l, mut b) = store::lock(&ctx.root)?;
    let h = b.resolve(object)?;
    let before = states(&b, ctx.now);
    ctx.append(
        &mut b,
        vec![Event::Retract {
            object: h.clone(),
            reason,
        }],
    )?;
    let after = states(&b, ctx.now);
    let (t, j) = changes(&b, &before, &after);
    ok(
        format!(
            "Retracted: {object} {}\nChanged ({}):\n{}",
            &h[..8],
            t.len(),
            t.join("\n")
        ),
        json!({ "retracted": h, "changed": j }),
    )
}

pub fn status(ctx: &Ctx, claim: Option<&str>) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let z = states(&b, ctx.now);
    let mut hs: Vec<Hash> = match claim {
        Some(r) => vec![claim_ref(&b, r)?],
        None => z.keys().cloned().collect(),
    };
    hs.sort_by_key(|h| b.number(h));
    ok(
        hs.iter()
            .map(|h| claim_line(&b, h, &z[h]))
            .collect::<Vec<_>>()
            .join("\n"),
        json!(
            hs.iter()
                .map(|h| claim_json(&b, h, &z[h]))
                .collect::<Vec<_>>()
        ),
    )
}

pub(crate) fn concerns(z: &Entry, h: &str) -> bool {
    match &z.event {
        Event::Record { object, .. } | Event::Retract { object, .. } => object == h,
        Event::Check { evidence, .. } | Event::Attach { evidence, .. } => evidence == h,
        Event::Observation { .. } => false,
    }
}

pub fn show(ctx: &Ctx, object: &str) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let h = b.resolve(object)?;
    let events: Vec<&Entry> = b.entries.iter().filter(|z| concerns(z, &h)).collect();
    let j = json!({ "hash": h, "object": b.objects[&h], "events": events });
    ok(serde_json::to_string_pretty(&j).unwrap_or_default(), j)
}

pub fn log(ctx: &Ctx) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let mut t = vec![];
    for z in &b.entries {
        let e = match &z.event {
            Event::Record { nr, object } => {
                format!("record   #{nr} {}  {}", &object[..8], text_of(&b, object))
            }
            Event::Check {
                evidence,
                ok,
                value,
                ..
            } => {
                format!(
                    "check    {} {} value={}",
                    &evidence[..8],
                    if *ok { "ok" } else { "FAIL" },
                    value.as_deref().unwrap_or("-")
                )
            }
            Event::Retract { object, reason } => format!("retract  {}  {reason}", &object[..8]),
            Event::Observation { command, exit, .. } => {
                let ex = exit.map(|c| c.to_string()).unwrap_or("?".into());
                format!("observation exit={ex}  {command}")
            }
            Event::Attach {
                observation,
                evidence,
            } => {
                format!("attach   {} -> {}", &observation[..8], &evidence[..8])
            }
        };
        t.push(format!("{} {:<10} {:?}  {e}", z.time, z.author, z.channel));
    }
    ok(t.join("\n"), json!(b.entries))
}

pub fn fsck(ctx: &Ctx) -> Result<Reply> {
    let findings = Ledger::fsck(&ctx.root)?;
    Ok(Reply {
        code: if findings.is_empty() { 0 } else { 1 },
        text: if findings.is_empty() {
            "ok".into()
        } else {
            findings.join("\n")
        },
        json: json!({ "findings": findings }),
    })
}

// ---------- audit ----------

/// `.quipu/allow`: one rule per line, tokens separated by whitespace. If a rule ends with `*`,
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
    /// only commands from `.quipu/allow`, never ask (git hook, watch)
    pub allowed_only: bool,
    /// do not fetch sources
    pub offline: bool,
    /// exit code 3 if a check fails in this run
    pub strict: bool,
}

/// `confirm(command)`: asks per command (only for evidence recorded via the CLI); returns false without a terminal.
pub fn audit(ctx: &Ctx, a: AuditArgs, confirm: &mut dyn FnMut(&str) -> bool) -> Result<Reply> {
    let (_l, mut b) = store::lock(&ctx.root)?;
    let before = states(&b, ctx.now);
    let retracted: HashSet<&Hash> = b
        .entries
        .iter()
        .filter_map(|z| match &z.event {
            Event::Retract { object, .. } => Some(object),
            _ => None,
        })
        .collect();
    let vf = Expiry::new(&b, ctx.now);
    let last = eval::last_checks(&b);
    let mut seen = HashSet::new();
    let mut candidates = vec![];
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
        if a.all || reason.is_some() {
            candidates.push((object.clone(), z.channel, reason));
        }
    }
    drop(vf);
    let (mut ev, mut reports, mut lines) = (vec![], vec![], vec![]);
    for (h, channel, reason) in candidates {
        let Object::Evidence { payload, .. } = b.objects[&h].clone() else {
            unreachable!()
        };
        let nr = b.number(&h).unwrap_or(0);
        let (result, check) = match payload {
            Payload::Source { .. } if a.dry_run => ("dry run: would fetch".to_string(), None),
            Payload::Source { .. } if a.offline => ("not fetched (--offline)".to_string(), None),
            Payload::Source {
                url,
                extractor,
                expected,
            } => match ctx.fetch.get(&url) {
                Err(Error(m)) => (format!("fetch failed, not counted: {m}"), None),
                Ok(content) => {
                    let value = check::extract(&extractor, &content).unwrap_or(None);
                    let good = value.as_deref() == Some(expected.as_str());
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
            },
            Payload::Command {
                argv,
                cwd,
                expected_exit,
                files,
                output,
            } => {
                let command = argv.join(" ");
                let listed = allowed(&ctx.root, &argv);
                let may_ask = channel == Channel::Cli && !a.allowed_only;
                if a.dry_run {
                    let how = if listed {
                        "allowlist"
                    } else if may_ask {
                        "after confirmation"
                    } else {
                        "only with allowlist (evidence from mcp/hook)"
                    };
                    (format!("dry run: would run ({how}): {command}"), None)
                } else if !(listed || may_ask && (a.yes || confirm(&command))) {
                    let why = if may_ask {
                        "not confirmed"
                    } else if a.allowed_only {
                        "not in .quipu/allow (--allowed-only)"
                    } else {
                        "evidence from mcp/hook, not in .quipu/allow"
                    };
                    (format!("not run ({why}): {command}"), None)
                } else {
                    match check::command(&ctx.root, &cwd, &argv) {
                        Err(Error(m)) => (
                            format!("FAIL: could not start: {m}"),
                            Some(Event::Check {
                                evidence: h.clone(),
                                ok: false,
                                value: None,
                                files: Default::default(),
                                content: None,
                            }),
                        ),
                        Ok(run) => {
                            let exit_ok = expected_exit.matches(run.exit);
                            let output_ok = output.as_ref().is_none_or(|e| {
                                check::output_matches(e, Some(&run.text()), &run.output)
                            });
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
                            let hashes = check::file_hashes(&ctx.root, &files)?;
                            (
                                t,
                                Some(Event::Check {
                                    evidence: h.clone(),
                                    ok: good,
                                    value,
                                    files: hashes,
                                    content: Some(run.output),
                                }),
                            )
                        }
                    }
                }
            }
            Payload::Derivation { .. } => unreachable!(),
        };
        let checked = check.is_some();
        lines.push(format!(
            "evidence #{nr} {}: {result}{}",
            &h[..8],
            reason
                .as_ref()
                .map(|g| format!("  ({g})"))
                .unwrap_or_default()
        ));
        reports.push(
            json!({ "nr": nr, "hash": h, "result": result, "checked": checked, "expiry": reason }),
        );
        ev.extend(check);
    }
    let n_checked = ev.len();
    let n_failed = ev
        .iter()
        .filter(|e| matches!(e, Event::Check { ok: false, .. }))
        .count();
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

// ---------- why ----------

pub fn why(ctx: &Ctx, claim: &str) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let h = claim_ref(&b, claim)?;
    let z = states(&b, ctx.now);
    let vf = Expiry::new(&b, ctx.now);
    let mut visited = HashSet::new();
    let mut text = vec![];
    let j = why_node(&b, &z, &vf, &h, 0, &mut visited, &mut text);
    ok(text.join("\n"), j)
}

/// why tree as JSON for a claim from an already loaded ledger (serve).
pub(crate) fn why_json(b: &Ledger, z: &HashMap<Hash, State>, vf: &Expiry, h: &Hash) -> Value {
    why_node(b, z, vf, h, 0, &mut HashSet::new(), &mut vec![])
}

pub(crate) fn evidence_of<'a>(b: &'a Ledger, a: &str) -> Vec<&'a Hash> {
    let mut v: Vec<&Hash> = b
        .objects
        .iter()
        .filter(|(_, o)| matches!(o, Object::Evidence { claim, .. } if claim == a))
        .map(|(h, _)| h)
        .collect();
    v.sort_by_key(|h| b.number(h));
    v
}

pub(crate) fn last_check<'a>(b: &'a Ledger, h: &str, only_ok: bool) -> Option<&'a Entry> {
    b.entries.iter().rev().find(|z| {
        matches!(&z.event, Event::Check { evidence, ok, .. } if evidence == h && (!only_ok || *ok))
    })
}

pub(crate) fn retraction_of<'a>(b: &'a Ledger, h: &str) -> Option<&'a Entry> {
    b.entries
        .iter()
        .find(|z| matches!(&z.event, Event::Retract { object, .. } if object == h))
}

fn why_node(
    b: &Ledger,
    z: &HashMap<Hash, State>,
    vf: &Expiry,
    h: &Hash,
    depth: usize,
    visited: &mut HashSet<Hash>,
    text: &mut Vec<String>,
) -> Value {
    let zs = z[h];
    let ind = "  ".repeat(depth);
    text.push(format!("{ind}{}", claim_line(b, h, &zs)));
    if !visited.insert(h.clone()) {
        text.push(format!("{ind}  (see above)"));
        return json!({ "nr": b.number(h), "hash": h, "see_above": true });
    }
    let reasons = reasons(b, &zs, vf, h);
    for g in &reasons {
        text.push(format!("{ind}  - {g}"));
    }
    let mut children = vec![];
    if let Object::Claim { depends_on, .. } = &b.objects[h] {
        for g in depends_on {
            if z.get(g).is_some_and(State::problem) {
                text.push(format!("{ind}  depends on:"));
                children.push(why_node(b, z, vf, g, depth + 2, visited, text));
            }
        }
    }
    json!({ "nr": b.number(h), "hash": h, "text": text_of(b, h), "color": zs.color(), "state": zs, "reasons": reasons, "premises_with_problems": children })
}

/// Reasons for the state of a claim, without its premises (`why` shows those recursively).
pub(crate) fn reasons(b: &Ledger, zs: &State, vf: &Expiry, h: &Hash) -> Vec<String> {
    let mut reasons = vec![];
    if zs.red == Some(Red::Retracted)
        && let Some(s) = retraction_of(b, h)
        && let Event::Retract { reason, .. } = &s.event
    {
        reasons.push(format!("retracted on {} by {}: {reason}", s.time, s.author));
    }
    for ev in evidence_of(b, h) {
        let enr = b.number(ev).unwrap_or(0);
        let desc = text_of(b, ev);
        if let Some(s) = retraction_of(b, ev) {
            if let Event::Retract { reason, .. } = &s.event {
                reasons.push(format!(
                    "evidence #{enr} ({desc}) retracted on {}: {reason}",
                    s.time
                ));
            }
            continue;
        }
        let expected = match &b.objects[ev] {
            Object::Evidence {
                payload: Payload::Source { expected, .. },
                ..
            } => format!(", expected {expected}"),
            Object::Evidence {
                payload:
                    Payload::Command {
                        expected_exit,
                        output,
                        ..
                    },
                ..
            } => match output {
                Some(e) => format!(", expected exit {expected_exit} and {e}"),
                None => format!(", expected exit {expected_exit}"),
            },
            _ => String::new(),
        };
        match last_check(b, ev, false) {
            Some(p) => {
                if let Event::Check { ok, value, .. } = &p.event {
                    let w = value.as_deref().unwrap_or("-");
                    if *ok {
                        reasons.push(format!(
                            "evidence #{enr} ({desc}): last checked successfully on {}, value {w}",
                            p.time
                        ));
                    } else {
                        reasons.push(format!(
                            "evidence #{enr} ({desc}): check on {} FAILED, value {w}{expected}",
                            p.time
                        ));
                    }
                }
            }
            None if matches!(
                &b.objects[ev],
                Object::Evidence {
                    payload: Payload::Derivation { .. },
                    ..
                }
            ) =>
            {
                reasons.push(format!(
                    "evidence #{enr} ({desc}): follows from the premises (no check of its own)"
                ))
            }
            None => reasons.push(format!("evidence #{enr} ({desc}): not checked yet")),
        }
        if let Some(g) = vf.reason(ev) {
            reasons.push(format!("evidence #{enr} stale: {g}"));
        }
    }
    if zs.unsupported {
        reasons.push("no active evidence".into());
    }
    reasons
}

// ---------- graph ----------

/// `html = false`: DOT. The text of the reply is the file content.
pub fn graph(ctx: &Ctx, html: bool) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let z = states(&b, ctx.now);
    let vf = Expiry::new(&b, ctx.now);
    let content = if html {
        crate::graph::html(&b, &z, &vf)
    } else {
        crate::graph::dot(&b, &z)
    };
    let n = z.len();
    Ok(Reply {
        code: 0,
        text: content,
        json: json!({ "claims": n, "format": if html { "html" } else { "dot" } }),
    })
}
