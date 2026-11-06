//! Graph model for the UI: nodes (claims and evidence), edges, levels, groups, colors,
//! node details and timeline. Everything read-only from the ledger.

use crate::eval::{self, Color, Red, State};
use crate::expiry::Expiry;
use crate::model::{Event, Hash, Object, Payload};
use crate::ops::{concerns, evidence_of, last_check, reasons, retraction_of, text_of, why_json};
use crate::store::Ledger;
use crate::time;
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

/// Structure of the graph; only changes with the log.
pub struct Model {
    pub hashes: Vec<Hash>,
    pub index: HashMap<Hash, u32>,
    pub nr: Vec<usize>,
    /// "claim", "command", "source", "derivation"
    pub kind: Vec<&'static str>,
    pub text: Vec<String>,
    pub level: Vec<u32>,
    pub edges: Vec<(u32, u32)>,
    pub author: Vec<String>,
    /// Log line and time of the first record
    pub line: Vec<u32>,
    pub time: Vec<String>,
    pub source: Vec<String>,
    pub topic: Vec<String>,
    pub seed: Vec<u64>,
}

fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

const NO_EVIDENCE: &str = "no evidence";

impl Model {
    pub fn new(b: &Ledger) -> Model {
        let mut m = Model {
            hashes: vec![],
            index: HashMap::new(),
            nr: vec![],
            kind: vec![],
            text: vec![],
            level: vec![],
            edges: vec![],
            author: vec![],
            line: vec![],
            time: vec![],
            source: vec![],
            topic: vec![],
            seed: vec![],
        };
        // Log order is topological: premises and the claim of an evidence are recorded earlier
        for (zi, z) in b.entries.iter().enumerate() {
            let Event::Record { object, .. } = &z.event else {
                continue;
            };
            if m.index.contains_key(object) {
                continue;
            }
            let i = m.hashes.len() as u32;
            let o = &b.objects[object];
            let (kind, level, source, topic) = match o {
                Object::Claim {
                    depends_on, topic, ..
                } => {
                    let mut e = 1;
                    let mut q = None;
                    for g in depends_on {
                        if let Some(&j) = m.index.get(g) {
                            m.edges.push((j, i));
                            e = e.max(m.level[j as usize] + 1);
                            q.get_or_insert_with(|| m.source[j as usize].clone());
                        }
                    }
                    (
                        "claim",
                        e,
                        q.unwrap_or_else(|| NO_EVIDENCE.into()),
                        topic.clone().unwrap_or_else(|| "no topic".into()),
                    )
                }
                Object::Evidence { claim, payload, .. } => {
                    let (kind, q) = match payload {
                        Payload::Command { argv, .. } => (
                            "command",
                            argv.first()
                                .map(|a| a.rsplit('/').next().unwrap_or(a).to_string())
                                .unwrap_or_default(),
                        ),
                        Payload::Source { url, .. } => ("source", host(url)),
                        Payload::Derivation { .. } => ("derivation", "derivation".into()),
                    };
                    let a = m.index.get(claim).copied();
                    if let Some(a) = a {
                        m.edges.push((i, a));
                        // The claim takes over the source of its first evidence
                        if m.source[a as usize] == NO_EVIDENCE
                            || kind != "derivation" && m.source[a as usize] == "derivation"
                        {
                            m.source[a as usize] = q.clone();
                        }
                    }
                    let topic = a.map(|a| m.topic[a as usize].clone()).unwrap_or_default();
                    (kind, 0, q, topic)
                }
            };
            m.seed
                .push(u64::from_str_radix(&object[..16], 16).unwrap_or(i as u64));
            m.index.insert(object.clone(), i);
            m.hashes.push(object.clone());
            m.nr.push(b.number(object).unwrap_or(0));
            m.kind.push(kind);
            m.text.push(text_of(b, object).chars().take(300).collect());
            m.level.push(level);
            m.author.push(z.author.clone());
            m.line.push(zi as u32);
            m.time.push(z.time.clone());
            m.source.push(source);
            m.topic.push(topic);
        }
        m
    }

    /// Group index per node and the group names, by size descending.
    pub fn groups(&self, by: &str) -> (Vec<u32>, Vec<String>) {
        let key: &Vec<String> = match by {
            "source" => &self.source,
            "topic" => &self.topic,
            _ => &self.author,
        };
        let mut count: HashMap<&str, usize> = HashMap::new();
        for s in key {
            *count.entry(s).or_default() += 1;
        }
        let mut names: Vec<&str> = count.keys().copied().collect();
        names.sort_by(|a, b| count[b].cmp(&count[a]).then(a.cmp(b)));
        let idx: HashMap<&str, u32> = names
            .iter()
            .enumerate()
            .map(|(i, n)| (*n, i as u32))
            .collect();
        (
            key.iter().map(|s| idx[s.as_str()]).collect(),
            names.into_iter().map(String::from).collect(),
        )
    }
}

