//! Akzeptanz v0.2a (`quipu serve`): nur 127.0.0.1, Host-Header, keine Schreibpfade, nur lesend, Escaping, SSE, Pfade.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BOESE: &str = "<script>alert(1)</script><img src=x onerror=alert(2)> \"zitat\" & </p>";

struct Server {
    kind: Child,
    port: u16,
    dir: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.kind.kill();
        let _ = self.kind.wait();
    }
}

fn quipu(dir: &Path, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_quipu"))
        .args(args)
        .current_dir(dir)
        .env("QUIPU_AUTOR", "test")
        .env_remove("QUIPU_JETZT")
        .env_remove("QUIPU_ARCHIV")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into()
}

/// Buch mit Datei-Beleg, Ableitung, Storno und einer Aussage mit HTML im Text; Server auf freiem Port.
fn starten() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    quipu(d, &["init"]);
    std::fs::write(d.join("a.txt"), "eins").unwrap();
    quipu(d, &["claim", "a.txt hat Inhalt"]);
    quipu(
        d,
        &[
            "run",
            "#1",
            "--dateien",
            "a.txt",
            "--",
            "test",
            "-s",
            "a.txt",
        ],
    );
    quipu(d, &["claim", BOESE, "--auf", "#1"]);
    quipu(d, &["derive", "#3", "--regel", "folgt"]);
    quipu(d, &["claim", "wird storniert"]);
    quipu(d, &["retract", "#5", "--grund", "falsch"]);
    let mut kind = Command::new(env!("CARGO_BIN_EXE_quipu"))
        .args(["serve", "--port", "0"])
        .current_dir(d)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut zeile = String::new();
    BufReader::new(kind.stdout.take().unwrap())
        .read_line(&mut zeile)
        .unwrap();
    let port = zeile
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("Port nicht gefunden: {zeile}"));
    Server { kind, port, dir }
}

/// Rohe HTTP/1.1-Anfrage mit frei wählbarem Host-Header. Rückgabe: (Status, Kopf, Rumpf).
fn anfrage(port: u16, methode: &str, pfad: &str, host: Option<&str>) -> (u16, String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let host = host.map(|h| format!("Host: {h}\r\n")).unwrap_or_default();
    write!(
        s,
        "{methode} {pfad} HTTP/1.1\r\n{host}Connection: close\r\nContent-Length: 0\r\n\r\n"
    )
    .unwrap();
    let mut roh = vec![];
    s.read_to_end(&mut roh).unwrap();
    let roh = String::from_utf8_lossy(&roh).to_string();
    let (kopf, rumpf) = roh.split_once("\r\n\r\n").unwrap_or((&roh, ""));
    let status = kopf
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    (status, kopf.to_lowercase(), rumpf.to_string())
}

fn get(s: &Server, pfad: &str) -> (u16, String, String) {
    anfrage(s.port, "GET", pfad, Some(&format!("127.0.0.1:{}", s.port)))
}

fn json(s: &Server, pfad: &str) -> Value {
    let (c, k, r) = get(s, pfad);
    assert_eq!(c, 200, "{pfad}: {r}");
    assert!(k.contains("content-type: application/json"), "{k}");
    serde_json::from_str(&r).unwrap_or_else(|e| panic!("{pfad}: {e}: {r}"))
}

