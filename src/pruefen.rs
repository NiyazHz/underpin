//! Mechanische Prüfungen: Befehle ausführen, Quellen abrufen und extrahieren, Dateien hashen.

use crate::model::{AusgabeErwartung, Extraktor, Hash, hash_bytes, kanonisch};
use crate::store::{Ergebnis, Fehler, fehler};
use globset::{Glob, GlobSetBuilder};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub const MAX_BYTES: u64 = 5 * 1024 * 1024;

pub struct Lauf {
    pub exit: Option<i32>,
    pub ausgabe: Hash,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Lauf {
    /// Text für den Ausgabe-Abgleich: stdout, Zeilenumbruch, stderr.
    pub fn text(&self) -> String {
        ausgabe_text(&self.stdout, &self.stderr)
    }
}

pub fn ausgabe_text(stdout: &[u8], stderr: &[u8]) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    )
}

fn regex(muster: &str) -> Ergebnis<regex_automata::meta::Regex> {
    regex_automata::meta::Regex::builder()
        .syntax(regex_automata::util::syntax::Config::new().multi_line(true))
        .build(muster)
        .map_err(|e| Fehler(format!("--ausgabe-regex {muster}: {e}")))
}

/// Prüft die Erwartung vorab (Regex übersetzbar), damit kein unprüfbarer Beleg entsteht.
pub fn erwartung_pruefen(e: &AusgabeErwartung) -> Ergebnis<()> {
    match e {
        AusgabeErwartung::Regex { muster } => regex(muster).map(|_| ()),
        AusgabeErwartung::Enthaelt { text } if text.trim().is_empty() => {
            fehler("--ausgabe-enthaelt: leerer Text")
        }
        _ => Ok(()),
    }
}

/// `text`: Ausgabe als Text (für enthaelt/regex), `hash`: Ausgabe-Hash (für gleich).
pub fn ausgabe_passt(e: &AusgabeErwartung, text: Option<&str>, hash: &str) -> bool {
    match e {
        AusgabeErwartung::Gleich { hash: h } => h == hash,
        AusgabeErwartung::Enthaelt { text: t } => {
            text.is_some_and(|x| leerraum(x).contains(&leerraum(t)))
        }
        AusgabeErwartung::Regex { muster } => {
            text.is_some_and(|x| regex(muster).is_ok_and(|r| r.is_match(x)))
        }
    }
}

// ---------- Zwischenspeicher für Ausgaben (nur nach Zustimmung, nur der Abgleich liest ihn) ----------

pub const CACHE_MAX_BYTES: usize = 64 * 1024;
pub const CACHE_MAX_DATEIEN: usize = 200;

fn cache_verz(wurzel: &Path) -> std::path::PathBuf {
    wurzel.join(crate::store::VERZ).join("cache").join("ausgaben")
}

fn hash_ok(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit())
}

