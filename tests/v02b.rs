//! Akzeptanz v0.2b (docs/VORGABEN-v0.2b.md): SessionStart, Warnung, audit-Hooks, Ausgabe-Abgleich, init --claude.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Kindprozess, der auch bei einem fehlgeschlagenen assert beendet wird (sonst bleiben serve/watch liegen).
struct Kind(std::process::Child);

impl Drop for Kind {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const BIN: &str = env!("CARGO_BIN_EXE_quipu");

/// Läuft mit eigenem HOME und CLAUDE_CONFIG_DIR (nie die echten).
struct Umgebung {
    _t: tempfile::TempDir,
    home: PathBuf,
    konfig: PathBuf,
}

impl Umgebung {
    fn neu() -> Umgebung {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let konfig = t.path().join("claude-konfig");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(&konfig).unwrap();
        std::fs::write(home.join(".claude/settings.json"), "{\"global\": true}\n").unwrap();
        std::fs::write(konfig.join("settings.json"), "{\"konfig\": true}\n").unwrap();
        Umgebung {
            _t: t,
            home,
            konfig,
        }
    }

    fn cmd(&self, dir: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(dir)
            .env("HOME", &self.home)
            .env("CLAUDE_CONFIG_DIR", &self.konfig)
            .env("QUIPU_AUTOR", "test")
            .env_remove("QUIPU_JETZT")
            .env_remove("QUIPU_ARCHIV")
            .env_remove("CLAUDE_CODE_SESSION_ID");
        c
    }

    fn roh(&self, dir: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
        let mut c = self
            .cmd(dir, args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into(),
            String::from_utf8_lossy(&o.stderr).into(),
        )
    }

    fn ok(&self, dir: &Path, args: &[&str]) -> String {
        let (c, out, err) = self.roh(dir, args, "");
        assert_eq!(c, 0, "{args:?}: {out}{err}");
        out
    }

    fn j(&self, dir: &Path, args: &[&str]) -> Value {
        let mut a = vec!["--json"];
        a.extend_from_slice(args);
        serde_json::from_str(self.ok(dir, &a).trim()).unwrap()
    }

    fn buch(&self, name: &str) -> PathBuf {
        let d = self.home.join(name);
        std::fs::create_dir_all(&d).unwrap();
        self.ok(&d, &["init"]);
        d
    }