#[test]
fn host_header_gegen_dns_rebinding() {
    let s = starten();
    let p = s.port;
    for h in [
        format!("127.0.0.1:{p}"),
        format!("localhost:{p}"),
        format!("LOCALHOST:{p}"),
    ] {
        assert_eq!(anfrage(p, "GET", "/api/graph", Some(&h)).0, 200, "{h}");
    }
    for h in [
        format!("evil.example:{p}"),
        format!("127.0.0.1.evil.example:{p}"),
        "127.0.0.1".to_string(),
        format!("127.0.0.1:{}", p.wrapping_add(1)),
    ] {
        let (c, k, _) = anfrage(p, "GET", "/api/graph", Some(&h));
        assert_eq!(c, 403, "{h}");
        assert!(
            k.contains("content-security-policy"),
            "Sicherheits-Header auch auf 403"
        );
    }
    for h in [Some(format!("localhost:{p}@evil.example")), None] {
        let c = anfrage(p, "GET", "/", h.as_deref()).0;
        assert!(c == 400 || c == 403, "{h:?}: {c}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn lauscht_nur_auf_loopback() {
    let s = starten();
    let tcp = std::fs::read_to_string("/proc/net/tcp").unwrap()
        + &std::fs::read_to_string("/proc/net/tcp6").unwrap_or_default();
    let port = format!(":{:04X}", s.port);
    let lauschend: Vec<&str> = tcp
        .lines()
        .filter(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            f.len() > 3 && f[1].ends_with(&port) && f[3] == "0A"
        })
        .collect();
    assert_eq!(lauschend.len(), 1, "{lauschend:?}");
    assert!(
        lauschend[0]
            .split_whitespace()
            .nth(1)
            .unwrap()
            .starts_with("0100007F:"),
        "{lauschend:?}"
    );
}

#[test]
fn keine_schreibpfade_und_nur_lesend() {
    let s = starten();
    let schnappschuss = || {
        let mut v = vec![];
        for e in walk(s.dir.path()) {
            v.push((e.clone(), std::fs::read(&e).unwrap()));
        }
        v.sort();
        v
    };
    let vorher = schnappschuss();
    for m in ["POST", "PUT", "DELETE", "PATCH"] {
        for pfad in [
            "/api/graph",
            "/api/knoten?id=%231",
            "/api/log",
            "/api/zeitleiste",
            "/",
            "/api/audit",
            "/api/run",
        ] {
            let (c, _, _) = anfrage(s.port, m, pfad, Some(&format!("127.0.0.1:{}", s.port)));
            assert_eq!(c, 405, "{m} {pfad}");
        }
    }
    for pfad in ["/api/audit", "/api/run", "/api/claim"] {
        assert_eq!(get(&s, pfad).0, 404, "{pfad}");
    }
    for g in ["autor", "quelle", "art"] {
        json(&s, &format!("/api/graph?gruppe={g}"));
    }
    json(&s, "/api/fokus?id=%231&tiefe=3");
    json(&s, "/api/knoten?id=%233");
    json(&s, "/api/log?ab=0");
    json(&s, "/api/zeitleiste");
    get(&s, "/");
    // Datei-Beleg ist nach Änderung gelb: der Server liest Dateien, prüft aber nicht neu
    std::fs::write(s.dir.path().join("a.txt"), "zwei").unwrap();
    let g = json(&s, "/api/graph");
    assert_eq!(g["knoten"]["farbe"][0], 1, "fällig nach Dateiänderung");
    std::fs::write(s.dir.path().join("a.txt"), "eins").unwrap();
    assert_eq!(schnappschuss(), vorher, "Buch und Projekt unverändert");
}

fn walk(d: &Path) -> Vec<std::path::PathBuf> {
    let mut v = vec![];
    for e in std::fs::read_dir(d).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            v.extend(walk(&p));
        } else {
            v.push(p);
        }
    }
    v
}

