//! Claude-Code-Hooks und Beobachtungen: Der Harness meldet ausgeführte Bash-Befehle, quipu bucht sie als
//! `beobachtung`; `attach` macht daraus einen Befehlsbeleg. Siehe docs/SPIKE-hooks.md.

use crate::eval::Farbe;
use crate::model::{Ereignis, Exit, Hash, Herkunft, Kanal, Nutzlast, Objekt, hash_bytes};
use crate::ops::{
    Antwort, Ctx, aussage_json, aussage_ref, aussage_zeile, buchungsnummer, verfall_pruefen,
    zustaende,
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

/// Verarbeitet eine Hook-Eingabe (PostToolUse, PostToolUseFailure, Stop). Liefert optional JSON für stdout.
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
    let (exit, ausgabe) = if ereignis == "PostToolUse" {
        // Erfolg ⇒ Exit 0 (die Antwort selbst enthält keinen Exit-Code)
        let r = &payload["tool_response"];
        let mut alles = r["stdout"].as_str().unwrap_or("").as_bytes().to_vec();
        alles.push(0);
        alles.extend_from_slice(r["stderr"].as_str().unwrap_or("").as_bytes());
        let unterbrochen = r["interrupted"] == true;
        (
            (!hintergrund && !unterbrochen).then_some(0),
            hash_bytes(&alles),
        )
    } else {
        // Erste Zeile "Exit code N"; fehlt sie, wurde die Shell nicht gestartet
        let fehler = payload["error"].as_str().unwrap_or("");
        let code = fehler
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("Exit code "))
            .and_then(|n| n.trim().parse().ok());
        (
            if payload["is_interrupt"] == true {
                None
            } else {
                code
            },
            hash_bytes(fehler.as_bytes()),
        )
    };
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
    let hashes = pruefen::datei_hashes_buchen(&ctx.wurzel, &a.dateien)?;
    let gut = a.exit.passt(exit);
    let beleg = Objekt::Beleg {
        aussage: aussage.clone(),
        nutzlast: Nutzlast::Befehl {
            argv: vec!["sh".into(), "-c".into(), befehl],
            cwd,
            erwarteter_exit: a.exit,
            dateien: a.dateien,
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
