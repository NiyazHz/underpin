use clap::{Parser, Subcommand};
use quipu_ledger::eval::{self, Zustand};
use quipu_ledger::model::{Ereignis, Exit, Extraktor, Hash, Herkunft, Kanal, Nutzlast, Objekt};
use quipu_ledger::store::{self, Buch, Ergebnis, Fehler, fehler};
use quipu_ledger::{pruefen, zeit};
use serde_json::json;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "quipu",
    version,
    about = "Git für Wissen: Aussagen, Belege, Abhängigkeiten"
)]
struct Cli {
    /// Ausgabe als JSON
    #[arg(long, global = true)]
    json: bool,
    /// Autor der Buchung (Standard: $QUIPU_AUTOR, sonst $USER)
    #[arg(long, global = true)]
    autor: Option<String>,
    #[command(subcommand)]
    befehl: Befehl,
}

#[derive(Subcommand)]
enum Befehl {
    /// Buch im aktuellen Verzeichnis anlegen
    Init {
        /// Rückspielbuch (erlaubt später gesetzte Uhr und Archiv)
        #[arg(long)]
        rueckspiel: bool,
    },
    /// Aussage buchen
    Claim {
        text: String,
        /// Grundlagen, durch Komma getrennt (#n oder Hash-Präfix)
        #[arg(long, value_delimiter = ',')]
        auf: Vec<String>,
        #[arg(long)]
        art: Option<String>,
    },
    /// Befehl ausführen und als Beleg buchen
    Run {
        aussage: String,
        /// Erwarteter Exit-Code: Zahl oder `ungleich0`
        #[arg(long, default_value = "0")]
        exit: String,
        /// Dateimuster, deren Hashes zum Beleg gehören (Verfall `dateien`)
        #[arg(long)]
        dateien: Vec<String>,
        #[arg(long)]
        verfall: Option<String>,
        #[arg(long, default_value = "unbekannt")]
        pruefmittel: String,
        #[arg(last = true, required = true)]
        argv: Vec<String>,
    },
    /// Quelle abrufen und als Beleg buchen
    Cite {
        aussage: String,
        url: String,
        #[arg(
            long,
            conflicts_with = "json_pfad",
            required_unless_present = "json_pfad"
        )]
        zitat: Option<String>,
        #[arg(long = "json-pfad", value_name = "PFAD")]
        json_pfad: Option<String>,
        #[arg(long, value_delimiter = ',', requires = "json_pfad")]
        stufen: Vec<f64>,
        #[arg(long, requires = "json_pfad")]
        datum_tag: bool,
        #[arg(long)]
        verfall: Option<String>,
        #[arg(long, default_value = "unbekannt")]
        pruefmittel: String,
    },
    /// Ableitungsbeleg buchen (Aussage braucht Grundlagen)
    Derive {
        aussage: String,
        #[arg(long)]
        regel: String,
    },
    /// Aussage oder einzelnen Beleg stornieren
    Retract {
        objekt: String,
        #[arg(long)]
        grund: String,
    },
    /// Zustände aller oder einer Aussage
    Status { aussage: Option<String> },
    /// Objekt und seine Ereignisse
    Show { objekt: String },
    /// Ereignisse in Reihenfolge
    Log,
    /// Unversehrtheit von Objekten und Log prüfen
    Fsck,
}

/// Ok(Exit-Code); 2 = abgewiesen
type R = Ergebnis<u8>;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match ausfuehren(cli) {
        Ok(c) => ExitCode::from(c),
        Err(Fehler(m)) => {
            eprintln!("quipu: {m}");
            ExitCode::from(1)
        }
    }
}

struct Ctx {
    json: bool,
    autor: String,
    wurzel: PathBuf,
}

impl Ctx {
    fn jetzt(&self) -> String {
        zeit::format(zeit::jetzt_sekunden())
    }

    fn aus(&self, text: impl AsRef<str>, j: serde_json::Value) {
        let mut o = std::io::stdout().lock();
        if self.json {
            let _ = writeln!(o, "{j}");
        } else {
            let _ = writeln!(o, "{}", text.as_ref());
        }
    }
}