#[test]
fn api_inhalt_und_escaping() {
    let s = starten();
    let g = json(&s, "/api/graph");
    let k = &g["knoten"];
    // 3 Aussagen + Befehlsbeleg + Ableitung + stornierte Aussage
    assert_eq!(k["nr"].as_array().unwrap().len(), 5);
    let i = k["text"]
        .as_array()
        .unwrap()
        .iter()
        .position(|t| t == BOESE)
        .expect("Text unverändert als JSON-String");
    assert_eq!(k["ebene"][i], 2, "Folgerung über dem Fakt");
    assert_eq!(g["kanten"].as_array().unwrap().len() / 2, 3);
    assert_eq!(g["pos"].as_array().unwrap().len(), 15);
    let (_, kopf, _) = get(&s, "/api/graph");
    assert!(kopf.contains("x-content-type-options: nosniff"));
    let d = json(
        &s,
        &format!("/api/knoten?id={}", k["hash"][i].as_str().unwrap()),
    );
    assert_eq!(d["text"], BOESE);
    assert_eq!(d["grundlagen"].as_array().unwrap().len(), 1);
    assert_eq!(d["farbe"], "gruen");
    let st = json(&s, "/api/knoten?id=%235");
    assert_eq!(st["farbe"], "rot");
    assert_eq!(get(&s, "/api/knoten?id=%2399").0, 404);
    assert_eq!(get(&s, "/api/graph?gruppe=%3Cx%3E").0, 400);
    let f = json(&s, "/api/fokus?id=%231&tiefe=2");
    assert_eq!(
        f["knoten"].as_array().unwrap().len(),
        4,
        "Fakt, Beleg, Folgerung, Ableitung"
    );
    let zl = json(&s, "/api/zeitleiste");
    assert_eq!(zl["zeilen"], g["stand"]["zeilen"]);
    let l = json(&s, "/api/log?ab=2");
    assert_eq!(l["ab"], 2);
}

#[test]
fn quellen_ohne_inner_html() {
    let mut gefunden = vec![];
    for p in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("web/src")) {
        let t = std::fs::read_to_string(&p).unwrap();
        for verboten in [
            "innerHTML",
            "dangerouslySetInnerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "eval(",
        ] {
            if t.contains(verboten) {
                gefunden.push(format!("{}: {verboten}", p.display()));
            }
        }
    }
    assert!(gefunden.is_empty(), "{gefunden:?}");
}

#[test]
fn statische_dateien_und_pfade() {
    let s = starten();
    let (c, k, r) = get(&s, "/");
    assert_eq!(c, 200);
    assert!(k.contains("content-type: text/html"));
    assert!(
        k.contains("content-security-policy: default-src 'none'; script-src 'self'"),
        "{k}"
    );
    assert!(k.contains("x-frame-options: deny"));
    for teil in r.split("<script").skip(1) {
        assert!(
            teil.split('>').next().unwrap().contains("src="),
            "keine Inline-Skripte: {r}"
        );
    }
    for pfad in [
        "/../Cargo.toml",
        "/%2e%2e/Cargo.toml",
        "/assets/../../Cargo.toml",
        "/..%2fCargo.toml",
        "/%2e%2e%2f%2e%2e%2fCargo.toml",
        "//etc/passwd",
        "/.quipu/log.jsonl",
    ] {
        let (c, _, r) = get(&s, pfad);
        assert!(c == 404 || c == 400, "{pfad}: {c}");
        assert!(
            !r.contains("[package]") && !r.contains("root:") && !r.contains("\"prev\""),
            "{pfad}"
        );
    }
}

#[test]
fn sse_meldet_neue_buchung() {
    let s = starten();
    let mut t = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    t.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        t,
        "GET /api/ereignisse HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: text/event-stream\r\n\r\n",
        s.port
    )
    .unwrap();
    let mut r = BufReader::new(t);
    let warte_auf_stand = |r: &mut BufReader<TcpStream>| {
        let ende = Instant::now() + Duration::from_secs(4);
        let mut z = String::new();
        while Instant::now() < ende {
            z.clear();
            if r.read_line(&mut z).unwrap_or(0) == 0 {
                break;
            }
            if z.trim() == "event: stand" {
                return true;
            }
        }
        false
    };
    assert!(warte_auf_stand(&mut r), "erstes stand-Ereignis");
    let t0 = Instant::now();
    quipu(s.dir.path(), &["claim", "neu"]);
    assert!(warte_auf_stand(&mut r), "stand nach claim");
    assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
}
