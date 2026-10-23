//! Akzeptanzkriterien M1 (docs/VORGABEN-v0.1.md §4), gegen das gebaute Binary.

use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

struct Buch(tempfile::TempDir);

impl Buch {
    fn neu() -> Buch {
        let b = Buch(tempfile::tempdir().unwrap());
        assert_eq!(b.roh(&["init"]).0, 0);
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
    fn claim(&self, text: &str, auf: &[&str]) -> String {
        let auf = auf.join(",");
        let mut a = vec!["claim", text];
        if !auf.is_empty() {
            a.extend(["--auf", &auf]);
        }
        format!("#{}", self.j(&a)["nr"])
    }
    fn farbe(&self, r: &str) -> String {
        self.j(&["status", r])[0]["farbe"]
            .as_str()
            .unwrap()
            .to_string()
    }
    fn log_zeilen(&self) -> usize {
        std::fs::read_to_string(self.pfad().join(".quipu/log.jsonl"))
            .unwrap()
            .lines()
            .count()
    }
}

#[test]
fn init_zweimal_ueberschreibt_nichts() {
    let b = Buch::neu();
    b.claim("x", &[]);
    let vorher = std::fs::read(b.pfad().join(".quipu/log.jsonl")).unwrap();
    assert_eq!(b.j(&["init"])["neu"], false);
    assert_eq!(
        std::fs::read(b.pfad().join(".quipu/log.jsonl")).unwrap(),
        vorher
    );
}

#[test]
fn claim_inhaltsadressiert_und_grundlagen_geprueft() {
    let b = Buch::neu();
    let a = b.j(&["claim", "gleich"]);
    let c = b.j(&["claim", "gleich"]);
    assert_eq!(a["hash"], c["hash"]);
    assert_eq!((a["nr"].as_u64(), c["nr"].as_u64()), (Some(1), Some(2)));
    assert_eq!(b.log_zeilen(), 2);
    let (code, _, err) = b.roh(&["claim", "y", "--auf", "#9"]);
    assert_eq!(code, 1, "{err}");
    // Reihenfolge der Grundlagen ändert den Hash nicht
    let x = b.claim("x", &[]);
    let y = b.claim("y", &[]);
    let h1 = b.j(&["claim", "z", "--auf", &format!("{x},{y}")])["hash"].clone();
    let h2 = b.j(&["claim", "z", "--auf", &format!("{y},{x}")])["hash"].clone();
    assert_eq!(h1, h2);
}

#[test]
fn run_erwarteter_exit_und_negative_aussagen() {
    let b = Buch::neu();
    let a = b.claim("true klappt", &[]);
    assert_eq!(b.farbe(&a), "grau");
    let r = b.j(&["run", &a, "--", "true"]);
    assert_eq!(r["ok"], true);
    assert_eq!(b.farbe(&a), "gruen");
    let f = b.claim("false klappt", &[]);
    assert_eq!(b.j(&["run", &f, "--", "false"])["ok"], false);
    assert_eq!(b.farbe(&f), "rot");
    let n = b.claim("sh scheitert mit 3", &[]);
    assert_eq!(
        b.j(&["run", &n, "--exit", "3", "--", "sh", "-c", "exit 3"])["ok"],
        true
    );
    let u = b.claim("ls auf fehlende Datei scheitert", &[]);
    assert_eq!(
        b.j(&["run", &u, "--exit", "ungleich0", "--", "ls", "fehlt.txt"])["ok"],
        true
    );
    assert_eq!(b.farbe(&u), "gruen");
    // Pruefung speichert Exit-Code und Datei-Hashes
    std::fs::write(b.pfad().join("d.txt"), "inhalt").unwrap();
    let d = b.claim("mit Datei", &[]);
    let beleg = b.j(&["run", &d, "--dateien", "*.txt", "--", "true"]);
    let show = b.j(&["show", beleg["hash"].as_str().unwrap()]);
    let p = &show["ereignisse"][1]["ereignis"];
    assert_eq!(p["wert"], "0");
    assert!(p["dateien"]["d.txt"].is_string(), "{show}");
    assert_eq!(show["objekt"]["verfall"], "dateien");
}

/// Minimaler HTTP-Server für genau so viele Anfragen, wie Antworten gegeben werden.
fn server(antworten: Vec<&'static str>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for body in antworten {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[test]
fn cite_zitat_und_json_extraktor() {
    let b = Buch::neu();
    let url = server(vec![
        "<p>Version   1.2 ist   aktuell</p>",
        "nichts",
        r#"{"stargazers_count": 12345, "tag_name": "v2"}"#,
    ]);
    let a = b.claim("Version 1.2 aktuell", &[]);
    let r = b.j(&["cite", &a, &url, "--zitat", "Version 1.2 ist aktuell"]);
    assert_eq!(r["ok"], true);
    assert_eq!(b.farbe(&a), "gruen");
    let vorher = b.log_zeilen();
    let (code, _, err) = b.roh(&["cite", &a, &url, "--zitat", "fehlt"]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(
        b.log_zeilen(),
        vorher,
        "abgewiesenes Zitat darf nichts buchen"
    );
    let s = b.claim("5k bis 20k Sterne", &[]);
    let r = b.j(&[
        "cite",
        &s,
        &url,
        "--json-pfad",
        ".stargazers_count",
        "--stufen",
        "1000,5000,20000",
    ]);
    let show = b.j(&["show", r["hash"].as_str().unwrap()]);
    assert_eq!(show["objekt"]["erwartet"], "5000..20000");
    let (code, _, _) = b.roh(&["cite", &s, "file:///etc/passwd", "--zitat", "root"]);
    assert_eq!(code, 1);
}

#[test]
fn derive_braucht_grundlagen() {
    let b = Buch::neu();
    let a = b.claim("Basis", &[]);
    assert_eq!(b.roh(&["derive", &a, "--regel", "r"]).0, 1);
    let c = b.claim("Folgerung", &[&a]);
    b.j(&["derive", &c, "--regel", "folgt aus Basis"]);
    assert_eq!(
        b.farbe(&c),
        "gelb",
        "unbelegte Grundlage ⇒ Folgerung gefährdet"
    );
    b.j(&["run", &a, "--", "true"]);
    assert_eq!(b.farbe(&c), "gruen");
}

#[test]
fn storno_kaskade_aendert_nur_abhaengige() {
    let b = Buch::neu();
    let a = b.claim("A", &[]);
    b.j(&["run", &a, "--", "true"]);
    let bb = b.claim("B", &[&a]);
    b.j(&["derive", &bb, "--regel", "aus A"]);
    let c = b.claim("C", &[&bb]);
    b.j(&["derive", &c, "--regel", "aus B"]);
    let d = b.claim("D unabhängig", &[]);
    b.j(&["run", &d, "--", "true"]);
    for x in [&a, &bb, &c, &d] {
        assert_eq!(b.farbe(x), "gruen");
    }
    let r = b.j(&["retract", &a, "--grund", "Test"]);
    let geaendert: Vec<String> = r["geaendert"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| format!("#{}", g["nr"]))
        .collect();
    assert_eq!(geaendert, vec![a.clone(), bb.clone(), c.clone()]);
    assert_eq!(b.farbe(&a), "rot");
    assert_eq!(b.farbe(&bb), "gelb");
    assert_eq!(b.farbe(&c), "gelb");
    assert_eq!(b.farbe(&d), "gruen");
}

#[test]
fn storno_eines_falschen_belegs() {
    let b = Buch::neu();
    let a = b.claim("A", &[]);
    b.j(&["run", &a, "--", "true"]);
    let falsch = b.j(&["run", &a, "--", "false"]);
    assert_eq!(
        b.farbe(&a),
        "rot",
        "Und-Regel: ein fehlgeschlagener Beleg macht rot"
    );
    b.j(&[
        "retract",
        falsch["hash"].as_str().unwrap(),
        "--grund",
        "falscher Befehl",
    ]);
    assert_eq!(b.farbe(&a), "gruen");
}

#[test]
fn fsck_erkennt_gekipptes_byte() {
    for ziel in ["objekt", "log"] {
        let b = Buch::neu();
        let a = b.claim("A", &[]);
        b.j(&["run", &a, "--", "true"]);
        assert_eq!(b.roh(&["fsck"]).0, 0);
        let p = if ziel == "log" {
            b.pfad().join(".quipu/log.jsonl")
        } else {
            let d = std::fs::read_dir(b.pfad().join(".quipu/objects"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap();
            d.path()
        };
        let mut bytes = std::fs::read(&p).unwrap();
        bytes[5] ^= 0x01;
        std::fs::write(&p, bytes).unwrap();
        let (code, out, _) = b.roh(&["fsck"]);
        assert_eq!(code, 1, "{ziel}: {out}");
        assert!(
            out.contains(if ziel == "log" {
                "log.jsonl Zeile"
            } else {
                "Objekt"
            }),
            "{ziel}: {out}"
        );
    }
}
