//! `quipu serve`: lesende Web-Oberfläche auf 127.0.0.1. Siehe docs/VORGABEN-v0.2a.md.
//! Nur GET/HEAD, Host-Header-Prüfung gegen DNS-Rebinding, strenge CSP, kein Schreiben, keine Befehle.

pub mod daten;
pub mod layout;
pub mod synth;

use crate::store::{Buch, Ergebnis, Fehler, VERZ};
use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use daten::Modell;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(rust_embed::Embed)]
#[folder = "web/dist/"]
struct Assets;

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
    font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Länge und Änderungszeit des Logs: das Buch wird nur neu geladen, wenn sich das ändert.
type Kennung = (u64, Option<SystemTime>);

struct Stand {
    kennung: Kennung,
    buch: Buch,
    modell: Modell,
}

struct Layout {
    kennung: Kennung,
    pos: Vec<[f32; 3]>,
    gruppe: Vec<u32>,
    gruppen: Vec<String>,
}

struct Geteilt {
    wurzel: PathBuf,
    port: u16,
    jetzt_fest: Option<i64>,
    stand: Mutex<Option<Arc<Stand>>>,
    layouts: Mutex<HashMap<String, Arc<Layout>>>,
    /// Letzte x/y je Gruppierung und Hash: warmer Start, damit sich der Graph bei neuen Buchungen wenig bewegt
    positionen: Mutex<HashMap<String, HashMap<String, [f32; 2]>>>,
    zeitleiste: Mutex<Option<(Kennung, Arc<String>)>>,
}

type Zustand = Arc<Geteilt>;

const ITER_KALT: usize = 100;
const ITER_WARM: usize = 40;

impl Geteilt {
    fn jetzt(&self) -> i64 {
        self.jetzt_fest.unwrap_or_else(crate::zeit::jetzt_sekunden)
    }

    fn kennung(&self) -> Kennung {
        match std::fs::metadata(self.wurzel.join(VERZ).join("log.jsonl")) {
            Ok(m) => (m.len(), m.modified().ok()),
            Err(_) => (0, None),
        }
    }

    fn stand(&self) -> Ergebnis<Arc<Stand>> {
        let k = self.kennung();
        let mut s = self.stand.lock().unwrap();
        if let Some(st) = s.as_ref()
            && st.kennung == k
        {
            return Ok(st.clone());
        }
        let buch = Buch::oeffnen(&self.wurzel)?;
        let modell = Modell::neu(&buch);
        let st = Arc::new(Stand {
            kennung: k,
            buch,
            modell,
        });
        *s = Some(st.clone());
        Ok(st)
    }

    fn layout(&self, st: &Stand, nach: &str) -> Arc<Layout> {
        if let Some(l) = self.layouts.lock().unwrap().get(nach)
            && l.kennung == st.kennung
        {
            return l.clone();
        }
        let m = &st.modell;
        let (gruppe, gruppen) = m.gruppen(nach);
        let mut alle = self.positionen.lock().unwrap();
        let alt_map = alle.entry(nach.to_string()).or_default();
        let alt: Vec<Option<[f32; 2]>> = m.hashes.iter().map(|h| alt_map.get(h).copied()).collect();
        let bekannt = alt.iter().filter(|a| a.is_some()).count();
        let iter = if bekannt * 2 >= m.hashes.len() && bekannt > 0 {
            ITER_WARM
        } else {
            ITER_KALT
        };
        let g = layout::Graph {
            ebene: &m.ebene,
            kanten: &m.kanten,
            gruppe: &gruppe,
            saat: &m.saat,
        };
        let pos = layout::layout3d(&g, &alt, iter);
        for (h, p) in m.hashes.iter().zip(&pos) {
            alt_map.insert(h.clone(), [p[0], p[1]]);
        }
        let l = Arc::new(Layout {
            kennung: st.kennung,
            pos,
            gruppe,
            gruppen,
        });
        self.layouts
            .lock()
            .unwrap()
            .insert(nach.to_string(), l.clone());
        l
    }
}

pub struct Optionen {
    pub wurzel: PathBuf,
    pub port: u16,
    pub jetzt_fest: Option<i64>,
}

