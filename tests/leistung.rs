//! Nicht funktional (VORGABEN §4): `status` auf 10.000 Aussagen unter 1 s.
//! Aufruf: cargo test --release --test leistung -- --ignored

use quipu_ledger::model::{Ereignis, Herkunft, Kanal, Nutzlast, Objekt};
use quipu_ledger::store::{self, Buch};
use std::process::Command;
use std::time::Instant;

#[test]
#[ignore]
fn status_auf_zehntausend_aussagen() {
    let d = tempfile::tempdir().unwrap();
    store::init(d.path(), false).unwrap();
    let mut b = Buch::oeffnen(d.path()).unwrap();
    let mut ev = vec![];
    let mut vorige: Vec<String> = vec![];
    for i in 0..10_000u64 {
        let beruht_auf = vorige
            .iter()
            .rev()
            .take((i % 3) as usize)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let (h, e) = b
            .speichere(
                Objekt::Aussage {
                    text: format!("Aussage {i}"),
                    art: None,
                    beruht_auf,
                },
                ev.len() as u64,
            )
            .unwrap();
        ev.push(e);
        let beleg = Objekt::Beleg {
            aussage: h.clone(),
            nutzlast: Nutzlast::Ableitung {
                regel: format!("r{i}"),
            },
            verfall: "nie".into(),
            pruefmittel_von: Herkunft::Unbekannt,
        };
        let (_, e) = b.speichere(beleg, ev.len() as u64).unwrap();
        ev.push(e);
        vorige.push(h);
    }
    let erstes = vorige[0].clone();
    ev.push(Ereignis::Storno {
        objekt: erstes,
        grund: "Kaskade über alles".into(),
    });
    b.anhaengen("test", Kanal::Cli, "2026-10-23T00:00:00Z", ev)
        .unwrap();
    assert!(Buch::fsck(d.path()).unwrap().is_empty());
    let t = Instant::now();
    let o = Command::new(env!("CARGO_BIN_EXE_quipu"))
        .args(["--json", "status"])
        .current_dir(d.path())
        .output()
        .unwrap();
    let dauer = t.elapsed();
    assert!(o.status.success());
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 10_000);
    eprintln!("status auf 10.000 Aussagen: {dauer:?}");
    assert!(dauer.as_secs_f64() < 1.0, "{dauer:?}");
}
