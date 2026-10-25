//! quipu meldet sich selbst außerhalb von Claude Code: pre-commit-Hook und `watch`. Beide führen Befehle nur per
//! Allowlist aus (`audit --nur-erlaubt`), wie Belege aus MCP und Hook.

use crate::model::{Nutzlast, Objekt};
use crate::ops::{self, Antwort, AuditArgs, Ctx};
use crate::pruefen::{self, Abruf};
use crate::store::{self, Buch, Ergebnis, Fehler, fehler};
use crate::zeit;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Kennzeile: Nur ein Hook mit dieser Zeile wird ersetzt.
pub const KENNUNG: &str = "# quipu-pre-commit";

/// Exit-Code von `audit --streng`, wenn eine Prüfung fehlschlägt (1 = Fehler, 2 = abgewiesen).
pub const CODE_FEHL: u8 = 3;

fn git(wurzel: &Path, args: &[&str]) -> Ergebnis<String> {
    let o = Command::new("git")
        .args(args)
        .current_dir(wurzel)
        .output()
        .map_err(|e| Fehler(format!("git: {e}")))?;
    if !o.status.success() {
        return fehler(format!(
            "kein Git-Repo um {} ({})",
            wurzel.display(),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn sh_zitat(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn hook_skript(rel: &str, blockieren: bool) -> String {
    let ziel = if rel.is_empty() {
        "\"$(git rev-parse --show-toplevel)\"".to_string()
    } else {
        format!("\"$(git rev-parse --show-toplevel)\"/{}", sh_zitat(rel))
    };
    let ende = if blockieren {
        "  echo \"quipu: Commit abgebrochen. Ohne Prüfung: git commit --no-verify\" >&2\n  exit 1"
    } else {
        "  echo \"quipu: Commit läuft trotzdem (blockieren: quipu hooks install-git --blockieren)\" >&2"
    };
    format!(
        "#!/bin/sh\n{KENNUNG}: angelegt von `quipu hooks install-git`, wird dort ersetzt.\n\
# Prüft fällige Belege; führt nur Befehle aus .quipu/erlaubt aus. Geprüft wird der Arbeitsbaum, nicht der Index.\n\
Q=${{QUIPU:-quipu}}\n\
if ! command -v \"$Q\" >/dev/null 2>&1; then echo \"quipu: nicht im PATH, audit übersprungen\" >&2; exit 0; fi\n\
cd {ziel} || exit 0\n\
\"$Q\" audit --nur-erlaubt --streng >&2\n\
s=$?\n\
if [ $s -eq {CODE_FEHL} ]; then\n\
  echo \"quipu: mindestens eine Prüfung ist fehlgeschlagen (siehe oben).\" >&2\n\
{ende}\n\
elif [ $s -ne 0 ]; then\n\
  echo \"quipu: audit nicht gelaufen (Exit $s), Commit läuft weiter\" >&2\n\
fi\n\
exit 0\n"
    )
}

/// Schreibt `pre-commit` in das Hook-Verzeichnis (`git rev-parse --git-path hooks`). Einen fremden Hook lässt es stehen.
pub fn install_git(wurzel: &Path, blockieren: bool) -> Ergebnis<Antwort> {
    use std::os::unix::fs::PermissionsExt;
    let oben = PathBuf::from(git(wurzel, &["rev-parse", "--show-toplevel"])?);
    let hooks = PathBuf::from(git(wurzel, &["rev-parse", "--git-path", "hooks"])?);
    let hooks = if hooks.is_absolute() {
        hooks
    } else {
        wurzel.join(hooks)
    };
    let rel = wurzel
        .canonicalize()?
        .strip_prefix(oben.canonicalize()?)
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|_| Fehler("Buch liegt nicht im Git-Repo".into()))?;
    let ziel = hooks.join("pre-commit");
    let ersetzt = match std::fs::read_to_string(&ziel) {
        Ok(alt) if alt.contains(KENNUNG) => true,
        Ok(_) => {
            return fehler(format!(
                "{} existiert und stammt nicht von quipu; nichts geändert. \
Von Hand ergänzen: QUIPU=quipu; \"$QUIPU\" audit --nur-erlaubt",
                ziel.display()
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    std::fs::create_dir_all(&hooks)?;
    std::fs::write(&ziel, hook_skript(&rel, blockieren))?;
    std::fs::set_permissions(&ziel, std::fs::Permissions::from_mode(0o755))?;
    let wie = if blockieren {
        "bricht den Commit ab, wenn eine Prüfung fehlschlägt"
    } else {
        "meldet nur, blockiert nicht"
    };
    Ok(Antwort {
        code: 0,
        text: format!(
            "pre-commit {}: {} ({wie})",
            if ersetzt { "ersetzt" } else { "angelegt" },
            ziel.display()
        ),
        json: json!({ "pfad": ziel, "ersetzt": ersetzt, "blockieren": blockieren }),
    })
}

/// Dateimuster aller aktiven Befehlsbelege (nur diese Dateien können einen Beleg fällig machen).
fn muster(b: &Buch) -> Vec<String> {
    let mut m: Vec<String> = b
        .objekte
        .values()
        .filter_map(|o| match o {
            Objekt::Beleg {
                nutzlast: Nutzlast::Befehl { dateien, .. },
                ..
            } => Some(dateien.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    m.sort();
    m.dedup();
    m
}

fn log_stempel(wurzel: &Path) -> Option<(u64, std::time::SystemTime)> {
    let md = std::fs::metadata(wurzel.join(store::VERZ).join("log.jsonl")).ok()?;
    Some((md.len(), md.modified().ok()?))
}

/// Fragt den Arbeitsbaum alle 500 ms ab (Länge und Änderungszeit der Dateien hinter Datei-Belegen). Ist er nach einer
/// Änderung `ruhe` lang still, folgt `audit --nur-erlaubt` für die fälligen Belege. Endet nur durch Abbruch.
pub fn watch(ctx: &Ctx, ruhe: &str, ohne_netz: bool) -> Ergebnis<std::convert::Infallible> {
    let ruhe = Duration::from_secs(
        zeit::dauer(ruhe)
            .filter(|&s| s >= 0)
            .ok_or_else(|| Fehler(format!("--ruhe: ungültige Dauer {ruhe} (z. B. 2s)")))?
            as u64,
    );
    let mut log = None;
    let mut m = vec![];
    let mut stand = None;
    let mut geaendert: Option<Instant> = None;
    loop {
        let l = log_stempel(&ctx.wurzel);
        if l != log {
            log = l;
            m = muster(&Buch::oeffnen(&ctx.wurzel)?);
        }
        let s = pruefen::datei_stempel(&ctx.wurzel, &m).unwrap_or_default();
        match &stand {
            None => {
                println!(
                    "quipu watch: {} Datei(en) hinter {} Muster(n), Ruhe {}s. Abbruch mit Strg+C.",
                    s.len(),
                    m.len(),
                    ruhe.as_secs()
                );
                stand = Some(s);
            }
            Some(alt) if *alt != s => {
                stand = Some(s);
                geaendert = Some(Instant::now());
            }
            _ => {}
        }
        if geaendert.is_some_and(|t| t.elapsed() >= ruhe) {
            geaendert = None;
            let c = Ctx {
                wurzel: ctx.wurzel.clone(),
                autor: ctx.autor.clone(),
                kanal: ctx.kanal,
                jetzt: zeit::jetzt_sekunden(),
                zeit_gesetzt: false,
                abruf: Abruf::Netz,
            };
            let args = AuditArgs {
                alle: false,
                trocken: false,
                ja: false,
                nur_erlaubt: true,
                ohne_netz,
                streng: false,
            };
            match ops::audit(&c, args, &mut |_| false) {
                Ok(a) => println!("{} Änderung erkannt\n{}", zeit::format(c.jetzt), a.text),
                Err(Fehler(e)) => eprintln!("quipu watch: audit: {e}"),
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
