//! Verfall eines Belegs, gemessen gegen seine letzte erfolgreiche Prüfung (VORGABEN §3).

use crate::model::{Ereignis, Hash, Nutzlast, Objekt, Zeile};
use crate::pruefen;
use crate::store::Buch;
use crate::zeit;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

pub struct Verfall<'a> {
    buch: &'a Buch,
    jetzt: i64,
    /// Letzte erfolgreiche Prüfung je Beleg
    letzte_ok: HashMap<&'a Hash, &'a Zeile>,
    /// Erste Buchung je Beleg (Bezug, falls nie erfolgreich geprüft)
    buchung: HashMap<&'a Hash, &'a Zeile>,
    /// Datei-Hashes je Musterliste, damit der Baum nur einmal je Muster gelesen wird
    dateien: RefCell<HashMap<Vec<String>, BTreeMap<String, Hash>>>,
}

impl<'a> Verfall<'a> {
    pub fn neu(buch: &'a Buch, jetzt: i64) -> Verfall<'a> {
        Self::bis(buch, buch.zeilen.len(), jetzt)
    }

    /// Verfall nach den ersten `n` Log-Zeilen (Zeitleiste).
    pub fn bis(buch: &'a Buch, n: usize, jetzt: i64) -> Verfall<'a> {
        let mut letzte_ok = HashMap::new();
        let mut buchung = HashMap::new();
        for z in &buch.zeilen[..n] {
            match &z.ereignis {
                Ereignis::Pruefung {
                    beleg, ok: true, ..
                } => {
                    letzte_ok.insert(beleg, z);
                }
                Ereignis::Buchung { objekt, .. } => {
                    buchung.entry(objekt).or_insert(z);
                }
                _ => {}
            }
        }
        Verfall {
            buch,
            jetzt,
            letzte_ok,
            buchung,
            dateien: RefCell::new(HashMap::new()),
        }
    }

    pub fn jetzt(&self) -> i64 {
        self.jetzt
    }

    /// Nur zeitlicher Verfall: Datei-Hashes lassen sich für ein Log-Präfix nicht rekonstruieren (Zeitleiste).
    pub fn grund_ohne_dateien(&self, beleg: &Hash) -> Option<String> {
        match self.buch.objekte.get(beleg) {
            Some(Objekt::Beleg { verfall, .. }) if verfall == "dateien" => None,
            _ => self.grund(beleg),
        }
    }

    /// `Some(grund)`, wenn der Beleg seit seiner letzten erfolgreichen Prüfung verfallen ist.
    pub fn grund(&self, beleg: &Hash) -> Option<String> {
        let Some(Objekt::Beleg {
            verfall, nutzlast, ..
        }) = self.buch.objekte.get(beleg)
        else {
            return None;
        };
        let bezug = self
            .letzte_ok
            .get(beleg)
            .or_else(|| self.buchung.get(beleg))?;
        let seit = zeit::parse(&bezug.zeit).unwrap_or(0);
        let geprueft = if self.letzte_ok.contains_key(beleg) {
            "letzter erfolgreicher Prüfung"
        } else {
            "Buchung (nie erfolgreich geprüft)"
        };
        match verfall.split_once(':') {
            Some(("ttl", d)) => {
                let ende = seit + zeit::dauer(d)?;
                (self.jetzt >= ende).then(|| {
                    format!(
                        "{verfall} seit {geprueft} am {} abgelaufen am {}",
                        bezug.zeit,
                        zeit::format(ende)
                    )
                })
            }
            Some(("bis", t)) => {
                let ende = zeit::parse(t)?;
                (self.jetzt >= ende).then(|| format!("{verfall} erreicht"))
            }
            None if verfall == "dateien" => {
                let Nutzlast::Befehl {
                    dateien: muster, ..
                } = nutzlast
                else {
                    return None;
                };
                let alt = match &bezug.ereignis {
                    Ereignis::Pruefung { dateien, .. } => dateien.clone(),
                    _ => BTreeMap::new(),
                };
                let neu = self.hashes(muster);
                let mut geaendert: Vec<&String> = alt
                    .keys()
                    .chain(neu.keys())
                    .filter(|k| alt.get(*k) != neu.get(*k))
                    .collect();
                geaendert.sort();
                geaendert.dedup();
                (!geaendert.is_empty()).then(|| {
                    let liste = geaendert
                        .iter()
                        .take(5)
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let mehr = if geaendert.len() > 5 {
                        format!(" und {} weitere", geaendert.len() - 5)
                    } else {
                        String::new()
                    };
                    format!(
                        "Dateien seit {geprueft} am {} geändert: {liste}{mehr}",
                        bezug.zeit
                    )
                })
            }
            _ => None,
        }
    }

    pub fn hashes(&self, muster: &[String]) -> BTreeMap<String, Hash> {
        if let Some(h) = self.dateien.borrow().get(muster) {
            return h.clone();
        }
        let h = pruefen::datei_hashes(&self.buch.wurzel, muster).unwrap_or_default();
        self.dateien.borrow_mut().insert(muster.to_vec(), h.clone());
        h
    }
}
