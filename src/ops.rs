//! Die Befehle als Bibliotheksfunktionen. CLI (main.rs) und MCP-Server rufen dieselben Funktionen auf.

use crate::eval::{self, Rot, Zustand};
use crate::model::{
    Ereignis, Exit, Extraktor, Hash, Herkunft, Kanal, Nutzlast, Objekt, Zeile, hash_bytes,
};
use crate::pruefen::{self, Abruf};
use crate::store::{self, Buch, Ergebnis, Fehler, fehler};
use crate::verfall::Verfall;
use crate::zeit;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Ctx {
    pub wurzel: PathBuf,
    pub autor: String,
    pub kanal: Kanal,
    pub jetzt: i64,
    /// Zeit wurde gesetzt (nur im Rückspielbuch erlaubt)
    pub zeit_gesetzt: bool,
    pub abruf: Abruf,
}

/// Ergebnis eines Befehls: Exit-Code (0 ok, 1 Fehler, 2 abgewiesen), Text und JSON.
pub struct Antwort {
    pub code: u8,
    pub text: String,
    pub json: Value,
}

fn ok(text: impl Into<String>, json: Value) -> Ergebnis<Antwort> {
    Ok(Antwort {
        code: 0,
        text: text.into(),
        json,
    })
}

impl Ctx {
    /// Sucht das Buch und prüft, dass gesetzte Zeit und Archiv nur im Rückspielbuch vorkommen.
    pub fn oeffnen(
        hier: &Path,
        autor: String,
        kanal: Kanal,
        jetzt: Option<String>,
        archiv: Option<PathBuf>,
    ) -> Ergebnis<Ctx> {
        let wurzel = store::finde_wurzel(hier)
            .ok_or_else(|| Fehler("kein Buch gefunden (quipu init)".into()))?;
        let rueckspiel = store::konfig(&wurzel)?.rueckspiel;
        if (jetzt.is_some() || archiv.is_some()) && !rueckspiel {
            return fehler(
                "--jetzt und --archiv sind nur in einem Rückspielbuch erlaubt (quipu init --rueckspiel)",
            );
        }
        let zeit_gesetzt = jetzt.is_some();
        let jetzt = match jetzt {
            Some(t) => {
                zeit::parse(&t).ok_or_else(|| Fehler(format!("--jetzt: ungültige Zeit {t}")))?
            }
            None => zeit::jetzt_sekunden(),
        };
        let abruf = match archiv {
            Some(verz) => Abruf::Archiv { verz, jetzt },
            None => Abruf::Netz,
        };
        Ok(Ctx {
            wurzel,
            autor,
            kanal,
            jetzt,
            zeit_gesetzt,
            abruf,
        })
    }

    fn zeit(&self) -> String {
        zeit::format(self.jetzt)
    }

    pub(crate) fn anhaengen(&self, b: &mut Buch, ev: Vec<Ereignis>) -> Ergebnis<()> {
        if self.zeit_gesetzt
            && let Some(letzte) = b.zeilen.last().and_then(|z| zeit::parse(&z.zeit))
            && self.jetzt < letzte
        {
            return fehler(format!(
                "--jetzt {} liegt vor der letzten Buchung {}",
                self.zeit(),
                zeit::format(letzte)
            ));
        }
        b.anhaengen(&self.autor, self.kanal, &self.zeit(), ev)
    }
}

pub fn zustaende(b: &Buch, jetzt: i64) -> HashMap<Hash, Zustand> {
    let vf = Verfall::neu(b, jetzt);
    eval::auswerten(&eval::eingabe(b, |h| vf.grund(h).is_some()))
}

pub(crate) fn buchungsnummer(e: &Ereignis) -> u64 {
    match e {
        Ereignis::Buchung { nr, .. } => *nr,
        _ => unreachable!("speichere liefert eine Buchung"),
    }
}

pub fn text_von(b: &Buch, h: &str) -> String {
    match &b.objekte[h] {
        Objekt::Aussage { text, .. } => text.clone(),
        Objekt::Beleg { nutzlast, .. } => match nutzlast {
            Nutzlast::Befehl { argv, .. } => format!("befehl: {}", argv.join(" ")),
            Nutzlast::Quelle { url, .. } => format!("quelle: {url}"),
            Nutzlast::Ableitung { regel } => format!("ableitung: {regel}"),
        },
    }
}