fn ausfuehren(cli: Cli) -> R {
    let hier = std::env::current_dir()?;
    let autor = cli
        .autor
        .or_else(|| std::env::var("QUIPU_AUTOR").ok())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "unbekannt".into());
    if let Befehl::Init { rueckspiel } = cli.befehl {
        let neu = store::init(&hier, rueckspiel)?;
        let t = if neu {
            "Buch angelegt"
        } else {
            "Buch existiert bereits, nichts geändert"
        };
        println!(
            "{}",
            if cli.json {
                json!({ "neu": neu }).to_string()
            } else {
                format!("{t}: {}", hier.join(store::VERZ).display())
            }
        );
        return Ok(0);
    }
    let wurzel = store::finde_wurzel(&hier)
        .ok_or_else(|| Fehler("kein Buch gefunden (quipu init)".into()))?;
    let ctx = Ctx {
        json: cli.json,
        autor,
        wurzel,
    };
    match cli.befehl {
        Befehl::Init { .. } => unreachable!(),
        Befehl::Claim { text, auf, art } => claim(&ctx, text, auf, art),
        Befehl::Run {
            aussage,
            exit,
            dateien,
            verfall,
            pruefmittel,
            argv,
        } => run(
            &ctx,
            &hier,
            aussage,
            exit,
            dateien,
            verfall,
            pruefmittel,
            argv,
        ),
        Befehl::Cite {
            aussage,
            url,
            zitat,
            json_pfad,
            stufen,
            datum_tag,
            verfall,
            pruefmittel,
        } => {
            let x = match (zitat, json_pfad) {
                (Some(text), _) => Extraktor::Zitat { text },
                (None, Some(pfad)) => Extraktor::Json {
                    pfad,
                    stufen: (!stufen.is_empty()).then_some(stufen),
                    datum_tag,
                },
                (None, None) => return fehler("--zitat oder --json-pfad nötig"),
            };
            cite(&ctx, aussage, url, x, verfall, pruefmittel)
        }
        Befehl::Derive { aussage, regel } => derive(&ctx, aussage, regel),
        Befehl::Retract { objekt, grund } => retract(&ctx, objekt, grund),
        Befehl::Status { aussage } => status(&ctx, aussage),
        Befehl::Show { objekt } => show(&ctx, objekt),
        Befehl::Log => log(&ctx),
        Befehl::Fsck => fsck(&ctx),
    }
}

fn buchungsnummer(e: &Ereignis) -> u64 {
    match e {
        Ereignis::Buchung { nr, .. } => *nr,
        _ => unreachable!("speichere liefert eine Buchung"),
    }
}

fn zustaende(b: &Buch) -> HashMap<Hash, Zustand> {
    eval::auswerten(&eval::eingabe(b, |_| false))
}

fn text_von(b: &Buch, h: &str) -> String {
    match &b.objekte[h] {
        Objekt::Aussage { text, .. } => text.clone(),
        Objekt::Beleg { nutzlast, .. } => match nutzlast {
            Nutzlast::Befehl { argv, .. } => format!("befehl: {}", argv.join(" ")),
            Nutzlast::Quelle { url, .. } => format!("quelle: {url}"),
            Nutzlast::Ableitung { regel } => format!("ableitung: {regel}"),
        },
    }
}

fn aussage_json(b: &Buch, h: &str, z: &Zustand) -> serde_json::Value {
    json!({ "nr": b.nummer(h), "hash": h, "text": text_von(b, h), "farbe": z.farbe(), "zustand": z })
}

