//! Zustände aus den festen Regeln (VORGABEN §3), von Hand in einem Durchgang in Log-Reihenfolge.
//! Die Log-Reihenfolge ist topologisch: `beruht_auf` verweist nur auf vorher gebuchte Aussagen.

use crate::model::{Ereignis, Hash, Objekt};
use crate::store::Buch;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Default, Debug, Clone)]
pub struct Eingabe {
    /// Aussagen in topologischer Reihenfolge mit ihren Grundlagen
    pub aussagen: Vec<(Hash, Vec<Hash>)>,
    /// Aussage → Belege
    pub belege: HashMap<Hash, Vec<Hash>>,
    /// stornierte Aussagen und Belege
    pub storniert: HashSet<Hash>,
    /// Belege, deren letzte Prüfung fehlschlug
    pub fehl: HashSet<Hash>,
    /// Belege, die seit der letzten erfolgreichen Prüfung verfallen sind
    pub verfallen: HashSet<Hash>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Rot {
    Storniert,
    Widerlegt,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Zustand {
    pub rot: Option<Rot>,
    pub faellig: bool,
    pub gefaehrdet: bool,
    pub unbelegt: bool,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Farbe {
    Gruen,
    Gelb,
    Grau,
    Rot,
}

impl Zustand {
    pub fn problem(&self) -> bool {
        self.rot.is_some() || self.faellig || self.unbelegt || self.gefaehrdet
    }

    /// Vorrang rot > gelb (fällig/gefährdet) > grau (unbelegt) > grün.
    pub fn farbe(&self) -> Farbe {
        if self.rot.is_some() {
            Farbe::Rot
        } else if self.faellig || self.gefaehrdet {
            Farbe::Gelb
        } else if self.unbelegt {
            Farbe::Grau
        } else {
            Farbe::Gruen
        }
    }

    pub fn beschreibung(&self) -> String {
        let mut t = vec![];
        match self.rot {
            Some(Rot::Storniert) => t.push("storniert"),
            Some(Rot::Widerlegt) => t.push("widerlegt"),
            None => {}
        }
        if self.faellig {
            t.push("fällig");
        }
        if self.gefaehrdet {
            t.push("gefährdet");
        }
        if self.unbelegt {
            t.push("unbelegt");
        }
        if t.is_empty() {
            t.push("gültig");
        }
        t.join(", ")
    }
}

pub fn auswerten(e: &Eingabe) -> HashMap<Hash, Zustand> {
    let mut z: HashMap<Hash, Zustand> = HashMap::new();
    let leer = vec![];
    for (a, grundlagen) in &e.aussagen {
        let aktiv: Vec<&Hash> = e
            .belege
            .get(a)
            .unwrap_or(&leer)
            .iter()
            .filter(|b| !e.storniert.contains(*b))
            .collect();
        let rot = if e.storniert.contains(a) {
            Some(Rot::Storniert)
        } else if aktiv.iter().any(|b| e.fehl.contains(*b)) {
            Some(Rot::Widerlegt)
        } else {
            None
        };
        let ok = rot.is_none();
        let zustand = Zustand {
            rot,
            faellig: ok && aktiv.iter().any(|b| e.verfallen.contains(*b)),
            unbelegt: ok && aktiv.is_empty(),
            // Unbekannte Grundlage gilt als Problem (kommt nur bei beschädigtem Buch vor)
            gefaehrdet: ok
                && grundlagen
                    .iter()
                    .any(|g| z.get(g).is_none_or(Zustand::problem)),
        };
        z.insert(a.clone(), zustand);
    }
    z
}

/// Letzte Prüfung je Beleg: (Index der Log-Zeile, ok)
pub fn letzte_pruefungen(buch: &Buch) -> HashMap<Hash, (usize, bool)> {
    letzte_pruefungen_bis(buch, buch.zeilen.len())
}

/// Wie `letzte_pruefungen`, aber nur die ersten `n` Log-Zeilen (Zeitleiste).
pub fn letzte_pruefungen_bis(buch: &Buch, n: usize) -> HashMap<Hash, (usize, bool)> {
    let mut m = HashMap::new();
    for (i, z) in buch.zeilen[..n].iter().enumerate() {
        if let Ereignis::Pruefung { beleg, ok, .. } = &z.ereignis {
            m.insert(beleg.clone(), (i, *ok));
        }
    }
    m
}

/// Eingabe aus dem Buch. `verfallen` entscheidet je Beleg (ab M2: Verfallsklassen).
pub fn eingabe(buch: &Buch, verfallen: impl Fn(&Hash) -> bool) -> Eingabe {
    eingabe_bis(buch, buch.zeilen.len(), verfallen)
}

/// Eingabe aus den ersten `n` Log-Zeilen (Zeitleiste).
pub fn eingabe_bis(buch: &Buch, n: usize, verfallen: impl Fn(&Hash) -> bool) -> Eingabe {
    let mut e = Eingabe::default();
    let mut gesehen = HashSet::new();
    for z in &buch.zeilen[..n] {
        match &z.ereignis {
            Ereignis::Buchung { objekt, .. } if gesehen.insert(objekt.clone()) => {
                match &buch.objekte[objekt] {
                    Objekt::Aussage { beruht_auf, .. } => {
                        e.aussagen.push((objekt.clone(), beruht_auf.clone()))
                    }
                    Objekt::Beleg { aussage, .. } => e
                        .belege
                        .entry(aussage.clone())
                        .or_default()
                        .push(objekt.clone()),
                }
            }
            Ereignis::Storno { objekt, .. } => {
                e.storniert.insert(objekt.clone());
            }
            _ => {}
        }
    }
    for (b, (_, ok)) in letzte_pruefungen_bis(buch, n) {
        if !ok {
            e.fehl.insert(b);
        }
    }
    for bs in e.belege.values() {
        for b in bs {
            if verfallen(b) {
                e.verfallen.insert(b.clone());
            }
        }
    }
    e
}
