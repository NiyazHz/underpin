//! Graph-Modell für die Oberfläche: Knoten (Aussagen und Belege), Kanten, Ebenen, Gruppen, Farben,
//! Knoten-Details und Zeitleiste. Alles nur lesend aus dem Buch.

use crate::eval::{self, Farbe, Rot, Zustand};
use crate::model::{Ereignis, Hash, Nutzlast, Objekt};
use crate::ops::{betrifft, gruende, text_von, why_json};
use crate::store::Buch;
use crate::verfall::Verfall;
use crate::zeit;
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

/// Struktur des Graphen; ändert sich nur mit dem Log.
pub struct Modell {
    pub hashes: Vec<Hash>,
    pub index: HashMap<Hash, u32>,
    pub nr: Vec<usize>,
    /// "aussage", "befehl", "quelle", "ableitung"
    pub typ: Vec<&'static str>,
    pub text: Vec<String>,
    pub ebene: Vec<u32>,
    pub kanten: Vec<(u32, u32)>,
    pub autor: Vec<String>,
    /// Log-Zeile und Zeit der ersten Buchung
    pub zeile: Vec<u32>,
    pub zeit: Vec<String>,
    pub quelle: Vec<String>,
    pub art: Vec<String>,
    pub saat: Vec<u64>,
}

fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

impl Modell {
    pub fn neu(b: &Buch) -> Modell {
        let mut m = Modell {
            hashes: vec![],
            index: HashMap::new(),
            nr: vec![],
            typ: vec![],
            text: vec![],
            ebene: vec![],
            kanten: vec![],
            autor: vec![],
            zeile: vec![],
            zeit: vec![],
            quelle: vec![],
            art: vec![],
            saat: vec![],
        };
        // Log-Reihenfolge ist topologisch: Grundlagen und Aussage eines Belegs sind vorher gebucht
        for (zi, z) in b.zeilen.iter().enumerate() {
            let Ereignis::Buchung { objekt, .. } = &z.ereignis else {
                continue;
            };
            if m.index.contains_key(objekt) {
                continue;
            }
            let i = m.hashes.len() as u32;
            let o = &b.objekte[objekt];
            let (typ, ebene, quelle, art) = match o {
                Objekt::Aussage {
                    beruht_auf, art, ..
                } => {
                    let mut e = 1;
                    let mut q = None;
                    for g in beruht_auf {
                        if let Some(&j) = m.index.get(g) {
                            m.kanten.push((j, i));
                            e = e.max(m.ebene[j as usize] + 1);
                            q.get_or_insert_with(|| m.quelle[j as usize].clone());
                        }
                    }
                    (
                        "aussage",
                        e,
                        q.unwrap_or_else(|| "ohne Beleg".into()),
                        art.clone().unwrap_or_else(|| "ohne Thema".into()),
                    )
                }
                Objekt::Beleg {
                    aussage, nutzlast, ..
                } => {
                    let (typ, q) = match nutzlast {
                        Nutzlast::Befehl { argv, .. } => (
                            "befehl",
                            argv.first()
                                .map(|a| a.rsplit('/').next().unwrap_or(a).to_string())
                                .unwrap_or_default(),
                        ),
                        Nutzlast::Quelle { url, .. } => ("quelle", host(url)),
                        Nutzlast::Ableitung { .. } => ("ableitung", "ableitung".into()),
                    };
                    let a = m.index.get(aussage).copied();
                    if let Some(a) = a {
                        m.kanten.push((i, a));
                        // Die Aussage übernimmt die Quelle ihres ersten Belegs
                        if m.quelle[a as usize] == "ohne Beleg"
                            || typ != "ableitung" && m.quelle[a as usize] == "ableitung"
                        {
                            m.quelle[a as usize] = q.clone();
                        }
                    }
                    let art = a.map(|a| m.art[a as usize].clone()).unwrap_or_default();
                    (typ, 0, q, art)
                }
            };
            m.saat
                .push(u64::from_str_radix(&objekt[..16], 16).unwrap_or(i as u64));
            m.index.insert(objekt.clone(), i);
            m.hashes.push(objekt.clone());
            m.nr.push(b.nummer(objekt).unwrap_or(0));
            m.typ.push(typ);
            m.text.push(text_von(b, objekt).chars().take(300).collect());
            m.ebene.push(ebene);
            m.autor.push(z.autor.clone());
            m.zeile.push(zi as u32);
            m.zeit.push(z.zeit.clone());
            m.quelle.push(quelle);
            m.art.push(art);
        }
        m
    }

