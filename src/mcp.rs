//! MCP-Server über stdio, von Hand geschrieben (kein async-Stapel nötig: ein Prozess, eine Anfrage nach der anderen).
//!
//! Dual-era nach Spezifikation 2026-07-28 (basic/versioning):
//! - modern: jede Anfrage trägt `_meta["io.modelcontextprotocol/protocolVersion"]` und `clientCapabilities`;
//!   `server/discover` ist Pflicht; Ergebnisse tragen `resultType`.
//! - legacy (≤ 2025-11-25): `initialize`-Handshake, danach Anfragen ohne `_meta`.
//!
//! Kein Werkzeug führt Befehle aus (VORGABEN §4). Befehlsbelege entstehen nur über Hook-Beobachtungen (`attach`).

use crate::hook::{self, AttachArgs};
use crate::model::{Exit, Extraktor, Kanal};
use crate::ops::{self, Antwort, AusgabeWunsch, Ctx};
use crate::store::{Ergebnis, Fehler};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

pub const MODERN: &str = "2026-07-28";
pub const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPS: &str = "io.modelcontextprotocol/clientCapabilities";

const ANLEITUNG: &str = "quipu ist ein append-only Buch aus Aussagen, Belegen und Abhängigkeiten. \
Buche jede Aussage mit claim (Grundlagen in `auf` als #n). Belege sie: Quellen mit cite (zitat oder json_pfad), \
Folgerungen mit derive, ausgeführte Befehle mit attach (erst beobachtungen aufrufen, dann @n anheften). \
status und why zeigen Zustände (grün gültig, gelb fällig/gefährdet, grau unbelegt, rot storniert/widerlegt). \
Beginnt eine Antwort mit WARNUNG, baust du auf nicht grünen Grundlagen auf: erst neu prüfen lassen, dann weiterbauen. \
Behauptet eine Aussage etwas über die Ausgabe eines Befehls, prüfe sie beim attach mit ausgabe_enthaelt oder ausgabe_regex. \
Grün heißt belegt und nachprüfbar, nicht wahr.";

pub struct Server {
    pub hier: PathBuf,
    pub autor: String,
    pub jetzt: Option<String>,
    pub archiv: Option<PathBuf>,
    /// Version aus `initialize`, falls ein Legacy-Client verbunden ist
    legacy: Option<String>,
}

impl Server {
    pub fn neu(
        hier: PathBuf,
        autor: String,
        jetzt: Option<String>,
        archiv: Option<PathBuf>,
    ) -> Server {
        Server {
            hier,
            autor,
            jetzt,
            archiv,
            legacy: None,
        }
    }