pub(crate) fn aussage_json(b: &Buch, h: &str, z: &Zustand) -> Value {
    json!({ "nr": b.nummer(h), "hash": h, "text": text_von(b, h), "farbe": z.farbe(), "zustand": z })
}

pub(crate) fn aussage_zeile(b: &Buch, h: &str, z: &Zustand) -> String {
    let farbe = format!("{:?}", z.farbe()).to_lowercase();
    format!(
        "#{:<4} {:<5} {}  [{}]  {}",
        b.nummer(h).unwrap_or(0),
        farbe,
        &h[..8],
        z.beschreibung(),
        text_von(b, h)
    )
}

pub(crate) fn aussage_ref(b: &Buch, r: &str) -> Ergebnis<Hash> {
    let h = b.aufloesen(r.trim())?;
    match b.objekte[&h] {
        Objekt::Aussage { .. } => Ok(h),
        _ => fehler(format!("{r} ist keine Aussage")),
    }
}

pub fn verfall_pruefen(v: &str) -> Ergebnis<String> {
    let ok = match v.split_once(':') {
        None => v == "nie" || v == "dateien",
        Some(("ttl", d)) => zeit::dauer(d).is_some(),
        Some(("bis", t)) => zeit::parse(t).is_some(),
        _ => false,
    };
    if ok {
        Ok(v.to_string())
    } else {
        fehler(format!(
            "ungültiger Verfall: {v} (nie, dateien, ttl:<n>[dhms], bis:<datum>)"
        ))
    }
}

pub fn herkunft(s: &str) -> Ergebnis<Herkunft> {
    match s {
        "selbst" => Ok(Herkunft::Selbst),
        "fremd" => Ok(Herkunft::Fremd),
        "unbekannt" => Ok(Herkunft::Unbekannt),
        _ => fehler(format!(
            "pruefmittel: selbst, fremd oder unbekannt, nicht {s}"
        )),
    }
}

pub fn exit_aus(s: &str) -> Ergebnis<Exit> {
    match s {
        "ungleich0" => Ok(Exit::Ungleich0),
        n => Ok(Exit::Code(n.parse().map_err(|_| {
            Fehler(format!("exit: Zahl oder ungleich0, nicht {n}"))
        })?)),
    }
}

pub fn claim(ctx: &Ctx, text: String, auf: &[String], art: Option<String>) -> Ergebnis<Antwort> {
    let (_s, mut b) = store::sperren(&ctx.wurzel)?;
    let mut beruht_auf = auf
        .iter()
        .map(|r| aussage_ref(&b, r))
        .collect::<Ergebnis<Vec<_>>>()?;
    beruht_auf.sort();
    beruht_auf.dedup();
    let (h, e) = b.speichere(
        Objekt::Aussage {
            text,
            art,
            beruht_auf,
        },
        0,
    )?;
    let nr = buchungsnummer(&e);
    ctx.anhaengen(&mut b, vec![e])?;
    let z = zustaende(&b, ctx.jetzt)[&h];
    let mut j = aussage_json(&b, &h, &z);
    j["nr"] = json!(nr);
    let erst = b
        .nummer(&h)
        .filter(|&n| n as u64 != nr)
        .map(|n| format!(" (gleicher Inhalt wie #{n})"))
        .unwrap_or_default();
    ok(format!("#{nr}{erst}\n{}", aussage_zeile(&b, &h, &z)), j)
}

