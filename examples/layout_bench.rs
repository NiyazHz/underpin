//! v0.2a pilot: load time, 3D layout (median of 5 runs), warm start, colors, timeline, JSON size.
//! Usage: cargo run --release --example layout_bench -- <ledger directory>

use quipu_ledger::serve::{data, layout};
use quipu_ledger::store::Ledger;
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let dir = std::env::args().nth(1).expect("ledger directory");
    let t = Instant::now();
    let b = Ledger::open(dir.as_ref()).unwrap();
    let load = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let m = data::Model::new(&b);
    let model = t.elapsed().as_secs_f64();
    let (group, groups) = m.groups("author");
    let g = layout::Graph {
        level: &m.level,
        edges: &m.edges,
        group: &group,
        seed: &m.seed,
    };
    let mut times = vec![];
    let mut pos = vec![];
    for _ in 0..5 {
        let t = Instant::now();
        pos = layout::layout3d(&g, &[], 100);
        times.push(t.elapsed().as_secs_f64());
    }
    let old: Vec<Option<[f32; 2]>> = pos.iter().map(|p| Some([p[0], p[1]])).collect();
    let t = Instant::now();
    let warm = layout::layout3d(&g, &old, 40);
    let t_warm = t.elapsed().as_secs_f64();
    let span = pos
        .iter()
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(0.0f32, f32::max);
    let mut mv: Vec<f64> = pos
        .iter()
        .zip(&warm)
        .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() as f64)
        .collect();
    mv.sort_by(f64::total_cmp);
    let (m50, m95, mmax) = (mv[mv.len() / 2], mv[mv.len() * 95 / 100], mv[mv.len() - 1]);
    let t = Instant::now();
    let f = data::colors(
        &b,
        &m,
        b.entries.len(),
        quipu_ledger::time::now_secs(),
        true,
    );
    let t_colors = t.elapsed().as_secs_f64();
    let j = data::graph_json(&m, &f, &pos, &group, &groups, serde_json::Value::Null).to_string();
    let t = Instant::now();
    let tl = data::timeline(&b, &m).to_string();
    let t_tl = t.elapsed().as_secs_f64();
    let n = m.hashes.len();
    println!(
        "nodes {n}, edges {}, levels up to {}, groups {}",
        m.edges.len(),
        m.level.iter().max().unwrap_or(&0),
        groups.len()
    );
    println!("load ledger {load:.3} s, model {model:.3} s");
    println!(
        "3D layout cold (100 it.): median {:.3} s, runs {:?}",
        median(times.clone()),
        times.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>()
    );
    let sp = span as f64 / 100.0;
    println!(
        "3D layout warm (40 it.), same graph: {t_warm:.3} s, movement in % of span {span:.0}: median {:.2}, p95 {:.2}, max {:.2}",
        m50 / sp,
        m95 / sp,
        mmax / sp
    );
    println!("colors {t_colors:.3} s, graph JSON {} KB", j.len() / 1024);
    println!("timeline {t_tl:.3} s, {} KB", tl.len() / 1024);
}
