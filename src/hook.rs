//! Claude-Code-Hooks und Beobachtungen: Der Harness meldet ausgeführte Bash-Befehle, quipu bucht sie als
//! `beobachtung`; `attach` macht daraus einen Befehlsbeleg. Siehe docs/SPIKE-hooks.md.

use crate::eval::Farbe;
use crate::model::{Ereignis, Exit, Hash, Herkunft, Kanal, Nutzlast, Objekt, hash_bytes};
use crate::ops::{
    Antwort, AusgabeWunsch, Ctx, abgewiesen, aussage_json, aussage_ref, aussage_zeile,
    buchungsnummer, verfall_pruefen, zustaende,
};
use crate::pruefen::{self, Abruf};
use crate::store::{self, Buch, Ergebnis, Fehler};
use crate::zeit;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn autor_aus_sitzung(sitzung: Option<&str>) -> String {
    match sitzung {
        Some(s) => format!("claude:{}", s.chars().take(8).collect::<String>()),
        None => "claude".into(),
    }
}

/// Verarbeitet eine Hook-Eingabe (SessionStart, PostToolUse, PostToolUseFailure, Stop). Liefert optional JSON für stdout.
/// Ohne Buch im cwd geschieht nichts.
pub fn hook(payload: &Value) -> Ergebnis<Option<Value>> {
    let cwd = match payload["cwd"].as_str() {
        Some(c) => PathBuf::from(c),
        None => std::env::current_dir()?,
    };
    let Some(wurzel) = store::finde_wurzel(&cwd) else {
        return Ok(None);
    };
    let sitzung = payload["session_id"].as_str().map(String::from);
    let ereignis = payload["hook_event_name"].as_str().unwrap_or("");
    if ereignis == "Stop" {
        return stop_bericht(&wurzel, sitzung.as_deref());
    }
    if ereignis == "SessionStart" {
        let b = Buch::oeffnen(&wurzel)?;
        return Ok(sitzungsstart(&b, zeit::jetzt_sekunden()).map(|t| {
            json!({ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": t } })
        }));
    }
    if payload["tool_name"] != "Bash" || !matches!(ereignis, "PostToolUse" | "PostToolUseFailure") {
        return Ok(None);
    }
    let befehl = payload["tool_input"]["command"]
        .as_str()
        .unwrap_or("")
        .to_string();
    if befehl.trim().is_empty() || befehl.trim_start().starts_with("quipu ") {
        return Ok(None);
    }
    let hintergrund = payload["tool_input"]["run_in_background"] == true;
    let (exit, ausgabe, text) = if ereignis == "PostToolUse" {
        // Erfolg ⇒ Exit 0 (die Antwort selbst enthält keinen Exit-Code)
        let r = &payload["tool_response"];
        let (out, err) = (
            r["stdout"].as_str().unwrap_or(""),
            r["stderr"].as_str().unwrap_or(""),
        );
        let mut alles = out.as_bytes().to_vec();
        alles.push(0);
        alles.extend_from_slice(err.as_bytes());
        let unterbrochen = r["interrupted"] == true;
        (
            (!hintergrund && !unterbrochen).then_some(0),
            hash_bytes(&alles),
            pruefen::ausgabe_text(out.as_bytes(), err.as_bytes()),
        )
    } else {
        // Erste Zeile "Exit code N"; fehlt sie, wurde die Shell nicht gestartet
        let fehler = payload["error"].as_str().unwrap_or("");
        let code = fehler
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("Exit code "))
            .and_then(|n| n.trim().parse().ok());
        // Für den Abgleich ohne die Zeile "Exit code N"
        let rest = fehler.split_once('\n').map(|(_, r)| r).unwrap_or("");
        (
            if payload["is_interrupt"] == true {
                None
            } else {
                code
            },
            hash_bytes(fehler.as_bytes()),
            rest.to_string(),
        )
    };
    // Nur nach Zustimmung (konfig ausgaben_merken); Fehler beim Ablegen stören die Beobachtung nicht
    if store::konfig(&wurzel).is_ok_and(|k| k.ausgaben_merken)
        && let Err(e) = pruefen::ausgabe_merken(&wurzel, &ausgabe, &text)
    {
        eprintln!("quipu: Ausgabe nicht abgelegt: {e}");
    }
    let rel = cwd
        .strip_prefix(&wurzel)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let cwd = if rel.is_empty() { ".".into() } else { rel };
    let ctx = Ctx {
        wurzel: wurzel.clone(),
        autor: autor_aus_sitzung(sitzung.as_deref()),
        kanal: Kanal::Hook,
        jetzt: zeit::jetzt_sekunden(),
        zeit_gesetzt: false,
        abruf: Abruf::Netz,
    };
    let (_s, mut b) = store::sperren(&wurzel)?;
    ctx.anhaengen(
        &mut b,
        vec![Ereignis::Beobachtung {
            befehl,
            cwd,
            exit,
            ausgabe,
            sitzung,
        }],
    )?;
    Ok(None)
}

pub const UEBERSICHT_ZEILEN: usize = 15;

/// Übersicht für den Sitzungsstart: rote (widerlegte), fällige und gefährdete Aussagen, höchstens 15 Zeilen.
/// Stornierte und graue fehlen (Stornieren ist eine Entscheidung, kein Alarm). `None`, wenn nichts zu melden ist.
pub fn sitzungsstart(b: &Buch, jetzt: i64) -> Option<String> {
    use crate::eval::Rot;
    let z = zustaende(b, jetzt);
    let rang = |s: &crate::eval::Zustand| match () {
        _ if s.rot == Some(Rot::Widerlegt) => Some(0),
        _ if s.rot.is_some() => None,
        _ if s.faellig => Some(1),
        _ if s.gefaehrdet => Some(2),
        _ => None,
    };
    let mut liste: Vec<(usize, usize, &Hash)> = z
        .iter()
        .filter_map(|(h, s)| Some((rang(s)?, b.nummer(h).unwrap_or(0), h)))
        .collect();
    if liste.is_empty() {
        return None;
    }
    liste.sort();
    let zahl = |r| liste.iter().filter(|x| x.0 == r).count();
    let mut t = vec![format!(
        "quipu: {} widerlegt, {} fällig, {} gefährdet (von {} Aussagen). Nicht ungeprüft darauf weiterbauen.",
        zahl(0),
        zahl(1),
        zahl(2),
        z.len()
    )];
    // Kopf + Einträge + Schluss ≤ 15; passt nicht alles, ersetzt eine Zeile „… und N weitere“ den letzten Eintrag
    let platz = UEBERSICHT_ZEILEN - 2;
    let zeigen = if liste.len() <= platz {
        liste.len()
    } else {
        platz - 1
    };
    for (_, nr, h) in &liste[..zeigen] {
        let s = &z[*h];
        let text = crate::ops::text_von(b, h);
        let kurz: String = text.chars().take(90).collect();
        let kurz = if kurz.len() < text.len() {
            format!("{kurz}…")
        } else {
            kurz
        };
        let farbe = format!("{:?}", s.farbe()).to_lowercase();
        t.push(format!("#{nr} {farbe} [{}] {kurz}", s.beschreibung()));
    }
    if zeigen < liste.len() {
        t.push(format!(
            "… und {} weitere (quipu status)",
            liste.len() - zeigen
        ));
    }
    t.push("Begründung: quipu why #n · neu prüfen: quipu audit".into());
    Some(t.join("\n"))
}

/// Stop-Hook: nicht-grüne Aussagen dieser Sitzung als Hinweis (blockiert nicht).
fn stop_bericht(wurzel: &Path, sitzung: Option<&str>) -> Ergebnis<Option<Value>> {
    if sitzung.is_none() {
        return Ok(None);
    }
    let autor = autor_aus_sitzung(sitzung);
    let b = Buch::oeffnen(wurzel)?;
    let z = zustaende(&b, zeit::jetzt_sekunden());
    let mut offen: Vec<&Hash> = b
        .zeilen
        .iter()
        .filter(|l| l.autor == autor)
        .filter_map(|l| match &l.ereignis {
            Ereignis::Buchung { objekt, .. }
                if z.get(objekt).is_some_and(|s| s.farbe() != Farbe::Gruen) =>
            {
                Some(objekt)
            }
            _ => None,
        })
        .collect();
    offen.sort_by_key(|h| b.nummer(h));
    offen.dedup();
    if offen.is_empty() {
        return Ok(None);
    }
    let liste: Vec<String> = offen.iter().map(|h| aussage_zeile(&b, h, &z[*h])).collect();
    Ok(Some(
        json!({ "systemMessage": format!("quipu: {} Aussage(n) dieser Sitzung nicht grün:\n{}", liste.len(), liste.join("\n")) }),
    ))
}

pub fn beobachtungen(ctx: &Ctx, anzahl: usize) -> Ergebnis<Antwort> {
    let b = Buch::oeffnen(&ctx.wurzel)?;
    let start = b.beobachtungen.len().saturating_sub(anzahl);
    let (mut t, mut j) = (vec![], vec![]);
    for (i, &zi) in b.beobachtungen.iter().enumerate().skip(start) {
        let z = &b.zeilen[zi];
        if let Ereignis::Beobachtung {
            befehl, cwd, exit, ..
        } = &z.ereignis
        {
            let ex = exit.map(|c| c.to_string()).unwrap_or("?".into());
            t.push(format!(
                "@{:<4} exit={ex:<3} {}  ({cwd})  {befehl}",
                i + 1,
                z.zeit
            ));
            j.push(json!({ "id": format!("@{}", i + 1), "zeit": z.zeit, "befehl": befehl, "cwd": cwd, "exit": exit }));
        }
    }
    Ok(Antwort {
        code: 0,
        text: t.join("\n"),
        json: json!(j),
    })
}

pub struct AttachArgs {
    pub beobachtung: String,
    pub aussage: String,
    pub exit: Exit,
    pub dateien: Vec<String>,
    pub verfall: Option<String>,
    pub pruefmittel: Herkunft,
    pub ausgabe: Option<AusgabeWunsch>,
}

/// Heftet eine Beobachtung als Befehlsbeleg an. Die Buchung gilt als `erfasst_durch=hook`, egal über
/// welchen Kanal angeheftet wird: Ausgeführt hat den Befehl der Harness, nicht quipu. Datei-Hashes werden
/// beim Anheften erhoben, nicht zum Zeitpunkt der Beobachtung.
pub fn attach(ctx: &Ctx, a: AttachArgs) -> Ergebnis<Antwort> {
    let verfall = verfall_pruefen(a.verfall.as_deref().unwrap_or(if a.dateien.is_empty() {
        "ttl:7d"
    } else {
        "dateien"
    }))?;
    let (_s, mut b) = store::sperren(&ctx.wurzel)?;
    let n: usize = a.beobachtung.trim_start_matches('@').parse().map_err(|_| {
        Fehler(format!(
            "Beobachtung als @n angeben, nicht {}",
            a.beobachtung
        ))
    })?;
    let zi = *b
        .beobachtungen
        .get(n.wrapping_sub(1))
        .ok_or_else(|| Fehler(format!("unbekannte Beobachtung @{n}")))?;
    let Ereignis::Beobachtung {
        befehl,
        cwd,
        exit,
        ausgabe,
        ..
    } = b.zeilen[zi].ereignis.clone()
    else {
        unreachable!()
    };
    let zeilen_hash = b.zeilen_hash[zi].clone();
    let aussage = aussage_ref(&b, &a.aussage)?;
    let erwartung = a.ausgabe.as_ref().map(|w| w.erwartung(&ausgabe));
    if let Some(e) = &erwartung {
        if exit != Some(0) && matches!(a.ausgabe, Some(AusgabeWunsch::Gleich)) {
            return Ok(abgewiesen(
                format!(
                    "@{n} endete nicht mit Exit 0; ihr Ausgabe-Hash ist nicht vergleichbar (quipu run nutzen)"
                ),
                "ausgabe nicht vergleichbar",
            ));
        }
        let text = match a.ausgabe {
            Some(AusgabeWunsch::Gleich) => None,
            _ => match pruefen::ausgabe_lesen(&ctx.wurzel, &ausgabe) {
                Some(t) => Some(t),
                None => {
                    return Ok(abgewiesen(
                        format!(
                            "Ausgabe von @{n} liegt nicht vor (Zwischenspeicher aus oder verdrängt); Abgleich mit quipu run"
                        ),
                        "ausgabe nicht vorhanden",
                    ));
                }
            },
        };
        if !pruefen::ausgabe_passt(e, text.as_deref(), &ausgabe) {
            return Ok(abgewiesen(
                format!("{e} trifft auf @{n} nicht zu"),
                "ausgabe passt nicht",
            ));
        }
    }
    let hashes = pruefen::datei_hashes_buchen(&ctx.wurzel, &a.dateien)?;
    let gut = a.exit.passt(exit);
    let beleg = Objekt::Beleg {
        aussage: aussage.clone(),
        nutzlast: Nutzlast::Befehl {
            argv: vec!["sh".into(), "-c".into(), befehl],
            cwd,
            erwarteter_exit: a.exit,
            dateien: a.dateien,
            ausgabe: erwartung,
        },
        verfall,
        pruefmittel_von: a.pruefmittel,
    };
    let hook_ctx = Ctx {
        wurzel: ctx.wurzel.clone(),
        autor: ctx.autor.clone(),
        kanal: Kanal::Hook,
        jetzt: ctx.jetzt,
        zeit_gesetzt: ctx.zeit_gesetzt,
        abruf: Abruf::Netz,
    };
    let (h, e) = b.speichere(beleg, 0)?;
    let nr = buchungsnummer(&e);
    let ev = vec![
        e,
        Ereignis::Anheften {
            beobachtung: zeilen_hash,
            beleg: h.clone(),
        },
        Ereignis::Pruefung {
            beleg: h.clone(),
            ok: gut,
            wert: exit.map(|c| c.to_string()),
            dateien: hashes,
            inhalt: Some(ausgabe),
        },
    ];
    hook_ctx.anhaengen(&mut b, ev)?;
    let z = zustaende(&b, ctx.jetzt)[&aussage];
    let pr = if gut {
        "passt"
    } else {
        "passt NICHT zum erwarteten Exit"
    };
    Ok(Antwort {
        code: 0,
        text: format!(
            "Beleg #{nr} {} aus @{n}: Exit {pr}\n{}",
            &h[..8],
            aussage_zeile(&b, &aussage, &z)
        ),
        json: json!({ "nr": nr, "hash": h, "ok": gut, "aussage": aussage_json(&b, &aussage, &z) }),
    })
}
