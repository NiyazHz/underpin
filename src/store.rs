//! Das Buch auf der Platte: `.quipu/objects/<hash>.json`, `.quipu/log.jsonl` (Hash-Kette), Dateisperre.

use crate::model::{Ereignis, Hash, Kanal, Objekt, Zeile, hash_bytes, kanonisch};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const VERZ: &str = ".quipu";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Konfig {
    pub version: u32,
    #[serde(default)]
    pub rueckspiel: bool,
    /// Hook legt Befehlsausgaben in `.quipu/cache/ausgaben/` ab (nur nach Zustimmung, v0.2b)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ausgaben_merken: bool,
}

pub struct Buch {
    pub wurzel: PathBuf,
    pub konfig: Konfig,
    pub objekte: HashMap<Hash, Objekt>,
    pub zeilen: Vec<Zeile>,
    /// Hash jeder Zeile (Kette)
    pub zeilen_hash: Vec<Hash>,
    /// #n → Objekt-Hash
    pub nummern: Vec<Hash>,
    /// Objekt-Hash → erste Nummer
    erste: HashMap<Hash, usize>,
    /// @n → Index der Log-Zeile
    pub beobachtungen: Vec<usize>,
}

#[derive(Debug)]
pub struct Fehler(pub String);

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<io::Error> for Fehler {
    fn from(e: io::Error) -> Self {
        Fehler(e.to_string())
    }
}

pub type Ergebnis<T> = Result<T, Fehler>;

pub fn fehler<T>(s: impl Into<String>) -> Ergebnis<T> {
    Err(Fehler(s.into()))
}

/// Sucht `.quipu` vom Startverzeichnis aufwärts (wie git).
pub fn finde_wurzel(start: &Path) -> Option<PathBuf> {
    let mut p = start.to_path_buf();
    loop {
        if p.join(VERZ).is_dir() {
            return Some(p);
        }
        if !p.pop() {
            return None;
        }
    }
}

pub fn init(wurzel: &Path, rueckspiel: bool) -> Ergebnis<bool> {
    let q = wurzel.join(VERZ);
    if q.join("konfig.json").exists() {
        return Ok(false);
    }
    fs::create_dir_all(q.join("objects"))?;
    let k = Konfig {
        version: 1,
        rueckspiel,
        ausgaben_merken: false,
    };
    fs::write(q.join("konfig.json"), kanonisch(&k) + "\n")?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(q.join("log.jsonl"))?;
    Ok(true)
}

pub fn konfig(wurzel: &Path) -> Ergebnis<Konfig> {
    serde_json::from_str(&fs::read_to_string(wurzel.join(VERZ).join("konfig.json"))?)
        .map_err(|e| Fehler(format!("konfig.json: {e}")))
}

/// Exklusive Sperre für die Dauer einer Schreiboperation.
pub struct Sperre(File);

impl Drop for Sperre {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Sperren und danach öffnen, damit der Schreiber das neueste Log sieht.
pub fn sperren(wurzel: &Path) -> Ergebnis<(Sperre, Buch)> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(wurzel.join(VERZ).join("lock"))?;
    f.lock()?;
    Ok((Sperre(f), Buch::oeffnen(wurzel)?))
}

impl Buch {
    pub fn oeffnen(wurzel: &Path) -> Ergebnis<Buch> {
        let q = wurzel.join(VERZ);
        let konfig: Konfig = serde_json::from_str(&fs::read_to_string(q.join("konfig.json"))?)
            .map_err(|e| Fehler(format!("konfig.json: {e}")))?;
        let mut b = Buch {
            wurzel: wurzel.to_path_buf(),
            konfig,
            objekte: HashMap::new(),
            zeilen: vec![],
            zeilen_hash: vec![],
            nummern: vec![],
            erste: HashMap::new(),
            beobachtungen: vec![],
        };
        let log = fs::read_to_string(q.join("log.jsonl"))?;
        for (i, l) in log.lines().enumerate() {
            let z: Zeile = serde_json::from_str(l)
                .map_err(|e| Fehler(format!("log.jsonl Zeile {}: {e}", i + 1)))?;
            if let Ereignis::Buchung { objekt, .. } = &z.ereignis {
                if !b.objekte.contains_key(objekt) {
                    let o = b.lies_objekt(objekt)?;
                    b.objekte.insert(objekt.clone(), o);
                }
                b.nummern.push(objekt.clone());
                b.erste.entry(objekt.clone()).or_insert(b.nummern.len());
            }
            if matches!(z.ereignis, Ereignis::Beobachtung { .. }) {
                b.beobachtungen.push(b.zeilen.len());
            }
            b.zeilen_hash.push(hash_bytes(l.as_bytes()));
            b.zeilen.push(z);
        }
        Ok(b)
    }