/// Bucht Beleg plus optional erste Prüfung und meldet den Zustand der Aussage.
fn buche_beleg(
    ctx: &Ctx,
    mut b: Buch,
    beleg: Objekt,
    pruefung: Option<Ereignis>,
) -> Ergebnis<Antwort> {
    let Objekt::Beleg { aussage, .. } = &beleg else {
        unreachable!()
    };
    let aussage = aussage.clone();
    let (h, e) = b.speichere(beleg, 0)?;
    let nr = buchungsnummer(&e);
    let mut ev = vec![e];
    let mut gepr = None;
    if let Some(Ereignis::Pruefung {
        ok,
        wert,
        dateien,
        inhalt,
        ..
    }) = pruefung
    {
        gepr = Some(ok);
        ev.push(Ereignis::Pruefung {
            beleg: h.clone(),
            ok,
            wert,
            dateien,
            inhalt,
        });
    }
    ctx.anhaengen(&mut b, ev)?;
    let z = zustaende(&b, ctx.jetzt)[&aussage];
    let pr = match gepr {
        Some(true) => "Prüfung bestanden",
        Some(false) => "Prüfung FEHLGESCHLAGEN",
        None => "ohne Prüfung",
    };
    ok(
        format!(
            "Beleg #{nr} {}: {pr}\n{}",
            &h[..8],
            aussage_zeile(&b, &aussage, &z)
        ),
        json!({ "nr": nr, "hash": h, "ok": gepr, "aussage": aussage_json(&b, &aussage, &z) }),
    )
}

pub struct RunArgs {
    pub aussage: String,
    pub exit: Exit,
    pub dateien: Vec<String>,
    pub verfall: Option<String>,
    pub pruefmittel: Herkunft,
    /// relativ zur Wurzel
    pub cwd: String,
    pub argv: Vec<String>,
}

/// Ausgabe des Befehls (stdout, stderr) wird zurückgegeben, damit die CLI sie zeigen kann.
pub fn run(ctx: &Ctx, a: RunArgs) -> Ergebnis<(Antwort, Vec<u8>)> {
    let verfall = verfall_pruefen(a.verfall.as_deref().unwrap_or(if a.dateien.is_empty() {
        "ttl:7d"
    } else {
        "dateien"
    }))?;
    if verfall == "dateien" && a.dateien.is_empty() {
        return fehler("Verfall `dateien` braucht --dateien");
    }
    let (_s, b) = store::sperren(&ctx.wurzel)?;
    let aussage = aussage_ref(&b, &a.aussage)?;
    let lauf = pruefen::befehl(&ctx.wurzel, &a.cwd, &a.argv)?;
    let hashes = pruefen::datei_hashes_buchen(&ctx.wurzel, &a.dateien)?;
    let ok = a.exit.passt(lauf.exit);
    let beleg = Objekt::Beleg {
        aussage,
        nutzlast: Nutzlast::Befehl {
            argv: a.argv,
            cwd: a.cwd,
            erwarteter_exit: a.exit,
            dateien: a.dateien,
        },
        verfall,
        pruefmittel_von: a.pruefmittel,
    };
    let p = Ereignis::Pruefung {
        beleg: String::new(),
        ok,
        wert: lauf.exit.map(|c| c.to_string()),
        dateien: hashes,
        inhalt: Some(lauf.ausgabe),
    };
    let mut ausgabe = lauf.stdout;
    ausgabe.extend_from_slice(&lauf.stderr);
    Ok((buche_beleg(ctx, b, beleg, Some(p))?, ausgabe))
}

pub fn cite(
    ctx: &Ctx,
    aussage: &str,
    url: String,
    x: Extraktor,
    verfall: Option<String>,
    pm: Herkunft,
) -> Ergebnis<Antwort> {
    let verfall = verfall_pruefen(verfall.as_deref().unwrap_or("ttl:30d"))?;
    if verfall == "dateien" {
        return fehler("Verfall `dateien` gilt nur für Befehlsbelege");
    }
    let (_s, b) = store::sperren(&ctx.wurzel)?;
    let a = aussage_ref(&b, aussage)?;
    let inhalt = ctx.abruf.hole(&url)?;
    let Some(wert) = pruefen::extrahieren(&x, &inhalt)? else {
        return Ok(Antwort {
            code: 2,
            text: format!("abgewiesen: Extraktor greift nicht (Zitat oder Pfad fehlt in {url})"),
            json: json!({ "abgewiesen": true, "grund": "extraktor greift nicht" }),
        });
    };
    let beleg = Objekt::Beleg {
        aussage: a,
        nutzlast: Nutzlast::Quelle {
            url,
            extraktor: x,
            erwartet: wert.clone(),
        },
        verfall,
        pruefmittel_von: pm,
    };
    let inhalt = Some(hash_bytes(&inhalt));
    let p = Ereignis::Pruefung {
        beleg: String::new(),
        ok: true,
        wert: Some(wert),
        dateien: Default::default(),
        inhalt,
    };
    buche_beleg(ctx, b, beleg, Some(p))
}

