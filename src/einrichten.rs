//! `quipu init --claude`: Buch anlegen und die projektlokale Claude-Code-Konfiguration zusammenführen
//! (`.mcp.json`, `.claude/settings.json`). Zeigt erst einen Diff; schreibt nur mit `--ja`.
//! Die globale Konfiguration (`~/.claude`, `$CLAUDE_CONFIG_DIR`) wird nie gelesen oder geschrieben.

use crate::model::kanonisch;
use crate::ops::Antwort;
use crate::store::{self, Ergebnis, Fehler, fehler};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub struct Optionen {
    pub rueckspiel: bool,
    pub ja: bool,
    pub absolut: bool,
    pub ausgaben_merken: bool,
}

/// Ereignisse und Matcher, für die `quipu hook` eingetragen wird.
const HOOKS: [(&str, Option<&str>); 4] = [
    ("SessionStart", None),
    ("PostToolUse", Some("Bash")),
    ("PostToolUseFailure", Some("Bash")),
    ("Stop", None),
];

fn echt(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// Weist ab, wenn eine Zieldatei in der globalen Konfiguration läge: Wurzel = `$HOME`, Wurzel in `~/.claude`
/// oder `$CLAUDE_CONFIG_DIR`, oder `.claude` bzw. eine Zieldatei ist ein Verweis dorthin.
fn nicht_global(wurzel: &Path, ziele: &[PathBuf]) -> Ergebnis<()> {
    let w = echt(wurzel);
    let mut global = vec![];
    if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        let h = echt(Path::new(&h));
        if w == h {
            return fehler(format!(
                "Buchwurzel ist $HOME ({}): .claude/settings.json wäre die globale Konfiguration; abgewiesen",
                h.display()
            ));
        }
        global.push(echt(&h.join(".claude")));
    }
    if let Some(c) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|c| !c.is_empty()) {
        global.push(echt(Path::new(&c)));
    }
    let mut pruefen = vec![w.clone(), echt(&wurzel.join(".claude"))];
    pruefen.extend(ziele.iter().map(|z| echt(z)));
    for p in &pruefen {
        if let Some(g) = global.iter().find(|g| p.starts_with(g)) {
            return fehler(format!(
                "{} liegt in der globalen Claude-Konfiguration ({}); abgewiesen",
                p.display(),
                g.display()
            ));
        }
    }
    for z in ziele {
        if !echt(z).starts_with(&w) {
            return fehler(format!(
                "{} zeigt aus dem Projekt heraus; abgewiesen",
                z.display()
            ));
        }
    }
    Ok(())
}

/// Ruft der Befehl schon `quipu hook` auf? (letztes Wort `hook`, davor eine Datei namens `quipu`)
pub fn ist_quipu_hook(befehl: &str) -> bool {
    let w: Vec<&str> = befehl
        .split_whitespace()
        .map(|t| t.trim_matches(|c| c == '"' || c == '\''))
        .collect();
    matches!(w.as_slice(), [.., q, "hook"] if Path::new(q).file_name().is_some_and(|n| n == "quipu"))
}

fn objekt<'a>(
    v: &'a mut Value,
    schluessel: &str,
    datei: &str,
) -> Ergebnis<&'a mut serde_json::Map<String, Value>> {
    let o = v
        .as_object_mut()
        .ok_or_else(|| Fehler(format!("{datei}: oberste Ebene ist kein Objekt")))?;
    o.entry(schluessel)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| Fehler(format!("{datei}: `{schluessel}` ist kein Objekt")))
}

pub fn settings_zusammenfuehren(v: &mut Value, befehl: &str) -> Ergebnis<()> {
    let hooks = objekt(v, "hooks", ".claude/settings.json")?;
    for (ereignis, matcher) in HOOKS {
        let gruppen = hooks
            .entry(ereignis)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                Fehler(format!(
                    ".claude/settings.json: hooks.{ereignis} ist keine Liste"
                ))
            })?;
        let da = gruppen.iter().any(|g| {
            g["hooks"].as_array().is_some_and(|hs| {
                hs.iter()
                    .any(|h| h["command"].as_str().is_some_and(ist_quipu_hook))
            })
        });
        if !da {
            let mut g =
                json!({ "hooks": [{ "type": "command", "command": format!("{befehl} hook") }] });
            if let Some(m) = matcher {
                g["matcher"] = json!(m);
            }
            gruppen.push(g);
        }
    }
    Ok(())
}

pub fn mcp_zusammenfuehren(v: &mut Value, befehl: &str) -> Ergebnis<()> {
    let s = objekt(v, "mcpServers", ".mcp.json")?;
    s.entry("quipu")
        .or_insert_with(|| json!({ "type": "stdio", "command": befehl, "args": ["mcp"] }));
    Ok(())
}

