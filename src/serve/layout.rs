//! Server-side layout: 3D after ForceAtlas2 (Jacomy et al. 2014) with a Barnes-Hut octree and anchor springs,
//! z fixed by level; 2D as a layered layout with the barycenter heuristic. See docs/dev/SPEC-v0.2a.md §3.

use std::collections::HashMap;

pub struct Graph<'a> {
    /// Level per node (evidence 0, claims 1 + highest level of their premises)
    pub level: &'a [u32],
    /// Edges (from, to) as node indices
    pub edges: &'a [(u32, u32)],
    /// Group per node (index into a list of groups)
    pub group: &'a [u32],
    /// Deterministic seed per node (from the hash)
    pub seed: &'a [u64],
}

/// Distance between levels in the simulation; small, so repulsion acts almost within the plane.
const DZ_SIM: f32 = 2.0;
const THETA: f32 = 1.5;
const KR: f32 = 1.0;
const KA: f32 = 0.05;
const K_OLD: f32 = 2.0;

fn random(seed: u64, k: u64) -> f32 {
    // splitmix64
    let mut z = seed ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn group_centers(g: &Graph) -> Vec<[f32; 2]> {
    let count = g.group.iter().copied().max().map_or(0, |m| m + 1) as usize;
    let n = g.level.len().max(1) as f32;
    // Groups far enough apart that their clouds barely overlap
    let r = if count > 1 { 4.0 * n.sqrt() } else { 0.0 };
    (0..count)
        .map(|i| {
            let w = std::f32::consts::TAU * i as f32 / count as f32;
            [r * w.cos(), r * w.sin()]
        })
        .collect()
}

/// 3D positions. `old`: known x/y positions from an earlier run (warm start, little movement).
/// z is `level × dz`, with dz chosen so the stack is about a third as high as it is wide.
pub fn layout3d(g: &Graph, old: &[Option<[f32; 2]>], iterations: usize) -> Vec<[f32; 3]> {
    let n = g.level.len();
    if n == 0 {
        return vec![];
    }
    let centers = group_centers(g);
    let mut degree = vec![0u32; n];
    let mut neighbors: Vec<Vec<u32>> = vec![vec![]; n];
    for &(a, b) in g.edges {
        degree[a as usize] += 1;
        degree[b as usize] += 1;
        neighbors[a as usize].push(b);
        neighbors[b as usize].push(a);
    }
    let mass: Vec<f32> = degree.iter().map(|&d| d as f32 + 1.0).collect();
    // Start positions: old, else centroid of known neighbors, else group center + scatter
    let mut pos: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    let mut known = vec![false; n];
    for i in 0..n {
        pos[i][2] = g.level[i] as f32 * DZ_SIM;
        if let Some(Some(p)) = old.get(i) {
            pos[i][0] = p[0];
            pos[i][1] = p[1];
            known[i] = true;
        }
    }
    let scatter = (n as f32).sqrt();
    // Index order is log order, hence topological: conclusions start at their premises
    for i in 0..n {
        if known[i] {
            continue;
        }
        let (mut sx, mut sy, mut k) = (0.0, 0.0, 0.0);
        for &j in &neighbors[i] {
            if known[j as usize] {
                sx += pos[j as usize][0];
                sy += pos[j as usize][1];
                k += 1.0;
            }
        }
        let jx = random(g.seed[i], 1) - 0.5;
        let jy = random(g.seed[i], 2) - 0.5;
        if k > 0.0 {
            pos[i][0] = sx / k + jx * 4.0;
            pos[i][1] = sy / k + jy * 4.0;
        } else {
            let c = centers[g.group[i] as usize];
            pos[i][0] = c[0] + jx * scatter;
            pos[i][1] = c[1] + jy * scatter;
        }
        known[i] = true;
    }
    let anchor_old: Vec<Option<[f32; 2]>> = (0..n).map(|i| old.get(i).copied().flatten()).collect();

    let mut force_prev = vec![[0.0f32; 2]; n];
    let mut force = vec![[0.0f32; 2]; n];
    let mut speed = 1.0f32;
    let threads = std::thread::available_parallelism()
        .map_or(1, |t| t.get())
        .min(8);
    for _ in 0..iterations {
        let tree = Octree::build(&pos, &mass);
        // Repulsion in parallel
        let chunk = n.div_ceil(threads);
        std::thread::scope(|s| {
            for (t, part) in force.chunks_mut(chunk).enumerate() {
                let (tree, pos, mass) = (&tree, &pos, &mass);
                s.spawn(move || {
                    let mut stack = Vec::with_capacity(256);
                    for (k, f) in part.iter_mut().enumerate() {
                        let i = t * chunk + k;
                        *f = tree.repulsion(i, pos[i], mass[i], &mut stack);
                    }
                });
            }
        });
        // Attraction along the edges (linear), anchors to the group center and to the old position
        for &(a, b) in g.edges {
            let (a, b) = (a as usize, b as usize);
            let dx = pos[b][0] - pos[a][0];
            let dy = pos[b][1] - pos[a][1];
            force[a][0] += dx;
            force[a][1] += dy;
            force[b][0] -= dx;
            force[b][1] -= dy;
        }
        for i in 0..n {
            let c = centers[g.group[i] as usize];
            force[i][0] += KA * mass[i] * (c[0] - pos[i][0]);
            force[i][1] += KA * mass[i] * (c[1] - pos[i][1]);
            if let Some(p) = anchor_old[i] {
                force[i][0] += K_OLD * mass[i] * (p[0] - pos[i][0]);
                force[i][1] += K_OLD * mass[i] * (p[1] - pos[i][1]);
            }
        }
        // Adaptive speed after ForceAtlas2 (swing/traction)
        let (mut swing, mut traction) = (0.0f32, 0.0f32);
        let mut swing_i = vec![0.0f32; n];
        for i in 0..n {
            let s = ((force[i][0] - force_prev[i][0]).powi(2)
                + (force[i][1] - force_prev[i][1]).powi(2))
            .sqrt();
            let t = ((force[i][0] + force_prev[i][0]).powi(2)
                + (force[i][1] + force_prev[i][1]).powi(2))
            .sqrt()
                / 2.0;
            swing_i[i] = s;
            swing += mass[i] * s;
            traction += mass[i] * t;
        }
        let tolerance = if n > 5000 { 10.0 } else { 1.0 };
        let target = if swing > 0.0 {
            tolerance * traction / swing
        } else {
            speed
        };
        speed += (target - speed).min(0.5 * speed);
        for i in 0..n {
            let f = (force[i][0].powi(2) + force[i][1].powi(2)).sqrt();
            let mut s = 0.1 * speed / (1.0 + speed * swing_i[i].sqrt());
            if f > 0.0 {
                s = s.min(10.0 / f);
            }
            pos[i][0] += force[i][0] * s;
            pos[i][1] += force[i][1] * s;
        }
        std::mem::swap(&mut force, &mut force_prev);
    }
    // Display z: stack height about a third of the width
    let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in &pos {
        for k in 0..2 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let width = (max[0] - min[0]).max(max[1] - min[1]).max(1.0);
    let levels = g.level.iter().copied().max().unwrap_or(0).max(1) as f32;
    let dz = 0.33 * width / levels;
    for (i, p) in pos.iter_mut().enumerate() {
        p[2] = g.level[i] as f32 * dz;
    }
    pos
}

struct Cell {
    center: [f32; 3],
    half: f32,
    mass: f32,
    centroid: [f32; 3],
    /// First child (8 consecutive cells) or 0
    children: u32,
    /// Node in a leaf, else u32::MAX; several nodes at the same place stay collected
    body: u32,
}

struct Octree {
    cells: Vec<Cell>,
}

impl Octree {
    fn build(pos: &[[f32; 3]], mass: &[f32]) -> Octree {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in pos {
            for ((lo, hi), x) in min.iter_mut().zip(max.iter_mut()).zip(p) {
                *lo = lo.min(*x);
                *hi = hi.max(*x);
            }
        }
        let half = (0..3).map(|k| max[k] - min[k]).fold(1.0f32, f32::max) / 2.0 + 1e-3;
        let center = [
            (min[0] + max[0]) / 2.0,
            (min[1] + max[1]) / 2.0,
            (min[2] + max[2]) / 2.0,
        ];
        let mut t = Octree {
            cells: Vec::with_capacity(pos.len() * 2),
        };
        t.cells.push(Cell {
            center,
            half,
            mass: 0.0,
            centroid: [0.0; 3],
            children: 0,
            body: u32::MAX,
        });
        for i in 0..pos.len() {
            t.insert(0, i as u32, pos, mass, 0);
        }
        t
    }

    fn insert(&mut self, z: usize, i: u32, pos: &[[f32; 3]], mass: &[f32], depth: u32) {
        let p = pos[i as usize];
        let m = mass[i as usize];
        let c = &mut self.cells[z];
        let new = c.mass + m;
        let old_mass = c.mass;
        for (s, x) in c.centroid.iter_mut().zip(p) {
            *s = (*s * old_mass + x * m) / new;
        }
        let was_empty = c.mass == 0.0;
        c.mass = new;
        if c.children == 0 {
            if was_empty {
                c.body = i;
                return;
            }
            if depth > 20 {
                c.body = u32::MAX; // same place: collecting leaf
                return;
            }
            let old = c.body;
            c.body = u32::MAX;
            self.split(z);
            if old != u32::MAX {
                let kz = self.child(z, pos[old as usize]);
                self.insert(kz, old, pos, mass, depth + 1);
            }
        }
        let kz = self.child(z, p);
        self.insert(kz, i, pos, mass, depth + 1);
    }

    fn split(&mut self, z: usize) {
        let (m, h) = (self.cells[z].center, self.cells[z].half / 2.0);
        let first = self.cells.len() as u32;
        for k in 0..8 {
            let d = |bit: usize| if k & bit != 0 { h } else { -h };
            self.cells.push(Cell {
                center: [m[0] + d(1), m[1] + d(2), m[2] + d(4)],
                half: h,
                mass: 0.0,
                centroid: [0.0; 3],
                children: 0,
                body: u32::MAX,
            });
        }
        self.cells[z].children = first;
    }

    fn child(&self, z: usize, p: [f32; 3]) -> usize {
        let c = &self.cells[z];
        let mut k = 0;
        if p[0] >= c.center[0] {
            k |= 1;
        }
        if p[1] >= c.center[1] {
            k |= 2;
        }
        if p[2] >= c.center[2] {
            k |= 4;
        }
        c.children as usize + k
    }

    /// Repulsion (degree+1)(degree+1)/d on node i, x/y only (z is fixed).
    fn repulsion(&self, i: usize, p: [f32; 3], m: f32, stack: &mut Vec<u32>) -> [f32; 2] {
        let mut f = [0.0f32; 2];
        stack.clear();
        stack.push(0);
        while let Some(z) = stack.pop() {
            let c = &self.cells[z as usize];
            if c.mass == 0.0 || c.body == i as u32 {
                continue;
            }
            let d = [
                p[0] - c.centroid[0],
                p[1] - c.centroid[1],
                p[2] - c.centroid[2],
            ];
            let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let leaf = c.children == 0;
            if leaf || (2.0 * c.half) * (2.0 * c.half) < THETA * THETA * d2 {
                let mut mass = c.mass;
                if leaf && c.body == u32::MAX {
                    // Collecting leaf with i inside: subtract its own mass
                    let inside = (0..3).all(|k| (p[k] - c.center[k]).abs() <= c.half);
                    if inside {
                        mass -= m;
                    }
                }
                if mass <= 0.0 {
                    continue;
                }
                let d2 = d2.max(0.01);
                let s = KR * m * mass / d2;
                f[0] += d[0] * s;
                f[1] += d[1] * s;
            } else {
                for k in c.children..c.children + 8 {
                    if self.cells[k as usize].mass > 0.0 {
                        stack.push(k);
                    }
                }
            }
        }
        f
    }
}

/// 2D layered layout for a subgraph: levels are condensed into consecutive layers,
/// the order within a layer by barycenter (4 sweeps each up and down). Returns [x, y], y = layer.
pub fn layout2d(level: &[u32], edges: &[(u32, u32)]) -> Vec<[f32; 2]> {
    let n = level.len();
    let mut steps: Vec<u32> = level.to_vec();
    steps.sort_unstable();
    steps.dedup();
    let rank: HashMap<u32, usize> = steps.iter().enumerate().map(|(i, &e)| (e, i)).collect();
    let layer: Vec<usize> = level.iter().map(|e| rank[e]).collect();
    let mut layers: Vec<Vec<usize>> = vec![vec![]; steps.len()];
    for i in 0..n {
        layers[layer[i]].push(i);
    }
    let mut down: Vec<Vec<usize>> = vec![vec![]; n];
    let mut up: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in edges {
        down[b as usize].push(a as usize);
        up[a as usize].push(b as usize);
    }
    let mut place = vec![0.0f32; n];
    let set = |layers: &Vec<Vec<usize>>, place: &mut Vec<f32>| {
        for s in layers {
            for (k, &i) in s.iter().enumerate() {
                place[i] = k as f32 - (s.len() as f32 - 1.0) / 2.0;
            }
        }
    };
    set(&layers, &mut place);
    for sweep in 0..8 {
        let upward = sweep % 2 == 0;
        let order: Vec<usize> = if upward {
            (1..layers.len()).collect()
        } else {
            (0..layers.len().saturating_sub(1)).rev().collect()
        };
        for s in order {
            let mut keys: Vec<(f32, usize)> = layers[s]
                .iter()
                .map(|&i| {
                    let nb = if upward { &down[i] } else { &up[i] };
                    let b = if nb.is_empty() {
                        place[i]
                    } else {
                        nb.iter().map(|&j| place[j]).sum::<f32>() / nb.len() as f32
                    };
                    (b, i)
                })
                .collect();
            keys.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            layers[s] = keys.into_iter().map(|(_, i)| i).collect();
            let len = layers[s].len() as f32;
            for (k, &i) in layers[s].iter().enumerate() {
                place[i] = k as f32 - (len - 1.0) / 2.0;
            }
        }
    }
    (0..n).map(|i| [place[i], layer[i] as f32]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Chain = (Vec<u32>, Vec<(u32, u32)>, Vec<u32>, Vec<u64>);

    fn chain(n: usize) -> Chain {
        let level = (0..n as u32).map(|i| i % 4).collect();
        let edges = (1..n as u32).map(|i| (i - 1, i)).collect();
        (level, edges, vec![0; n], (0..n as u64).collect())
    }

    #[test]
    fn deterministic_and_finite() {
        let (e, k, g, s) = chain(200);
        let gr = Graph {
            level: &e,
            edges: &k,
            group: &g,
            seed: &s,
        };
        let a = layout3d(&gr, &[], 50);
        let b = layout3d(&gr, &[], 50);
        assert_eq!(a, b);
        assert!(a.iter().all(|p| p.iter().all(|x| x.is_finite())));
        // z follows the level
        assert!(a[3][2] > a[2][2] && a[4][2] == a[0][2]);
    }

    #[test]
    fn warm_start_moves_little() {
        let (e, k, g, s) = chain(300);
        let gr = Graph {
            level: &e,
            edges: &k,
            group: &g,
            seed: &s,
        };
        let a = layout3d(&gr, &[], 150);
        let old: Vec<Option<[f32; 2]>> = a.iter().map(|p| Some([p[0], p[1]])).collect();
        let b = layout3d(&gr, &old, 30);
        let span = a
            .iter()
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(0.0, f32::max);
        let movement = a
            .iter()
            .zip(&b)
            .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
            .fold(0.0, f32::max);
        assert!(movement < 0.1 * span, "{movement} at span {span}");
    }

    #[test]
    fn layers_2d() {
        let p = layout2d(&[0, 0, 1, 3], &[(0, 2), (1, 2), (2, 3)]);
        assert_eq!(p[3][1], 2.0, "level 3 is condensed to layer 2");
        assert_eq!(p[2][0], 0.0);
    }
}