/// Startet den Server und blockiert. Gibt die Adresse auf stdout aus (Tests lesen sie).
pub fn starten(o: Optionen) -> Ergebnis<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let lauscher = tokio::net::TcpListener::bind(("127.0.0.1", o.port)).await?;
        let port = lauscher.local_addr()?.port();
        let zustand = Arc::new(Geteilt {
            wurzel: o.wurzel,
            port,
            jetzt_fest: o.jetzt_fest,
            stand: Mutex::new(None),
            layouts: Mutex::new(HashMap::new()),
            positionen: Mutex::new(HashMap::new()),
            zeitleiste: Mutex::new(None),
        });
        println!("quipu serve: http://127.0.0.1:{port}/  (nur lesend, Strg+C beendet)");
        use std::io::Write;
        let _ = std::io::stdout().flush();
        axum::serve(lauscher, router(zustand))
            .await
            .map_err(|e| Fehler(e.to_string()))
    })
}

fn router(z: Zustand) -> Router {
    Router::new()
        .route("/api/graph", get(graph))
        .route("/api/fokus", get(fokus))
        .route("/api/knoten", get(knoten))
        .route("/api/log", get(log))
        .route("/api/zeitleiste", get(zeitleiste))
        .route("/api/ereignisse", get(ereignisse))
        .fallback(statisch)
        .layer(middleware::from_fn_with_state(z.clone(), waechter))
        .with_state(z)
}

/// Host-Header gegen DNS-Rebinding, Methoden nur GET/HEAD, Sicherheits-Header auf jeder Antwort.
async fn waechter(State(z): State<Zustand>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let erlaubt = [
        format!("127.0.0.1:{}", z.port),
        format!("localhost:{}", z.port),
        format!("[::1]:{}", z.port),
    ];
    let mut r = if !erlaubt.iter().any(|e| e.eq_ignore_ascii_case(host)) {
        (StatusCode::FORBIDDEN, "Host nicht erlaubt").into_response()
    } else if req.method() != Method::GET && req.method() != Method::HEAD {
        (StatusCode::METHOD_NOT_ALLOWED, "nur lesend").into_response()
    } else {
        next.run(req).await
    };
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    r
}

fn json_antwort(s: Arc<String>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        s.as_ref().clone(),
    )
        .into_response()
}

fn fehler_antwort(code: StatusCode, m: impl Into<String>) -> Response {
    (code, axum::Json(json!({ "fehler": m.into() }))).into_response()
}