/// Verfall einer Ableitung: Standard `nie` (folgt den Grundlagen), `bis:` für Aussagen, die durch Zeitablauf falsch werden.
pub fn derive(
    ctx: &Ctx,
    aussage: &str,
    regel: String,
    verfall: Option<String>,
) -> Ergebnis<Antwort> {
    let verfall = verfall_pruefen(verfall.as_deref().unwrap_or("nie"))?;
    if verfall == "dateien" {
        return fehler("Verfall `dateien` gilt nur für Befehlsbelege");
    }
    let (_s, b) = store::sperren(&ctx.wurzel)?;
    let a = aussage_ref(&b, aussage)?;
    if let Objekt::Aussage { beruht_auf, .. } = &b.objekte[&a]
        && beruht_auf.is_empty()
    {
        return fehler(format!(
            "{aussage} hat keine Grundlagen (claim --auf); Ableitung nicht möglich"
        ));
    }
    let beleg = Objekt::Beleg {
        aussage: a,
        nutzlast: Nutzlast::Ableitung { regel },
        verfall,
        pruefmittel_von: Herkunft::Unbekannt,
    };
    buche_beleg(ctx, b, beleg, None)
}

/// Meldet alle Aussagen, deren Zustand sich zwischen vorher und nachher geändert hat.
fn aenderungen(
    b: &Buch,
    vorher: &HashMap<Hash, Zustand>,
    nachher: &HashMap<Hash, Zustand>,
) -> (Vec<String>, Vec<Value>) {
    let mut g: Vec<&Hash> = nachher
        .keys()
        .filter(|k| vorher.get(*k) != nachher.get(*k))
        .collect();
    g.sort_by_key(|k| b.nummer(k));
    (
        g.iter()
            .map(|k| aussage_zeile(b, k, &nachher[*k]))
            .collect(),
        g.iter().map(|k| aussage_json(b, k, &nachher[*k])).collect(),
    )
}

pub fn retract(ctx: &Ctx, objekt: &str, grund: String) -> Ergebnis<Antwort> {
    let (_s, mut b) = store::sperren(&ctx.wurzel)?;
    let h = b.aufloesen(objekt)?;
    let vorher = zustaende(&b, ctx.jetzt);
    ctx.anhaengen(
        &mut b,
        vec![Ereignis::Storno {
            objekt: h.clone(),
            grund,
        }],
    )?;
    let nachher = zustaende(&b, ctx.jetzt);
    let (t, j) = aenderungen(&b, &vorher, &nachher);
    ok(
        format!(
            "Storniert: {objekt} {}\nGeändert ({}):\n{}",
            &h[..8],
            t.len(),
            t.join("\n")
        ),
        json!({ "storniert": h, "geaendert": j }),
    )
}

pub fn status(ctx: &Ctx, aussage: Option<&str>) -> Ergebnis<Antwort> {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let z = zustaende(&b, ctx.jetzt);
    let mut hs: Vec<Hash> = match aussage {
        Some(r) => vec![aussage_ref(&b, r)?],
        None => z.keys().cloned().collect(),
    };
    hs.sort_by_key(|h| b.nummer(h));
    ok(
        hs.iter()
            .map(|h| aussage_zeile(&b, h, &z[h]))
            .collect::<Vec<_>>()
            .join("\n"),
        json!(
            hs.iter()
                .map(|h| aussage_json(&b, h, &z[h]))
                .collect::<Vec<_>>()
        ),
    )
}

pub(crate) fn betrifft(z: &Zeile, h: &str) -> bool {
    match &z.ereignis {
        Ereignis::Buchung { objekt, .. } | Ereignis::Storno { objekt, .. } => objekt == h,
        Ereignis::Pruefung { beleg, .. } | Ereignis::Anheften { beleg, .. } => beleg == h,
        Ereignis::Beobachtung { .. } => false,
    }
}