    /// Liest Zeilen von stdin, bis die Eingabe endet.
    pub fn laufen(&mut self) -> std::io::Result<()> {
        let stdin = std::io::stdin();
        let mut out = std::io::stdout().lock();
        // Optionaler Mitschnitt zur Fehlersuche: jede Nachricht in beide Richtungen als Zeile
        let mut mitschnitt = std::env::var_os("QUIPU_MCP_MITSCHNITT").and_then(|p| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .ok()
        });
        if let Some(m) = mitschnitt.as_mut() {
            // Kommt die Sitzungs-ID des Clients an? (für Autor claude:<sitzung>)
            let _ = writeln!(m, "# CLAUDE_CODE_SESSION_ID={:?}", std::env::var("CLAUDE_CODE_SESSION_ID").ok());
        }
        for zeile in stdin.lock().lines() {
            let zeile = zeile?;
            if zeile.trim().is_empty() {
                continue;
            }
            if let Some(m) = mitschnitt.as_mut() {
                let _ = writeln!(m, "-> {zeile}");
            }
            if let Some(antwort) = self.verarbeite(&zeile) {
                writeln!(out, "{antwort}")?;
                out.flush()?;
                if let Some(m) = mitschnitt.as_mut() {
                    let _ = writeln!(m, "<- {antwort}");
                }
            }
        }
        Ok(())
    }

    /// Eine JSON-RPC-Nachricht; `None` bei Benachrichtigungen.
    pub fn verarbeite(&mut self, zeile: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(zeile) {
            Ok(v) => v,
            Err(e) => {
                return Some(fehler_antwort(
                    Value::Null,
                    -32700,
                    &format!("Parse error: {e}"),
                    None,
                ));
            }
        };
        let id = msg.get("id").cloned();
        let methode = msg["method"].as_str().unwrap_or("");
        let Some(id) = id.filter(|i| !i.is_null()) else {
            return None; // Benachrichtigung (notifications/initialized, cancelled, …): keine Antwort
        };
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let meta = &params["_meta"];
        if methode == "initialize" {
            let gewuenscht = params["protocolVersion"].as_str().unwrap_or("");
            let v = if LEGACY.contains(&gewuenscht) {
                gewuenscht
            } else {
                LEGACY[0]
            };
            self.legacy = Some(v.to_string());
            return Some(json!({ "jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": v,
                "capabilities": { "tools": {} },
                "serverInfo": server_info(),
                "instructions": ANLEITUNG,
            }}));
        }
        let modern = match meta.get(META_VERSION).and_then(Value::as_str) {
            Some(MODERN) => {
                if meta.get(META_CAPS).is_none() {
                    return Some(fehler_antwort(
                        id,
                        -32602,
                        "Invalid params: _meta clientCapabilities fehlt",
                        None,
                    ));
                }
                true
            }
            Some(v) => {
                let mut unterstuetzt = vec![MODERN];
                unterstuetzt.extend(LEGACY);
                return Some(fehler_antwort(
                    id,
                    -32022,
                    "Unsupported protocol version",
                    Some(json!({ "supported": unterstuetzt, "requested": v })),
                ));
            }
            None if self.legacy.is_some() => false,
            None => {
                return Some(fehler_antwort(
                    id,
                    -32602,
                    &format!(
                        "Invalid params: _meta[\"{META_VERSION}\"] fehlt (oder zuerst initialize senden)"
                    ),
                    None,
                ));
            }
        };
        let ergebnis = match methode {
            "server/discover" if modern => Ok(json!({
                "supportedVersions": [MODERN],
                "capabilities": { "tools": {} },
                "instructions": ANLEITUNG,
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": werkzeuge() })),
            "tools/call" => Ok(self.aufruf(&params)),
            _ => Err((-32601, format!("Method not found: {methode}"))),
        };
        Some(match ergebnis {
            Ok(mut r) => {
                if modern {
                    r["resultType"] = json!("complete");
                    r["_meta"] = json!({ "io.modelcontextprotocol/serverInfo": server_info() });
                }
                json!({ "jsonrpc": "2.0", "id": id, "result": r })
            }
            Err((code, m)) => fehler_antwort(id, code, &m, None),
        })
    }

    /// Werkzeugfehler sind Ergebnisse mit `isError`, keine Protokollfehler.
    fn aufruf(&self, params: &Value) -> Value {
        let name = params["name"].as_str().unwrap_or("");
        let args = params.get("arguments").cloned().unwrap_or(json!({}));
        match self.werkzeug(name, &args) {
            Ok(a) => {
                let strukturiert = if a.json.is_object() {
                    a.json.clone()
                } else {
                    json!({ "ergebnis": a.json })
                };
                json!({ "content": [{ "type": "text", "text": a.text }], "structuredContent": strukturiert, "isError": a.code != 0 })
            }
            Err(Fehler(m)) => {
                json!({ "content": [{ "type": "text", "text": format!("quipu: {m}") }], "isError": true })
            }
        }
    }

    fn werkzeug(&self, name: &str, a: &Value) -> Ergebnis<Antwort> {
        let ctx = Ctx::oeffnen(
            &self.hier,
            self.autor.clone(),
            Kanal::Mcp,
            self.jetzt.clone(),
            self.archiv.clone(),
        )?;
        let s = |k: &str| a[k].as_str().map(String::from);
        let pflicht = |k: &str| s(k).ok_or_else(|| Fehler(format!("Argument `{k}` fehlt")));
        let liste = |k: &str| -> Vec<String> {
            a[k].as_array()
                .map(|v| {
                    v.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let pm = || ops::herkunft(a["pruefmittel"].as_str().unwrap_or("unbekannt"));
        match name {
            "claim" => ops::claim(
                &ctx,
                pflicht("text")?,
                &liste("auf"),
                s("art"),
                a["streng"] == true,
            ),
            "cite" => {
                let x = match (s("zitat"), s("json_pfad")) {
                    (Some(text), None) => Extraktor::Zitat { text },
                    (None, Some(pfad)) => {
                        let stufen: Vec<f64> = a["stufen"]
                            .as_array()
                            .map(|v| v.iter().filter_map(Value::as_f64).collect())
                            .unwrap_or_default();
                        Extraktor::Json {
                            pfad,
                            stufen: (!stufen.is_empty()).then_some(stufen),
                            datum_tag: a["datum_tag"] == true,
                        }
                    }
                    _ => {
                        return Err(Fehler(
                            "genau eines von `zitat` oder `json_pfad` angeben".into(),
                        ));
                    }
                };
                ops::cite(
                    &ctx,
                    &pflicht("aussage")?,
                    pflicht("url")?,
                    x,
                    s("verfall"),
                    pm()?,
                )
            }
            "derive" => ops::derive(
                &ctx,
                &pflicht("aussage")?,
                pflicht("regel")?,
                s("verfall"),
                a["streng"] == true,
            ),
            "beobachtungen" => {
                hook::beobachtungen(&ctx, a["anzahl"].as_u64().unwrap_or(20) as usize)
            }
            "attach" => {
                let exit = match &a["exit"] {
                    Value::Number(n) => Exit::Code(n.as_i64().unwrap_or(0) as i32),
                    Value::String(t) => ops::exit_aus(t)?,
                    _ => Exit::Code(0),
                };
                let args = AttachArgs {
                    beobachtung: pflicht("beobachtung")?,
                    aussage: pflicht("aussage")?,
                    exit,
                    dateien: liste("dateien"),
                    verfall: s("verfall"),
                    pruefmittel: pm()?,
                    ausgabe: AusgabeWunsch::aus(
                        s("ausgabe_enthaelt"),
                        s("ausgabe_regex"),
                        a["ausgabe_gleich"] == true,
                    )?,
                };
                hook::attach(&ctx, args)
            }
            "retract" => ops::retract(&ctx, &pflicht("objekt")?, pflicht("grund")?),
            "status" => ops::status(&ctx, s("aussage").as_deref()),
            "why" => ops::why(&ctx, &pflicht("aussage")?),
            _ => Err(Fehler(format!("unbekanntes Werkzeug: {name}"))),
        }
    }
}

fn server_info() -> Value {
    json!({ "name": "quipu", "version": env!("CARGO_PKG_VERSION") })
}

fn fehler_antwort(id: Value, code: i64, m: &str, data: Option<Value>) -> Value {
    let mut e = json!({ "code": code, "message": m });
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": e })
}

fn werkzeuge() -> Value {
    let s = |d: &str| json!({ "type": "string", "description": d });
    let pm = json!({ "type": "string", "enum": ["selbst", "fremd", "unbekannt"], "description": "Wer hat das Prüfmittel erstellt? Wird nur protokolliert." });
    let verfall = s("nie | ttl:<n>[dhms] | bis:<YYYY-MM-DD> | dateien (nur attach)");
    json!([
        { "name": "claim", "description": "Aussage buchen. Liefert #n.",
          "inputSchema": { "type": "object", "required": ["text"], "properties": {
            "text": s("Die Aussage"), "auf": { "type": "array", "items": { "type": "string" }, "description": "Grundlagen als #n" }, "art": s("Aufgabenart (freier Tag)"),
            "streng": { "type": "boolean", "description": "nicht buchen, wenn eine Grundlage nicht grün ist" } } } },
        { "name": "cite", "description": "Quelle abrufen und als Beleg buchen. quipu ruft selbst ab und extrahiert; abgewiesen, wenn der Extraktor nicht greift.",
          "inputSchema": { "type": "object", "required": ["aussage", "url"], "properties": {
            "aussage": s("#n"), "url": s("http(s)-URL"), "zitat": s("wörtliches Zitat im Inhalt"),
            "json_pfad": s("JSON-Pfad wie .tag_name oder .[0].commit.committer.date"),
            "stufen": { "type": "array", "items": { "type": "number" }, "description": "Zahl auf Intervall abbilden, z. B. [1000,5000,20000]" },
            "datum_tag": { "type": "boolean", "description": "ISO-Zeitstempel auf das Datum kürzen" },
            "verfall": verfall, "pruefmittel": pm } } },
        { "name": "derive", "description": "Ableitungsbeleg für eine Aussage mit Grundlagen.",
          "inputSchema": { "type": "object", "required": ["aussage", "regel"], "properties": { "aussage": s("#n"), "regel": s("Warum folgt die Aussage aus ihren Grundlagen?"), "verfall": s("Standard nie; bis:<YYYY-MM-DD> für Aussagen, die durch Zeitablauf falsch werden"),
            "streng": { "type": "boolean", "description": "nicht buchen, wenn eine Grundlage nicht grün ist" } } } },
        { "name": "beobachtungen", "description": "Vom Hook beobachtete Shell-Befehle (neueste zuletzt) mit Exit-Code, als @n.",
          "inputSchema": { "type": "object", "properties": { "anzahl": { "type": "integer", "description": "Standard 20" } } } },
        { "name": "attach", "description": "Beobachtung @n als Befehlsbeleg an Aussage #n heften. Für negative Aussagen exit setzen (Zahl oder \"ungleich0\").",
          "inputSchema": { "type": "object", "required": ["beobachtung", "aussage"], "properties": {
            "beobachtung": s("@n"), "aussage": s("#n"), "exit": { "type": ["integer", "string"], "description": "erwarteter Exit, Standard 0" },
            "dateien": { "type": "array", "items": { "type": "string" }, "description": "Dateimuster; Beleg verfällt, wenn sie sich ändern" },
            "ausgabe_enthaelt": s("Ausgabe (stdout + stderr) muss diesen Text enthalten"),
            "ausgabe_regex": s("Ausgabe muss auf dieses Muster passen (zeilenweise ^ und $)"),
            "ausgabe_gleich": { "type": "boolean", "description": "Ausgabe muss gleich bleiben (Hash)" },
            "verfall": verfall, "pruefmittel": pm } } },
        { "name": "retract", "description": "Aussage oder Beleg stornieren. Meldet alle Aussagen, deren Zustand sich ändert.",
          "inputSchema": { "type": "object", "required": ["objekt", "grund"], "properties": { "objekt": s("#n"), "grund": s("Begründung") } } },
        { "name": "status", "description": "Zustände aller oder einer Aussage.",
          "inputSchema": { "type": "object", "properties": { "aussage": s("#n (optional)") } } },
        { "name": "why", "description": "Begründung eines Zustands bis zur Ursache.",
          "inputSchema": { "type": "object", "required": ["aussage"], "properties": { "aussage": s("#n") } } }
    ])
}