/// Color of a piece of evidence: red (retracted or last check failed), amber (expired),
/// green (last checked successfully, or a derivation), grey (never checked).
fn evidence_color(
    e: &eval::Input,
    last: &HashMap<Hash, (usize, bool)>,
    kind: &str,
    h: &Hash,
) -> Color {
    if e.retracted.contains(h) || e.failed.contains(h) {
        Color::Red
    } else if e.expired.contains(h) {
        Color::Amber
    } else if kind == "derivation" || last.contains_key(h) {
        Color::Green
    } else {
        Color::Grey
    }
}

pub fn color_code(f: Color) -> u8 {
    match f {
        Color::Green => 0,
        Color::Amber => 1,
        Color::Grey => 2,
        Color::Red => 3,
    }
}

/// Colors of all nodes recorded after `n` log lines (255 = not recorded yet).
/// `with_files = false` leaves out file expiry (timeline).
pub fn colors(b: &Ledger, m: &Model, n: usize, now: i64, with_files: bool) -> Vec<u8> {
    let vf = Expiry::until(b, n, now);
    let e = eval::input_until(b, n, |h| {
        if with_files {
            vf.reason(h).is_some()
        } else {
            vf.reason_without_files(h).is_some()
        }
    });
    let z = eval::evaluate(&e);
    let last = eval::last_checks_until(b, n);
    (0..m.hashes.len())
        .map(|i| {
            if m.line[i] as usize >= n {
                return 255;
            }
            let h = &m.hashes[i];
            color_code(if m.kind[i] == "claim" {
                z.get(h).map_or(Color::Grey, State::color)
            } else {
                evidence_color(&e, &last, m.kind[i], h)
            })
        })
        .collect()
}

/// Graph JSON in columns: compact even with 10,000 nodes.
pub fn graph_json(
    m: &Model,
    colors: &[u8],
    pos: &[[f32; 3]],
    group: &[u32],
    groups: &[String],
    snapshot: Value,
) -> Value {
    let r = |x: f32| (x * 100.0).round() / 100.0;
    let mut edges = Vec::with_capacity(m.edges.len() * 2);
    for &(a, b) in &m.edges {
        edges.push(a);
        edges.push(b);
    }
    let mut authors: Vec<&str> = m.author.iter().map(String::as_str).collect();
    authors.sort_unstable();
    authors.dedup();
    let aidx: HashMap<&str, usize> = authors.iter().enumerate().map(|(i, a)| (*a, i)).collect();
    json!({
        "snapshot": snapshot,
        "groups": groups,
        "authors": authors,
        "nodes": {
            "hash": m.hashes,
            "nr": m.nr,
            "type": m.kind,
            "text": m.text,
            "color": colors,
            "level": m.level,
            "group": group,
            "author": m.author.iter().map(|a| aidx[a.as_str()]).collect::<Vec<_>>(),
            "line": m.line,
            "time": m.time,
        },
        "edges": edges,
        "pos": pos.iter().flat_map(|p| p.map(r)).collect::<Vec<f32>>(),
    })
}

/// Subgraph around a node: premises up to `depth` steps down, conclusions up to `depth` steps up,
/// plus the evidence of all included claims.
pub fn focus(m: &Model, i: u32, depth: usize) -> (Vec<u32>, Vec<(u32, u32)>) {
    let mut down: Vec<Vec<u32>> = vec![vec![]; m.hashes.len()];
    let mut up: Vec<Vec<u32>> = vec![vec![]; m.hashes.len()];
    for &(a, b) in &m.edges {
        down[b as usize].push(a);
        up[a as usize].push(b);
    }
    let mut inside: HashSet<u32> = HashSet::from([i]);
    for direction in [&down, &up] {
        let mut rim = vec![i];
        for _ in 0..depth {
            let mut new = vec![];
            for k in rim {
                for &j in &direction[k as usize] {
                    if inside.insert(j) {
                        new.push(j);
                    }
                }
            }
            rim = new;
        }
    }
    // The evidence of included claims belongs in, so one can see what every claim stands on
    for &(a, b) in &m.edges {
        if m.kind[a as usize] != "claim" && inside.contains(&b) {
            inside.insert(a);
        }
    }
    let mut nodes: Vec<u32> = inside.into_iter().collect();
    nodes.sort_unstable();
    let local: HashMap<u32, u32> = nodes
        .iter()
        .enumerate()
        .map(|(k, &j)| (j, k as u32))
        .collect();
    let edges = m
        .edges
        .iter()
        .filter_map(|(a, b)| Some((*local.get(a)?, *local.get(b)?)))
        .collect();
    (nodes, edges)
}