pub fn show(ctx: &Ctx, objekt: &str) -> Ergebnis<Antwort> {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let h = b.aufloesen(objekt)?;
    let ereignisse: Vec<&Zeile> = b.zeilen.iter().filter(|z| betrifft(z, &h)).collect();
    let j = json!({ "hash": h, "objekt": b.objekte[&h], "ereignisse": ereignisse });
    ok(serde_json::to_string_pretty(&j).unwrap_or_default(), j)
}

pub fn log(ctx: &Ctx) -> Ergebnis<Antwort> {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let mut t = vec![];
    for z in &b.zeilen {
        let e = match &z.ereignis {
            Ereignis::Buchung { nr, objekt } => {
                format!("buchung  #{nr} {}  {}", &objekt[..8], text_von(&b, objekt))
            }
            Ereignis::Pruefung {
                beleg, ok, wert, ..
            } => {
                format!(
                    "pruefung {} {} wert={}",
                    &beleg[..8],
                    if *ok { "ok" } else { "FEHL" },
                    wert.as_deref().unwrap_or("-")
                )
            }
            Ereignis::Storno { objekt, grund } => format!("storno   {}  {grund}", &objekt[..8]),
            Ereignis::Beobachtung { befehl, exit, .. } => {
                let ex = exit.map(|c| c.to_string()).unwrap_or("?".into());
                format!("beobachtung exit={ex}  {befehl}")
            }
            Ereignis::Anheften { beobachtung, beleg } => {
                format!("anheften {} -> {}", &beobachtung[..8], &beleg[..8])
            }
        };
        t.push(format!(
            "{} {:<10} {:?}  {e}",
            z.zeit, z.autor, z.erfasst_durch
        ));
    }
    ok(t.join("\n"), json!(b.zeilen))
}

pub fn fsck(ctx: &Ctx) -> Ergebnis<Antwort> {
    let befunde = Buch::fsck(&ctx.wurzel)?;
    Ok(Antwort {
        code: if befunde.is_empty() { 0 } else { 1 },
        text: if befunde.is_empty() {
            "ok".into()
        } else {
            befunde.join("\n")
        },
        json: json!({ "befunde": befunde }),
    })
}

// ---------- audit ----------

/// `.quipu/erlaubt`: eine Regel je Zeile, Tokens durch Leerraum getrennt. Endet die Regel mit `*`,
/// genügt ein passendes Präfix von argv. `#` leitet Kommentare ein. Argumente mit Leerraum lassen sich nicht erlauben.
/// Beobachtete Shell-Befehle (`sh -c X`) werden mit den Wörtern von X verglichen. Präfixregeln (`*`)
/// gelten dann nur, wenn X keine Shell-Metazeichen enthält; sonst nur exakte Gleichheit.
pub fn erlaubt(wurzel: &Path, argv: &[String]) -> bool {
    let Ok(s) = std::fs::read_to_string(wurzel.join(store::VERZ).join("erlaubt")) else {
        return false;
    };
    const META: &str = ";&|<>$`()\\\n'\"*?~{}[]#!";
    let (argv, praefix_ok): (Vec<String>, bool) = match argv {
        [sh, c, x] if sh == "sh" && c == "-c" => (
            x.split_whitespace().map(String::from).collect(),
            !x.contains(|ch: char| META.contains(ch)),
        ),
        _ => (argv.to_vec(), true),
    };
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .any(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            match t.split_last() {
                Some((&"*", vor)) => {
                    praefix_ok
                        && argv.len() >= vor.len()
                        && vor.iter().zip(&argv).all(|(a, b)| *a == b)
                }
                _ => t.len() == argv.len() && t.iter().zip(&argv).all(|(a, b)| *a == b),
            }
        })
}

pub struct AuditArgs {
    pub alle: bool,
    pub trocken: bool,
    pub ja: bool,
}

