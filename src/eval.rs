//! States from the fixed rules (SPEC §3), hand-written in one pass in log order.
//! Log order is topological: `depends_on` only refers to claims recorded earlier.

use crate::model::{Event, Hash, Object};
use crate::store::Ledger;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Default, Debug, Clone)]
pub struct Input {
    /// Claims in topological order with their premises
    pub claims: Vec<(Hash, Vec<Hash>)>,
    /// claim → evidence
    pub evidence: HashMap<Hash, Vec<Hash>>,
    /// claims and evidence whose retraction is in force (see `retractions_until`)
    pub retracted: HashSet<Hash>,
    /// evidence whose last check failed
    pub failed: HashSet<Hash>,
    /// evidence that expired since its last successful check
    pub expired: HashSet<Hash>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Red {
    Retracted,
    Refuted,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    pub red: Option<Red>,
    pub stale: bool,
    pub at_risk: bool,
    pub unsupported: bool,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Color {
    Green,
    Amber,
    Grey,
    Red,
}

impl Color {
    pub fn name(self) -> &'static str {
        match self {
            Color::Green => "green",
            Color::Amber => "amber",
            Color::Grey => "grey",
            Color::Red => "red",
        }
    }
}

impl State {
    pub fn problem(&self) -> bool {
        self.red.is_some() || self.stale || self.unsupported || self.at_risk
    }

    /// Precedence red > amber (stale/at-risk) > grey (unsupported) > green.
    pub fn color(&self) -> Color {
        if self.red.is_some() {
            Color::Red
        } else if self.stale || self.at_risk {
            Color::Amber
        } else if self.unsupported {
            Color::Grey
        } else {
            Color::Green
        }
    }

    pub fn describe(&self) -> String {
        let mut t = vec![];
        match self.red {
            Some(Red::Retracted) => t.push("retracted"),
            Some(Red::Refuted) => t.push("refuted"),
            None => {}
        }
        if self.stale {
            t.push("stale");
        }
        if self.at_risk {
            t.push("at-risk");
        }
        if self.unsupported {
            t.push("unsupported");
        }
        if t.is_empty() {
            t.push("verified");
        }
        t.join(", ")
    }
}

pub fn evaluate(e: &Input) -> HashMap<Hash, State> {
    let mut z: HashMap<Hash, State> = HashMap::new();
    let none = vec![];
    for (a, premises) in &e.claims {
        let active: Vec<&Hash> = e
            .evidence
            .get(a)
            .unwrap_or(&none)
            .iter()
            .filter(|b| !e.retracted.contains(*b))
            .collect();
        let red = if e.retracted.contains(a) {
            Some(Red::Retracted)
        } else if active.iter().any(|b| e.failed.contains(*b)) {
            Some(Red::Refuted)
        } else {
            None
        };
        let ok = red.is_none();
        let state = State {
            red,
            stale: ok && active.iter().any(|b| e.expired.contains(*b)),
            unsupported: ok && active.is_empty(),
            // An unknown premise counts as a problem (only happens in a damaged ledger)
            at_risk: ok && premises.iter().any(|g| z.get(g).is_none_or(State::problem)),
        };
        z.insert(a.clone(), state);
    }
    z
}

/// Last check per evidence: (index of the log entry, ok)
pub fn last_checks(b: &Ledger) -> HashMap<Hash, (usize, bool)> {
    last_checks_until(b, b.entries.len())
}

/// Like `last_checks`, but only the first `n` log entries (timeline).
pub fn last_checks_until(b: &Ledger, n: usize) -> HashMap<Hash, (usize, bool)> {
    let mut m = HashMap::new();
    for (i, z) in b.entries[..n].iter().enumerate() {
        if let Event::Check { evidence, ok, .. } = &z.event {
            m.insert(evidence.clone(), (i, *ok));
        }
    }
    m
}

/// Retractions in force: object → index of the log entry that retracted it.
pub fn retractions(b: &Ledger) -> HashMap<&Hash, usize> {
    retractions_until(b, b.entries.len())
}

/// Like `retractions`, but only the first `n` log entries (timeline). A retraction applies to what was
/// recorded before it: recording the same content again afterwards (same hash, e.g. the same command run
/// again as evidence) makes the object count again.
pub fn retractions_until(b: &Ledger, n: usize) -> HashMap<&Hash, usize> {
    let mut m = HashMap::new();
    for (i, z) in b.entries[..n].iter().enumerate() {
        match &z.event {
            Event::Retract { object, .. } => {
                m.entry(object).or_insert(i);
            }
            Event::Record { object, .. } => {
                m.remove(object);
            }
            _ => {}
        }
    }
    m
}

/// Input from the ledger. `expired` decides per evidence (from M2: expiry classes).
pub fn input(b: &Ledger, expired: impl Fn(&Hash) -> bool) -> Input {
    input_until(b, b.entries.len(), expired)
}

/// Input from the first `n` log entries (timeline).
pub fn input_until(b: &Ledger, n: usize, expired: impl Fn(&Hash) -> bool) -> Input {
    let mut e = Input::default();
    let mut seen = HashSet::new();
    for z in &b.entries[..n] {
        match &z.event {
            Event::Record { object, .. } if seen.insert(object.clone()) => {
                match &b.objects[object] {
                    Object::Claim { depends_on, .. } => {
                        e.claims.push((object.clone(), depends_on.clone()))
                    }
                    Object::Evidence { claim, .. } => e
                        .evidence
                        .entry(claim.clone())
                        .or_default()
                        .push(object.clone()),
                }
            }
            _ => {}
        }
    }
    e.retracted = retractions_until(b, n).into_keys().cloned().collect();
    for (b, (_, ok)) in last_checks_until(b, n) {
        if !ok {
            e.failed.insert(b);
        }
    }
    for bs in e.evidence.values() {
        for b in bs {
            if expired(b) {
                e.expired.insert(b.clone());
            }
        }
    }
    e
}