/// Zeilen-Diff (LCS) mit zwei Zeilen Kontext.
pub fn diff(alt: &str, neu: &str) -> String {
    let a: Vec<&str> = alt.lines().collect();
    let b: Vec<&str> = neu.lines().collect();
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] {
                l[i + 1][j + 1] + 1
            } else {
                l[i + 1][j].max(l[i][j + 1])
            };
        }
    }
    let mut zeilen: Vec<(char, &str)> = vec![];
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            zeilen.push((' ', a[i]));
            i += 1;
            j += 1;
        } else if j < m && (i == n || l[i][j + 1] >= l[i + 1][j]) {
            zeilen.push(('+', b[j]));
            j += 1;
        } else {
            zeilen.push(('-', a[i]));
            i += 1;
        }
    }
    let nah = |k: usize| {
        zeilen[k.saturating_sub(2)..(k + 3).min(zeilen.len())]
            .iter()
            .any(|z| z.0 != ' ')
    };
    let mut aus = vec![];
    let mut luecke = false;
    for (k, (c, t)) in zeilen.iter().enumerate() {
        if nah(k) {
            aus.push(format!("{c} {t}"));
            luecke = false;
        } else if !luecke {
            aus.push("  …".into());
            luecke = true;
        }
    }
    aus.join("\n")
}

struct Plan {
    pfad: PathBuf,
    alt: Option<String>,
    neu: String,
}

fn planen(pfad: PathBuf, f: impl Fn(&mut Value) -> Ergebnis<()>) -> Ergebnis<Plan> {
    let alt = match std::fs::read_to_string(&pfad) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let mut v = match &alt {
        Some(s) => serde_json::from_str(s).map_err(|e| {
            Fehler(format!(
                "{}: kein gültiges JSON ({e}); nichts geschrieben",
                pfad.display()
            ))
        })?,
        None => json!({}),
    };
    let vorher = v.clone();
    f(&mut v)?;
    let neu = if alt.is_some() && v == vorher {
        alt.clone().unwrap_or_default()
    } else {
        serde_json::to_string_pretty(&v).map_err(|e| Fehler(e.to_string()))? + "\n"
    };
    Ok(Plan { pfad, alt, neu })
}

pub fn init_claude(hier: &Path, o: Optionen) -> Ergebnis<Antwort> {
    let wurzel = hier.to_path_buf();
    let mcp = wurzel.join(".mcp.json");
    let settings = wurzel.join(".claude").join("settings.json");
    nicht_global(&wurzel, &[mcp.clone(), settings.clone()])?;
    let befehl = if o.absolut {
        let p = std::env::current_exe()?.canonicalize()?;
        let s = p.to_string_lossy().to_string();
        if s.contains(char::is_whitespace) {
            format!("\"{s}\"")
        } else {
            s
        }
    } else {
        "quipu".to_string()
    };
    let plaene = vec![
        planen(mcp, |v| mcp_zusammenfuehren(v, &befehl))?,
        planen(settings, |v| settings_zusammenfuehren(v, &befehl))?,
    ];
    let buch_da = wurzel.join(store::VERZ).join("konfig.json").exists();
    let konfig_alt = if buch_da {
        Some(store::konfig(&wurzel)?)
    } else {
        None
    };
    let merken_neu = o.ausgaben_merken && !konfig_alt.as_ref().is_some_and(|k| k.ausgaben_merken);

    let mut t = vec![];
    let mut geaendert = vec![];
    if !buch_da {
        t.push(format!(
            "Buch wird angelegt: {}",
            wurzel.join(store::VERZ).display()
        ));
    }
    if merken_neu {
        t.push(
            "konfig.json: ausgaben_merken = true (der Hook legt Befehlsausgaben in .quipu/cache/ab; \
sie können Geheimnisse enthalten; löschen mit quipu cache leeren)"
                .into(),
        );
    }
    for p in &plaene {
        let rel = p
            .pfad
            .strip_prefix(&wurzel)
            .unwrap_or(&p.pfad)
            .display()
            .to_string();
        if p.alt.as_deref() == Some(p.neu.as_str()) {
            t.push(format!("{rel}: schon eingerichtet, unverändert"));
            continue;
        }
        geaendert.push(rel.clone());
        let wie = if p.alt.is_some() {
            "zusammengeführt"
        } else {
            "neu"
        };
        t.push(format!(
            "--- {rel} ({wie})\n{}",
            diff(p.alt.as_deref().unwrap_or(""), &p.neu)
        ));
    }
    let noetig = !buch_da || merken_neu || !geaendert.is_empty();
    if !o.ja {
        if noetig {
            t.push("Nichts geschrieben. Mit --ja schreiben.".into());
        }
        return Ok(Antwort {
            code: 0,
            text: t.join("\n"),
            json: json!({ "geschrieben": false, "aenderungen": geaendert, "buch_neu": !buch_da, "ausgaben_merken": merken_neu }),
        });
    }
    if !buch_da {
        store::init(&wurzel, o.rueckspiel)?;
    }
    if merken_neu {
        let mut k = store::konfig(&wurzel)?;
        k.ausgaben_merken = true;
        std::fs::write(
            wurzel.join(store::VERZ).join("konfig.json"),
            kanonisch(&k) + "\n",
        )?;
    }
    for p in &plaene {
        if p.alt.as_deref() != Some(p.neu.as_str()) {
            if let Some(d) = p.pfad.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&p.pfad, &p.neu)?;
        }
    }
    t.push(
        if noetig {
            "geschrieben."
        } else {
            "nichts zu tun."
        }
        .into(),
    );
    Ok(Antwort {
        code: 0,
        text: t.join("\n"),
        json: json!({ "geschrieben": noetig, "aenderungen": geaendert, "buch_neu": !buch_da, "ausgaben_merken": merken_neu }),
    })
}