    fn globale_unveraendert(&self) {
        assert_eq!(
            std::fs::read_to_string(self.home.join(".claude/settings.json")).unwrap(),
            "{\"global\": true}\n"
        );
        assert_eq!(
            std::fs::read_to_string(self.konfig.join("settings.json")).unwrap(),
            "{\"konfig\": true}\n"
        );
        let n = |p: &Path| std::fs::read_dir(p).unwrap().count();
        assert_eq!((n(&self.home.join(".claude")), n(&self.konfig)), (1, 1));
    }
}

fn nr(v: &Value) -> String {
    format!("#{}", v["nr"])
}

fn log(d: &Path) -> Vec<u8> {
    std::fs::read(d.join(".quipu/log.jsonl")).unwrap()
}

fn farbe(u: &Umgebung, d: &Path, r: &str) -> String {
    u.j(d, &["status", r])[0]["farbe"].as_str().unwrap().into()
}

fn sitzungsstart(u: &Umgebung, d: &Path) -> String {
    let p = json!({ "session_id": "s-1234567890", "cwd": d, "hook_event_name": "SessionStart", "source": "startup" });
    let (c, out, err) = u.roh(d, &["hook"], &p.to_string());
    assert_eq!(c, 0, "{err}");
    if out.trim().is_empty() {
        return String::new();
    }
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .into()
}

/// Buch mit grün (#1), rot/widerlegt (#3), grau (#5), storniert (#6), fällig (#7), gefährdet (#9).
fn gemischtes_buch(u: &Umgebung) -> PathBuf {
    let d = u.buch("gemischt");
    std::fs::write(d.join("a.txt"), "eins").unwrap();
    let gruen = nr(&u.j(&d, &["claim", "immer wahr"]));
    u.ok(&d, &["run", &gruen, "--", "true"]);
    let rot = nr(&u.j(&d, &["claim", "falsch belegt"]));
    u.ok(&d, &["run", &rot, "--", "false"]);
    u.j(&d, &["claim", "grau ohne Beleg"]);
    let st = nr(&u.j(&d, &["claim", "zurückgezogen"]));
    u.ok(&d, &["retract", &st, "--grund", "egal"]);
    let f = nr(&u.j(&d, &["claim", "a.txt ist nicht leer"]));
    u.ok(
        &d,
        &["run", &f, "--dateien", "a.txt", "--", "test", "-s", "a.txt"],
    );
    let g = nr(&u.j(&d, &["claim", "folgt aus a.txt", "--auf", &f]));
    u.ok(&d, &["derive", &g, "--regel", "folgt"]);
    std::fs::write(d.join("a.txt"), "zwei").unwrap();
    assert_eq!(
        [&gruen, &rot, &st, &f, &g].map(|s| s.as_str()),
        ["#1", "#3", "#6", "#7", "#9"]
    );
    d
}

// ---------- 1 SessionStart ----------

#[test]
fn sitzungsstart_zeigt_rote_faellige_gefaehrdete() {
    let u = Umgebung::neu();
    let d = gemischtes_buch(&u);
    let t = sitzungsstart(&u, &d);
    let z: Vec<&str> = t.lines().collect();
    assert_eq!(z.len(), 5, "{t}");
    assert!(
        z[0].starts_with("quipu: 1 widerlegt, 1 fällig, 1 gefährdet"),
        "{t}"
    );
    assert!(z[1].starts_with("#3 rot [widerlegt]"), "{t}");
    assert!(z[2].starts_with("#7 gelb [fällig]"), "{t}");
    assert!(z[3].starts_with("#9 gelb [gefährdet]"), "{t}");
    assert!(
        z[4].contains("quipu why") && z[4].contains("quipu audit"),
        "{t}"
    );
    assert!(!t.contains("grau ohne") && !t.contains("zurückgezogen") && !t.contains("immer wahr"));
}

#[test]
fn sitzungsstart_begrenzt_und_leer_wenn_gruen() {
    let u = Umgebung::neu();
    let d = u.buch("viele");
    std::fs::write(d.join("a.txt"), "eins").unwrap();
    u.ok(&d, &["claim", "Basis"]);
    u.ok(
        &d,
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
    let lang = "x".repeat(300);
    for i in 0..100 {
        u.ok(
            &d,
            &["claim", &format!("Folgerung {i} {lang}"), "--auf", "#1"],
        );
    }
    assert_eq!(sitzungsstart(&u, &d), "", "alles grau/grün: leer");
    std::fs::write(d.join("a.txt"), "zwei").unwrap();
    let t = sitzungsstart(&u, &d);
    assert!(t.lines().count() <= 15, "{t}");
    assert!(t.chars().count() <= 2000, "{} Zeichen", t.chars().count());
    assert!(
        t.contains("1 fällig, 100 gefährdet") && t.contains("… und 89 weitere"),
        "{t}"
    );

    let g = u.buch("gruen");
    u.ok(&g, &["claim", "x"]);
    u.ok(&g, &["run", "#1", "--", "true"]);
    assert_eq!(sitzungsstart(&u, &g), "");
    let leer = u.home.join("ohne-buch");
    std::fs::create_dir_all(&leer).unwrap();
    assert_eq!(sitzungsstart(&u, &leer), "");
}

// ---------- 2 Warnung ----------

#[test]
fn warnung_bei_wackeligen_grundlagen_cli() {
    let u = Umgebung::neu();
    let d = gemischtes_buch(&u);
    let t = u.ok(&d, &["claim", "auf grün", "--auf", "#1"]);
    assert!(!t.contains("WARNUNG"), "{t}");
    let t = u.ok(&d, &["claim", "auf fällig", "--auf", "#7"]);
    assert!(
        t.starts_with("WARNUNG: baut auf nicht grünen Grundlagen auf"),
        "{t}"
    );
    assert!(
        t.contains("#7") && t.contains("Dateien seit") && t.contains("Vorschlag: erst neu prüfen"),
        "{t}"
    );
    assert!(t.contains("#12"), "trotzdem gebucht: {t}");
    let v = u.j(&d, &["claim", "auf rot", "--auf", "#3"]);
    assert!(v["warnung"]["grundlagen"][0]["nr"] == 3, "{v}");

    let vorher = log(&d);
    let (c, out, _) = u.roh(&d, &["claim", "streng", "--auf", "#3", "--streng"], "");
    assert_eq!(c, 2, "{out}");
    assert!(
        out.contains("WARNUNG") && out.contains("nichts gebucht"),
        "{out}"
    );
    assert_eq!(log(&d), vorher);

    // derive prüft die Grundlagen der Aussage (#11 auf grün, #12 auf fällig, #13 auf rot)
    let t = u.ok(&d, &["derive", "#12", "--regel", "r"]);
    assert!(t.starts_with("WARNUNG"), "{t}");
    let vorher = log(&d);
    let (c, _, _) = u.roh(&d, &["derive", "#13", "--regel", "r", "--streng"], "");
    assert_eq!(c, 2);
    assert_eq!(log(&d), vorher);
    let t = u.ok(&d, &["derive", "#11", "--regel", "r"]);
    assert!(!t.contains("WARNUNG"), "auf grün: {t}");
}

fn mcp(u: &Umgebung, d: &Path, aufrufe: &[(&str, Value)]) -> Vec<Value> {
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} });
    let eingabe: String = aufrufe
        .iter()
        .enumerate()
        .map(|(i, (n, a))| {
            json!({ "jsonrpc": "2.0", "id": i + 1, "method": "tools/call", "params": { "_meta": meta, "name": n, "arguments": a } })
                .to_string()
                + "\n"
        })
        .collect();
    let (c, out, err) = u.roh(d, &["mcp"], &eingabe);
    assert_eq!(c, 0, "{err}");
    out.lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["result"].clone())
        .collect()
}

