//! Property test: the hand-written evaluation (eval.rs) agrees with the Datalog rules
//! from docs/SPEC-v0.1.md §3, executed by `ascent` as an oracle.

use ascent::ascent;
use proptest::prelude::*;
use quipu_ledger::eval::{Input, Red, evaluate};

ascent! {
    struct Oracle;
    relation claim(u32);
    relation depends_on(u32, u32);
    relation evidence(u32, u32);
    relation retraction(u32);
    relation failed(u32);
    relation expired(u32);

    relation active_evidence(u32, u32);
    relation has_active_evidence(u32);
    relation retracted(u32);
    relation refuted(u32);
    relation red(u32);
    relation stale(u32);
    relation unsupported(u32);
    relation problem(u32);
    relation at_risk(u32);

    active_evidence(a, b) <-- evidence(a, b), !retraction(b);
    has_active_evidence(a) <-- active_evidence(a, _);
    retracted(a) <-- claim(a), retraction(a);
    refuted(a) <-- active_evidence(a, b), failed(b), !retraction(a);
    red(a) <-- retracted(a);
    red(a) <-- refuted(a);
    stale(a) <-- active_evidence(a, b), expired(b), !red(a);
    unsupported(a) <-- claim(a), !has_active_evidence(a), !red(a);
    problem(a) <-- red(a);
    problem(a) <-- stale(a);
    problem(a) <-- unsupported(a);
    problem(a) <-- at_risk(a);
    at_risk(a) <-- depends_on(a, g), problem(g), !red(a);
}

#[derive(Debug, Clone)]
struct Case {
    /// per claim: premises (indices of smaller claims), retracted?
    claims: Vec<(Vec<usize>, bool)>,
    /// per evidence: claim, retracted, last check failed, expired
    evidence: Vec<(usize, bool, bool, bool)>,
}

fn case() -> impl Strategy<Value = Case> {
    (1usize..300).prop_flat_map(|n| {
        let claims = (0..n)
            .map(|i| {
                (
                    proptest::collection::vec(0..i.max(1), if i == 0 { 0..1 } else { 0..4 }),
                    proptest::bool::weighted(0.05),
                )
            })
            .collect::<Vec<_>>();
        let evidence = proptest::collection::vec(
            (
                0..n,
                proptest::bool::weighted(0.05),
                proptest::bool::weighted(0.08),
                proptest::bool::weighted(0.1),
            ),
            0..(2 * n),
        );
        (claims, evidence).prop_map(|(claims, evidence)| Case { claims, evidence })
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
    fn hand_evaluation_equals_oracle(f in case()) {
        // The first claim has no premises; indices are always smaller than the own position
        let mut e = Input::default();
        let mut o = Oracle::default();
        let b_off = f.claims.len() as u32;
        for (i, (g, s)) in f.claims.iter().enumerate() {
            let g: Vec<usize> = g.iter().copied().filter(|&x| x < i).collect();
            e.claims.push((id_a(i), g.iter().map(|&x| id_a(x)).collect()));
            o.claim.push((i as u32,));
            for &x in &g {
                o.depends_on.push((i as u32, x as u32));
            }
            if *s {
                e.retracted.insert(id_a(i));
                o.retraction.push((i as u32,));
            }
        }
        for (j, &(a, s, fe, v)) in f.evidence.iter().enumerate() {
            let bid = b_off + j as u32;
            e.evidence.entry(id_a(a)).or_default().push(id_b(j));
            o.evidence.push((a as u32, bid));
            if s { e.retracted.insert(id_b(j)); o.retraction.push((bid,)); }
            if fe { e.failed.insert(id_b(j)); o.failed.push((bid,)); }
            if v { e.expired.insert(id_b(j)); o.expired.push((bid,)); }
        }
        o.run();
        let has = |rel: &Vec<(u32,)>, i: usize| rel.iter().any(|&(x,)| x == i as u32);
        let z = evaluate(&e);
        for i in 0..f.claims.len() {
            let zi = z[&id_a(i)];
            let red_o = if has(&o.retracted, i) { Some(Red::Retracted) } else if has(&o.refuted, i) { Some(Red::Refuted) } else { None };
            prop_assert_eq!(zi.red, red_o, "red a{}", i);
            prop_assert_eq!(zi.stale, has(&o.stale, i), "stale a{}", i);
            prop_assert_eq!(zi.unsupported, has(&o.unsupported, i), "unsupported a{}", i);
            prop_assert_eq!(zi.at_risk, has(&o.at_risk, i), "at_risk a{}", i);
        }
    }
}