/// Details of a node for the sidebar.
pub fn node_json(b: &Ledger, m: &Model, i: usize, now: i64) -> Value {
    let h = &m.hashes[i];
    let vf = Expiry::new(b, now);
    let e = eval::input(b, |x| vf.reason(x).is_some());
    let z = eval::evaluate(&e);
    let (mut premises, mut evidence, mut conclusions) = (vec![], vec![], vec![]);
    for &(a, c) in &m.edges {
        if c as usize == i {
            if m.kind[a as usize] == "claim" {
                premises.push(a);
            } else {
                evidence.push(a);
            }
        } else if a as usize == i {
            conclusions.push(c);
        }
    }
    let history: Vec<Value> = b
        .entries
        .iter()
        .enumerate()
        .filter(|(_, zl)| concerns(zl, h))
        .map(|(k, zl)| json!({ "index": k, "entry": zl }))
        .collect();
    let (color, state, reasons_, why) = if m.kind[i] == "claim" {
        let zs = z.get(h).copied().unwrap_or_default();
        (
            zs.color(),
            zs.describe(),
            reasons(b, &zs, &vf, h),
            why_json(b, &z, &vf, h),
        )
    } else {
        let last = eval::last_checks(b);
        let f = evidence_color(&e, &last, m.kind[i], h);
        let mut g = vec![];
        if let Some(reason) = vf.reason(h) {
            g.push(format!("stale: {reason}"));
        }
        if let Some((k, ok)) = last.get(h) {
            g.push(format!(
                "last check on {}: {}",
                b.entries[*k].time,
                if *ok { "passed" } else { "FAILED" }
            ));
        }
        let desc = match f {
            Color::Red if e.retracted.contains(h) => "retracted",
            Color::Red => "refuted",
            Color::Amber => "stale",
            Color::Grey => "never checked",
            Color::Green => "verified",
        };
        (f, desc.to_string(), g, Value::Null)
    };
    // Structured explanation for the sidebar (the UI phrases it; `reasons` stays for the CLI wording)
    let last = eval::last_checks(b);
    let (own_evidence, root_causes) = if m.kind[i] == "claim" {
        let ev: Vec<Value> = evidence_of(b, h)
            .into_iter()
            .map(|x| evidence_info(b, &e, &last, &vf, x))
            .collect();
        (ev, root_causes(b, &z, &e, &last, &vf, h))
    } else {
        (vec![evidence_info(b, &e, &last, &vf, h)], vec![])
    };
    json!({
        "evidence_info": own_evidence,
        "root_causes": root_causes,
        "dependents": dependents(m, i),
        "index": i,
        "hash": h,
        "nr": m.nr[i],
        "type": m.kind[i],
        "text": text_of(b, h),
        "object": b.objects[h],
        "color": color,
        "state": state,
        "reasons": reasons_,
        "why": why,
        "premises": premises,
        "evidence": evidence,
        "conclusions": conclusions,
        "author": m.author[i],
        "history": history,
    })
}

/// Number of claims that depend on node `i`, directly or further up.
fn dependents(m: &Model, i: usize) -> usize {
    let mut up: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(a, c) in &m.edges {
        up.entry(a).or_default().push(c);
    }
    let mut seen = HashSet::new();
    let mut open = vec![i as u32];
    while let Some(x) = open.pop() {
        for &c in up.get(&x).into_iter().flatten() {
            if seen.insert(c) {
                open.push(c);
            }
        }
    }
    seen.iter()
        .filter(|&&c| m.kind[c as usize] == "claim")
        .count()
}