#[test]
fn warnung_ueber_mcp() {
    let u = Umgebung::neu();
    let d = gemischtes_buch(&u);
    let r = mcp(
        &u,
        &d,
        &[("claim", json!({ "text": "über MCP", "auf": ["#7"] }))],
    );
    assert_eq!(r[0]["isError"], false);
    assert!(
        r[0]["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("WARNUNG"),
        "{}",
        r[0]
    );
    assert!(r[0]["structuredContent"]["warnung"].is_object());
    let vorher = log(&d);
    let r = mcp(
        &u,
        &d,
        &[
            (
                "claim",
                json!({ "text": "streng", "auf": ["#7"], "streng": true }),
            ),
            (
                "derive",
                json!({ "aussage": "#9", "regel": "r", "streng": true }),
            ),
        ],
    );
    assert_eq!(
        (r[0]["isError"].clone(), r[1]["isError"].clone()),
        (json!(true), json!(true)),
        "{r:?}"
    );
    assert_eq!(log(&d), vorher);
}

// ---------- 3 audit-Hooks ----------

#[test]
fn audit_nur_erlaubt_fuehrt_nichts_fremdes_aus() {
    let u = Umgebung::neu();
    let d = u.buch("erlaubt");
    std::fs::write(d.join("a.txt"), "eins").unwrap();
    u.ok(&d, &["claim", "x"]);
    u.ok(
        &d,
        &[
            "run",
            "#1",
            "--dateien",
            "a.txt",
            "--",
            "sh",
            "-c",
            "touch spur",
        ],
    );
    std::fs::remove_file(d.join("spur")).unwrap();
    std::fs::write(d.join("a.txt"), "zwei").unwrap();
    let v = u.j(&d, &["audit", "--nur-erlaubt"]);
    assert_eq!(v["geprueft"], 0, "{v}");
    assert!(
        v["belege"][0]["ergebnis"]
            .as_str()
            .unwrap()
            .contains("--nur-erlaubt")
    );
    assert!(!d.join("spur").exists());
    // Beobachtete Form `sh -c X` wird mit den Wörtern von X verglichen
    std::fs::write(d.join(".quipu/erlaubt"), "touch *\n").unwrap();
    assert_eq!(u.j(&d, &["audit", "--nur-erlaubt"])["geprueft"], 1);
    assert!(d.join("spur").exists());
}

fn git(d: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(d)
        .env("QUIPU", BIN)
        .env("QUIPU_AUTOR", "test")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
    )
}

/// Git-Repo mit Buch in `projekt/`, ein Beleg prüft per Allowlist, ob wert.txt "30" enthält.
fn git_projekt(u: &Umgebung) -> (PathBuf, PathBuf) {
    let repo = u.home.join("repo");
    let d = repo.join("projekt");
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(git(&repo, &["init", "-q"]).0, 0);
    u.ok(&d, &["init"]);
    std::fs::write(d.join("wert.txt"), "30\n").unwrap();
    std::fs::write(d.join("pruefe.sh"), "grep -qx 30 wert.txt\n").unwrap();
    std::fs::write(d.join(".quipu/erlaubt"), "sh pruefe.sh\n").unwrap();
    u.ok(&d, &["claim", "Grenze ist 30"]);
    u.ok(
        &d,
        &[
            "run",
            "#1",
            "--dateien",
            "wert.txt",
            "--",
            "sh",
            "pruefe.sh",
        ],
    );
    assert_eq!(git(&repo, &["add", "-A"]).0, 0);
    assert_eq!(git(&repo, &["commit", "-qm", "start"]).0, 0);
    (repo, d)
}

