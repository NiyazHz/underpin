//! The commands as library functions. The CLI (main.rs) and the MCP server call the same functions.

use crate::check::{self, Fetch};
use crate::eval::{self, Color, Red, State};
use crate::expiry::Expiry;
use crate::model::{
    Channel, Entry, Event, Exit, Hash, Object, Origin, OutputExpectation, Payload, hash_bytes,
};
use crate::store::{self, Error, Ledger, Result, err};
use crate::time;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod audit;
mod claim;
mod evidence;
mod status;
mod why;

pub use audit::{AuditArgs, DEFAULT_TIMEOUT, allowed, audit, parse_timeout};
pub use claim::{claim, derive, retract};
pub use evidence::{RunArgs, cite, run};
pub use status::{fsck, graph, log, show, status};
pub use why::why;
use why::why_node;
pub(crate) use why::{evidence_of, last_check, reasons, retraction_of, why_json};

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
        let root = store::find_root(here)
            .ok_or_else(|| Error("no ledger found (underpin init)".into()))?;
        let replay = store::config(&root)?.replay;
        if (now.is_some() || archive.is_some()) && !replay {
            return err(
                "--now and --archive are only allowed in a replay ledger (underpin init --replay)",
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

    /// Time of a new entry: the set clock, otherwise the time of writing (an audit appends after its checks ran).
    fn time(&self) -> String {
        time::format(if self.time_set {
            self.now
        } else {
            self.now.max(time::now_secs())
        })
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
                "  … {more} more lines (underpin why #{})",
                b.number(g).unwrap_or(0)
            ));
        }
        t.extend(lines.into_iter().map(|l| format!("  {l}")));
        j.push(w);
    }
    t.push("Suggestion: re-check first (underpin audit), then record again.".into());
    Some((
        t.join("\n"),
        json!({ "premises": j, "suggestion": "re-check first (underpin audit), then record again" }),
    ))
}

/// Puts the warning in front of the reply; `strict`: reject instead (nothing recorded).
/// Warning when an object is recorded again while a retraction of it is in force: the record makes it count again
/// (documented), which should not happen unnoticed when someone else retracted it.
pub(crate) fn revival_warning(b: &Ledger, h: &str) -> Option<(String, Value)> {
    let r = retraction_of(b, h)?;
    let Event::Retract { reason, .. } = &r.event else {
        return None;
    };
    let n = b.number(h).unwrap_or(0);
    Some((
        format!(
            "WARNING: #{n} was retracted on {} by {}: {reason}\n  Recording it again makes it count again. If the retraction still holds: underpin retract #{n} --reason …",
            r.time, r.author
        ),
        json!({ "nr": n, "time": r.time, "author": r.author, "reason": reason }),
    ))
}

/// Puts a revival warning (see `revival_warning`) in front of a reply.
pub(crate) fn with_revival(w: Option<(String, Value)>, mut a: Reply) -> Reply {
    if let Some((t, j)) = w {
        a.text = format!("{t}\n{}", a.text);
        if a.json.is_object() {
            a.json["revives_retracted"] = j;
        }
    }
    a
}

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

pub(crate) fn concerns(z: &Entry, h: &str) -> bool {
    match &z.event {
        Event::Record { object, .. } | Event::Retract { object, .. } => object == h,
        Event::Check { evidence, .. } | Event::Attach { evidence, .. } => evidence == h,
        Event::Observation { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_expiry_strings_are_errors() {
        for v in [
            "ttl:5é",
            "ttl:é",
            "ttl:",
            "ttl:5",
            "ttl:-1d",
            "ttl:9223372036854775807d",
            "until:2026-02-31",
            "until:2026-13-01",
            "until:tomorrow",
            "until:",
            "ttl",
            "until",
            "forever",
            "Never",
            "files:x",
            "ttl:5d:x",
            "",
        ] {
            assert!(parse_expiry(v).is_err(), "{v:?}");
        }
        for v in [
            "never",
            "files",
            "ttl:0s",
            "ttl:30d",
            "ttl:12h",
            "until:2028-02-29",
            "until:2026-10-23T12:00:00Z",
        ] {
            assert_eq!(parse_expiry(v).unwrap(), v);
        }
    }
}
