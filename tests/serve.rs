//! Acceptance v0.2a (`underpin serve`): only 127.0.0.1, Host header, no write paths, read-only, escaping, SSE, paths.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const EVIL: &str = "<script>alert(1)</script><img src=x onerror=alert(2)> \"quote\" & </p>";

struct Server {
    child: Child,
    port: u16,
    dir: tempfile::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn underpin(dir: &Path, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_underpin"))
        .args(args)
        .current_dir(dir)
        .env("UNDERPIN_AUTHOR", "test")
        .env_remove("UNDERPIN_NOW")
        .env_remove("UNDERPIN_ARCHIVE")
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

/// Ledger with file evidence, a derivation, a retraction and a claim with HTML in its text; server on a free port.
fn start() -> Server {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    underpin(d, &["init"]);
    std::fs::write(d.join("a.txt"), "one").unwrap();
    underpin(d, &["claim", "a.txt has content"]);
    underpin(
        d,
        &["run", "#1", "--files", "a.txt", "--", "test", "-s", "a.txt"],
    );
    underpin(d, &["claim", EVIL, "--on", "#1"]);
    underpin(d, &["derive", "#3", "--rule", "follows"]);
    underpin(d, &["claim", "will be retracted"]);
    underpin(d, &["retract", "#5", "--reason", "wrong"]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpin"))
        .args(["serve", "--port", "0"])
        .current_dir(d)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let port = line
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("port not found: {line}"));
    Server { child, port, dir }
}

/// Raw HTTP/1.1 request with a freely chosen Host header. Returns (status, head, body).
fn request(port: u16, method: &str, path: &str, host: Option<&str>) -> (u16, String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let host = host.map(|h| format!("Host: {h}\r\n")).unwrap_or_default();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\n{host}Connection: close\r\nContent-Length: 0\r\n\r\n"
    )
    .unwrap();
    let mut raw = vec![];
    s.read_to_end(&mut raw).unwrap();
    let raw = String::from_utf8_lossy(&raw).to_string();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    (status, head.to_lowercase(), body.to_string())
}

fn get(s: &Server, path: &str) -> (u16, String, String) {
    request(s.port, "GET", path, Some(&format!("127.0.0.1:{}", s.port)))
}

fn json(s: &Server, path: &str) -> Value {
    let (c, k, r) = get(s, path);
    assert_eq!(c, 200, "{path}: {r}");
    assert!(k.contains("content-type: application/json"), "{k}");
    serde_json::from_str(&r).unwrap_or_else(|e| panic!("{path}: {e}: {r}"))
}

#[test]
fn host_header_against_dns_rebinding() {
    let s = start();
    let p = s.port;
    for h in [
        format!("127.0.0.1:{p}"),
        format!("localhost:{p}"),
        format!("LOCALHOST:{p}"),
    ] {
        assert_eq!(request(p, "GET", "/api/graph", Some(&h)).0, 200, "{h}");
    }
    for h in [
        format!("evil.example:{p}"),
        format!("127.0.0.1.evil.example:{p}"),
        "127.0.0.1".to_string(),
        format!("127.0.0.1:{}", p.wrapping_add(1)),
    ] {
        let (c, k, _) = request(p, "GET", "/api/graph", Some(&h));
        assert_eq!(c, 403, "{h}");
        assert!(
            k.contains("content-security-policy"),
            "security headers on 403 too"
        );
    }
    for h in [Some(format!("localhost:{p}@evil.example")), None] {
        let c = request(p, "GET", "/", h.as_deref()).0;
        assert!(c == 400 || c == 403, "{h:?}: {c}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn listens_on_loopback_only() {
    let s = start();
    let tcp = std::fs::read_to_string("/proc/net/tcp").unwrap()
        + &std::fs::read_to_string("/proc/net/tcp6").unwrap_or_default();
    let port = format!(":{:04X}", s.port);
    let listening: Vec<&str> = tcp
        .lines()
        .filter(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            f.len() > 3 && f[1].ends_with(&port) && f[3] == "0A"
        })
        .collect();
    assert_eq!(listening.len(), 1, "{listening:?}");
    assert!(
        listening[0]
            .split_whitespace()
            .nth(1)
            .unwrap()
            .starts_with("0100007F:"),
        "{listening:?}"
    );
}

#[test]
fn no_write_paths_and_read_only() {
    let s = start();
    let snapshot = || {
        let mut v = vec![];
        for e in walk(s.dir.path()) {
            v.push((e.clone(), std::fs::read(&e).unwrap()));
        }
        v.sort();
        v
    };
    let before = snapshot();
    for m in ["POST", "PUT", "DELETE", "PATCH"] {
        for path in [
            "/api/graph",
            "/api/node?id=%231",
            "/api/log",
            "/api/timeline",
            "/",
            "/api/audit",
            "/api/run",
        ] {
            let (c, _, _) = request(s.port, m, path, Some(&format!("127.0.0.1:{}", s.port)));
            assert_eq!(c, 405, "{m} {path}");
        }
    }
    for path in ["/api/audit", "/api/run", "/api/claim"] {
        assert_eq!(get(&s, path).0, 404, "{path}");
    }
    for g in ["author", "source", "topic"] {
        json(&s, &format!("/api/graph?group={g}"));
    }
    json(&s, "/api/focus?id=%231&depth=3");
    json(&s, "/api/node?id=%233");
    json(&s, "/api/log?from=0");
    json(&s, "/api/timeline");
    get(&s, "/");
    // File evidence is amber after a change: the server reads files but does not re-check
    std::fs::write(s.dir.path().join("a.txt"), "two").unwrap();
    let g = json(&s, "/api/graph");
    assert_eq!(g["nodes"]["color"][0], 1, "stale after a file change");
    std::fs::write(s.dir.path().join("a.txt"), "one").unwrap();
    assert_eq!(snapshot(), before, "ledger and project unchanged");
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
fn api_content_and_escaping() {
    let s = start();
    let g = json(&s, "/api/graph");
    let k = &g["nodes"];
    // 3 claims + command evidence + derivation + retracted claim
    assert_eq!(k["nr"].as_array().unwrap().len(), 5);
    let i = k["text"]
        .as_array()
        .unwrap()
        .iter()
        .position(|t| t == EVIL)
        .expect("text unchanged as a JSON string");
    assert_eq!(k["level"][i], 2, "conclusion above the fact");
    assert_eq!(g["edges"].as_array().unwrap().len() / 2, 3);
    assert_eq!(g["pos"].as_array().unwrap().len(), 15);
    let (_, head, _) = get(&s, "/api/graph");
    assert!(head.contains("x-content-type-options: nosniff"));
    let d = json(
        &s,
        &format!("/api/node?id={}", k["hash"][i].as_str().unwrap()),
    );
    assert_eq!(d["text"], EVIL);
    assert_eq!(d["premises"].as_array().unwrap().len(), 1);
    assert_eq!(d["color"], "green");
    // Structured explanation for the sidebar
    assert_eq!(d["evidence_info"][0]["status"], "derived");
    assert_eq!(d["root_causes"], json!([]), "green: no causes");
    assert_eq!(d["dependents"], 0);
    let fact = json(&s, "/api/node?id=%231");
    assert_eq!(fact["evidence_info"][0]["status"], "ok");
    assert_eq!(fact["evidence_info"][0]["kind"], "command");
    assert_eq!(fact["dependents"], 1);
    let st = json(&s, "/api/node?id=%235");
    assert_eq!(st["color"], "red");
    assert_eq!(st["root_causes"][0]["retraction"]["reason"], "wrong");
    assert_eq!(get(&s, "/api/node?id=%2399").0, 404);
    assert_eq!(get(&s, "/api/graph?group=%3Cx%3E").0, 400);
    let f = json(&s, "/api/focus?id=%231&depth=2");
    assert_eq!(
        f["nodes"].as_array().unwrap().len(),
        4,
        "fact, evidence, conclusion, derivation"
    );
    let tl = json(&s, "/api/timeline");
    assert_eq!(tl["lines"], g["snapshot"]["lines"]);
    assert_eq!(g["snapshot"]["observations"], 0, "a count only");
    let l = json(&s, "/api/log?from=2");
    assert_eq!(l["from"], 2);
}

#[test]
fn sources_without_inner_html() {
    let mut found = vec![];
    for p in walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("web/src")) {
        let t = std::fs::read_to_string(&p).unwrap();
        for forbidden in [
            "innerHTML",
            "dangerouslySetInnerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "eval(",
        ] {
            if t.contains(forbidden) {
                found.push(format!("{}: {forbidden}", p.display()));
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn static_files_and_paths() {
    let s = start();
    let (c, k, r) = get(&s, "/");
    assert_eq!(c, 200);
    assert!(k.contains("content-type: text/html"));
    assert!(
        k.contains("content-security-policy: default-src 'none'; script-src 'self'"),
        "{k}"
    );
    assert!(k.contains("x-frame-options: deny"));
    for part in r.split("<script").skip(1) {
        assert!(
            part.split('>').next().unwrap().contains("src="),
            "no inline scripts: {r}"
        );
    }
    for path in [
        "/../Cargo.toml",
        "/%2e%2e/Cargo.toml",
        "/assets/../../Cargo.toml",
        "/..%2fCargo.toml",
        "/%2e%2e%2f%2e%2e%2fCargo.toml",
        "//etc/passwd",
        "/.underpin/log.jsonl",
    ] {
        let (c, _, r) = get(&s, path);
        assert!(c == 404 || c == 400, "{path}: {c}");
        assert!(
            !r.contains("[package]") && !r.contains("root:") && !r.contains("\"prev\""),
            "{path}"
        );
    }
}

#[test]
fn sse_reports_new_record() {
    let s = start();
    let mut t = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    t.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        t,
        "GET /api/events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: text/event-stream\r\n\r\n",
        s.port
    )
    .unwrap();
    let mut r = BufReader::new(t);
    let wait_for_snapshot = |r: &mut BufReader<TcpStream>| {
        let end = Instant::now() + Duration::from_secs(4);
        let mut z = String::new();
        while Instant::now() < end {
            z.clear();
            if r.read_line(&mut z).unwrap_or(0) == 0 {
                break;
            }
            if z.trim() == "event: snapshot" {
                return true;
            }
        }
        false
    };
    assert!(wait_for_snapshot(&mut r), "first snapshot event");
    let t0 = Instant::now();
    underpin(s.dir.path(), &["claim", "new"]);
    assert!(wait_for_snapshot(&mut r), "snapshot after claim");
    assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
}
