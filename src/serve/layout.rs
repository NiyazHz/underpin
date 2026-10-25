//! Layout serverseitig: 3D nach ForceAtlas2 (Jacomy et al. 2014) mit Barnes-Hut-Octree und Ankerfedern,
//! z fest nach Ebene; 2D als Schichtlayout mit Baryzentrum-Heuristik. Siehe docs/VORGABEN-v0.2a.md §3.

use std::collections::HashMap;

pub struct Graph<'a> {
    /// Ebene je Knoten (Belege 0, Aussagen 1 + größte Ebene ihrer Grundlagen)
    pub ebene: &'a [u32],
    /// Kanten (von, nach) als Knotenindizes
    pub kanten: &'a [(u32, u32)],
    /// Gruppe je Knoten (Index in eine Gruppenliste)
    pub gruppe: &'a [u32],
    /// Deterministischer Startwert je Knoten (aus dem Hash)
    pub saat: &'a [u64],
}

/// Abstand der Ebenen in der Simulation; klein, damit die Abstoßung fast in der Ebene wirkt.
const DZ_SIM: f32 = 2.0;
const THETA: f32 = 1.5;
const KR: f32 = 1.0;
const KA: f32 = 0.05;
const K_ALT: f32 = 2.0;

fn zufall(saat: u64, k: u64) -> f32 {
    // splitmix64
    let mut z = saat ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn gruppen_zentren(g: &Graph) -> Vec<[f32; 2]> {
    let anzahl = g.gruppe.iter().copied().max().map_or(0, |m| m + 1) as usize;
    let n = g.ebene.len().max(1) as f32;
    // Gruppen weit genug auseinander, dass sich ihre Wolken kaum überlappen
    let r = if anzahl > 1 { 4.0 * n.sqrt() } else { 0.0 };
    (0..anzahl)
        .map(|i| {
            let w = std::f32::consts::TAU * i as f32 / anzahl as f32;
            [r * w.cos(), r * w.sin()]
        })
        .collect()
}

/// 3D-Positionen. `alt`: bekannte x/y-Positionen aus einem früheren Lauf (warmer Start, wenig Bewegung).
/// z ist `ebene × dz`, dz so gewählt, dass der Stapel etwa ein Drittel so hoch wie breit ist.
pub fn layout3d(g: &Graph, alt: &[Option<[f32; 2]>], iterationen: usize) -> Vec<[f32; 3]> {
    let n = g.ebene.len();
    if n == 0 {
        return vec![];
    }
    let zentren = gruppen_zentren(g);
    let mut grad = vec![0u32; n];
    let mut nachbarn: Vec<Vec<u32>> = vec![vec![]; n];
    for &(a, b) in g.kanten {
        grad[a as usize] += 1;
        grad[b as usize] += 1;
        nachbarn[a as usize].push(b);
        nachbarn[b as usize].push(a);
    }
    let masse: Vec<f32> = grad.iter().map(|&d| d as f32 + 1.0).collect();
    // Startpositionen: alt, sonst Schwerpunkt bekannter Nachbarn, sonst Gruppenzentrum + Streuung
    let mut pos: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    let mut bekannt = vec![false; n];
    for i in 0..n {
        pos[i][2] = g.ebene[i] as f32 * DZ_SIM;
        if let Some(Some(p)) = alt.get(i) {
            pos[i][0] = p[0];
            pos[i][1] = p[1];
            bekannt[i] = true;
        }
    }
    let streu = (n as f32).sqrt();
    // Indexreihenfolge ist die Log-Reihenfolge, also topologisch: Folgerungen starten bei ihren Grundlagen
    for i in 0..n {
        if bekannt[i] {
            continue;
        }
        let (mut sx, mut sy, mut k) = (0.0, 0.0, 0.0);
        for &j in &nachbarn[i] {
            if bekannt[j as usize] {
                sx += pos[j as usize][0];
                sy += pos[j as usize][1];
                k += 1.0;
            }
        }
        let jx = zufall(g.saat[i], 1) - 0.5;
        let jy = zufall(g.saat[i], 2) - 0.5;
        if k > 0.0 {
            pos[i][0] = sx / k + jx * 4.0;
            pos[i][1] = sy / k + jy * 4.0;
        } else {
            let c = zentren[g.gruppe[i] as usize];
            pos[i][0] = c[0] + jx * streu;
            pos[i][1] = c[1] + jy * streu;
        }
        bekannt[i] = true;
    }
    let anker_alt: Vec<Option<[f32; 2]>> = (0..n).map(|i| alt.get(i).copied().flatten()).collect();

    let mut kraft_vorher = vec![[0.0f32; 2]; n];
    let mut kraft = vec![[0.0f32; 2]; n];
    let mut tempo = 1.0f32;
    let threads = std::thread::available_parallelism()
        .map_or(1, |t| t.get())
        .min(8);
    for _ in 0..iterationen {
        let baum = Octree::bauen(&pos, &masse);
        // Abstoßung parallel
        let stueck = n.div_ceil(threads);
        std::thread::scope(|s| {
            for (t, teil) in kraft.chunks_mut(stueck).enumerate() {
                let (baum, pos, masse) = (&baum, &pos, &masse);
                s.spawn(move || {
                    let mut stapel = Vec::with_capacity(256);
                    for (k, f) in teil.iter_mut().enumerate() {
                        let i = t * stueck + k;
                        *f = baum.abstossung(i, pos[i], masse[i], &mut stapel);
                    }
                });
            }
        });
        // Anziehung entlang der Kanten (linear), Anker zum Gruppenzentrum und zur alten Position
        for &(a, b) in g.kanten {
            let (a, b) = (a as usize, b as usize);
            let dx = pos[b][0] - pos[a][0];
            let dy = pos[b][1] - pos[a][1];
            kraft[a][0] += dx;
            kraft[a][1] += dy;
            kraft[b][0] -= dx;
            kraft[b][1] -= dy;
        }
        for i in 0..n {
            let c = zentren[g.gruppe[i] as usize];
            kraft[i][0] += KA * masse[i] * (c[0] - pos[i][0]);
            kraft[i][1] += KA * masse[i] * (c[1] - pos[i][1]);
            if let Some(p) = anker_alt[i] {
                kraft[i][0] += K_ALT * masse[i] * (p[0] - pos[i][0]);
                kraft[i][1] += K_ALT * masse[i] * (p[1] - pos[i][1]);
            }
        }
        // Adaptive Geschwindigkeit nach ForceAtlas2 (swing/traction)
        let (mut swing, mut traktion) = (0.0f32, 0.0f32);
        let mut swing_i = vec![0.0f32; n];
        for i in 0..n {
            let s = ((kraft[i][0] - kraft_vorher[i][0]).powi(2)
                + (kraft[i][1] - kraft_vorher[i][1]).powi(2))
            .sqrt();
            let t = ((kraft[i][0] + kraft_vorher[i][0]).powi(2)
                + (kraft[i][1] + kraft_vorher[i][1]).powi(2))
            .sqrt()
                / 2.0;
            swing_i[i] = s;
            swing += masse[i] * s;
            traktion += masse[i] * t;
        }
        let toleranz = if n > 5000 { 10.0 } else { 1.0 };
        let ziel = if swing > 0.0 {
            toleranz * traktion / swing
        } else {
            tempo
        };
        tempo += (ziel - tempo).min(0.5 * tempo);
        for i in 0..n {
            let f = (kraft[i][0].powi(2) + kraft[i][1].powi(2)).sqrt();
            let mut s = 0.1 * tempo / (1.0 + tempo * swing_i[i].sqrt());
            if f > 0.0 {
                s = s.min(10.0 / f);
            }
            pos[i][0] += kraft[i][0] * s;
            pos[i][1] += kraft[i][1] * s;
        }
        std::mem::swap(&mut kraft, &mut kraft_vorher);
    }
    // Anzeige-z: Stapelhöhe etwa ein Drittel der Breite
    let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in &pos {
        for k in 0..2 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let breite = (max[0] - min[0]).max(max[1] - min[1]).max(1.0);
    let ebenen = g.ebene.iter().copied().max().unwrap_or(0).max(1) as f32;
    let dz = 0.33 * breite / ebenen;
    for (i, p) in pos.iter_mut().enumerate() {
        p[2] = g.ebene[i] as f32 * dz;
    }
    pos
}

struct Zelle {
    mitte: [f32; 3],
    halb: f32,
    masse: f32,
    schwer: [f32; 3],
    /// Erstes Kind (8 aufeinanderfolgende Zellen) oder 0
    kinder: u32,
    /// Knoten in einem Blatt, sonst u32::MAX; mehrere Knoten am gleichen Ort bleiben gesammelt
    koerper: u32,
}

struct Octree {
    zellen: Vec<Zelle>,
}

impl Octree {
    fn bauen(pos: &[[f32; 3]], masse: &[f32]) -> Octree {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in pos {
            for ((lo, hi), x) in min.iter_mut().zip(max.iter_mut()).zip(p) {
                *lo = lo.min(*x);
                *hi = hi.max(*x);
            }
        }
        let halb = (0..3).map(|k| max[k] - min[k]).fold(1.0f32, f32::max) / 2.0 + 1e-3;
        let mitte = [
            (min[0] + max[0]) / 2.0,
            (min[1] + max[1]) / 2.0,
            (min[2] + max[2]) / 2.0,
        ];
        let mut t = Octree {
            zellen: Vec::with_capacity(pos.len() * 2),
        };
        t.zellen.push(Zelle {
            mitte,
            halb,
            masse: 0.0,
            schwer: [0.0; 3],
            kinder: 0,
            koerper: u32::MAX,
        });
        for i in 0..pos.len() {
            t.einfuegen(0, i as u32, pos, masse, 0);
        }
        t
    }

    fn einfuegen(&mut self, z: usize, i: u32, pos: &[[f32; 3]], masse: &[f32], tiefe: u32) {
        let p = pos[i as usize];
        let m = masse[i as usize];
        let c = &mut self.zellen[z];
        let neu = c.masse + m;
        let alt_masse = c.masse;
        for (s, x) in c.schwer.iter_mut().zip(p) {
            *s = (*s * alt_masse + x * m) / neu;
        }
        let war_leer = c.masse == 0.0;
        c.masse = neu;
        if c.kinder == 0 {
            if war_leer {
                c.koerper = i;
                return;
            }
            if tiefe > 20 {
                c.koerper = u32::MAX; // gleicher Ort: Sammelblatt
                return;
            }
            let alt = c.koerper;
            c.koerper = u32::MAX;
            self.teilen(z);
            if alt != u32::MAX {
                let kz = self.kind(z, pos[alt as usize]);
                self.einfuegen(kz, alt, pos, masse, tiefe + 1);
            }
        }
        let kz = self.kind(z, p);
        self.einfuegen(kz, i, pos, masse, tiefe + 1);
    }

    fn teilen(&mut self, z: usize) {
        let (m, h) = (self.zellen[z].mitte, self.zellen[z].halb / 2.0);
        let erstes = self.zellen.len() as u32;
        for k in 0..8 {
            let d = |bit: usize| if k & bit != 0 { h } else { -h };
            self.zellen.push(Zelle {
                mitte: [m[0] + d(1), m[1] + d(2), m[2] + d(4)],
                halb: h,
                masse: 0.0,
                schwer: [0.0; 3],
                kinder: 0,
                koerper: u32::MAX,
            });
        }
        self.zellen[z].kinder = erstes;
    }

    fn kind(&self, z: usize, p: [f32; 3]) -> usize {
        let c = &self.zellen[z];
        let mut k = 0;
        if p[0] >= c.mitte[0] {
            k |= 1;
        }
        if p[1] >= c.mitte[1] {
            k |= 2;
        }
        if p[2] >= c.mitte[2] {
            k |= 4;
        }
        c.kinder as usize + k
    }

    /// Abstoßung (Grad+1)(Grad+1)/d auf Knoten i, nur x/y (z ist fest).
    fn abstossung(&self, i: usize, p: [f32; 3], m: f32, stapel: &mut Vec<u32>) -> [f32; 2] {
        let mut f = [0.0f32; 2];
        stapel.clear();
        stapel.push(0);
        while let Some(z) = stapel.pop() {
            let c = &self.zellen[z as usize];
            if c.masse == 0.0 || c.koerper == i as u32 {
                continue;
            }
            let d = [p[0] - c.schwer[0], p[1] - c.schwer[1], p[2] - c.schwer[2]];
            let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let blatt = c.kinder == 0;
            if blatt || (2.0 * c.halb) * (2.0 * c.halb) < THETA * THETA * d2 {
                let mut masse = c.masse;
                if blatt && c.koerper == u32::MAX {
                    // Sammelblatt mit i darin: eigene Masse abziehen
                    let innen = (0..3).all(|k| (p[k] - c.mitte[k]).abs() <= c.halb);
                    if innen {
                        masse -= m;
                    }
                }
                if masse <= 0.0 {
                    continue;
                }
                let d2 = d2.max(0.01);
                let s = KR * m * masse / d2;
                f[0] += d[0] * s;
                f[1] += d[1] * s;
            } else {
                for k in c.kinder..c.kinder + 8 {
                    if self.zellen[k as usize].masse > 0.0 {
                        stapel.push(k);
                    }
                }
            }
        }
        f
    }
}

/// 2D-Schichtlayout für einen Teilgraphen: Ebenen werden zu aufeinanderfolgenden Schichten verdichtet,
/// die Reihenfolge in der Schicht nach Baryzentrum (je 4 Durchläufe auf und ab). Rückgabe [x, y], y = Schicht.
pub fn layout2d(ebene: &[u32], kanten: &[(u32, u32)]) -> Vec<[f32; 2]> {
    let n = ebene.len();
    let mut stufen: Vec<u32> = ebene.to_vec();
    stufen.sort_unstable();
    stufen.dedup();
    let rang: HashMap<u32, usize> = stufen.iter().enumerate().map(|(i, &e)| (e, i)).collect();
    let schicht: Vec<usize> = ebene.iter().map(|e| rang[e]).collect();
    let mut schichten: Vec<Vec<usize>> = vec![vec![]; stufen.len()];
    for i in 0..n {
        schichten[schicht[i]].push(i);
    }
    let mut unten: Vec<Vec<usize>> = vec![vec![]; n];
    let mut oben: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in kanten {
        unten[b as usize].push(a as usize);
        oben[a as usize].push(b as usize);
    }
    let mut ort = vec![0.0f32; n];
    let setze = |schichten: &Vec<Vec<usize>>, ort: &mut Vec<f32>| {
        for s in schichten {
            for (k, &i) in s.iter().enumerate() {
                ort[i] = k as f32 - (s.len() as f32 - 1.0) / 2.0;
            }
        }
    };
    setze(&schichten, &mut ort);
    for durchlauf in 0..8 {
        let aufwaerts = durchlauf % 2 == 0;
        let reihe: Vec<usize> = if aufwaerts {
            (1..schichten.len()).collect()
        } else {
            (0..schichten.len().saturating_sub(1)).rev().collect()
        };
        for s in reihe {
            let mut schluessel: Vec<(f32, usize)> = schichten[s]
                .iter()
                .map(|&i| {
                    let nb = if aufwaerts { &unten[i] } else { &oben[i] };
                    let b = if nb.is_empty() {
                        ort[i]
                    } else {
                        nb.iter().map(|&j| ort[j]).sum::<f32>() / nb.len() as f32
                    };
                    (b, i)
                })
                .collect();
            schluessel.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            schichten[s] = schluessel.into_iter().map(|(_, i)| i).collect();
            let len = schichten[s].len() as f32;
            for (k, &i) in schichten[s].iter().enumerate() {
                ort[i] = k as f32 - (len - 1.0) / 2.0;
            }
        }
    }
    (0..n).map(|i| [ort[i], schicht[i] as f32]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Kette = (Vec<u32>, Vec<(u32, u32)>, Vec<u32>, Vec<u64>);

    fn kette(n: usize) -> Kette {
        let ebene = (0..n as u32).map(|i| i % 4).collect();
        let kanten = (1..n as u32).map(|i| (i - 1, i)).collect();
        (ebene, kanten, vec![0; n], (0..n as u64).collect())
    }

    #[test]
    fn deterministisch_und_endlich() {
        let (e, k, g, s) = kette(200);
        let gr = Graph {
            ebene: &e,
            kanten: &k,
            gruppe: &g,
            saat: &s,
        };
        let a = layout3d(&gr, &[], 50);
        let b = layout3d(&gr, &[], 50);
        assert_eq!(a, b);
        assert!(a.iter().all(|p| p.iter().all(|x| x.is_finite())));
        // z folgt der Ebene
        assert!(a[3][2] > a[2][2] && a[4][2] == a[0][2]);
    }

    #[test]
    fn warmer_start_bewegt_wenig() {
        let (e, k, g, s) = kette(300);
        let gr = Graph {
            ebene: &e,
            kanten: &k,
            gruppe: &g,
            saat: &s,
        };
        let a = layout3d(&gr, &[], 150);
        let alt: Vec<Option<[f32; 2]>> = a.iter().map(|p| Some([p[0], p[1]])).collect();
        let b = layout3d(&gr, &alt, 30);
        let spanne = a
            .iter()
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(0.0, f32::max);
        let bewegung = a
            .iter()
            .zip(&b)
            .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
            .fold(0.0, f32::max);
        assert!(bewegung < 0.1 * spanne, "{bewegung} bei Spanne {spanne}");
    }

    #[test]
    fn schichten_2d() {
        let p = layout2d(&[0, 0, 1, 3], &[(0, 2), (1, 2), (2, 3)]);
        assert_eq!(p[3][1], 2.0, "Ebene 3 wird zu Schicht 2 verdichtet");
        assert_eq!(p[2][0], 0.0);
    }
}