    /// Gruppenindex je Knoten und die Gruppennamen, nach Größe absteigend.
    pub fn gruppen(&self, nach: &str) -> (Vec<u32>, Vec<String>) {
        let schluessel: &Vec<String> = match nach {
            "quelle" => &self.quelle,
            "art" => &self.art,
            _ => &self.autor,
        };
        let mut zahl: HashMap<&str, usize> = HashMap::new();
        for s in schluessel {
            *zahl.entry(s).or_default() += 1;
        }
        let mut namen: Vec<&str> = zahl.keys().copied().collect();
        namen.sort_by(|a, b| zahl[b].cmp(&zahl[a]).then(a.cmp(b)));
        let idx: HashMap<&str, u32> = namen
            .iter()
            .enumerate()
            .map(|(i, n)| (*n, i as u32))
            .collect();
        (
            schluessel.iter().map(|s| idx[s.as_str()]).collect(),
            namen.into_iter().map(String::from).collect(),
        )
    }
}

/// Farbe eines Belegs: rot (storniert oder letzte Prüfung fehlgeschlagen), gelb (verfallen),
/// grün (zuletzt erfolgreich geprüft oder Ableitung), grau (nie geprüft).
fn beleg_farbe(
    e: &eval::Eingabe,
    letzte: &HashMap<Hash, (usize, bool)>,
    typ: &str,
    h: &Hash,
) -> Farbe {
    if e.storniert.contains(h) || e.fehl.contains(h) {
        Farbe::Rot
    } else if e.verfallen.contains(h) {
        Farbe::Gelb
    } else if typ == "ableitung" || letzte.contains_key(h) {
        Farbe::Gruen
    } else {
        Farbe::Grau
    }
}

pub fn farbcode(f: Farbe) -> u8 {
    match f {
        Farbe::Gruen => 0,
        Farbe::Gelb => 1,
        Farbe::Grau => 2,
        Farbe::Rot => 3,
    }
}

/// Farben aller nach `n` Log-Zeilen gebuchten Knoten (255 = noch nicht gebucht).
/// `mit_dateien = false` lässt Datei-Verfall weg (Zeitleiste).
pub fn farben(b: &Buch, m: &Modell, n: usize, jetzt: i64, mit_dateien: bool) -> Vec<u8> {
    let vf = Verfall::bis(b, n, jetzt);
    let e = eval::eingabe_bis(b, n, |h| {
        if mit_dateien {
            vf.grund(h).is_some()
        } else {
            vf.grund_ohne_dateien(h).is_some()
        }
    });
    let z = eval::auswerten(&e);
    let letzte = eval::letzte_pruefungen_bis(b, n);
    (0..m.hashes.len())
        .map(|i| {
            if m.zeile[i] as usize >= n {
                return 255;
            }
            let h = &m.hashes[i];
            farbcode(if m.typ[i] == "aussage" {
                z.get(h).map_or(Farbe::Grau, Zustand::farbe)
            } else {
                beleg_farbe(&e, &letzte, m.typ[i], h)
            })
        })
        .collect()
}

/// Graph-JSON spaltenweise: kompakt auch bei 10.000 Knoten.
pub fn graph_json(
    m: &Modell,
    farben: &[u8],
    pos: &[[f32; 3]],
    gruppe: &[u32],
    gruppen: &[String],
    stand: Value,
) -> Value {
    let r = |x: f32| (x * 100.0).round() / 100.0;
    let mut kanten = Vec::with_capacity(m.kanten.len() * 2);
    for &(a, b) in &m.kanten {
        kanten.push(a);
        kanten.push(b);
    }
    let mut autoren: Vec<&str> = m.autor.iter().map(String::as_str).collect();
    autoren.sort_unstable();
    autoren.dedup();
    let aidx: HashMap<&str, usize> = autoren.iter().enumerate().map(|(i, a)| (*a, i)).collect();
    json!({
        "stand": stand,
        "gruppen": gruppen,
        "autoren": autoren,
        "knoten": {
            "hash": m.hashes,
            "nr": m.nr,
            "typ": m.typ,
            "text": m.text,
            "farbe": farben,
            "ebene": m.ebene,
            "gruppe": gruppe,
            "autor": m.autor.iter().map(|a| aidx[a.as_str()]).collect::<Vec<_>>(),
            "zeile": m.zeile,
            "zeit": m.zeit,
        },
        "kanten": kanten,
        "pos": pos.iter().flat_map(|p| p.map(r)).collect::<Vec<f32>>(),
    })
}