/// Legt eine Ausgabe ab (Rechte 600, Verzeichnisse 700) und verdrängt die ältesten über 200.
pub fn ausgabe_merken(wurzel: &Path, hash: &str, text: &str) -> Ergebnis<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    if text.len() > CACHE_MAX_BYTES || !hash_ok(hash) {
        return Ok(());
    }
    let verz = cache_verz(wurzel);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&verz)?;
    let oben = verz.parent().expect("cache");
    for d in [oben, verz.as_path()] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700))?;
    }
    let gi = oben.join(".gitignore");
    if !gi.exists() {
        std::fs::write(&gi, "*\n")?;
    }
    let ziel = verz.join(hash);
    let tmp = verz.join(format!(".{hash}.tmp"));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(text.as_bytes())?;
    drop(f);
    std::fs::rename(&tmp, &ziel)?;
    let mut alle: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(&verz)?
        .filter_map(|e| e.ok())
        .filter(|e| hash_ok(&e.file_name().to_string_lossy()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if alle.len() > CACHE_MAX_DATEIEN {
        alle.sort();
        for (_, p) in &alle[..alle.len() - CACHE_MAX_DATEIEN] {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

pub fn ausgabe_lesen(wurzel: &Path, hash: &str) -> Option<String> {
    if !hash_ok(hash) {
        return None;
    }
    std::fs::read_to_string(cache_verz(wurzel).join(hash)).ok()
}

/// Löscht alle abgelegten Ausgaben; liefert ihre Anzahl.
pub fn cache_leeren(wurzel: &Path) -> Ergebnis<usize> {
    let verz = cache_verz(wurzel);
    let Ok(rd) = std::fs::read_dir(&verz) else {
        return Ok(0);
    };
    let mut n = 0;
    for e in rd {
        let e = e?;
        std::fs::remove_file(e.path())?;
        n += 1;
    }
    Ok(n)
}

/// Führt argv direkt aus (keine Shell). Wer eine Shell braucht, schreibt `sh -c '…'`.
pub fn befehl(wurzel: &Path, cwd: &str, argv: &[String]) -> Ergebnis<Lauf> {
    let (prog, args) = argv
        .split_first()
        .ok_or_else(|| Fehler("leerer Befehl".into()))?;
    let out = Command::new(prog)
        .args(args)
        .current_dir(wurzel.join(cwd))
        .output()
        .map_err(|e| Fehler(format!("{prog}: {e}")))?;
    let mut alles = out.stdout.clone();
    alles.push(0);
    alles.extend_from_slice(&out.stderr);
    Ok(Lauf {
        exit: out.status.code(),
        ausgabe: hash_bytes(&alles),
        stdout: out.stdout,
        stderr: out.stderr,
    })
}

/// Hashes aller Dateien unter der Wurzel, die auf eines der Muster passen (Pfade relativ, mit `/`).
/// Wie `datei_hashes`, aber jedes Muster muss beim Buchen auf mindestens eine Datei passen.
/// Sonst verfiele der Beleg nie (ein Muster ohne Treffer bleibt ohne Treffer).
pub fn datei_hashes_buchen(wurzel: &Path, muster: &[String]) -> Ergebnis<BTreeMap<String, Hash>> {
    let m = datei_hashes(wurzel, muster)?;
    for g in muster {
        let einzeln = Glob::new(g).map_err(|e| Fehler(format!("Muster {g}: {e}")))?.compile_matcher();
        if !m.keys().any(|k| einzeln.is_match(k)) {
            return fehler(format!("Dateimuster {g} passt auf keine Datei (relativ zur Buchwurzel)"));
        }
    }
    Ok(m)
}

pub fn datei_hashes(wurzel: &Path, muster: &[String]) -> Ergebnis<BTreeMap<String, Hash>> {
    let mut m = BTreeMap::new();
    dateien_durchlaufen(wurzel, muster, |rel, p| {
        m.insert(rel, hash_bytes(&std::fs::read(p)?));
        Ok(())
    })?;
    Ok(m)
}

/// Länge und Änderungszeit der passenden Dateien (watch: billiger als Hashes).
pub fn datei_stempel(
    wurzel: &Path,
    muster: &[String],
) -> Ergebnis<BTreeMap<String, (u64, Option<std::time::SystemTime>)>> {
    let mut m = BTreeMap::new();
    dateien_durchlaufen(wurzel, muster, |rel, p| {
        let md = std::fs::metadata(p)?;
        m.insert(rel, (md.len(), md.modified().ok()));
        Ok(())
    })?;
    Ok(m)
}

fn dateien_durchlaufen(
    wurzel: &Path,
    muster: &[String],
    mut f: impl FnMut(String, &Path) -> Ergebnis<()>,
) -> Ergebnis<()> {
    if muster.is_empty() {
        return Ok(());
    }
    let mut b = GlobSetBuilder::new();
    for g in muster {
        b.add(Glob::new(g).map_err(|e| Fehler(format!("Muster {g}: {e}")))?);
    }
    let set = b.build().map_err(|e| Fehler(e.to_string()))?;
    let mut stapel = vec![wurzel.to_path_buf()];
    while let Some(d) = stapel.pop() {
        for e in std::fs::read_dir(&d)? {
            let e = e?;
            let p = e.path();
            let name = e.file_name();
            if e.file_type()?.is_dir() {
                if name != ".git" && name != crate::store::VERZ {
                    stapel.push(p);
                }
                continue;
            }
            let rel = p
                .strip_prefix(wurzel)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            if set.is_match(&rel) {
                f(rel, &p)?;
            }
        }
    }
    Ok(())
}

/// Woher Quellen kommen: Netz, oder im Rückspielbuch ein Archiv (URL × Zeitpunkt → Antwort).
pub enum Abruf {
    Netz,
    /// `<verz>/index.jsonl`: Zeilen `{"url":…, "ab":"<zeit>", "datei":"<relativer Pfad>"}`.
    /// Gilt der Eintrag mit dem spätesten `ab` ≤ jetzt.
    Archiv {
        verz: std::path::PathBuf,
        jetzt: i64,
    },
}

impl Abruf {
    pub fn hole(&self, url: &str) -> Ergebnis<Vec<u8>> {
        match self {
            Abruf::Netz => abrufen(url),
            Abruf::Archiv { verz, jetzt } => {
                let index = std::fs::read_to_string(verz.join("index.jsonl"))
                    .map_err(|e| Fehler(format!("Archiv: {e}")))?;
                let mut best: Option<(i64, String)> = None;
                for (i, l) in index
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| !l.trim().is_empty())
                {
                    let v: serde_json::Value = serde_json::from_str(l)
                        .map_err(|e| Fehler(format!("Archiv Zeile {}: {e}", i + 1)))?;
                    let (Some(u), Some(ab), Some(d)) =
                        (v["url"].as_str(), v["ab"].as_str(), v["datei"].as_str())
                    else {
                        return fehler(format!("Archiv Zeile {}: url, ab, datei nötig", i + 1));
                    };
                    let ab = crate::zeit::parse(ab)
                        .ok_or_else(|| Fehler(format!("Archiv Zeile {}: Zeit {ab}", i + 1)))?;
                    if u == url && ab <= *jetzt && best.as_ref().is_none_or(|(b, _)| ab >= *b) {
                        best = Some((ab, d.to_string()));
                    }
                }
                let (_, d) = best.ok_or_else(|| {
                    Fehler(format!(
                        "Archiv: keine Antwort für {url} zu {}",
                        crate::zeit::format(*jetzt)
                    ))
                })?;
                if d.contains("..") || d.starts_with('/') {
                    return fehler(format!("Archiv: unzulässiger Pfad {d}"));
                }
                Ok(std::fs::read(verz.join(&d)).map_err(|e| Fehler(format!("Archiv {d}: {e}")))?)
            }
        }
    }
}

pub fn abrufen(url: &str) -> Ergebnis<Vec<u8>> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return fehler(format!("nur http/https erlaubt: {url}"));
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!("quipu/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut r = agent
        .get(url)
        .call()
        .map_err(|e| Fehler(format!("{url}: {e}")))?;
    r.body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|e| Fehler(format!("{url}: {e}")))
}

fn leerraum(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extrahiert den Wert, der als `erwartet` gespeichert und bei Prüfungen verglichen wird.
/// `Ok(None)`: Extraktor greift nicht (Zitat fehlt, Pfad fehlt, falscher Typ).
pub fn extrahieren(x: &Extraktor, inhalt: &[u8]) -> Ergebnis<Option<String>> {
    let text = String::from_utf8_lossy(inhalt);
    match x {
        Extraktor::Zitat { text: zitat } => {
            let z = leerraum(zitat);
            Ok(leerraum(&text).contains(&z).then_some(z))
        }
        Extraktor::Json {
            pfad,
            stufen,
            datum_tag,
        } => {
            let v: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| Fehler(format!("kein JSON: {e}")))?;
            let Some(w) = json_pfad(&v, pfad)? else {
                return Ok(None);
            };
            if let Some(st) = stufen {
                return Ok(w.as_f64().map(|x| stufe(x, st)));
            }
            if *datum_tag {
                return Ok(w
                    .as_str()
                    .and_then(|s| crate::zeit::parse(s.get(..10)?).map(|_| s[..10].to_string())));
            }
            Ok(Some(kanonisch(w)))
        }
    }
}

/// Pfade wie `.tag_name`, `.[0].commit.date`, `.items[2].name`, `.` für die Wurzel.
pub fn json_pfad<'a>(
    v: &'a serde_json::Value,
    pfad: &str,
) -> Ergebnis<Option<&'a serde_json::Value>> {
    let rest = pfad
        .strip_prefix('.')
        .ok_or_else(|| Fehler(format!("Pfad muss mit . beginnen: {pfad}")))?;
    let mut cur = v;
    for seg in rest.split('.').filter(|s| !s.is_empty()) {
        let (name, mut idx) = match seg.find('[') {
            Some(i) => (&seg[..i], &seg[i..]),
            None => (seg, ""),
        };
        if !name.is_empty() {
            match cur.get(name) {
                Some(n) => cur = n,
                None => return Ok(None),
            }
        }
        while let Some(r) = idx.strip_prefix('[') {
            let ende = r
                .find(']')
                .ok_or_else(|| Fehler(format!("fehlende ] in {pfad}")))?;
            let i: usize = r[..ende]
                .parse()
                .map_err(|_| Fehler(format!("ungültiger Index in {pfad}")))?;
            match cur.get(i) {
                Some(n) => cur = n,
                None => return Ok(None),
            }
            idx = &r[ende + 1..];
        }
        if !idx.is_empty() {
            return fehler(format!("ungültiges Segment {seg} in {pfad}"));
        }
    }
    Ok(Some(cur))
}

