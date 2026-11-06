//! `underpin serve`: read-only web UI on 127.0.0.1. See docs/dev/SPEC-v0.2a.md.
//! Only GET/HEAD, Host header check against DNS rebinding, strict CSP, no writes, no commands.

pub mod data;
pub mod layout;
pub mod synth;

use crate::store::{DIR, Error, Ledger, Result};
use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use data::Model;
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

/// Length and modification time of the log: the ledger is only reloaded when this changes.
type Stamp = (u64, Option<SystemTime>);

struct Snapshot {
    stamp: Stamp,
    ledger: Ledger,
    model: Model,
}

struct Layout {
    stamp: Stamp,
    pos: Vec<[f32; 3]>,
    group: Vec<u32>,
    groups: Vec<String>,
}

struct Shared {
    root: PathBuf,
    port: u16,
    fixed_now: Option<i64>,
    snapshot: Mutex<Option<Arc<Snapshot>>>,
    layouts: Mutex<HashMap<String, Arc<Layout>>>,
    /// Last x/y per grouping and hash: warm start, so the graph moves little when new records arrive
    positions: Mutex<HashMap<String, HashMap<String, [f32; 2]>>>,
    timeline: Mutex<Option<(Stamp, Arc<String>)>>,
}

type AppState = Arc<Shared>;

const ITER_COLD: usize = 100;
const ITER_WARM: usize = 40;

impl Shared {
    fn now(&self) -> i64 {
        self.fixed_now.unwrap_or_else(crate::time::now_secs)
    }

    fn stamp(&self) -> Stamp {
        match std::fs::metadata(self.root.join(DIR).join("log.jsonl")) {
            Ok(m) => (m.len(), m.modified().ok()),
            Err(_) => (0, None),
        }
    }

    fn snapshot(&self) -> Result<Arc<Snapshot>> {
        let k = self.stamp();
        let mut s = self.snapshot.lock().unwrap();
        if let Some(st) = s.as_ref()
            && st.stamp == k
        {
            return Ok(st.clone());
        }
        let ledger = Ledger::open(&self.root)?;
        let model = Model::new(&ledger);
        let st = Arc::new(Snapshot {
            stamp: k,
            ledger,
            model,
        });
        *s = Some(st.clone());
        Ok(st)
    }

    fn layout(&self, st: &Snapshot, by: &str) -> Arc<Layout> {
        if let Some(l) = self.layouts.lock().unwrap().get(by)
            && l.stamp == st.stamp
        {
            return l.clone();
        }
        let m = &st.model;
        let (group, groups) = m.groups(by);
        let mut all = self.positions.lock().unwrap();
        let old_map = all.entry(by.to_string()).or_default();
        let old: Vec<Option<[f32; 2]>> = m.hashes.iter().map(|h| old_map.get(h).copied()).collect();
        let known = old.iter().filter(|a| a.is_some()).count();
        let iter = if known * 2 >= m.hashes.len() && known > 0 {
            ITER_WARM
        } else {
            ITER_COLD
        };
        let g = layout::Graph {
            level: &m.level,
            edges: &m.edges,
            group: &group,
            seed: &m.seed,
        };
        let pos = layout::layout3d(&g, &old, iter);
        for (h, p) in m.hashes.iter().zip(&pos) {
            old_map.insert(h.clone(), [p[0], p[1]]);
        }
        let l = Arc::new(Layout {
            stamp: st.stamp,
            pos,
            group,
            groups,
        });
        self.layouts
            .lock()
            .unwrap()
            .insert(by.to_string(), l.clone());
        l
    }
}

pub struct Options {
    pub root: PathBuf,
    pub port: u16,
    pub fixed_now: Option<i64>,
}

/// Starts the server and blocks. Prints the address on stdout (tests read it).
pub fn start(o: Options) -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", o.port)).await?;
        let port = listener.local_addr()?.port();
        let state = Arc::new(Shared {
            root: o.root,
            port,
            fixed_now: o.fixed_now,
            snapshot: Mutex::new(None),
            layouts: Mutex::new(HashMap::new()),
            positions: Mutex::new(HashMap::new()),
            timeline: Mutex::new(None),
        });
        println!("underpin serve: http://127.0.0.1:{port}/  (read-only, Ctrl+C stops)");
        use std::io::Write;
        let _ = std::io::stdout().flush();
        axum::serve(listener, router(state))
            .await
            .map_err(|e| Error(e.to_string()))
    })
}

fn router(z: AppState) -> Router {
    Router::new()
        .route("/api/graph", get(graph))
        .route("/api/focus", get(focus))
        .route("/api/node", get(node))
        .route("/api/log", get(log))
        .route("/api/timeline", get(timeline))
        .route("/api/events", get(events))
        .fallback(static_file)
        .layer(middleware::from_fn_with_state(z.clone(), guard))
        .with_state(z)
}