fn aussage_zeile(b: &Buch, h: &str, z: &Zustand) -> String {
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

fn aussage_ref(b: &Buch, r: &str) -> Ergebnis<Hash> {
    let h = b.aufloesen(r)?;
    match b.objekte[&h] {
        Objekt::Aussage { .. } => Ok(h),
        _ => fehler(format!("{r} ist keine Aussage")),
    }
}

fn verfall_pruefen(v: &str) -> Ergebnis<String> {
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

fn herkunft(s: &str) -> Ergebnis<Herkunft> {
    match s {
        "selbst" => Ok(Herkunft::Selbst),
        "fremd" => Ok(Herkunft::Fremd),
        "unbekannt" => Ok(Herkunft::Unbekannt),
        _ => fehler(format!(
            "--pruefmittel: selbst, fremd oder unbekannt, nicht {s}"
        )),
    }
}

fn claim(ctx: &Ctx, text: String, auf: Vec<String>, art: Option<String>) -> R {
    let (_s, mut b) = store::sperren(&ctx.wurzel)?;
    let mut beruht_auf = auf
        .iter()
        .map(|r| aussage_ref(&b, r.trim()))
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
    b.anhaengen(&ctx.autor, Kanal::Cli, &ctx.jetzt(), vec![e])?;
    let z = zustaende(&b)[&h];
    let mut j = aussage_json(&b, &h, &z);
    j["nr"] = json!(nr);
    let erst = b
        .nummer(&h)
        .filter(|&n| n as u64 != nr)
        .map(|n| format!(" (gleicher Inhalt wie #{n})"))
        .unwrap_or_default();
    ctx.aus(format!("#{nr}{erst}\n{}", aussage_zeile(&b, &h, &z)), j);
    Ok(0)
}

/// Bucht Beleg plus optional erste Prüfung und meldet den Zustand der Aussage.
fn buche_beleg(ctx: &Ctx, mut b: Buch, beleg: Objekt, pruefung: Option<Ereignis>) -> R {
    let Objekt::Beleg { aussage, .. } = &beleg else {
        unreachable!()
    };
    let aussage = aussage.clone();
    let (h, e) = b.speichere(beleg, 0)?;
    let nr = buchungsnummer(&e);
    let mut ev = vec![e];
    if let Some(Ereignis::Pruefung {
        ok,
        wert,
        dateien,
        inhalt,
        ..
    }) = pruefung
    {
        ev.push(Ereignis::Pruefung {
            beleg: h.clone(),
            ok,
            wert,
            dateien,
            inhalt,
        });
    }
    let ok = match ev.get(1) {
        Some(Ereignis::Pruefung { ok, .. }) => Some(*ok),
        _ => None,
    };
    b.anhaengen(&ctx.autor, Kanal::Cli, &ctx.jetzt(), ev)?;
    let z = zustaende(&b)[&aussage];
    let pr = match ok {
        Some(true) => "Prüfung bestanden",
        Some(false) => "Prüfung FEHLGESCHLAGEN",
        None => "ohne Prüfung",
    };
    ctx.aus(
        format!(
            "Beleg #{nr} {}: {pr}\n{}",
            &h[..8],
            aussage_zeile(&b, &aussage, &z)
        ),
        json!({ "nr": nr, "hash": h, "ok": ok, "aussage": aussage_json(&b, &aussage, &z) }),
    );
    Ok(0)
}

#[allow(clippy::too_many_arguments)]
fn run(
    ctx: &Ctx,
    hier: &std::path::Path,
    aussage: String,
    exit: String,
    dateien: Vec<String>,
    verfall: Option<String>,
    pm: String,
    argv: Vec<String>,
) -> R {
    let erwarteter_exit = match exit.as_str() {
        "ungleich0" => Exit::Ungleich0,
        n => Exit::Code(
            n.parse()
                .map_err(|_| Fehler(format!("--exit: Zahl oder ungleich0, nicht {n}")))?,
        ),
    };
    let verfall = verfall_pruefen(verfall.as_deref().unwrap_or(if dateien.is_empty() {
        "ttl:7d"
    } else {
        "dateien"
    }))?;
    let pruefmittel_von = herkunft(&pm)?;
    let cwd = hier
        .strip_prefix(&ctx.wurzel)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let cwd = if cwd.is_empty() { ".".to_string() } else { cwd };
    let (_s, b) = store::sperren(&ctx.wurzel)?;
    let a = aussage_ref(&b, &aussage)?;
    let lauf = pruefen::befehl(&ctx.wurzel, &cwd, &argv)?;
    let _ = std::io::stderr().write_all(&lauf.stdout);
    let _ = std::io::stderr().write_all(&lauf.stderr);
    let hashes = pruefen::datei_hashes(&ctx.wurzel, &dateien)?;
    let ok = erwarteter_exit.passt(lauf.exit);
    let beleg = Objekt::Beleg {
        aussage: a,
        nutzlast: Nutzlast::Befehl {
            argv,
            cwd,
            erwarteter_exit,
            dateien,
        },
        verfall,
        pruefmittel_von,
    };
    let p = Ereignis::Pruefung {
        beleg: String::new(),
        ok,
        wert: lauf.exit.map(|c| c.to_string()),
        dateien: hashes,
        inhalt: Some(lauf.ausgabe),
    };
    buche_beleg(ctx, b, beleg, Some(p))
}

fn cite(
    ctx: &Ctx,
    aussage: String,
    url: String,
    x: Extraktor,
    verfall: Option<String>,
    pm: String,
) -> R {
    let verfall = verfall_pruefen(verfall.as_deref().unwrap_or("ttl:30d"))?;
    let pruefmittel_von = herkunft(&pm)?;
    let (_s, b) = store::sperren(&ctx.wurzel)?;
    let a = aussage_ref(&b, &aussage)?;
    let inhalt = pruefen::abrufen(&url)?;
    let Some(wert) = pruefen::extrahieren(&x, &inhalt)? else {
        eprintln!("quipu: abgewiesen: Extraktor greift nicht (Zitat oder Pfad fehlt in {url})");
        return Ok(2);
    };
    let beleg = Objekt::Beleg {
        aussage: a,
        nutzlast: Nutzlast::Quelle {
            url,
            extraktor: x,
            erwartet: wert.clone(),
        },
        verfall,
        pruefmittel_von,
    };
    let inhalt = Some(quipu_ledger::model::hash_bytes(&inhalt));
    let p = Ereignis::Pruefung {
        beleg: String::new(),
        ok: true,
        wert: Some(wert),
        dateien: Default::default(),
        inhalt,
    };
    buche_beleg(ctx, b, beleg, Some(p))
}

fn derive(ctx: &Ctx, aussage: String, regel: String) -> R {
    let (_s, b) = store::sperren(&ctx.wurzel)?;
    let a = aussage_ref(&b, &aussage)?;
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
        verfall: "nie".into(),
        pruefmittel_von: Herkunft::Unbekannt,
    };
    buche_beleg(ctx, b, beleg, None)
}

fn retract(ctx: &Ctx, objekt: String, grund: String) -> R {
    let (_s, mut b) = store::sperren(&ctx.wurzel)?;
    let h = b.aufloesen(&objekt)?;
    let vorher = zustaende(&b);
    b.anhaengen(
        &ctx.autor,
        Kanal::Cli,
        &ctx.jetzt(),
        vec![Ereignis::Storno {
            objekt: h.clone(),
            grund,
        }],
    )?;
    let nachher = zustaende(&b);
    let mut geaendert: Vec<&Hash> = nachher
        .keys()
        .filter(|k| vorher.get(*k) != nachher.get(*k))
        .collect();
    geaendert.sort_by_key(|k| b.nummer(k));
    let zeilen: Vec<String> = geaendert
        .iter()
        .map(|k| aussage_zeile(&b, k, &nachher[*k]))
        .collect();
    ctx.aus(
        format!("Storniert: {} {}\nGeändert ({}):\n{}", objekt, &h[..8], zeilen.len(), zeilen.join("\n")),
        json!({ "storniert": h, "geaendert": geaendert.iter().map(|k| aussage_json(&b, k, &nachher[*k])).collect::<Vec<_>>() }),
    );
    Ok(0)
}

fn status(ctx: &Ctx, aussage: Option<String>) -> R {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let z = zustaende(&b);
    let mut hs: Vec<&Hash> = match &aussage {
        Some(r) => vec![
            z.get_key_value(&aussage_ref(&b, r)?)
                .map(|(k, _)| k)
                .unwrap(),
        ],
        None => z.keys().collect(),
    };
    hs.sort_by_key(|h| b.nummer(h));
    ctx.aus(
        hs.iter()
            .map(|h| aussage_zeile(&b, h, &z[*h]))
            .collect::<Vec<_>>()
            .join("\n"),
        json!(
            hs.iter()
                .map(|h| aussage_json(&b, h, &z[*h]))
                .collect::<Vec<_>>()
        ),
    );
    Ok(0)
}

fn show(ctx: &Ctx, objekt: String) -> R {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let h = b.aufloesen(&objekt)?;
    let ereignisse: Vec<&quipu_ledger::model::Zeile> = b
        .zeilen
        .iter()
        .filter(|z| match &z.ereignis {
            Ereignis::Buchung { objekt, .. } | Ereignis::Storno { objekt, .. } => objekt == &h,
            Ereignis::Pruefung { beleg, .. } => beleg == &h,
        })
        .collect();
    let j = json!({ "hash": h, "objekt": b.objekte[&h], "ereignisse": ereignisse });
    ctx.aus(serde_json::to_string_pretty(&j).unwrap_or_default(), j);
    Ok(0)
}

fn log(ctx: &Ctx) -> R {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    for z in &b.zeilen {
        let t = match &z.ereignis {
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
        };
        ctx.aus(
            format!("{} {:<10} {:?}  {t}", z.zeit, z.autor, z.erfasst_durch),
            serde_json::to_value(z).unwrap_or_default(),
        );
    }
    Ok(0)
}

fn fsck(ctx: &Ctx) -> R {
    let befunde = Buch::fsck(&ctx.wurzel)?;
    ctx.aus(
        if befunde.is_empty() {
            "ok".to_string()
        } else {
            befunde.join("\n")
        },
        json!({ "befunde": befunde }),
    );
    Ok(if befunde.is_empty() { 0 } else { 1 })
}