/// Teilgraph um einen Knoten: Grundlagen bis `tiefe` Schritte abwärts, Folgerungen bis `tiefe` aufwärts,
/// dazu die Belege aller enthaltenen Aussagen.
pub fn fokus(m: &Modell, i: u32, tiefe: usize) -> (Vec<u32>, Vec<(u32, u32)>) {
    let mut unten: Vec<Vec<u32>> = vec![vec![]; m.hashes.len()];
    let mut oben: Vec<Vec<u32>> = vec![vec![]; m.hashes.len()];
    for &(a, b) in &m.kanten {
        unten[b as usize].push(a);
        oben[a as usize].push(b);
    }
    let mut drin: HashSet<u32> = HashSet::from([i]);
    for richtung in [&unten, &oben] {
        let mut rand = vec![i];
        for _ in 0..tiefe {
            let mut neu = vec![];
            for k in rand {
                for &j in &richtung[k as usize] {
                    if drin.insert(j) {
                        neu.push(j);
                    }
                }
            }
            rand = neu;
        }
    }
    // Belege der enthaltenen Aussagen gehören dazu, damit man sieht, worauf jede Aussage steht
    for &(a, b) in &m.kanten {
        if m.typ[a as usize] != "aussage" && drin.contains(&b) {
            drin.insert(a);
        }
    }
    let mut knoten: Vec<u32> = drin.into_iter().collect();
    knoten.sort_unstable();
    let lokal: HashMap<u32, u32> = knoten
        .iter()
        .enumerate()
        .map(|(k, &j)| (j, k as u32))
        .collect();
    let kanten = m
        .kanten
        .iter()
        .filter_map(|(a, b)| Some((*lokal.get(a)?, *lokal.get(b)?)))
        .collect();
    (knoten, kanten)
}

/// Details eines Knotens für die Seitenleiste.
pub fn knoten_json(b: &Buch, m: &Modell, i: usize, jetzt: i64) -> Value {
    let h = &m.hashes[i];
    let vf = Verfall::neu(b, jetzt);
    let e = eval::eingabe(b, |x| vf.grund(x).is_some());
    let z = eval::auswerten(&e);
    let (mut grundlagen, mut belege, mut folgerungen) = (vec![], vec![], vec![]);
    for &(a, c) in &m.kanten {
        if c as usize == i {
            if m.typ[a as usize] == "aussage" {
                grundlagen.push(a);
            } else {
                belege.push(a);
            }
        } else if a as usize == i {
            folgerungen.push(c);
        }
    }
    let historie: Vec<Value> = b
        .zeilen
        .iter()
        .enumerate()
        .filter(|(_, zl)| betrifft(zl, h))
        .map(|(k, zl)| json!({ "index": k, "zeile": zl }))
        .collect();
    let (farbe, zustand, gruende_, why) = if m.typ[i] == "aussage" {
        let zs = z.get(h).copied().unwrap_or_default();
        (
            zs.farbe(),
            zs.beschreibung(),
            gruende(b, &zs, &vf, h),
            why_json(b, &z, &vf, h),
        )
    } else {
        let letzte = eval::letzte_pruefungen(b);
        let f = beleg_farbe(&e, &letzte, m.typ[i], h);
        let mut g = vec![];
        if let Some(grund) = vf.grund(h) {
            g.push(format!("fällig: {grund}"));
        }
        if let Some((k, ok)) = letzte.get(h) {
            g.push(format!(
                "letzte Prüfung am {}: {}",
                b.zeilen[*k].zeit,
                if *ok { "erfolgreich" } else { "FEHLGESCHLAGEN" }
            ));
        }
        let beschr = match f {
            Farbe::Rot if e.storniert.contains(h) => "storniert",
            Farbe::Rot => "widerlegt",
            Farbe::Gelb => "fällig",
            Farbe::Grau => "nie geprüft",
            Farbe::Gruen => "gültig",
        };
        (f, beschr.to_string(), g, Value::Null)
    };
    json!({
        "index": i,
        "hash": h,
        "nr": m.nr[i],
        "typ": m.typ[i],
        "text": text_von(b, h),
        "objekt": b.objekte[h],
        "farbe": farbe,
        "zustand": zustand,
        "gruende": gruende_,
        "why": why,
        "grundlagen": grundlagen,
        "belege": belege,
        "folgerungen": folgerungen,
        "autor": m.autor[i],
        "historie": historie,
    })
}