/// `bestaetigen(befehl)`: Rückfrage je Befehl (nur bei Belegen aus der CLI); liefert false ohne Terminal.
pub fn audit(
    ctx: &Ctx,
    a: AuditArgs,
    bestaetigen: &mut dyn FnMut(&str) -> bool,
) -> Ergebnis<Antwort> {
    let (_s, mut b) = store::sperren(&ctx.wurzel)?;
    let vorher = zustaende(&b, ctx.jetzt);
    let storniert: HashSet<&Hash> = b
        .zeilen
        .iter()
        .filter_map(|z| match &z.ereignis {
            Ereignis::Storno { objekt, .. } => Some(objekt),
            _ => None,
        })
        .collect();
    let vf = Verfall::neu(&b, ctx.jetzt);
    let mut gesehen = HashSet::new();
    let mut kandidaten = vec![];
    for z in &b.zeilen {
        let Ereignis::Buchung { objekt, .. } = &z.ereignis else {
            continue;
        };
        if !gesehen.insert(objekt) || storniert.contains(objekt) {
            continue;
        }
        let Objekt::Beleg {
            aussage, nutzlast, ..
        } = &b.objekte[objekt]
        else {
            continue;
        };
        if storniert.contains(aussage) || matches!(nutzlast, Nutzlast::Ableitung { .. }) {
            continue;
        }
        let grund = vf.grund(objekt);
        if a.alle || grund.is_some() {
            kandidaten.push((objekt.clone(), z.erfasst_durch, grund));
        }
    }
    drop(vf);
    let (mut ev, mut berichte, mut zeilen) = (vec![], vec![], vec![]);
    for (h, kanal, grund) in kandidaten {
        let Objekt::Beleg { nutzlast, .. } = b.objekte[&h].clone() else {
            unreachable!()
        };
        let nr = b.nummer(&h).unwrap_or(0);
        let (ergebnis, pruefung) = match nutzlast {
            Nutzlast::Quelle { .. } if a.trocken => ("trocken: würde abrufen".to_string(), None),
            Nutzlast::Quelle {
                url,
                extraktor,
                erwartet,
            } => match ctx.abruf.hole(&url) {
                Err(Fehler(m)) => (format!("Abruf fehlgeschlagen, nicht gewertet: {m}"), None),
                Ok(inhalt) => {
                    let wert = pruefen::extrahieren(&extraktor, &inhalt).unwrap_or(None);
                    let gut = wert.as_deref() == Some(erwartet.as_str());
                    let t = if gut {
                        "ok".into()
                    } else {
                        format!(
                            "FEHL: erwartet {erwartet}, gefunden {}",
                            wert.as_deref().unwrap_or("nichts")
                        )
                    };
                    (
                        t,
                        Some(Ereignis::Pruefung {
                            beleg: h.clone(),
                            ok: gut,
                            wert,
                            dateien: Default::default(),
                            inhalt: Some(hash_bytes(&inhalt)),
                        }),
                    )
                }
            },
            Nutzlast::Befehl {
                argv,
                cwd,
                erwarteter_exit,
                dateien,
            } => {
                let befehl = argv.join(" ");
                let in_liste = erlaubt(&ctx.wurzel, &argv);
                let darf_fragen = kanal == Kanal::Cli;
                if a.trocken {
                    let wie = if in_liste {
                        "Allowlist"
                    } else if darf_fragen {
                        "nach Bestätigung"
                    } else {
                        "nur mit Allowlist (Beleg aus mcp/hook)"
                    };
                    (format!("trocken: würde ausführen ({wie}): {befehl}"), None)
                } else if !(in_liste || darf_fragen && (a.ja || bestaetigen(&befehl))) {
                    let warum = if darf_fragen {
                        "nicht bestätigt"
                    } else {
                        "Beleg aus mcp/hook, nicht in .quipu/erlaubt"
                    };
                    (format!("nicht ausgeführt ({warum}): {befehl}"), None)
                } else {
                    match pruefen::befehl(&ctx.wurzel, &cwd, &argv) {
                        Err(Fehler(m)) => (
                            format!("FEHL: nicht startbar: {m}"),
                            Some(Ereignis::Pruefung {
                                beleg: h.clone(),
                                ok: false,
                                wert: None,
                                dateien: Default::default(),
                                inhalt: None,
                            }),
                        ),
                        Ok(lauf) => {
                            let gut = erwarteter_exit.passt(lauf.exit);
                            let wert = lauf.exit.map(|c| c.to_string());
                            let t = if gut {
                                "ok".into()
                            } else {
                                format!("FEHL: Exit {}", wert.as_deref().unwrap_or("?"))
                            };
                            let hashes = pruefen::datei_hashes(&ctx.wurzel, &dateien)?;
                            (
                                t,
                                Some(Ereignis::Pruefung {
                                    beleg: h.clone(),
                                    ok: gut,
                                    wert,
                                    dateien: hashes,
                                    inhalt: Some(lauf.ausgabe),
                                }),
                            )
                        }
                    }
                }
            }
            Nutzlast::Ableitung { .. } => unreachable!(),
        };
        let ausgefuehrt = pruefung.is_some();
        zeilen.push(format!(
            "Beleg #{nr} {}: {ergebnis}{}",
            &h[..8],
            grund
                .as_ref()
                .map(|g| format!("  ({g})"))
                .unwrap_or_default()
        ));
        berichte.push(json!({ "nr": nr, "hash": h, "ergebnis": ergebnis, "geprueft": ausgefuehrt, "verfall": grund }));
        ev.extend(pruefung);
    }
    let n_pr = ev.len();
    if !ev.is_empty() {
        ctx.anhaengen(&mut b, ev)?;
    }
    let nachher = zustaende(&b, ctx.jetzt);
    let (t, j) = aenderungen(&b, &vorher, &nachher);
    ok(
        format!(
            "{} Beleg(e) betrachtet, {n_pr} geprüft.\n{}\nZustandsänderungen ({}):\n{}",
            zeilen.len(),
            zeilen.join("\n"),
            t.len(),
            t.join("\n")
        ),
        json!({ "belege": berichte, "geprueft": n_pr, "geaendert": j }),
    )
}