#[test]
fn install_git_legt_an_ersetzt_eigenen_laesst_fremden() {
    let u = Umgebung::neu();
    let (repo, d) = git_projekt(&u);
    let hook = repo.join(".git/hooks/pre-commit");
    let t = u.ok(&d, &["hooks", "install-git"]);
    assert!(t.contains("angelegt"), "{t}");
    let s = std::fs::read_to_string(&hook).unwrap();
    assert!(
        s.contains("# quipu-pre-commit") && s.contains("'projekt'"),
        "{s}"
    );
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&hook).unwrap().permissions().mode() & 0o111,
        0o111
    );
    assert!(
        u.ok(&d, &["hooks", "install-git", "--blockieren"])
            .contains("ersetzt")
    );
    std::fs::write(&hook, "#!/bin/sh\necho fremd\n").unwrap();
    let (c, _, err) = u.roh(&d, &["hooks", "install-git"], "");
    assert_eq!(c, 1);
    assert!(err.contains("nicht von quipu"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&hook).unwrap(),
        "#!/bin/sh\necho fremd\n"
    );
    let ohne = u.home.join("kein-repo");
    std::fs::create_dir_all(&ohne).unwrap();
    u.ok(&ohne, &["init"]);
    let (c, _, err) = u.roh(&ohne, &["hooks", "install-git"], "");
    assert!(c == 1 && err.contains("kein Git-Repo"), "{err}");
}