    fn objekt_pfad(&self, h: &str) -> PathBuf {
        self.wurzel
            .join(VERZ)
            .join("objects")
            .join(format!("{h}.json"))
    }

    fn lies_objekt(&self, h: &str) -> Ergebnis<Objekt> {
        let s = fs::read_to_string(self.objekt_pfad(h))
            .map_err(|e| Fehler(format!("Objekt {h}: {e}")))?;
        serde_json::from_str(&s).map_err(|e| Fehler(format!("Objekt {h}: {e}")))
    }

    /// Hängt Ereignisse an. Der Aufrufer hält die Sperre und hat das Buch danach geöffnet.
    pub fn anhaengen(
        &mut self,
        autor: &str,
        kanal: Kanal,
        zeit: &str,
        ereignisse: Vec<Ereignis>,
    ) -> Ergebnis<()> {
        let mut f = OpenOptions::new()
            .append(true)
            .open(self.wurzel.join(VERZ).join("log.jsonl"))?;
        let mut puffer = String::new();
        for e in ereignisse {
            let z = Zeile {
                prev: self.zeilen_hash.last().cloned(),
                zeit: zeit.to_string(),
                autor: autor.to_string(),
                erfasst_durch: kanal,
                ereignis: e,
            };
            let l = kanonisch(&z);
            if let Ereignis::Buchung { objekt, .. } = &z.ereignis {
                self.nummern.push(objekt.clone());
                self.erste
                    .entry(objekt.clone())
                    .or_insert(self.nummern.len());
            }
            if matches!(z.ereignis, Ereignis::Beobachtung { .. }) {
                self.beobachtungen.push(self.zeilen.len());
            }
            self.zeilen_hash.push(hash_bytes(l.as_bytes()));
            self.zeilen.push(z);
            puffer.push_str(&l);
            puffer.push('\n');
        }
        f.write_all(puffer.as_bytes())?;
        f.sync_all()?;
        Ok(())
    }

    /// Schreibt das Objekt (falls neu) und gibt das Buchungsereignis mit der nächsten Nummer zurück.
    pub fn speichere(&mut self, o: Objekt, offen: u64) -> Ergebnis<(Hash, Ereignis)> {
        let h = o.hash();
        let p = self.objekt_pfad(&h);
        if !p.exists() {
            let tmp = p.with_extension("tmp");
            fs::write(&tmp, kanonisch(&o))?;
            fs::rename(&tmp, &p)?;
        }
        self.objekte.insert(h.clone(), o);
        let nr = self.nummern.len() as u64 + 1 + offen;
        Ok((h.clone(), Ereignis::Buchung { nr, objekt: h }))
    }

    /// `#n` oder ein eindeutiges Hash-Präfix (mindestens 4 Zeichen).
    pub fn aufloesen(&self, r: &str) -> Ergebnis<Hash> {
        if let Some(n) = r.strip_prefix('#') {
            let n: usize = n
                .parse()
                .map_err(|_| Fehler(format!("ungültige Nummer: {r}")))?;
            return self
                .nummern
                .get(n.wrapping_sub(1))
                .cloned()
                .ok_or_else(|| Fehler(format!("unbekannt: {r}")));
        }
        if r.len() < 4 || !r.chars().all(|c| c.is_ascii_hexdigit()) {
            return fehler(format!("weder #n noch Hash-Präfix: {r}"));
        }
        let mut treffer = self.objekte.keys().filter(|h| h.starts_with(r));
        match (treffer.next(), treffer.next()) {
            (Some(h), None) => Ok(h.clone()),
            (None, _) => fehler(format!("unbekannt: {r}")),
            _ => fehler(format!("mehrdeutig: {r}")),
        }
    }

