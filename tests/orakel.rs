//! Property-Test: Die handgeschriebene Auswertung (eval.rs) stimmt mit den Datalog-Regeln
//! aus docs/VORGABEN-v0.1.md §3 überein, ausgeführt von `ascent` als Orakel.

use ascent::ascent;
use proptest::prelude::*;
use quipu_ledger::eval::{Eingabe, Rot, auswerten};

ascent! {
    struct Orakel;
    relation aussage(u32);
    relation beruht_auf(u32, u32);
    relation beleg(u32, u32);
    relation storno(u32);
    relation fehl(u32);
    relation verfallen(u32);

    relation aktiv_beleg(u32, u32);
    relation hat_aktiven_beleg(u32);
    relation storniert(u32);
    relation widerlegt(u32);
    relation rot(u32);
    relation faellig(u32);
    relation unbelegt(u32);
    relation problem(u32);
    relation gefaehrdet(u32);

    aktiv_beleg(a, b) <-- beleg(a, b), !storno(b);
    hat_aktiven_beleg(a) <-- aktiv_beleg(a, _);
    storniert(a) <-- aussage(a), storno(a);
    widerlegt(a) <-- aktiv_beleg(a, b), fehl(b), !storno(a);
    rot(a) <-- storniert(a);
    rot(a) <-- widerlegt(a);
    faellig(a) <-- aktiv_beleg(a, b), verfallen(b), !rot(a);
    unbelegt(a) <-- aussage(a), !hat_aktiven_beleg(a), !rot(a);
    problem(a) <-- rot(a);
    problem(a) <-- faellig(a);
    problem(a) <-- unbelegt(a);
    problem(a) <-- gefaehrdet(a);
    gefaehrdet(a) <-- beruht_auf(a, g), problem(g), !rot(a);
}

#[derive(Debug, Clone)]
struct Fall {
    /// je Aussage: Grundlagen (Indizes kleinerer Aussagen), storniert?
    aussagen: Vec<(Vec<usize>, bool)>,
    /// je Beleg: Aussage, storniert, letzte Prüfung fehl, verfallen
    belege: Vec<(usize, bool, bool, bool)>,
}

fn fall() -> impl Strategy<Value = Fall> {
    (1usize..300).prop_flat_map(|n| {
        let aussagen = (0..n)
            .map(|i| {
                (
                    proptest::collection::vec(0..i.max(1), if i == 0 { 0..1 } else { 0..4 }),
                    proptest::bool::weighted(0.05),
                )
            })
            .collect::<Vec<_>>();
        let belege = proptest::collection::vec(
            (
                0..n,
                proptest::bool::weighted(0.05),
                proptest::bool::weighted(0.08),
                proptest::bool::weighted(0.1),
            ),
            0..(2 * n),
        );
        (aussagen, belege).prop_map(|(aussagen, belege)| Fall { aussagen, belege })
    })
}

fn id_a(i: usize) -> String {
    format!("a{i}")
}
fn id_b(i: usize) -> String {
    format!("b{i}")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]
    #[test]
    fn handauswertung_gleich_orakel(f in fall()) {
        // Erste Aussage hat keine Grundlagen; Indizes sind immer kleiner als die eigene Position
        let mut e = Eingabe::default();
        let mut o = Orakel::default();
        let b_off = f.aussagen.len() as u32;
        for (i, (g, s)) in f.aussagen.iter().enumerate() {
            let g: Vec<usize> = g.iter().copied().filter(|&x| x < i).collect();
            e.aussagen.push((id_a(i), g.iter().map(|&x| id_a(x)).collect()));
            o.aussage.push((i as u32,));
            for &x in &g {
                o.beruht_auf.push((i as u32, x as u32));
            }
            if *s {
                e.storniert.insert(id_a(i));
                o.storno.push((i as u32,));
            }
        }
        for (j, &(a, s, fe, v)) in f.belege.iter().enumerate() {
            let bid = b_off + j as u32;
            e.belege.entry(id_a(a)).or_default().push(id_b(j));
            o.beleg.push((a as u32, bid));
            if s { e.storniert.insert(id_b(j)); o.storno.push((bid,)); }
            if fe { e.fehl.insert(id_b(j)); o.fehl.push((bid,)); }
            if v { e.verfallen.insert(id_b(j)); o.verfallen.push((bid,)); }
        }
        o.run();
        let hat = |rel: &Vec<(u32,)>, i: usize| rel.iter().any(|&(x,)| x == i as u32);
        let z = auswerten(&e);
        for i in 0..f.aussagen.len() {
            let zi = z[&id_a(i)];
            let rot_o = if hat(&o.storniert, i) { Some(Rot::Storniert) } else if hat(&o.widerlegt, i) { Some(Rot::Widerlegt) } else { None };
            prop_assert_eq!(zi.rot, rot_o, "rot a{}", i);
            prop_assert_eq!(zi.faellig, hat(&o.faellig, i), "faellig a{}", i);
            prop_assert_eq!(zi.unbelegt, hat(&o.unbelegt, i), "unbelegt a{}", i);
            prop_assert_eq!(zi.gefaehrdet, hat(&o.gefaehrdet, i), "gefaehrdet a{}", i);
        }
    }
}
