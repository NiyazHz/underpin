//! Akzeptanzkriterien M2: Verfall, audit (Sicherheit, Trockenmodus), Rückspielmodus, why.

use quipu_ledger::model::{Exit, Herkunft, Kanal};
use quipu_ledger::ops::{self, Ctx, RunArgs};
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

struct Buch(tempfile::TempDir);

impl Buch {
    fn neu(rueckspiel: bool) -> Buch {
        let b = Buch(tempfile::tempdir().unwrap());
        let mut a = vec!["init"];
        if rueckspiel {
            a.push("--rueckspiel");
        }
        assert_eq!(b.roh(&a).0, 0);
        b
    }
    fn pfad(&self) -> &Path {
        self.0.path()
    }
    fn roh(&self, args: &[&str]) -> (i32, String, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_quipu"))
            .args(args)
            .current_dir(self.pfad())
            .env("QUIPU_AUTOR", "test")
            .env_remove("QUIPU_JETZT")
            .env_remove("QUIPU_ARCHIV")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into(),
            String::from_utf8_lossy(&o.stderr).into(),
        )
    }
    fn j(&self, args: &[&str]) -> Value {
        let mut a = vec!["--json"];
        a.extend_from_slice(args);
        let (c, out, err) = self.roh(&a);
        assert_eq!(c, 0, "{args:?}: {err}");
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{args:?}: {e}: {out}"))
    }
    fn farbe(&self, r: &str, extra: &[&str]) -> String {
        let mut a = extra.to_vec();
        a.extend(["status", r]);
        self.j(&a)[0]["farbe"].as_str().unwrap().to_string()
    }
    fn log_zeilen(&self) -> usize {
        std::fs::read_to_string(self.pfad().join(".quipu/log.jsonl"))
            .unwrap()
            .lines()
            .count()
    }
    /// Archiv: (url, ab, inhalt)
    fn archiv(&self, eintraege: &[(&str, &str, &str)]) -> String {
        let d = self.pfad().join("archiv");
        std::fs::create_dir_all(&d).unwrap();
        let mut idx = String::new();
        for (i, (url, ab, inhalt)) in eintraege.iter().enumerate() {
            std::fs::write(d.join(format!("{i}.json")), inhalt).unwrap();
            idx.push_str(&format!(
                "{{\"url\":\"{url}\",\"ab\":\"{ab}\",\"datei\":\"{i}.json\"}}\n"
            ));
        }
        std::fs::write(d.join("index.jsonl"), idx).unwrap();
        d.to_string_lossy().into()
    }
}

const U: &str = "https://api.example.org/repos/o/r/releases/latest";

