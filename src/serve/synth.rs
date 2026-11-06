//! Synthetic replay ledger (self-generated data) for the v0.2a pilot and the tests.
//! One piece of evidence per claim: facts (command or source) on level 1, conclusions (derivation) above.
//! Some sources expire after two hours; at the end checks fail and facts are retracted,
//! so the timeline shows cascades.

use crate::model::{Channel, Event, Exit, Extractor, Object, Origin, Payload};
use crate::store::{self, Ledger, Result, err};
use crate::time;
use std::collections::BTreeMap;
use std::path::Path;

struct Rng(u64);

impl Rng {
    fn n(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

const AGENTS: [&str; 5] = ["agent-a", "agent-b", "agent-c", "agent-d", "human"];
const TOPICS: [&str; 6] = [
    "checkout",
    "warehouse",
    "shipping",
    "prices",
    "customers",
    "reports",
];

struct Writer {
    ledger: Ledger,
    pending: Vec<Event>,
    records: u64,
    time: i64,
    author: &'static str,
}

impl Writer {
    fn record(&mut self, o: Object) -> Result<String> {
        let (h, ev) = self.ledger.store(o, self.records)?;
        self.records += 1;
        self.pending.push(ev);
        Ok(h)
    }
    fn event(&mut self, e: Event) {
        self.pending.push(e);
    }
    /// Writes pending events as one time/author group and advances the clock.
    fn flush(&mut self) -> Result<()> {
        let ev = std::mem::take(&mut self.pending);
        if !ev.is_empty() {
            let z = time::format(self.time);
            self.ledger.append(self.author, Channel::Cli, &z, ev)?;
        }
        self.records = 0;
        self.time += 600;
        Ok(())
    }
}

fn check(evidence: &str, ok: bool) -> Event {
    Event::Check {
        evidence: evidence.into(),
        ok,
        value: Some(if ok { "0" } else { "1" }.into()),
        files: BTreeMap::new(),
        content: None,
    }
}

/// Creates a replay ledger with about `nodes` nodes in `dir`. Returns (objects, log lines).
pub fn generate(dir: &Path, nodes: usize) -> Result<(usize, usize)> {
    std::fs::create_dir_all(dir)?;
    if !store::init(dir, true)? {
        return err(format!("{}: ledger already exists", dir.display()));
    }
    let (_lock, ledger) = store::lock(dir)?;
    let mut s = Writer {
        ledger,
        pending: vec![],
        records: 0,
        time: time::parse("2026-01-01").unwrap_or(0),
        author: AGENTS[0],
    };
    let mut r = Rng(0x5EED_1234_ABCD);
    let claims = nodes / 2;
    let facts = claims * 2 / 5;
    // (hash, level, agent, evidence)
    let mut list: Vec<(String, u32, usize, String)> = vec![];
    let mut agent = 0;
    for i in 0..claims {
        if i % 20 == 0 {
            s.flush()?;
            agent = r.n(AGENTS.len());
            s.author = AGENTS[agent];
        }
        let topic = TOPICS[r.n(TOPICS.len())];
        let (text, depends_on, level) = if i < facts {
            (format!("Fact {i}: {topic} value {}", r.n(1000)), vec![], 1)
        } else {
            let k = 1 + r.n(3);
            let mut g: Vec<String> = vec![];
            let mut e = 1;
            for _ in 0..k {
                // Recent claims, mostly by the same agent, chains up to level 6 (flat, as in real ledgers)
                let foreign = r.n(100) < 15;
                let mut j = list.len() - 1 - r.n(list.len().min(800));
                for attempt in 0..=30 {
                    if list[j].1 < 6 && (foreign || list[j].2 == agent) {
                        break;
                    }
                    j = if attempt < 30 {
                        list.len() - 1 - r.n(list.len().min(800))
                    } else {
                        r.n(facts) // no suitable candidate: a fact
                    };
                }
                g.push(list[j].0.clone());
                e = e.max(list[j].1 + 1);
            }
            g.sort();
            g.dedup();
            (
                format!("Conclusion {i}: {topic} follows from {} premises", g.len()),
                g,
                e,
            )
        };
        let h = s.record(Object::Claim {
            text,
            topic: Some(topic.into()),
            depends_on,
        })?;
        let payload = if level > 1 {
            Payload::Derivation {
                rule: "synthetic".into(),
            }
        } else if r.n(2) == 0 {
            Payload::Command {
                argv: vec!["pytest".into(), format!("tests/test_{topic}.py::t{i}")],
                cwd: ".".into(),
                expected_exit: Exit::Code(0),
                files: vec![],
                output: None,
                merged_output: false,
            }
        } else {
            Payload::Source {
                url: format!("https://data.example.org/{topic}/{i}.json"),
                extractor: Extractor::Json {
                    path: ".value".into(),
                    buckets: None,
                    date_only: false,
                },
                expected: "\"ok\"".into(),
            }
        };
        let expiry = match &payload {
            Payload::Source { .. } if r.n(10) == 0 => "ttl:2h",
            Payload::Source { .. } => "ttl:90d",
            _ => "never",
        };
        let derivation = matches!(payload, Payload::Derivation { .. });
        let b = s.record(Object::Evidence {
            claim: h.clone(),
            payload,
            expiry: expiry.into(),
            checker: Origin::Unknown,
        })?;
        if !derivation {
            s.event(check(&b, true));
        }
        list.push((h, level, agent, b));
    }
    s.flush()?;
    // Later: some checks fail, some facts are retracted
    s.author = "human";
    for k in 0..(claims / 160).max(3) {
        let j = r.n(facts);
        s.event(check(&list[j].3, false));
        if k % 3 == 2 {
            s.flush()?;
        }
    }
    for _ in 0..(claims / 250).max(2) {
        let j = r.n(facts);
        s.event(Event::Retract {
            object: list[j].0.clone(),
            reason: "synthetic: premise withdrawn".into(),
        });
        s.flush()?;
    }
    s.flush()?;
    Ok((s.ledger.objects.len(), s.ledger.entries.len()))
}
