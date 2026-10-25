//! Vorversuch v0.2a: Ladezeit, 3D-Layout (Median aus 5 Läufen), warmer Start, Farben, Zeitleiste, JSON-Größe.
//! Aufruf: cargo run --release --example layout_messung -- <buchverzeichnis>

use quipu_ledger::serve::{daten, layout};
use quipu_ledger::store::Buch;
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let verz = std::env::args().nth(1).expect("Buchverzeichnis");
    let t = Instant::now();
    let b = Buch::oeffnen(verz.as_ref()).unwrap();
    let laden = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let m = daten::Modell::neu(&b);
    let modell = t.elapsed().as_secs_f64();
    let (gruppe, gruppen) = m.gruppen("autor");
    let g = layout::Graph {
        ebene: &m.ebene,
        kanten: &m.kanten,
        gruppe: &gruppe,
        saat: &m.saat,
    };
    let mut zeiten = vec![];
    let mut pos = vec![];
    for _ in 0..5 {
        let t = Instant::now();
        pos = layout::layout3d(&g, &[], 100);
        zeiten.push(t.elapsed().as_secs_f64());
    }
    let alt: Vec<Option<[f32; 2]>> = pos.iter().map(|p| Some([p[0], p[1]])).collect();
    let t = Instant::now();
    let warm = layout::layout3d(&g, &alt, 40);
    let t_warm = t.elapsed().as_secs_f64();
    let spanne = pos
        .iter()
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(0.0f32, f32::max);
    let mut bew: Vec<f64> = pos
        .iter()
        .zip(&warm)
        .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() as f64)
        .collect();
    bew.sort_by(f64::total_cmp);
    let (b50, b95, bmax) = (
        bew[bew.len() / 2],
        bew[bew.len() * 95 / 100],
        bew[bew.len() - 1],
    );
    let t = Instant::now();
    let f = daten::farben(
        &b,
        &m,
        b.zeilen.len(),
        quipu_ledger::zeit::jetzt_sekunden(),
        true,
    );
    let t_farben = t.elapsed().as_secs_f64();
    let j = daten::graph_json(&m, &f, &pos, &gruppe, &gruppen, serde_json::Value::Null).to_string();
    let t = Instant::now();
    let zl = daten::zeitleiste(&b, &m).to_string();
    let t_zl = t.elapsed().as_secs_f64();
    let n = m.hashes.len();
    println!(
        "Knoten {n}, Kanten {}, Ebenen bis {}, Gruppen {}",
        m.kanten.len(),
        m.ebene.iter().max().unwrap_or(&0),
        gruppen.len()
    );
    println!("Buch laden {laden:.3} s, Modell {modell:.3} s");
    println!(
        "3D-Layout kalt (100 It.): Median {:.3} s, Läufe {:?}",
        median(zeiten.clone()),
        zeiten.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>()
    );
    let sp = spanne as f64 / 100.0;
    println!(
        "3D-Layout warm (40 It.), gleicher Graph: {t_warm:.3} s, Bewegung in % der Spanne {spanne:.0}: Median {:.2}, p95 {:.2}, max {:.2}",
        b50 / sp,
        b95 / sp,
        bmax / sp
    );
    println!("Farben {t_farben:.3} s, Graph-JSON {} KB", j.len() / 1024);
    println!("Zeitleiste {t_zl:.3} s, {} KB", zl.len() / 1024);
}