// ---------- why ----------

pub fn why(ctx: &Ctx, aussage: &str) -> Ergebnis<Antwort> {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let h = aussage_ref(&b, aussage)?;
    let z = zustaende(&b, ctx.jetzt);
    let vf = Verfall::neu(&b, ctx.jetzt);
    let mut besucht = HashSet::new();
    let mut text = vec![];
    let j = why_knoten(&b, &z, &vf, &h, 0, &mut besucht, &mut text);
    ok(text.join("\n"), j)
}

/// why-Baum als JSON für eine Aussage aus einem bereits geladenen Buch (serve).
pub(crate) fn why_json(b: &Buch, z: &HashMap<Hash, Zustand>, vf: &Verfall, h: &Hash) -> Value {
    why_knoten(b, z, vf, h, 0, &mut HashSet::new(), &mut vec![])
}

fn belege_von<'a>(b: &'a Buch, a: &str) -> Vec<&'a Hash> {
    let mut v: Vec<&Hash> = b
        .objekte
        .iter()
        .filter(|(_, o)| matches!(o, Objekt::Beleg { aussage, .. } if aussage == a))
        .map(|(h, _)| h)
        .collect();
    v.sort_by_key(|h| b.nummer(h));
    v
}

fn letzte<'a>(b: &'a Buch, h: &str, nur_ok: bool) -> Option<&'a Zeile> {
    b.zeilen.iter().rev().find(|z| matches!(&z.ereignis, Ereignis::Pruefung { beleg, ok, .. } if beleg == h && (!nur_ok || *ok)))
}

fn storno_von<'a>(b: &'a Buch, h: &str) -> Option<&'a Zeile> {
    b.zeilen
        .iter()
        .find(|z| matches!(&z.ereignis, Ereignis::Storno { objekt, .. } if objekt == h))
}