#[test]
fn ttl_audit_und_kaskade_im_rueckspiel() {
    let b = Buch::neu(true);
    let ar = b.archiv(&[
        (U, "2026-01-01", r#"{"tag_name":"v1"}"#),
        (U, "2026-01-20", r#"{"tag_name":"v2"}"#),
    ]);
    let t0 = ["--archiv", &ar, "--jetzt", "2026-01-02"];
    let mut a = t0.to_vec();
    a.extend(["claim", "neuestes Release ist v1"]);
    let r = b.j(&a);
    let fakt = format!("#{}", r["nr"]);
    let mut a = t0.to_vec();
    a.extend([
        "cite",
        &fakt,
        U,
        "--json-pfad",
        ".tag_name",
        "--verfall",
        "ttl:14d",
    ]);
    b.j(&a);
    let mut a = t0.to_vec();
    a.extend(["claim", "Projekt hat v1", "--auf", &fakt]);
    let folg = format!("#{}", b.j(&a)["nr"]);
    let mut a = t0.to_vec();
    a.extend(["derive", &folg, "--regel", "aus Release"]);
    b.j(&a);
    assert_eq!(b.farbe(&fakt, &["--jetzt", "2026-01-15"]), "gruen");
    // Nach 14 Tagen fällig, Folgerung gefährdet
    assert_eq!(b.farbe(&fakt, &["--jetzt", "2026-01-16T00:00:01Z"]), "gelb");
    assert_eq!(b.farbe(&folg, &["--jetzt", "2026-01-16T00:00:01Z"]), "gelb");
    // audit am 17.: Archiv liefert noch v1 ⇒ grün, Verfall ab letzter erfolgreicher Prüfung neu
    let r = b.j(&["--archiv", &ar, "--jetzt", "2026-01-17", "audit"]);
    assert_eq!(r["geprueft"], 1);
    assert_eq!(b.farbe(&folg, &["--jetzt", "2026-01-17"]), "gruen");
    assert_eq!(
        b.farbe(&fakt, &["--jetzt", "2026-01-30"]),
        "gruen",
        "ttl zählt ab letzter erfolgreicher Prüfung"
    );
    // audit nach Ablauf mit geändertem Wert ⇒ widerlegt, Folgerung gefährdet
    let r = b.j(&["--archiv", &ar, "--jetzt", "2026-02-01", "audit"]);
    assert!(
        r["belege"][0]["ergebnis"]
            .as_str()
            .unwrap()
            .contains("FEHL"),
        "{r}"
    );
    assert_eq!(b.farbe(&fakt, &["--jetzt", "2026-02-01"]), "rot");
    assert_eq!(b.farbe(&folg, &["--jetzt", "2026-02-01"]), "gelb");
    // why der Folgerung führt bis zur fehlgeschlagenen Prüfung mit Wert
    let (_, w, _) = b.roh(&["--jetzt", "2026-02-01", "why", &folg]);
    assert!(
        w.contains("FEHLGESCHLAGEN") && w.contains("\"v2\"") && w.contains("beruht auf"),
        "{w}"
    );
}

#[test]
fn bis_verfaellt_durch_zeitablauf() {
    let b = Buch::neu(true);
    let ar = b.archiv(&[(U, "2026-01-01", r#"{"tag_name":"v1"}"#)]);
    let a = format!(
        "#{}",
        b.j(&["--archiv", &ar, "--jetzt", "2026-01-01", "claim", "aktiv"])["nr"]
    );
    b.j(&[
        "--archiv",
        &ar,
        "--jetzt",
        "2026-01-01",
        "cite",
        &a,
        U,
        "--json-pfad",
        ".tag_name",
        "--verfall",
        "bis:2026-01-31",
    ]);
    assert_eq!(b.farbe(&a, &["--jetzt", "2026-01-30"]), "gruen");
    assert_eq!(b.farbe(&a, &["--jetzt", "2026-01-31"]), "gelb");
    b.j(&["--archiv", &ar, "--jetzt", "2026-02-01", "audit"]);
    assert_eq!(
        b.farbe(&a, &["--jetzt", "2026-02-01"]),
        "gelb",
        "bis ist absolut, eine Prüfung hebt es nicht auf"
    );
}

#[test]
fn dateien_verfall_und_allowlist() {
    let b = Buch::neu(false);
    std::fs::write(b.pfad().join("a.txt"), "eins").unwrap();
    let a = format!("#{}", b.j(&["claim", "a.txt hat Inhalt"])["nr"]);
    b.j(&["run", &a, "--dateien", "a.txt", "--", "test", "-s", "a.txt"]);
    assert_eq!(b.farbe(&a, &[]), "gruen");
    std::fs::write(b.pfad().join("a.txt"), "zwei").unwrap();
    assert_eq!(b.farbe(&a, &[]), "gelb");
    let (_, w, _) = b.roh(&["why", &a]);
    assert!(w.contains("geändert: a.txt"), "{w}");
    // Ohne Terminal, ohne --ja, ohne Allowlist: nicht ausgeführt
    let n = b.log_zeilen();
    let r = b.j(&["audit"]);
    assert_eq!(r["geprueft"], 0, "{r}");
    assert_eq!(b.log_zeilen(), n);
    // Trocken: nichts ausgeführt, nichts gebucht
    let r = b.j(&["audit", "--trocken", "--ja"]);
    assert_eq!(r["geprueft"], 0);
    assert_eq!(b.log_zeilen(), n);
    // Allowlist erlaubt den Befehl
    std::fs::write(b.pfad().join(".quipu/erlaubt"), "# Kommentar\ntest -s *\n").unwrap();
    let r = b.j(&["audit"]);
    assert_eq!(r["geprueft"], 1, "{r}");
    assert_eq!(b.farbe(&a, &[]), "gruen", "neue Datei-Hashes gespeichert");
    // --ja bestätigt CLI-Belege
    std::fs::write(b.pfad().join(".quipu/erlaubt"), "").unwrap();
    std::fs::write(b.pfad().join("a.txt"), "drei").unwrap();
    assert_eq!(b.j(&["audit", "--ja"])["geprueft"], 1);
    assert_eq!(b.farbe(&a, &[]), "gruen");
}

#[test]
fn dateien_mit_komma_und_ohne_treffer() {
    let b = Buch::neu(false);
    std::fs::write(b.pfad().join("a.txt"), "eins").unwrap();
    std::fs::write(b.pfad().join("b.txt"), "eins").unwrap();
    let a = format!("#{}", b.j(&["claim", "a und b haben Inhalt"])["nr"]);
    b.j(&["run", &a, "--dateien", "a.txt,b.txt", "--", "true"]);
    std::fs::write(b.pfad().join("b.txt"), "zwei").unwrap();
    assert_eq!(b.farbe(&a, &[]), "gelb", "zweites Muster nach dem Komma zählt");
    // Ein Muster ohne Treffer würde nie verfallen: wird beim Buchen abgewiesen
    let c = format!("#{}", b.j(&["claim", "c"])["nr"]);
    let (code, _, err) = b.roh(&["run", &c, "--dateien", "fehlt.txt", "--", "true"]);
    assert_ne!(code, 0);
    assert!(err.contains("passt auf keine Datei"), "{err}");
}

#[test]
fn hook_belege_nur_mit_allowlist() {
    let b = Buch::neu(false);
    std::fs::write(b.pfad().join("a.txt"), "eins").unwrap();
    let a = format!("#{}", b.j(&["claim", "aus Hook belegt"])["nr"]);
    let ctx = Ctx::oeffnen(b.pfad(), "hook".into(), Kanal::Hook, None, None).unwrap();
    let args = RunArgs {
        aussage: a.clone(),
        exit: Exit::Code(0),
        dateien: vec!["a.txt".into()],
        verfall: None,
        pruefmittel: Herkunft::Unbekannt,
        cwd: ".".into(),
        argv: vec!["true".into()],
        ausgabe: None,
    };
    ops::run(&ctx, args).unwrap();
    std::fs::write(b.pfad().join("a.txt"), "zwei").unwrap();
    let r = b.j(&["audit", "--ja"]);
    assert_eq!(r["geprueft"], 0, "--ja gilt nicht für Hook-Belege: {r}");
    assert!(
        r["belege"][0]["ergebnis"]
            .as_str()
            .unwrap()
            .contains("mcp/hook")
    );
    std::fs::write(b.pfad().join(".quipu/erlaubt"), "true\n").unwrap();
    assert_eq!(b.j(&["audit"])["geprueft"], 1);
}

#[test]
fn zeit_nur_im_rueckspielbuch_und_nie_rueckwaerts() {
    let b = Buch::neu(false);
    assert_eq!(b.roh(&["--jetzt", "2026-01-01", "status"]).0, 1);
    let r = Buch::neu(true);
    r.j(&["--jetzt", "2026-01-10", "claim", "x"]);
    assert_eq!(r.roh(&["--jetzt", "2026-01-05", "claim", "y"]).0, 1);
}
