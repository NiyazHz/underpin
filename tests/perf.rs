//! Non-functional (SPEC §4): `status` on 10,000 claims in under 1 s.
//! Usage: cargo test --release --test perf -- --ignored

use quipu_ledger::model::{Channel, Event, Object, Origin, Payload};
use quipu_ledger::store::{self, Ledger};
use std::process::Command;
use std::time::Instant;

#[test]
#[ignore]
fn status_on_ten_thousand_claims() {
    let d = tempfile::tempdir().unwrap();
    store::init(d.path(), false).unwrap();
    let mut b = Ledger::open(d.path()).unwrap();
    let mut ev = vec![];
    let mut previous: Vec<String> = vec![];
    for i in 0..10_000u64 {
        let depends_on = previous
            .iter()
            .rev()
            .take((i % 3) as usize)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let (h, e) = b
            .store(
                Object::Claim {
                    text: format!("claim {i}"),
                    topic: None,
                    depends_on,
                },
                ev.len() as u64,
            )
            .unwrap();
        ev.push(e);
        let evidence = Object::Evidence {
            claim: h.clone(),
            payload: Payload::Derivation {
                rule: format!("r{i}"),
            },
            expiry: "never".into(),
            checker: Origin::Unknown,
        };
        let (_, e) = b.store(evidence, ev.len() as u64).unwrap();
        ev.push(e);
        previous.push(h);
    }
    let first = previous[0].clone();
    ev.push(Event::Retract {
        object: first,
        reason: "cascade over everything".into(),
    });
    b.append("test", Channel::Cli, "2026-10-23T00:00:00Z", ev)
        .unwrap();
    assert!(Ledger::fsck(d.path()).unwrap().is_empty());
    let t = Instant::now();
    let o = Command::new(env!("CARGO_BIN_EXE_quipu"))
        .args(["--json", "status"])
        .current_dir(d.path())
        .output()
        .unwrap();
    let took = t.elapsed();
    assert!(o.status.success());
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 10_000);
    eprintln!("status on 10,000 claims: {took:?}");
    assert!(took.as_secs_f64() < 1.0, "{took:?}");
}
