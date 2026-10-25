//! Synthetisches Rückspielbuch für den Vorversuch v0.2a (selbst erzeugte Daten).
//! Aufruf: cargo run --release --example synth_buch -- <verzeichnis> [knoten, Standard 10000]

fn main() {
    let mut args = std::env::args().skip(1);
    let verz = std::path::PathBuf::from(args.next().expect("Verzeichnis"));
    let knoten: usize = args.next().map_or(10_000, |s| s.parse().expect("Zahl"));
    let (o, z) = quipu_ledger::serve::synth::erzeugen(&verz, knoten).expect("erzeugen");
    println!("{}: {o} Objekte, {z} Log-Zeilen", verz.display());
}