/// Host header against DNS rebinding, only GET/HEAD, security headers on every response.
async fn guard(State(z): State<AppState>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let allowed = [
        format!("127.0.0.1:{}", z.port),
        format!("localhost:{}", z.port),
        format!("[::1]:{}", z.port),
    ];
    let mut r = if !allowed.iter().any(|e| e.eq_ignore_ascii_case(host)) {
        (StatusCode::FORBIDDEN, "host not allowed").into_response()
    } else if req.method() != Method::GET && req.method() != Method::HEAD {
        (StatusCode::METHOD_NOT_ALLOWED, "read-only").into_response()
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

fn json_response(s: Arc<String>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        s.as_ref().clone(),
    )
        .into_response()
}

fn error_response(code: StatusCode, m: impl Into<String>) -> Response {
    (code, axum::Json(json!({ "error": m.into() }))).into_response()
}

/// Computation outside the async threads.
async fn blocking(
    z: AppState,
    f: impl FnOnce(&Shared) -> Result<Value, (StatusCode, String)> + Send + 'static,
) -> Response {
    match tokio::task::spawn_blocking(move || f(&z)).await {
        Ok(Ok(v)) => json_response(Arc::new(v.to_string())),
        Ok(Err((c, m))) => error_response(c, m),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

fn internal(e: Error) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.0)
}

fn snapshot_json(z: &Shared, st: &Snapshot) -> Value {
    json!({
        "lines": st.ledger.entries.len(),
        "observations": st.ledger.observations.len(),
        "now": crate::time::format(z.now()),
        "replay": z.fixed_now.is_some(),
    })
}

/// `#n`, hash or hash prefix (as in the CLI) → node index.
fn node_index(st: &Snapshot, id: &str) -> Result<usize, (StatusCode, String)> {
    let h = st
        .ledger
        .resolve(id.trim())
        .map_err(|e| (StatusCode::NOT_FOUND, e.0))?;
    st.model
        .index
        .get(&h)
        .map(|&i| i as usize)
        .ok_or((StatusCode::NOT_FOUND, format!("no node: {id}")))
}

#[derive(Deserialize)]
struct GraphQ {
    group: Option<String>,
}

async fn graph(State(z): State<AppState>, Query(q): Query<GraphQ>) -> Response {
    let by = q.group.unwrap_or_else(|| "author".into());
    if !["author", "source", "topic"].contains(&by.as_str()) {
        return error_response(StatusCode::BAD_REQUEST, "group: author, source or topic");
    }
    blocking(z, move |z| {
        let st = z.snapshot().map_err(internal)?;
        let l = z.layout(&st, &by);
        let colors = data::colors(
            &st.ledger,
            &st.model,
            st.ledger.entries.len(),
            z.now(),
            true,
        );
        Ok(data::graph_json(
            &st.model,
            &colors,
            &l.pos,
            &l.group,
            &l.groups,
            snapshot_json(z, &st),
        ))
    })
    .await
}

#[derive(Deserialize)]
struct IdQ {
    id: String,
    depth: Option<usize>,
}

async fn focus(State(z): State<AppState>, Query(q): Query<IdQ>) -> Response {
    blocking(z, move |z| {
        let st = z.snapshot().map_err(internal)?;
        let i = node_index(&st, &q.id)?;
        let (nodes, edges) = data::focus(&st.model, i as u32, q.depth.unwrap_or(3).min(12));
        // Evidence directly below its claim (layer 2e-1), not all of it in the bottom layer
        let m = &st.model;
        let mut level: Vec<u32> = nodes.iter().map(|&k| 2 * m.level[k as usize]).collect();
        for &(a, b) in &edges {
            if m.kind[nodes[a as usize] as usize] != "claim" {
                level[a as usize] = level[b as usize] - 1;
            }
        }
        let pos = layout::layout2d(&level, &edges);
        Ok(json!({
            "center": i,
            "nodes": nodes,
            "edges": edges.iter().flat_map(|&(a, b)| [a, b]).collect::<Vec<_>>(),
            "pos": pos.iter().flatten().collect::<Vec<_>>(),
        }))
    })
    .await
}

async fn node(State(z): State<AppState>, Query(q): Query<IdQ>) -> Response {
    blocking(z, move |z| {
        let st = z.snapshot().map_err(internal)?;
        let i = node_index(&st, &q.id)?;
        Ok(data::node_json(&st.ledger, &st.model, i, z.now()))
    })
    .await
}

#[derive(Deserialize)]
struct LogQ {
    from: Option<usize>,
}

async fn log(State(z): State<AppState>, Query(q): Query<LogQ>) -> Response {
    blocking(z, move |z| {
        let st = z.snapshot().map_err(internal)?;
        let l = st.ledger.entries.len();
        let from = q.from.unwrap_or(0).min(l);
        let to = (from + 1000).min(l);
        Ok(json!({ "lines": l, "from": from, "entries": &st.ledger.entries[from..to] }))
    })
    .await
}

async fn timeline(State(z): State<AppState>) -> Response {
    let z2 = z.clone();
    let r = tokio::task::spawn_blocking(move || -> Result<Arc<String>> {
        let st = z2.snapshot()?;
        if let Some((k, s)) = z2.timeline.lock().unwrap().as_ref()
            && *k == st.stamp
        {
            return Ok(s.clone());
        }
        let s = Arc::new(data::timeline(&st.ledger, &st.model).to_string());
        *z2.timeline.lock().unwrap() = Some((st.stamp, s.clone()));
        Ok(s)
    })
    .await;
    match r {
        Ok(Ok(s)) => json_response(s),
        Ok(Err(e)) => error_response(StatusCode::INTERNAL_SERVER_ERROR, e.0),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// SSE: `snapshot` on connect and whenever the log changes, `tick` every minute (time-based expiry).
async fn events(State(z): State<AppState>) -> impl IntoResponse {
    let stream =
        futures_util::stream::unfold((z, None::<Stamp>, 0u32), |(z, old, tick)| async move {
            let mut tick = tick;
            loop {
                let k = z.stamp();
                if old != Some(k) {
                    let ev = Event::default()
                        .event("snapshot")
                        .data(json!({ "length": k.0 }).to_string());
                    return Some((Ok::<_, std::convert::Infallible>(ev), (z, Some(k), tick)));
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
                tick += 1;
                if tick >= 120 {
                    return Some((Ok(Event::default().event("tick").data("{}")), (z, old, 0)));
                }
            }
        });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn static_file(req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match Assets::get(path) {
        Some(d) => {
            let cache = if path.starts_with("assets/") {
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
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}