const MAX_SCHRITTE: usize = 1500;

/// Ablauf eines Belegs aus Verfallsklasse und Bezugszeit (wie `Verfall::grund`, ohne Datei-Verfall).
fn ablauf(verfall: &str, bezug: i64) -> Option<i64> {
    match verfall.split_once(':') {
        Some(("ttl", d)) => Some(bezug + zeit::dauer(d)?),
        Some(("bis", t)) => zeit::parse(t),
        _ => None,
    }
}

/// Farbänderungen je Schritt, inkrementell: nur betroffene Knoten und ihre Folgerungen werden neu bewertet
/// (Regeln wie `eval::auswerten`, geprüft im Test gegen `farben`). Ein Schritt ist eine Log-Zeile; lange Logs
/// werden zu höchstens `MAX_SCHRITTE` Schritten zusammengefasst. „jetzt“ ist die Zeit der letzten Zeile des Schritts.
pub fn zeitleiste(b: &Buch, m: &Modell) -> Value {
    let n = m.hashes.len();
    let l = b.zeilen.len();
    let mut oben: Vec<Vec<u32>> = vec![vec![]; n];
    let mut belege: Vec<Vec<u32>> = vec![vec![]; n];
    let mut grundlagen: Vec<Vec<u32>> = vec![vec![]; n];
    let mut ziel = vec![u32::MAX; n];
    for &(a, c) in &m.kanten {
        if m.typ[a as usize] == "aussage" {
            oben[a as usize].push(c);
            grundlagen[c as usize].push(a);
        } else {
            belege[c as usize].push(a);
            ziel[a as usize] = c;
        }
    }
    let verfall: Vec<&str> = m
        .hashes
        .iter()
        .map(|h| match &b.objekte[h] {
            Objekt::Beleg { verfall, .. } => verfall.as_str(),
            _ => "",
        })
        .collect();
    let (mut storniert, mut fehl, mut geprueft, mut verfallen, mut gebucht) = (
        vec![false; n],
        vec![false; n],
        vec![false; n],
        vec![false; n],
        vec![false; n],
    );
    let mut ende: Vec<Option<i64>> = vec![None; n];
    let mut fristen: BinaryHeap<Reverse<(i64, u32)>> = BinaryHeap::new();
    let mut zust = vec![Zustand::default(); n];
    let mut farbe = vec![255u8; n];
    let mut jetzt = i64::MIN;
    let schritte = l.min(MAX_SCHRITTE);
    let mut aus = vec![];
    for s in 0..schritte {
        let von = (s * l).div_ceil(schritte);
        let bis = ((s + 1) * l).div_ceil(schritte);
        let mut offen: BTreeSet<u32> = BTreeSet::new();
        let mut arten = vec![];
        for zl in &b.zeilen[von..bis] {
            let t = zeit::parse(&zl.zeit).unwrap_or(0);
            jetzt = jetzt.max(t);
            let mut frist = |i: usize, ende: &mut Vec<Option<i64>>, verfallen: &mut Vec<bool>| {
                ende[i] = ablauf(verfall[i], t);
                verfallen[i] = ende[i].is_some_and(|e| jetzt >= e);
                if let Some(e) = ende[i] {
                    fristen.push(Reverse((e, i as u32)));
                }
            };
            arten.push(match &zl.ereignis {
                Ereignis::Buchung { objekt, .. } => {
                    let i = m.index[objekt] as usize;
                    if !gebucht[i] {
                        gebucht[i] = true;
                        if m.typ[i] != "aussage" {
                            frist(i, &mut ende, &mut verfallen);
                            offen.insert(ziel[i]);
                        }
                        offen.insert(i as u32);
                    }
                    "buchung"
                }
                Ereignis::Pruefung { beleg, ok, .. } => {
                    if let Some(&i) = m.index.get(beleg) {
                        let i = i as usize;
                        fehl[i] = !ok;
                        geprueft[i] = true;
                        if *ok {
                            frist(i, &mut ende, &mut verfallen);
                        }
                        offen.extend([i as u32, ziel[i]]);
                    }
                    if *ok { "pruefung" } else { "fehlpruefung" }
                }
                Ereignis::Storno { objekt, .. } => {
                    if let Some(&i) = m.index.get(objekt) {
                        storniert[i as usize] = true;
                        offen.extend([i, ziel[i as usize]]);
                    }
                    "storno"
                }
                Ereignis::Beobachtung { .. } => "beobachtung",
                Ereignis::Anheften { .. } => "anheften",
            });
        }
        // Zeitlicher Verfall bis zum Ende des Schritts
        while let Some(&Reverse((e, i))) = fristen.peek() {
            if e > jetzt {
                break;
            }
            fristen.pop();
            let i = i as usize;
            if ende[i] == Some(e) && !verfallen[i] {
                verfallen[i] = true;
                offen.extend([i as u32, ziel[i]]);
            }
        }
        offen.remove(&u32::MAX);
        // Index = Log-Reihenfolge = topologisch: kleinster offener Knoten zuerst
        let mut aenderungen = vec![];
        while let Some(i) = offen.pop_first() {
            let i = i as usize;
            if !gebucht[i] {
                continue;
            }
            let f = if m.typ[i] == "aussage" {
                let aktiv: Vec<usize> = belege[i]
                    .iter()
                    .map(|&k| k as usize)
                    .filter(|&k| gebucht[k] && !storniert[k])
                    .collect();
                let rot = if storniert[i] {
                    Some(Rot::Storniert)
                } else if aktiv.iter().any(|&k| fehl[k]) {
                    Some(Rot::Widerlegt)
                } else {
                    None
                };
                let ok = rot.is_none();
                let neu = Zustand {
                    rot,
                    faellig: ok && aktiv.iter().any(|&k| verfallen[k]),
                    unbelegt: ok && aktiv.is_empty(),
                    gefaehrdet: ok && grundlagen[i].iter().any(|&g| zust[g as usize].problem()),
                };
                if neu.problem() != zust[i].problem() {
                    offen.extend(oben[i].iter().copied());
                }
                zust[i] = neu;
                neu.farbe()
            } else if storniert[i] || fehl[i] {
                Farbe::Rot
            } else if verfallen[i] {
                Farbe::Gelb
            } else if m.typ[i] == "ableitung" || geprueft[i] {
                Farbe::Gruen
            } else {
                Farbe::Grau
            };
            let f = farbcode(f);
            if f != farbe[i] {
                farbe[i] = f;
                aenderungen.push(json!([i, f]));
            }
        }
        let zl = &b.zeilen[bis - 1];
        aus.push(json!({ "bis": bis, "zeit": zl.zeit, "autor": zl.autor, "arten": arten, "aenderungen": aenderungen }));
    }
    json!({ "zeilen": l, "schritte": aus, "hinweis": "Datei-Verfall ist in der Zeitleiste nicht enthalten (historische Dateistände sind nicht bekannt)." })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die inkrementelle Zeitleiste ergibt nach jedem Schritt dieselben Farben wie die volle Auswertung.
    #[test]
    fn zeitleiste_gleich_volle_auswertung() {
        let d = tempfile::tempdir().unwrap();
        crate::serve::synth::erzeugen(d.path(), 1200).unwrap();
        let b = Buch::oeffnen(d.path()).unwrap();
        let m = Modell::neu(&b);
        let zl = zeitleiste(&b, &m);
        let mut farbe = vec![255u8; m.hashes.len()];
        let (mut gelb_oder_rot, mut beleg_verfallen) = (0, 0);
        for s in zl["schritte"].as_array().unwrap() {
            for a in s["aenderungen"].as_array().unwrap() {
                let (i, f) = (
                    a[0].as_u64().unwrap() as usize,
                    a[1].as_u64().unwrap() as u8,
                );
                farbe[i] = f;
                if f == 1 && m.typ[i] != "aussage" {
                    beleg_verfallen += 1;
                }
            }
            let bis = s["bis"].as_u64().unwrap() as usize;
            let jetzt = zeit::parse(s["zeit"].as_str().unwrap()).unwrap();
            assert_eq!(
                farbe,
                farben(&b, &m, bis, jetzt, false),
                "Schritt bis {bis}"
            );
            gelb_oder_rot = farbe.iter().filter(|&&f| f == 1 || f == 3).count();
        }
        assert!(gelb_oder_rot > 20, "Kaskaden kommen vor: {gelb_oder_rot}");
        assert!(beleg_verfallen > 0, "zeitlicher Verfall kommt vor");
    }
}