fn why_knoten(
    b: &Buch,
    z: &HashMap<Hash, Zustand>,
    vf: &Verfall,
    h: &Hash,
    tiefe: usize,
    besucht: &mut HashSet<Hash>,
    text: &mut Vec<String>,
) -> Value {
    let zs = z[h];
    let einr = "  ".repeat(tiefe);
    text.push(format!("{einr}{}", aussage_zeile(b, h, &zs)));
    if !besucht.insert(h.clone()) {
        text.push(format!("{einr}  (siehe oben)"));
        return json!({ "nr": b.nummer(h), "hash": h, "siehe_oben": true });
    }
    let gruende = gruende(b, &zs, vf, h);
    for g in &gruende {
        text.push(format!("{einr}  - {g}"));
    }
    let mut kinder = vec![];
    if let Objekt::Aussage { beruht_auf, .. } = &b.objekte[h] {
        for g in beruht_auf {
            if z.get(g).is_some_and(Zustand::problem) {
                text.push(format!("{einr}  beruht auf:"));
                kinder.push(why_knoten(b, z, vf, g, tiefe + 2, besucht, text));
            }
        }
    }
    json!({ "nr": b.nummer(h), "hash": h, "text": text_von(b, h), "farbe": zs.farbe(), "zustand": zs, "gruende": gruende, "grundlagen_mit_problem": kinder })
}

/// Gründe für den Zustand einer Aussage, ohne ihre Grundlagen (die zeigt `why` rekursiv).
pub(crate) fn gruende(b: &Buch, zs: &Zustand, vf: &Verfall, h: &Hash) -> Vec<String> {
    let mut gruende = vec![];
    if zs.rot == Some(Rot::Storniert)
        && let Some(s) = storno_von(b, h)
        && let Ereignis::Storno { grund, .. } = &s.ereignis
    {
        gruende.push(format!("storniert am {} von {}: {grund}", s.zeit, s.autor));
    }
    for bel in belege_von(b, h) {
        let bnr = b.nummer(bel).unwrap_or(0);
        let beschr = text_von(b, bel);
        if let Some(s) = storno_von(b, bel) {
            if let Ereignis::Storno { grund, .. } = &s.ereignis {
                gruende.push(format!(
                    "Beleg #{bnr} ({beschr}) storniert am {}: {grund}",
                    s.zeit
                ));
            }
            continue;
        }
        let erwartet = match &b.objekte[bel] {
            Objekt::Beleg {
                nutzlast: Nutzlast::Quelle { erwartet, .. },
                ..
            } => format!(", erwartet {erwartet}"),
            Objekt::Beleg {
                nutzlast:
                    Nutzlast::Befehl {
                        erwarteter_exit, ..
                    },
                ..
            } => format!(", erwartet Exit {erwarteter_exit:?}"),
            _ => String::new(),
        };
        match letzte(b, bel, false) {
            Some(p) => {
                if let Ereignis::Pruefung { ok, wert, .. } = &p.ereignis {
                    let w = wert.as_deref().unwrap_or("-");
                    if *ok {
                        gruende.push(format!(
                            "Beleg #{bnr} ({beschr}): zuletzt erfolgreich geprüft am {}, Wert {w}",
                            p.zeit
                        ));
                    } else {
                        gruende.push(format!("Beleg #{bnr} ({beschr}): Prüfung am {} FEHLGESCHLAGEN, Wert {w}{erwartet}", p.zeit));
                    }
                }
            }
            None => gruende.push(format!("Beleg #{bnr} ({beschr}): ohne Prüfung")),
        }
        if let Some(g) = vf.grund(bel) {
            gruende.push(format!("Beleg #{bnr} fällig: {g}"));
        }
    }
    if zs.unbelegt {
        gruende.push("kein aktiver Beleg".into());
    }
    gruende
}

// ---------- graph ----------

/// `html = false`: DOT. Der Text der Antwort ist der Dateiinhalt.
pub fn graph(ctx: &Ctx, html: bool) -> Ergebnis<Antwort> {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let z = zustaende(&b, ctx.jetzt);
    let vf = Verfall::neu(&b, ctx.jetzt);
    let inhalt = if html {
        crate::graph::html(&b, &z, &vf)
    } else {
        crate::graph::dot(&b, &z)
    };
    let n = z.len();
    Ok(Antwort {
        code: 0,
        text: inhalt,
        json: json!({ "aussagen": n, "format": if html { "html" } else { "dot" } }),
    })
}