/// One piece of evidence with its current status in a single record:
/// `ok`, `derived`, `unchecked`, `failed`, `expired`, `files_changed` or `retracted`.
fn evidence_info(
    b: &Ledger,
    e: &eval::Input,
    last: &HashMap<Hash, (usize, bool)>,
    vf: &Expiry,
    ev: &Hash,
) -> Value {
    let Some(Object::Evidence {
        payload, expiry, ..
    }) = b.objects.get(ev)
    else {
        return Value::Null;
    };
    let (kind, label, expected) = match payload {
        Payload::Command {
            argv,
            expected_exit,
            output,
            ..
        } => (
            "command",
            argv.join(" "),
            match output {
                Some(o) => format!("exit {expected_exit} and {o}"),
                None => format!("exit {expected_exit}"),
            },
        ),
        Payload::Source { url, expected, .. } => ("source", url.clone(), expected.clone()),
        Payload::Derivation { rule } => ("derivation", rule.clone(), String::new()),
    };
    let checked = last_check(b, ev, false);
    let ok = last_check(b, ev, true);
    let value = checked.and_then(|z| match &z.event {
        Event::Check { value, .. } => value.clone(),
        _ => None,
    });
    let expired = e.expired.contains(ev);
    let status = if e.retracted.contains(ev) {
        "retracted"
    } else if e.failed.contains(ev) {
        "failed"
    } else if expired && expiry == "files" {
        "files_changed"
    } else if expired {
        "expired"
    } else if kind == "derivation" && !last.contains_key(ev) {
        "derived"
    } else if last.contains_key(ev) {
        "ok"
    } else {
        "unchecked"
    };
    let since = ok
        .or_else(|| b.entries.iter().find(|z| concerns(z, ev)))
        .and_then(|z| time::parse(&z.time));
    let expires = since.and_then(|t| ends_at(expiry, t)).map(time::format);
    let retraction = retraction_of(b, ev).map(|z| match &z.event {
        Event::Retract { reason, .. } => {
            json!({ "time": z.time, "author": z.author, "reason": reason })
        }
        _ => Value::Null,
    });
    json!({
        "nr": b.number(ev),
        "hash": ev,
        "kind": kind,
        "label": label,
        "status": status,
        "expiry": expiry,
        "expires": expires,
        "checked": checked.map(|z| &z.time),
        "last_ok": ok.map(|z| &z.time),
        "value": value,
        "expected": expected,
        // Only the list of changed files ("… on <time>: a.txt, b.txt")
        "files": if status == "files_changed" {
            vf.reason(ev).and_then(|r| r.split_once("Z: ").map(|x| x.1.to_string()))
        } else {
            None
        },
        "retraction": retraction,
    })
}

/// The actual triggers below a claim: itself and the premises (transitively) that have a problem of their own
/// (retracted, refuted, stale, unsupported), not only because of their premises. Order: depth first, as in `why`.
fn root_causes(
    b: &Ledger,
    z: &HashMap<Hash, State>,
    e: &eval::Input,
    last: &HashMap<Hash, (usize, bool)>,
    vf: &Expiry,
    h: &Hash,
) -> Vec<Value> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut open = vec![h.clone()];
    while let Some(x) = open.pop() {
        if !seen.insert(x.clone()) {
            continue;
        }
        let Some(zs) = z.get(&x) else { continue };
        if zs.red.is_some() || zs.stale || zs.unsupported {
            let retraction = (zs.red == Some(Red::Retracted))
                .then(|| retraction_of(b, &x))
                .flatten()
                .map(|r| match &r.event {
                    Event::Retract { reason, .. } => {
                        json!({ "time": r.time, "author": r.author, "reason": reason })
                    }
                    _ => Value::Null,
                });
            let evidence: Vec<Value> = evidence_of(b, &x)
                .into_iter()
                .map(|ev| evidence_info(b, e, last, vf, ev))
                .filter(|v| !matches!(v["status"].as_str(), Some("ok" | "derived")))
                .collect();
            out.push(json!({
                "nr": b.number(&x),
                "hash": x,
                "text": text_of(b, &x),
                "color": zs.color(),
                "state": zs.describe(),
                "retraction": retraction,
                "evidence": evidence,
            }));
            if zs.red == Some(Red::Retracted) {
                continue; // a retracted claim is the cause; what lies below it no longer matters here
            }
        }
        if let Some(Object::Claim { depends_on, .. }) = b.objects.get(&x) {
            for g in depends_on.iter().rev() {
                if z.get(g).is_some_and(State::problem) {
                    open.push(g.clone());
                }
            }
        }
    }
    out
}

const MAX_STEPS: usize = 1500;

/// End of validity of a piece of evidence from its expiry class and reference time (like `Expiry::reason`, without file expiry).
fn ends_at(expiry: &str, since: i64) -> Option<i64> {
    match expiry.split_once(':') {
        Some(("ttl", d)) => Some(since.saturating_add(time::duration(d)?)),
        Some(("until", t)) => time::parse(t),
        _ => None,
    }
}