/// Ordnet eine Zahl ihrem Intervall zu, z. B. Grenzen 1000,5000 → "<1000", "1000..5000", ">=5000".
pub fn stufe(x: f64, grenzen: &[f64]) -> String {
    let mut g = grenzen.to_vec();
    g.sort_by(f64::total_cmp);
    match g.iter().position(|&b| x < b) {
        Some(0) => format!("<{}", g[0]),
        Some(i) => format!("{}..{}", g[i - 1], g[i]),
        None => format!(">={}", g.last().copied().unwrap_or(f64::NAN)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(pfad: &str, stufen: Option<Vec<f64>>, datum_tag: bool, inhalt: &str) -> Option<String> {
        extrahieren(
            &Extraktor::Json {
                pfad: pfad.into(),
                stufen,
                datum_tag,
            },
            inhalt.as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn extraktoren() {
        let gh = r#"[{"commit":{"committer":{"date":"2026-10-20T08:15:00Z"}}}]"#;
        assert_eq!(
            json(".[0].commit.committer.date", None, true, gh).as_deref(),
            Some("2026-10-20")
        );
        assert_eq!(
            json(".tag_name", None, false, r#"{"tag_name":"v1.2"}"#).as_deref(),
            Some("\"v1.2\"")
        );
        assert_eq!(
            json(".a.b[1]", None, false, r#"{"a":{"b":[1,{"y":2,"x":1}]}}"#).as_deref(),
            Some(r#"{"x":1,"y":2}"#)
        );
        assert_eq!(json(".fehlt", None, false, "{}"), None);
        let st = Some(vec![5000.0, 1000.0, 20000.0]);
        assert_eq!(
            json(".n", st.clone(), false, r#"{"n":12345}"#).as_deref(),
            Some("5000..20000")
        );
        assert_eq!(
            json(".n", st.clone(), false, r#"{"n":12999}"#).as_deref(),
            Some("5000..20000")
        );
        assert_eq!(
            json(".n", st.clone(), false, r#"{"n":999}"#).as_deref(),
            Some("<1000")
        );
        assert_eq!(
            json(".n", st, false, r#"{"n":20000}"#).as_deref(),
            Some(">=20000")
        );
        let z = Extraktor::Zitat {
            text: "Hallo   Welt".into(),
        };
        assert_eq!(
            extrahieren(&z, b"<p>Hallo\n Welt</p>").unwrap().as_deref(),
            Some("Hallo Welt")
        );
        assert_eq!(extrahieren(&z, b"Hallo Erde").unwrap(), None);
    }
}
