//! Synthetisches Rückspielbuch (selbst erzeugte Daten) für den Vorversuch v0.2a und die Tests.
//! Je Aussage ein Beleg: Fakten (Befehl oder Quelle) auf Ebene 1, Folgerungen (Ableitung) darüber.
//! Einige Quellen verfallen nach zwei Stunden; am Ende schlagen Prüfungen fehl und Fakten werden storniert,
//! damit die Zeitleiste Kaskaden zeigt.

use crate::model::{Ereignis, Exit, Extraktor, Herkunft, Kanal, Nutzlast, Objekt};
use crate::store::{self, Buch, Ergebnis, fehler};
use crate::zeit;
use std::collections::BTreeMap;
use std::path::Path;

struct Zufall(u64);

impl Zufall {
    fn n(&mut self, bis: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bis as u64) as usize
    }
}

const AGENTEN: [&str; 5] = ["agent-a", "agent-b", "agent-c", "agent-d", "mensch"];
const THEMEN: [&str; 6] = ["kasse", "lager", "versand", "preise", "kunden", "berichte"];

struct Schreiber {
    buch: Buch,
    offen: Vec<Ereignis>,
    buchungen: u64,
    zeit: i64,
    autor: &'static str,
}

impl Schreiber {
    fn buche(&mut self, o: Objekt) -> Ergebnis<String> {
        let (h, ev) = self.buch.speichere(o, self.buchungen)?;
        self.buchungen += 1;
        self.offen.push(ev);
        Ok(h)
    }
    fn ereignis(&mut self, e: Ereignis) {
        self.offen.push(e);
    }
    /// Schreibt offene Ereignisse als eine Zeit/Autor-Gruppe und rückt die Uhr vor.
    fn fertig(&mut self) -> Ergebnis<()> {
        let ev = std::mem::take(&mut self.offen);
        if !ev.is_empty() {
            let z = zeit::format(self.zeit);
            self.buch.anhaengen(self.autor, Kanal::Cli, &z, ev)?;
        }
        self.buchungen = 0;
        self.zeit += 600;
        Ok(())
    }
}

fn pruefung(beleg: &str, ok: bool) -> Ereignis {
    Ereignis::Pruefung {
        beleg: beleg.into(),
        ok,
        wert: Some(if ok { "0" } else { "1" }.into()),
        dateien: BTreeMap::new(),
        inhalt: None,
    }
}

/// Legt in `verz` ein Rückspielbuch mit etwa `knoten` Knoten an. Rückgabe: (Objekte, Log-Zeilen).
pub fn erzeugen(verz: &Path, knoten: usize) -> Ergebnis<(usize, usize)> {
    std::fs::create_dir_all(verz)?;
    if !store::init(verz, true)? {
        return fehler(format!("{}: Buch existiert schon", verz.display()));
    }
    let (_sperre, buch) = store::sperren(verz)?;
    let mut s = Schreiber {
        buch,
        offen: vec![],
        buchungen: 0,
        zeit: zeit::parse("2026-01-01").unwrap_or(0),
        autor: AGENTEN[0],
    };
    let mut r = Zufall(0x5EED_1234_ABCD);
    let aussagen = knoten / 2;
    let fakten = aussagen * 2 / 5;
    // (hash, ebene, agent, beleg)
    let mut liste: Vec<(String, u32, usize, String)> = vec![];
    let mut agent = 0;
    for i in 0..aussagen {
        if i % 20 == 0 {
            s.fertig()?;
            agent = r.n(AGENTEN.len());
            s.autor = AGENTEN[agent];
        }
        let thema = THEMEN[r.n(THEMEN.len())];
        let (text, beruht_auf, ebene) = if i < fakten {
            (format!("Fakt {i}: {thema} Wert {}", r.n(1000)), vec![], 1)
        } else {
            let k = 1 + r.n(3);
            let mut g: Vec<String> = vec![];
            let mut e = 1;
            for _ in 0..k {
                // Jüngere Aussagen, meist vom selben Agenten, Ketten bis Ebene 6 (wie in echten Büchern flach)
                let fremd = r.n(100) < 15;
                let mut j = liste.len() - 1 - r.n(liste.len().min(800));
                for versuch in 0..=30 {
                    if liste[j].1 < 6 && (fremd || liste[j].2 == agent) {
                        break;
                    }
                    j = if versuch < 30 {
                        liste.len() - 1 - r.n(liste.len().min(800))
                    } else {
                        r.n(fakten) // kein passender Kandidat: ein Fakt
                    };
                }
                g.push(liste[j].0.clone());
                e = e.max(liste[j].1 + 1);
            }
            g.sort();
            g.dedup();
            (
                format!("Folgerung {i}: {thema} folgt aus {} Grundlagen", g.len()),
                g,
                e,
            )
        };
        let h = s.buche(Objekt::Aussage {
            text,
            art: Some(thema.into()),
            beruht_auf,
        })?;
        let nutzlast = if ebene > 1 {
            Nutzlast::Ableitung {
                regel: "synthetisch".into(),
            }
        } else if r.n(2) == 0 {
            Nutzlast::Befehl {
                argv: vec!["pytest".into(), format!("tests/test_{thema}.py::t{i}")],
                cwd: ".".into(),
                erwarteter_exit: Exit::Code(0),
                dateien: vec![],
                ausgabe: None,
            }
        } else {
            Nutzlast::Quelle {
                url: format!("https://daten.example.org/{thema}/{i}.json"),
                extraktor: Extraktor::Json {
                    pfad: ".wert".into(),
                    stufen: None,
                    datum_tag: false,
                },
                erwartet: "\"ok\"".into(),
            }
        };
        let verfall = match &nutzlast {
            Nutzlast::Quelle { .. } if r.n(10) == 0 => "ttl:2h",
            Nutzlast::Quelle { .. } => "ttl:90d",
            _ => "nie",
        };
        let ableitung = matches!(nutzlast, Nutzlast::Ableitung { .. });
        let b = s.buche(Objekt::Beleg {
            aussage: h.clone(),
            nutzlast,
            verfall: verfall.into(),
            pruefmittel_von: Herkunft::Unbekannt,
        })?;
        if !ableitung {
            s.ereignis(pruefung(&b, true));
        }
        liste.push((h, ebene, agent, b));
    }
    s.fertig()?;
    // Später: einige Prüfungen schlagen fehl, einige Fakten werden storniert
    s.autor = "mensch";
    for k in 0..(aussagen / 160).max(3) {
        let j = r.n(fakten);
        s.ereignis(pruefung(&liste[j].3, false));
        if k % 3 == 2 {
            s.fertig()?;
        }
    }
    for _ in 0..(aussagen / 250).max(2) {
        let j = r.n(fakten);
        s.ereignis(Ereignis::Storno {
            objekt: liste[j].0.clone(),
            grund: "synthetisch: Grundlage zurückgezogen".into(),
        });
        s.fertig()?;
    }
    s.fertig()?;
    Ok((s.buch.objekte.len(), s.buch.zeilen.len()))
}