#[test]
fn pre_commit_meldet_und_blockiert_auf_wunsch() {
    let u = Umgebung::neu();
    let (repo, d) = git_projekt(&u);
    u.ok(&d, &["hooks", "install-git"]);
    std::fs::write(d.join("wert.txt"), "50\n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "bruch, nur gemeldet"]);
    assert_eq!(c, 0, "{out}");
    assert!(
        out.contains("1 fehlgeschlagen") && out.contains("Commit läuft trotzdem"),
        "{out}"
    );
    assert_eq!(farbe(&u, &d, "#1"), "rot");

    u.ok(&d, &["hooks", "install-git", "--blockieren"]);
    std::fs::write(d.join("wert.txt"), "51\n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "bruch, blockiert"]);
    assert_ne!(c, 0, "{out}");
    assert!(out.contains("Commit abgebrochen"), "{out}");
    assert_eq!(git(&repo, &["log", "--oneline"]).1.lines().count(), 2);

    std::fs::write(d.join("wert.txt"), "30\n").unwrap();
    let (c, out) = git(&repo, &["commit", "-qam", "repariert"]);
    assert_eq!(c, 0, "{out}");
    assert_eq!(farbe(&u, &d, "#1"), "gruen");
}

#[test]
fn watch_prueft_nach_dateiaenderung() {
    let u = Umgebung::neu();
    let (_repo, d) = git_projekt(&u);
    let mut kind = Kind(
        u.cmd(&d, &["watch", "--ruhe", "1s"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut aus = BufReader::new(kind.0.stdout.take().unwrap());
    let mut erste = String::new();
    aus.read_line(&mut erste).unwrap();
    assert!(erste.contains("1 Datei(en)"), "{erste}");
    std::fs::write(d.join("wert.txt"), "50\n").unwrap();
    let start = Instant::now();
    while farbe(&u, &d, "#1") != "rot" {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "watch hat nicht geprüft"
        );
        std::thread::sleep(Duration::from_millis(300));
    }
    drop(kind);
    let mut rest = String::new();
    let _ = aus.read_to_string(&mut rest);
    assert!(
        rest.contains("Änderung erkannt") && rest.contains("FEHL"),
        "{rest}"
    );
}

// ---------- 4 Ausgabe-Abgleich ----------

#[test]
fn ausgabe_abgleich_faengt_was_der_exit_nicht_sieht() {
    let u = Umgebung::neu();
    let d = u.buch("ausgabe");
    std::fs::write(d.join("wert.txt"), "Summe: 13.99\n").unwrap();
    let befehl = ["--", "cat", "wert.txt"];
    let mut nrn = vec![];
    for (i, extra) in [
        vec![],
        vec!["--ausgabe-enthaelt", "13.99"],
        vec!["--ausgabe-regex", r"^Summe: 13\.99$"],
        vec!["--ausgabe-gleich"],
    ]
    .iter()
    .enumerate()
    {
        let a = nr(&u.j(&d, &["claim", &format!("gibt 13.99 aus ({i})")]));
        let mut args = vec!["run", a.as_str(), "--dateien", "wert.txt"];
        args.extend(extra.iter().copied());
        args.extend(befehl);
        assert_eq!(u.j(&d, &args)["ok"], true);
        nrn.push(a);
    }
    let w = u.ok(&d, &["why", &nrn[1]]);
    assert!(!w.contains("enthält"), "grün: why zeigt nur Erfolg: {w}");
    std::fs::write(d.join("wert.txt"), "Summe: 14.00\n").unwrap();
    let v = u.j(&d, &["audit", "--ja"]);
    assert_eq!(
        (v["geprueft"].clone(), v["fehlgeschlagen"].clone()),
        (json!(4), json!(3)),
        "{v}"
    );
    let f: Vec<String> = nrn.iter().map(|n| farbe(&u, &d, n)).collect();
    assert_eq!(f, ["gruen", "rot", "rot", "rot"]);
    let w = u.ok(&d, &["why", &nrn[1]]);
    assert!(
        w.contains("FEHLGESCHLAGEN") && w.contains("Ausgabe enthält \"13.99\""),
        "{w}"
    );
    let a = u.ok(&d, &["audit", "--alle", "--ja"]);
    assert!(a.contains("FEHL: Ausgabe passt nicht"), "{a}");

    // Erwartung trifft beim Buchen nicht zu: abgewiesen, nichts gebucht
    let vorher = log(&d);
    for extra in [["--ausgabe-enthaelt", "99.99"], ["--ausgabe-regex", "^13"]] {
        let mut args = vec!["run", "#1"];
        args.extend(extra);
        args.extend(befehl);
        let (c, out, _) = u.roh(&d, &args, "");
        assert_eq!(c, 2, "{out}");
        assert!(out.contains("abgewiesen"));
    }
    let (c, _, err) = u.roh(&d, &["run", "#1", "--ausgabe-regex", "(", "--", "true"], "");
    assert!(c == 1 && err.contains("--ausgabe-regex"), "{err}");
    let (c, _, _) = u.roh(
        &d,
        &[
            "run",
            "#1",
            "--ausgabe-gleich",
            "--ausgabe-enthaelt",
            "x",
            "--",
            "true",
        ],
        "",
    );
    assert_eq!(c, 1);
    assert_eq!(log(&d), vorher);
}

#[test]
fn objekte_ohne_erwartung_behalten_ihr_format() {
    use quipu_ledger::model::{Exit, Herkunft, Nutzlast, Objekt, kanonisch};
    let o = Objekt::Beleg {
        aussage: "a".repeat(64),
        nutzlast: Nutzlast::Befehl {
            argv: vec!["true".into()],
            cwd: ".".into(),
            erwarteter_exit: Exit::Code(0),
            dateien: vec![],
            ausgabe: None,
        },
        verfall: "ttl:7d".into(),
        pruefmittel_von: Herkunft::Unbekannt,
    };
    // Format wie in v0.1 (Schlüssel sortiert, kein Feld `ausgabe`)
    let erwartet = format!(
        r#"{{"argv":["true"],"aussage":"{}","cwd":".","erwarteter_exit":{{"code":0}},"objekt":"beleg","pruefmittel_von":"unbekannt","typ":"befehl","verfall":"ttl:7d"}}"#,
        "a".repeat(64)
    );
    assert_eq!(kanonisch(&o), erwartet);
}

fn bash_hook(u: &Umgebung, d: &Path, befehl: &str, stdout: &str) {
    let p = json!({ "session_id": "s-1234567890", "cwd": d, "hook_event_name": "PostToolUse", "tool_name": "Bash",
        "tool_input": { "command": befehl }, "tool_response": { "stdout": stdout, "stderr": "", "interrupted": false } });
    assert_eq!(u.roh(d, &["hook"], &p.to_string()).0, 0);
}

fn alle_dateien(d: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for e in std::fs::read_dir(d).unwrap().flatten() {
        if e.file_type().unwrap().is_dir() {
            v.extend(alle_dateien(&e.path()));
        } else {
            v.push(e.path());
        }
    }
    v
}

#[test]
fn attach_ohne_zustimmung_kein_zwischenspeicher() {
    let u = Umgebung::neu();
    let d = u.buch("ohne-zustimmung");
    bash_hook(&u, &d, "python -m kasse 19.99 30", "13.99\n");
    assert!(
        !d.join(".quipu/cache").exists(),
        "ohne Zustimmung nichts abgelegt"
    );
    u.ok(&d, &["claim", "gibt 13.99 aus"]);
    let (c, out, _) = u.roh(
        &d,
        &["attach", "@1", "#1", "--ausgabe-enthaelt", "13.99"],
        "",
    );
    assert_eq!(c, 2, "{out}");
    assert!(out.contains("quipu run"), "{out}");
    // Hash steht im Log: --ausgabe-gleich geht ohne Zwischenspeicher
    assert_eq!(
        u.j(&d, &["attach", "@1", "#1", "--ausgabe-gleich"])["ok"],
        true
    );
}

#[test]
fn attach_mit_zustimmung_rechte_und_leeren() {
    use std::os::unix::fs::PermissionsExt;
    let u = Umgebung::neu();
    let d = u.home.join("mit-zustimmung");
    std::fs::create_dir_all(&d).unwrap();
    u.ok(&d, &["init", "--claude", "--ausgaben-merken", "--ja"]);
    bash_hook(&u, &d, "python -m kasse 19.99 30", "13.99\n");
    let c = d.join(".quipu/cache/ausgaben");
    let dateien: Vec<PathBuf> = std::fs::read_dir(&c)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(dateien.len(), 1);
    let modus = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        (modus(&dateien[0]), modus(&c), modus(c.parent().unwrap())),
        (0o600, 0o700, 0o700)
    );
    assert_eq!(
        std::fs::read_to_string(d.join(".quipu/cache/.gitignore")).unwrap(),
        "*\n"
    );
    u.ok(&d, &["claim", "gibt 13.99 aus"]);
    let (code, out, _) = u.roh(
        &d,
        &["attach", "@1", "#1", "--ausgabe-enthaelt", "14.00"],
        "",
    );
    assert_eq!(code, 2, "{out}");
    let v = u.j(&d, &["attach", "@1", "#1", "--ausgabe-regex", r"^13\.99$"]);
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(u.ok(&d, &["fsck"]).trim(), "ok");
    assert!(u.ok(&d, &["cache", "leeren"]).contains("1 abgelegte"));
    assert_eq!(std::fs::read_dir(&c).unwrap().count(), 0);
    // Fehlgeschlagene Beobachtung: Hash nicht vergleichbar
    let p = json!({ "session_id": "s-1", "cwd": &d, "hook_event_name": "PostToolUseFailure", "tool_name": "Bash",
        "tool_input": { "command": "false" }, "error": "Exit code 1\n" });
    u.roh(&d, &["hook"], &p.to_string());
    let (code, out, _) = u.roh(
        &d,
        &["attach", "@2", "#1", "--exit", "1", "--ausgabe-gleich"],
        "",
    );
    assert!(code == 2 && out.contains("nicht vergleichbar"), "{out}");
}

const GEHEIM: &str = "xyz-4711-geheim";

#[test]
fn zwischenspeicher_nie_ueber_serve_oder_mcp() {
    let u = Umgebung::neu();
    let d = u.home.join("geheim");
    std::fs::create_dir_all(&d).unwrap();
    u.ok(&d, &["init", "--claude", "--ausgaben-merken", "--ja"]);
    bash_hook(&u, &d, "cat token.txt", &format!("TOKEN={GEHEIM}\n"));
    u.ok(&d, &["claim", "Token ist gesetzt"]);
    u.ok(&d, &["attach", "@1", "#1", "--ausgabe-regex", "^TOKEN="]);
    let cache = alle_dateien(&d.join(".quipu/cache/ausgaben"));
    assert!(std::fs::read_to_string(&cache[0]).unwrap().contains(GEHEIM));
    let hash = cache[0].file_name().unwrap().to_string_lossy().to_string();

    // MCP: alle Werkzeuge
    let r = mcp(
        &u,
        &d,
        &[
            ("status", json!({})),
            ("why", json!({ "aussage": "#1" })),
            ("beobachtungen", json!({})),
            ("claim", json!({ "text": "weiter", "auf": ["#1"] })),
            ("derive", json!({ "aussage": "#3", "regel": "r" })),
            (
                "attach",
                json!({ "beobachtung": "@1", "aussage": "#1", "ausgabe_regex": "^TOKEN=" }),
            ),
            (
                "attach",
                json!({ "beobachtung": "@1", "aussage": "#1", "ausgabe_enthaelt": "nicht da" }),
            ),
            (
                "cite",
                json!({ "aussage": "#1", "url": "file:///x", "zitat": "x" }),
            ),
            ("retract", json!({ "objekt": "#3", "grund": "test" })),
        ],
    );
    assert_eq!(r.len(), 9);
    for x in &r {
        assert!(
            !x.to_string().contains(GEHEIM),
            "MCP liefert Geheimnis: {x}"
        );
    }
    for args in [
        vec!["show", "#2"],
        vec!["log"],
        vec!["graph", "--dot"],
        vec!["graph", "--html"],
        vec!["--json", "log"],
    ] {
        assert!(!u.ok(&d, &args).contains(GEHEIM), "{args:?}");
    }

    // serve: alle Endpunkte und Pfade zum Zwischenspeicher
    let mut kind = Kind(
        u.cmd(&d, &["serve", "--port", "0"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut zeile = String::new();
    BufReader::new(kind.0.stdout.take().unwrap())
        .read_line(&mut zeile)
        .unwrap();
    let port: u16 = zeile
        .split("127.0.0.1:")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("Port nicht gefunden: {zeile}"));
    let get = |pfad: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(
            s,
            "GET {pfad} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut roh = vec![];
        s.read_to_end(&mut roh).unwrap();
        String::from_utf8_lossy(&roh).to_string()
    };
    let graph: Value =
        serde_json::from_str(get("/api/graph").split_once("\r\n\r\n").unwrap().1).unwrap();
    let mut pfade: Vec<String> = [
        "/api/graph",
        "/api/graph?gruppe=quelle",
        "/api/log?ab=0",
        "/api/zeitleiste",
    ]
    .map(String::from)
    .to_vec();
    for id in graph["knoten"]["hash"].as_array().unwrap() {
        let id = id.as_str().unwrap();
        pfade.push(format!("/api/knoten?id={id}"));
        pfade.push(format!("/api/fokus?id={id}&tiefe=3"));
    }
    for p in [
        format!("/.quipu/cache/ausgaben/{hash}"),
        format!("/../.quipu/cache/ausgaben/{hash}"),
        format!("/%2e%2e/.quipu/cache/ausgaben/{hash}"),
        format!("/cache/ausgaben/{hash}"),
        format!("/{hash}"),
    ] {
        pfade.push(p);
    }
    assert!(pfade.len() > 8);
    let mut antworten_200 = 0;
    for p in &pfade {
        let r = get(p);
        assert!(!r.contains(GEHEIM), "serve liefert Geheimnis unter {p}");
        antworten_200 += r.starts_with("HTTP/1.1 200") as usize;
    }
    // Die API-Pfade antworten wirklich (der Test ist nicht leer); die Cache-Pfade liefern nur die Oberfläche oder 404
    assert!(
        antworten_200 >= pfade.len() - 5,
        "{antworten_200} von {}",
        pfade.len()
    );
}

// ---------- 5 init --claude ----------

fn lies(p: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn init_claude_fuehrt_zusammen_und_fasst_global_nie_an() {
    let u = Umgebung::neu();
    let d = u.home.join("projekt");
    std::fs::create_dir_all(d.join(".claude")).unwrap();
    let alt_settings = r#"{"permissions":{"allow":["Read"]},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo fremd"}]}]}}"#;
    let alt_mcp = r#"{"mcpServers":{"anderer":{"command":"x"}}}"#;
    std::fs::write(d.join(".claude/settings.json"), alt_settings).unwrap();
    std::fs::write(d.join(".mcp.json"), alt_mcp).unwrap();

    let t = u.ok(&d, &["init", "--claude"]);
    assert!(
        t.contains("Nichts geschrieben") && t.contains("+ ") && t.contains("SessionStart"),
        "{t}"
    );
    assert!(!d.join(".quipu").exists());
    assert_eq!(
        std::fs::read_to_string(d.join(".claude/settings.json")).unwrap(),
        alt_settings
    );
    assert_eq!(
        std::fs::read_to_string(d.join(".mcp.json")).unwrap(),
        alt_mcp
    );

    u.ok(&d, &["init", "--claude", "--ja"]);
    assert!(d.join(".quipu/konfig.json").exists());
    let s = lies(&d.join(".claude/settings.json"));
    assert_eq!(s["permissions"]["allow"], json!(["Read"]));
    assert_eq!(s["hooks"]["Stop"][0]["hooks"][0]["command"], "echo fremd");
    assert_eq!(s["hooks"]["Stop"][1]["hooks"][0]["command"], "quipu hook");
    for e in ["SessionStart", "PostToolUse", "PostToolUseFailure"] {
        assert_eq!(s["hooks"][e][0]["hooks"][0]["command"], "quipu hook", "{e}");
    }
    assert_eq!(s["hooks"]["PostToolUse"][0]["matcher"], "Bash");
    assert!(s["hooks"]["SessionStart"][0].get("matcher").is_none());
    let m = lies(&d.join(".mcp.json"));
    assert_eq!(m["mcpServers"]["anderer"]["command"], "x");
    assert_eq!(
        m["mcpServers"]["quipu"],
        json!({ "type": "stdio", "command": "quipu", "args": ["mcp"] })
    );
    assert!(
        !lies(&d.join(".quipu/konfig.json"))
            .as_object()
            .unwrap()
            .contains_key("ausgaben_merken")
    );

    let vorher = (
        std::fs::read(d.join(".claude/settings.json")).unwrap(),
        std::fs::read(d.join(".mcp.json")).unwrap(),
        log(&d),
    );
    let t = u.ok(&d, &["init", "--claude", "--ja"]);
    assert!(t.contains("nichts zu tun"), "{t}");
    assert_eq!(
        vorher,
        (
            std::fs::read(d.join(".claude/settings.json")).unwrap(),
            std::fs::read(d.join(".mcp.json")).unwrap(),
            log(&d)
        )
    );
    // --absolut trägt diese Binary ein, aber nur, wo noch nichts steht
    let neu = u.home.join("absolut");
    std::fs::create_dir_all(&neu).unwrap();
    u.ok(&neu, &["init", "--claude", "--absolut", "--ja"]);
    let bin = std::fs::canonicalize(BIN).unwrap();
    assert_eq!(
        lies(&neu.join(".mcp.json"))["mcpServers"]["quipu"]["command"],
        json!(bin)
    );
    u.globale_unveraendert();
}

#[test]
fn init_claude_weist_globale_ziele_ab() {
    let u = Umgebung::neu();
    // Wurzel = HOME
    let (c, _, err) = u.roh(&u.home, &["init", "--claude", "--ja"], "");
    assert!(c == 1 && err.contains("$HOME"), "{err}");
    assert!(!u.home.join(".quipu").exists() && !u.home.join(".mcp.json").exists());
    // Wurzel in ~/.claude
    let innen = u.home.join(".claude/projekt");
    std::fs::create_dir_all(&innen).unwrap();
    let (c, _, err) = u.roh(&innen, &["init", "--claude", "--ja"], "");
    assert!(c == 1 && err.contains("globalen"), "{err}");
    std::fs::remove_dir(&innen).unwrap();
    // .claude des Projekts ist CLAUDE_CONFIG_DIR
    let p = u.konfig.parent().unwrap().to_path_buf();
    let mut c = u.cmd(&p, &["init", "--claude", "--ja"]);
    c.env("CLAUDE_CONFIG_DIR", p.join(".claude"));
    std::fs::create_dir_all(p.join(".claude")).unwrap();
    let o = c.output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(std::fs::read_dir(p.join(".claude")).unwrap().count(), 0);
    // .claude ist ein Verweis auf die globale Konfiguration
    let v = u.home.join("verweis");
    std::fs::create_dir_all(&v).unwrap();
    std::os::unix::fs::symlink(u.home.join(".claude"), v.join(".claude")).unwrap();
    let (c, _, err) = u.roh(&v, &["init", "--claude", "--ja"], "");
    assert!(c == 1 && err.contains("globalen"), "{err}");
    // ungültiges JSON: nichts geschrieben
    let k = u.home.join("kaputt");
    std::fs::create_dir_all(&k).unwrap();
    std::fs::write(k.join(".mcp.json"), "{kaputt").unwrap();
    let (c, _, err) = u.roh(&k, &["init", "--claude", "--ja"], "");
    assert!(c == 1 && err.contains("kein gültiges JSON"), "{err}");
    assert!(!k.join(".quipu").exists() && !k.join(".claude").exists());
    u.globale_unveraendert();
}
