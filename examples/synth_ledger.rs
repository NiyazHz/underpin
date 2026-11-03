//! Synthetic replay ledger for the v0.2a pilot (self-generated data).
//! Usage: cargo run --release --example synth_ledger -- <directory> [nodes, default 10000]

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("directory"));
    let nodes: usize = args.next().map_or(10_000, |s| s.parse().expect("number"));
    let (o, z) = quipu_ledger::serve::synth::generate(&dir, nodes).expect("generate");
    println!("{}: {o} objects, {z} log lines", dir.display());
}
