//! Objekte (unveränderlich, inhaltsadressiert) und Log-Ereignisse. Siehe docs/VORGABEN-v0.1.md §3.

use serde::{Deserialize, Serialize};

pub type Hash = String;

/// Kanonisches JSON: sortierte Schlüssel (serde_json::Map ist ohne `preserve_order` ein BTreeMap), kein Leerraum.
pub fn kanonisch<T: Serialize>(wert: &T) -> String {
    let v = serde_json::to_value(wert).expect("serialisierbar");
    serde_json::to_string(&v).expect("serialisierbar")
}

pub fn hash_bytes(b: &[u8]) -> Hash {
    blake3::hash(b).to_hex().to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "objekt", rename_all = "snake_case")]
pub enum Objekt {
    Aussage {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        art: Option<String>,
        /// Sortiert und ohne Dubletten, damit gleicher Inhalt gleichen Hash ergibt.
        beruht_auf: Vec<Hash>,
    },
    Beleg {
        aussage: Hash,
        #[serde(flatten)]
        nutzlast: Nutzlast,
        verfall: String,
        pruefmittel_von: Herkunft,
    },
}

impl Objekt {
    pub fn hash(&self) -> Hash {
        hash_bytes(kanonisch(self).as_bytes())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "typ", rename_all = "snake_case")]
pub enum Nutzlast {
    Befehl {
        argv: Vec<String>,
        /// relativ zur Buchwurzel, "." für die Wurzel
        cwd: String,
        erwarteter_exit: Exit,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dateien: Vec<String>,
        /// Erwartung an die Ausgabe (v0.2b). Fehlt sie, bleibt das Objekt wie bisher (gleicher Hash).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ausgabe: Option<AusgabeErwartung>,
    },
    Quelle {
        url: String,
        extraktor: Extraktor,
        erwartet: String,
    },
    Ableitung {
        regel: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    Code(i32),
    Ungleich0,
}

impl Exit {
    pub fn passt(&self, code: Option<i32>) -> bool {
        match (self, code) {
            (Exit::Code(e), Some(c)) => *e == c,
            (Exit::Ungleich0, Some(c)) => c != 0,
            (_, None) => false,
        }
    }
}

/// Geprüft gegen stdout + Zeilenumbruch + stderr (enthaelt, regex) bzw. den Ausgabe-Hash (gleich).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum AusgabeErwartung {
    Enthaelt { text: String },
    Regex { muster: String },
    Gleich { hash: Hash },
}

impl std::fmt::Display for AusgabeErwartung {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AusgabeErwartung::Enthaelt { text } => write!(f, "Ausgabe enthält {text:?}"),
            AusgabeErwartung::Regex { muster } => write!(f, "Ausgabe passt auf /{muster}/"),
            AusgabeErwartung::Gleich { hash } => {
                write!(f, "Ausgabe gleich {}", &hash[..8.min(hash.len())])
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Extraktor {
    Zitat {
        text: String,
    },
    Json {
        pfad: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stufen: Option<Vec<f64>>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        datum_tag: bool,
    },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Herkunft {
    Selbst,
    Fremd,
    Unbekannt,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kanal {
    Cli,
    Mcp,
    Hook,
}

/// Eine Zeile in `.quipu/log.jsonl`. `prev` ist der Hash der vorigen Zeile (kanonisch, ohne Zeilenende).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Zeile {
    pub prev: Option<Hash>,
    pub zeit: String,
    pub autor: String,
    pub erfasst_durch: Kanal,
    pub ereignis: Ereignis,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Ereignis {
    /// `nr` ist die laufende Nummer #n über alle Buchungen.
    Buchung {
        nr: u64,
        objekt: Hash,
    },
    Pruefung {
        beleg: Hash,
        ok: bool,
        /// Exit-Code (Befehl) oder extrahierter Wert (Quelle)
        wert: Option<String>,
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        dateien: std::collections::BTreeMap<String, Hash>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inhalt: Option<Hash>,
    },
    Storno {
        objekt: Hash,
        grund: String,
    },
    /// Vom Hook beobachteter Shell-Befehl (noch keiner Aussage zugeordnet). Nummer @n in Log-Reihenfolge.
    Beobachtung {
        befehl: String,
        /// relativ zur Buchwurzel
        cwd: String,
        /// `None`: unbekannt (Hintergrund, Abbruch, Shell nicht gestartet)
        exit: Option<i32>,
        /// Hash über stdout, 0-Byte, stderr (wie bei `run`); bei Fehlschlag über den Fehlertext
        ausgabe: Hash,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sitzung: Option<String>,
    },
    /// Beobachtung (Hash ihrer Log-Zeile) als Beleg angeheftet
    Anheften {
        beobachtung: Hash,
        beleg: Hash,
    },
}