    /// Erste Nummer, unter der ein Objekt gebucht wurde.
    pub fn nummer(&self, h: &str) -> Option<usize> {
        self.erste.get(h).copied()
    }

    /// Prüft Objekt-Hashes, Kette, Nummern und Verweise. Liefert alle Befunde.
    pub fn fsck(wurzel: &Path) -> Ergebnis<Vec<String>> {
        let q = wurzel.join(VERZ);
        let mut befunde = vec![];
        let mut bekannt = HashMap::new();
        for e in fs::read_dir(q.join("objects"))? {
            let p = e?.path();
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            let inhalt = fs::read(&p)?;
            if hash_bytes(&inhalt) != name {
                befunde.push(format!("Objekt {name}: Inhalt passt nicht zum Hash"));
                continue;
            }
            match serde_json::from_slice::<Objekt>(&inhalt) {
                Ok(o) if kanonisch(&o).as_bytes() == inhalt.as_slice() => {
                    bekannt.insert(name, o);
                }
                Ok(_) => befunde.push(format!("Objekt {name}: nicht kanonisch")),
                Err(err) => befunde.push(format!("Objekt {name}: {err}")),
            }
        }
        let log = fs::read_to_string(q.join("log.jsonl"))?;
        let (mut prev, mut nr) = (None::<Hash>, 0u64);
        let mut zeilen_bisher = std::collections::HashSet::new();
        for (i, l) in log.lines().enumerate() {
            let ort = format!("log.jsonl Zeile {}", i + 1);
            let z: Zeile = match serde_json::from_str(l) {
                Ok(z) => z,
                Err(err) => {
                    befunde.push(format!("{ort}: {err}"));
                    prev = Some(hash_bytes(l.as_bytes()));
                    continue;
                }
            };
            if kanonisch(&z) != l {
                befunde.push(format!("{ort}: nicht kanonisch"));
            }
            if z.prev != prev {
                befunde.push(format!("{ort}: Kette unterbrochen (prev passt nicht)"));
            }
            let verweise: Vec<&Hash> = match &z.ereignis {
                Ereignis::Buchung { nr: n, objekt } => {
                    nr += 1;
                    if *n != nr {
                        befunde.push(format!("{ort}: Nummer {n}, erwartet {nr}"));
                    }
                    vec![objekt]
                }
                Ereignis::Pruefung { beleg, .. } => vec![beleg],
                Ereignis::Storno { objekt, .. } => vec![objekt],
                Ereignis::Beobachtung { .. } => vec![],
                Ereignis::Anheften { beobachtung, beleg } => {
                    if !zeilen_bisher.contains(beobachtung) {
                        befunde.push(format!(
                            "{ort}: Verweis auf unbekannte Beobachtung {beobachtung}"
                        ));
                    }
                    vec![beleg]
                }
            };
            for h in verweise {
                if !bekannt.contains_key(h) {
                    befunde.push(format!(
                        "{ort}: Verweis auf fehlendes oder defektes Objekt {h}"
                    ));
                }
            }
            prev = Some(hash_bytes(l.as_bytes()));
            zeilen_bisher.insert(hash_bytes(l.as_bytes()));
        }
        for (h, o) in &bekannt {
            let refs: Vec<&Hash> = match o {
                Objekt::Aussage { beruht_auf, .. } => beruht_auf.iter().collect(),
                Objekt::Beleg { aussage, .. } => vec![aussage],
            };
            for r in refs {
                if !bekannt.contains_key(r) {
                    befunde.push(format!("Objekt {h}: verweist auf fehlendes Objekt {r}"));
                }
            }
        }
        Ok(befunde)
    }
}