/// Color changes per step, incremental: only affected nodes and their conclusions are re-evaluated
/// (rules as in `eval::evaluate`, tested against `colors`). A step is one log line; long logs are
/// condensed to at most `MAX_STEPS` steps. "now" is the time of the last line of the step.
pub fn timeline(b: &Ledger, m: &Model) -> Value {
    let n = m.hashes.len();
    let l = b.entries.len();
    let mut up: Vec<Vec<u32>> = vec![vec![]; n];
    let mut evidence: Vec<Vec<u32>> = vec![vec![]; n];
    let mut premises: Vec<Vec<u32>> = vec![vec![]; n];
    let mut target = vec![u32::MAX; n];
    for &(a, c) in &m.edges {
        if m.kind[a as usize] == "claim" {
            up[a as usize].push(c);
            premises[c as usize].push(a);
        } else {
            evidence[c as usize].push(a);
            target[a as usize] = c;
        }
    }
    let expiry: Vec<&str> = m
        .hashes
        .iter()
        .map(|h| match &b.objects[h] {
            Object::Evidence { expiry, .. } => expiry.as_str(),
            _ => "",
        })
        .collect();
    let (mut retracted, mut failed, mut checked, mut expired, mut recorded) = (
        vec![false; n],
        vec![false; n],
        vec![false; n],
        vec![false; n],
        vec![false; n],
    );
    let mut end: Vec<Option<i64>> = vec![None; n];
    let mut deadlines: BinaryHeap<Reverse<(i64, u32)>> = BinaryHeap::new();
    let mut state = vec![State::default(); n];
    let mut color = vec![255u8; n];
    let mut now = i64::MIN;
    let steps = l.min(MAX_STEPS);
    let mut out = vec![];
    for s in 0..steps {
        let from = (s * l).div_ceil(steps);
        let until = ((s + 1) * l).div_ceil(steps);
        let mut open: BTreeSet<u32> = BTreeSet::new();
        let mut kinds = vec![];
        for zl in &b.entries[from..until] {
            let t = time::parse(&zl.time).unwrap_or(0);
            now = now.max(t);
            let mut deadline = |i: usize, end: &mut Vec<Option<i64>>, expired: &mut Vec<bool>| {
                end[i] = ends_at(expiry[i], t);
                expired[i] = end[i].is_some_and(|e| now >= e);
                if let Some(e) = end[i] {
                    deadlines.push(Reverse((e, i as u32)));
                }
            };
            kinds.push(match &zl.event {
                Event::Record { object, .. } => {
                    let i = m.index[object] as usize;
                    if !recorded[i] {
                        recorded[i] = true;
                        if m.kind[i] != "claim" {
                            deadline(i, &mut end, &mut expired);
                            open.insert(target[i]);
                        }
                        open.insert(i as u32);
                    } else if retracted[i] {
                        // Recorded again after its retraction: counts again
                        retracted[i] = false;
                        open.extend([i as u32, target[i]]);
                    }
                    "record"
                }
                Event::Check { evidence, ok, .. } => {
                    if let Some(&i) = m.index.get(evidence) {
                        let i = i as usize;
                        failed[i] = !ok;
                        checked[i] = true;
                        if *ok {
                            deadline(i, &mut end, &mut expired);
                        }
                        open.extend([i as u32, target[i]]);
                    }
                    if *ok { "check" } else { "failed_check" }
                }
                Event::Retract { object, .. } => {
                    if let Some(&i) = m.index.get(object) {
                        retracted[i as usize] = true;
                        open.extend([i, target[i as usize]]);
                    }
                    "retract"
                }
                Event::Observation { .. } => "observation",
                Event::Attach { .. } => "attach",
            });
        }
        // Time-based expiry up to the end of the step
        while let Some(&Reverse((e, i))) = deadlines.peek() {
            if e > now {
                break;
            }
            deadlines.pop();
            let i = i as usize;
            if end[i] == Some(e) && !expired[i] {
                expired[i] = true;
                open.extend([i as u32, target[i]]);
            }
        }
        open.remove(&u32::MAX);
        // Index = log order = topological: smallest open node first
        let mut changes = vec![];
        while let Some(i) = open.pop_first() {
            let i = i as usize;
            if !recorded[i] {
                continue;
            }
            let f = if m.kind[i] == "claim" {
                let active: Vec<usize> = evidence[i]
                    .iter()
                    .map(|&k| k as usize)
                    .filter(|&k| recorded[k] && !retracted[k])
                    .collect();
                let red = if retracted[i] {
                    Some(Red::Retracted)
                } else if active.iter().any(|&k| failed[k]) {
                    Some(Red::Refuted)
                } else {
                    None
                };
                let ok = red.is_none();
                let new = State {
                    red,
                    stale: ok && active.iter().any(|&k| expired[k]),
                    unsupported: ok && active.is_empty(),
                    at_risk: ok && premises[i].iter().any(|&g| state[g as usize].problem()),
                };
                if new.problem() != state[i].problem() {
                    open.extend(up[i].iter().copied());
                }
                state[i] = new;
                new.color()
            } else if retracted[i] || failed[i] {
                Color::Red
            } else if expired[i] {
                Color::Amber
            } else if m.kind[i] == "derivation" || checked[i] {
                Color::Green
            } else {
                Color::Grey
            };
            let f = color_code(f);
            if f != color[i] {
                color[i] = f;
                changes.push(json!([i, f]));
            }
        }
        let zl = &b.entries[until - 1];
        out.push(json!({ "until": until, "time": zl.time, "author": zl.author, "kinds": kinds, "changes": changes }));
    }
    json!({ "lines": l, "steps": out, "note": "File expiry is not part of the timeline (historical file contents are unknown)." })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After every step the incremental timeline yields the same colors as the full evaluation.
    #[test]
    fn timeline_equals_full_evaluation() {
        let d = tempfile::tempdir().unwrap();
        crate::serve::synth::generate(d.path(), 1200).unwrap();
        let b = Ledger::open(d.path()).unwrap();
        let (amber_or_red, evidence_expired) = compare_timeline(&b);
        assert!(amber_or_red > 20, "cascades occur: {amber_or_red}");
        assert!(evidence_expired > 0, "time-based expiry occurs");
    }

    /// Evidence recorded again after its retraction counts again, in the timeline as in the full evaluation.
    #[test]
    fn timeline_after_retraction_and_recording_again() {
        use crate::model::{Channel, Exit, Origin};
        use crate::ops::{self, Ctx, RunArgs};
        let d = tempfile::tempdir().unwrap();
        crate::store::init(d.path(), false).unwrap();
        let ctx = Ctx {
            root: d.path().to_path_buf(),
            author: "test".into(),
            channel: Channel::Cli,
            now: time::now_secs(),
            time_set: false,
            fetch: crate::check::Fetch::Net,
        };
        let run = || RunArgs {
            claim: "#1".into(),
            exit: Exit::Code(0),
            files: vec![],
            expiry: None,
            checker: Origin::Own,
            cwd: ".".into(),
            argv: vec!["true".into()],
            output: None,
        };
        ops::claim(&ctx, "A".into(), &[], None, false).unwrap();
        ops::run(&ctx, run()).unwrap();
        ops::retract(&ctx, "#2", "wrong".into()).unwrap();
        ops::run(&ctx, run()).unwrap();
        let b = Ledger::open(d.path()).unwrap();
        compare_timeline(&b);
        assert_eq!(
            colors(&b, &Model::new(&b), b.entries.len(), ctx.now, false)[0],
            color_code(Color::Green)
        );
    }

    /// Steps through the timeline and compares every step with the full evaluation.
    /// Returns the number of amber or red nodes at the end and how often evidence expired.
    fn compare_timeline(b: &Ledger) -> (usize, usize) {
        let m = Model::new(b);
        let zl = timeline(b, &m);
        let mut color = vec![255u8; m.hashes.len()];
        let (mut amber_or_red, mut evidence_expired) = (0, 0);
        for s in zl["steps"].as_array().unwrap() {
            for a in s["changes"].as_array().unwrap() {
                let (i, f) = (
                    a[0].as_u64().unwrap() as usize,
                    a[1].as_u64().unwrap() as u8,
                );
                color[i] = f;
                if f == 1 && m.kind[i] != "claim" {
                    evidence_expired += 1;
                }
            }
            let until = s["until"].as_u64().unwrap() as usize;
            let now = time::parse(s["time"].as_str().unwrap()).unwrap();
            assert_eq!(
                color,
                colors(b, &m, until, now, false),
                "step until {until}"
            );
            amber_or_red = color.iter().filter(|&&f| f == 1 || f == 3).count();
        }
        (amber_or_red, evidence_expired)
    }
}