/// Rechenarbeit außerhalb der async-Threads.
async fn blockierend(
    z: Zustand,
    f: impl FnOnce(&Geteilt) -> Result<Value, (StatusCode, String)> + Send + 'static,
) -> Response {
    match tokio::task::spawn_blocking(move || f(&z)).await {
        Ok(Ok(v)) => json_antwort(Arc::new(v.to_string())),
        Ok(Err((c, m))) => fehler_antwort(c, m),
        Err(e) => fehler_antwort(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

fn intern(e: Fehler) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.0)
}

fn stand_json(z: &Geteilt, st: &Stand) -> Value {
    json!({ "zeilen": st.buch.zeilen.len(), "jetzt": crate::zeit::format(z.jetzt()), "rueckspiel": z.jetzt_fest.is_some() })
}

/// `#n`, Hash oder Hash-Präfix (wie in der CLI) → Knotenindex.
fn knoten_index(st: &Stand, id: &str) -> Result<usize, (StatusCode, String)> {
    let h = st
        .buch
        .aufloesen(id.trim())
        .map_err(|e| (StatusCode::NOT_FOUND, e.0))?;
    st.modell
        .index
        .get(&h)
        .map(|&i| i as usize)
        .ok_or((StatusCode::NOT_FOUND, format!("kein Knoten: {id}")))
}

#[derive(Deserialize)]
struct GraphQ {
    gruppe: Option<String>,
}

async fn graph(State(z): State<Zustand>, Query(q): Query<GraphQ>) -> Response {
    let nach = q.gruppe.unwrap_or_else(|| "autor".into());
    if !["autor", "quelle", "art"].contains(&nach.as_str()) {
        return fehler_antwort(StatusCode::BAD_REQUEST, "gruppe: autor, quelle oder art");
    }
    blockierend(z, move |z| {
        let st = z.stand().map_err(intern)?;
        let l = z.layout(&st, &nach);
        let farben = daten::farben(&st.buch, &st.modell, st.buch.zeilen.len(), z.jetzt(), true);
        Ok(daten::graph_json(
            &st.modell,
            &farben,
            &l.pos,
            &l.gruppe,
            &l.gruppen,
            stand_json(z, &st),
        ))
    })
    .await
}

#[derive(Deserialize)]
struct IdQ {
    id: String,
    tiefe: Option<usize>,
}

async fn fokus(State(z): State<Zustand>, Query(q): Query<IdQ>) -> Response {
    blockierend(z, move |z| {
        let st = z.stand().map_err(intern)?;
        let i = knoten_index(&st, &q.id)?;
        let (knoten, kanten) = daten::fokus(&st.modell, i as u32, q.tiefe.unwrap_or(3).min(12));
        // Belege direkt unter ihre Aussage (Schicht 2e-1), nicht alle in die unterste Schicht
        let m = &st.modell;
        let mut ebene: Vec<u32> = knoten.iter().map(|&k| 2 * m.ebene[k as usize]).collect();
        for &(a, b) in &kanten {
            if m.typ[knoten[a as usize] as usize] != "aussage" {
                ebene[a as usize] = ebene[b as usize] - 1;
            }
        }
        let pos = layout::layout2d(&ebene, &kanten);
        Ok(json!({
            "mitte": i,
            "knoten": knoten,
            "kanten": kanten.iter().flat_map(|&(a, b)| [a, b]).collect::<Vec<_>>(),
            "pos": pos.iter().flatten().collect::<Vec<_>>(),
        }))
    })
    .await
}

async fn knoten(State(z): State<Zustand>, Query(q): Query<IdQ>) -> Response {
    blockierend(z, move |z| {
        let st = z.stand().map_err(intern)?;
        let i = knoten_index(&st, &q.id)?;
        Ok(daten::knoten_json(&st.buch, &st.modell, i, z.jetzt()))
    })
    .await
}

#[derive(Deserialize)]
struct LogQ {
    ab: Option<usize>,
}

async fn log(State(z): State<Zustand>, Query(q): Query<LogQ>) -> Response {
    blockierend(z, move |z| {
        let st = z.stand().map_err(intern)?;
        let l = st.buch.zeilen.len();
        let ab = q.ab.unwrap_or(0).min(l);
        let bis = (ab + 1000).min(l);
        Ok(json!({ "zeilen": l, "ab": ab, "eintraege": &st.buch.zeilen[ab..bis] }))
    })
    .await
}

async fn zeitleiste(State(z): State<Zustand>) -> Response {
    let z2 = z.clone();
    let r = tokio::task::spawn_blocking(move || -> Ergebnis<Arc<String>> {
        let st = z2.stand()?;
        if let Some((k, s)) = z2.zeitleiste.lock().unwrap().as_ref()
            && *k == st.kennung
        {
            return Ok(s.clone());
        }
        let s = Arc::new(daten::zeitleiste(&st.buch, &st.modell).to_string());
        *z2.zeitleiste.lock().unwrap() = Some((st.kennung, s.clone()));
        Ok(s)
    })
    .await;
    match r {
        Ok(Ok(s)) => json_antwort(s),
        Ok(Err(e)) => fehler_antwort(StatusCode::INTERNAL_SERVER_ERROR, e.0),
        Err(e) => fehler_antwort(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// SSE: `stand` beim Verbinden und sobald sich das Log ändert, `takt` jede Minute (zeitlicher Verfall).
async fn ereignisse(State(z): State<Zustand>) -> impl IntoResponse {
    let strom =
        futures_util::stream::unfold((z, None::<Kennung>, 0u32), |(z, alt, takt)| async move {
            let mut takt = takt;
            loop {
                let k = z.kennung();
                if alt != Some(k) {
                    let ev = Event::default()
                        .event("stand")
                        .data(json!({ "laenge": k.0 }).to_string());
                    return Some((Ok::<_, std::convert::Infallible>(ev), (z, Some(k), takt)));
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
                takt += 1;
                if takt >= 120 {
                    return Some((Ok(Event::default().event("takt").data("{}")), (z, alt, 0)));
                }
            }
        });
    Sse::new(strom).keep_alive(KeepAlive::default())
}

async fn statisch(req: Request) -> Response {
    let pfad = req.uri().path().trim_start_matches('/');
    let pfad = if pfad.is_empty() { "index.html" } else { pfad };
    match Assets::get(pfad) {
        Some(d) => {
            let cache = if pfad.starts_with("assets/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            };
            (
                [
                    (header::CONTENT_TYPE, d.metadata.mimetype().to_string()),
                    (header::CACHE_CONTROL, cache.to_string()),
                ],
                d.data.into_owned(),
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "nicht gefunden").into_response(),
    }
}
