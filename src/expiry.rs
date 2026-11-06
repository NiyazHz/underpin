//! Expiry of a piece of evidence, measured against its last successful check (SPEC §3).

use crate::check;
use crate::model::{Entry, Event, Hash, Object, Payload};
use crate::store::Ledger;
use crate::time;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

pub struct Expiry<'a> {
    ledger: &'a Ledger,
    now: i64,
    /// Last successful check per evidence
    last_ok: HashMap<&'a Hash, &'a Entry>,
    /// First record per evidence (reference point if never checked successfully)
    record: HashMap<&'a Hash, &'a Entry>,
    /// File hashes per pattern list, so the tree is read only once per pattern
    files: RefCell<HashMap<Vec<String>, BTreeMap<String, Hash>>>,
}

impl<'a> Expiry<'a> {
    pub fn new(ledger: &'a Ledger, now: i64) -> Expiry<'a> {
        Self::until(ledger, ledger.entries.len(), now)
    }

    /// Expiry after the first `n` log entries (timeline).
    pub fn until(ledger: &'a Ledger, n: usize, now: i64) -> Expiry<'a> {
        let mut last_ok = HashMap::new();
        let mut record = HashMap::new();
        for z in &ledger.entries[..n] {
            match &z.event {
                Event::Check {
                    evidence, ok: true, ..
                } => {
                    last_ok.insert(evidence, z);
                }
                Event::Record { object, .. } => {
                    record.entry(object).or_insert(z);
                }
                _ => {}
            }
        }
        Expiry {
            ledger,
            now,
            last_ok,
            record,
            files: RefCell::new(HashMap::new()),
        }
    }

    pub fn now(&self) -> i64 {
        self.now
    }

    /// Time-based expiry only: file hashes cannot be reconstructed for a log prefix (timeline).
    pub fn reason_without_files(&self, evidence: &Hash) -> Option<String> {
        match self.ledger.objects.get(evidence) {
            Some(Object::Evidence { expiry, .. }) if expiry == "files" => None,
            _ => self.reason(evidence),
        }
    }

    /// `Some(reason)` if the evidence expired since its last successful check.
    pub fn reason(&self, evidence: &Hash) -> Option<String> {
        let Some(Object::Evidence {
            expiry, payload, ..
        }) = self.ledger.objects.get(evidence)
        else {
            return None;
        };
        let reference = self
            .last_ok
            .get(evidence)
            .or_else(|| self.record.get(evidence))?;
        let since = time::parse(&reference.time).unwrap_or(0);
        let checked = if self.last_ok.contains_key(evidence) {
            "last successful check"
        } else {
            "recording (never checked successfully)"
        };
        match expiry.split_once(':') {
            Some(("ttl", d)) => {
                let end = since.saturating_add(time::duration(d)?);
                (self.now >= end).then(|| {
                    format!(
                        "{expiry} since {checked} on {} expired on {}",
                        reference.time,
                        time::format(end)
                    )
                })
            }
            Some(("until", t)) => {
                let end = time::parse(t)?;
                (self.now >= end).then(|| format!("{expiry} reached"))
            }
            None if expiry == "files" => {
                let Payload::Command {
                    files: patterns, ..
                } = payload
                else {
                    return None;
                };
                let old = match &reference.event {
                    Event::Check { files, .. } => files.clone(),
                    _ => BTreeMap::new(),
                };
                let new = self.hashes(patterns);
                let mut changed: Vec<&String> = old
                    .keys()
                    .chain(new.keys())
                    .filter(|k| old.get(*k) != new.get(*k))
                    .collect();
                changed.sort();
                changed.dedup();
                (!changed.is_empty()).then(|| {
                    let list = changed
                        .iter()
                        .take(5)
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let more = if changed.len() > 5 {
                        format!(" and {} more", changed.len() - 5)
                    } else {
                        String::new()
                    };
                    format!(
                        "files changed since {checked} on {}: {list}{more}",
                        reference.time
                    )
                })
            }
            _ => None,
        }
    }

    pub fn hashes(&self, patterns: &[String]) -> BTreeMap<String, Hash> {
        if let Some(h) = self.files.borrow().get(patterns) {
            return h.clone();
        }
        let h = check::file_hashes(&self.ledger.root, patterns).unwrap_or_default();
        self.files.borrow_mut().insert(patterns.to_vec(), h.clone());
        h
    }
}
