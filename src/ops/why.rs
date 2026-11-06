//! why: the reasons behind a state, down to the evidence.

use super::*;

pub fn why(ctx: &Ctx, claim: &str) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let h = claim_ref(&b, claim)?;
    let z = states(&b, ctx.now);
    let vf = Expiry::new(&b, ctx.now);
    let mut visited = HashSet::new();
    let mut text = vec![];
    let j = why_node(&b, &z, &vf, &h, 0, &mut visited, &mut text);
    ok(text.join("\n"), j)
}

/// why tree as JSON for a claim from an already loaded ledger (serve).
pub(crate) fn why_json(b: &Ledger, z: &HashMap<Hash, State>, vf: &Expiry, h: &Hash) -> Value {
    why_node(b, z, vf, h, 0, &mut HashSet::new(), &mut vec![])
}

pub(crate) fn evidence_of<'a>(b: &'a Ledger, a: &str) -> Vec<&'a Hash> {
    let mut v: Vec<&Hash> = b
        .objects
        .iter()
        .filter(|(_, o)| matches!(o, Object::Evidence { claim, .. } if claim == a))
        .map(|(h, _)| h)
        .collect();
    v.sort_by_key(|h| b.number(h));
    v
}

pub(crate) fn last_check<'a>(b: &'a Ledger, h: &str, only_ok: bool) -> Option<&'a Entry> {
    b.entries.iter().rev().find(|z| {
        matches!(&z.event, Event::Check { evidence, ok, .. } if evidence == h && (!only_ok || *ok))
    })
}

/// The retraction in force for an object, if any (see `eval::retractions_until`).
pub(crate) fn retraction_of<'a>(b: &'a Ledger, h: &str) -> Option<&'a Entry> {
    let mut found = None;
    for z in &b.entries {
        match &z.event {
            Event::Retract { object, .. } if object == h => found = found.or(Some(z)),
            Event::Record { object, .. } if object == h => found = None,
            _ => {}
        }
    }
    found
}

pub(super) fn why_node(
    b: &Ledger,
    z: &HashMap<Hash, State>,
    vf: &Expiry,
    h: &Hash,
    depth: usize,
    visited: &mut HashSet<Hash>,
    text: &mut Vec<String>,
) -> Value {
    let zs = z[h];
    let ind = "  ".repeat(depth);
    text.push(format!("{ind}{}", claim_line(b, h, &zs)));
    if !visited.insert(h.clone()) {
        text.push(format!("{ind}  (see above)"));
        return json!({ "nr": b.number(h), "hash": h, "see_above": true });
    }
    let reasons = reasons(b, &zs, vf, h);
    for g in &reasons {
        text.push(format!("{ind}  - {g}"));
    }
    let mut children = vec![];
    if let Object::Claim { depends_on, .. } = &b.objects[h] {
        for g in depends_on {
            if z.get(g).is_some_and(State::problem) {
                text.push(format!("{ind}  depends on:"));
                children.push(why_node(b, z, vf, g, depth + 2, visited, text));
            }
        }
    }
    json!({ "nr": b.number(h), "hash": h, "text": text_of(b, h), "color": zs.color(), "state": zs, "reasons": reasons, "premises_with_problems": children })
}

/// Reasons for the state of a claim, without its premises (`why` shows those recursively).
pub(crate) fn reasons(b: &Ledger, zs: &State, vf: &Expiry, h: &Hash) -> Vec<String> {
    let mut reasons = vec![];
    if zs.red == Some(Red::Retracted)
        && let Some(s) = retraction_of(b, h)
        && let Event::Retract { reason, .. } = &s.event
    {
        reasons.push(format!("retracted on {} by {}: {reason}", s.time, s.author));
    }
    for ev in evidence_of(b, h) {
        let enr = b.number(ev).unwrap_or(0);
        let desc = text_of(b, ev);
        if let Some(s) = retraction_of(b, ev) {
            if let Event::Retract { reason, .. } = &s.event {
                reasons.push(format!(
                    "evidence #{enr} ({desc}) retracted on {}: {reason}",
                    s.time
                ));
            }
            continue;
        }
        let expected = match &b.objects[ev] {
            Object::Evidence {
                payload: Payload::Source { expected, .. },
                ..
            } => format!(", expected {expected}"),
            Object::Evidence {
                payload:
                    Payload::Command {
                        expected_exit,
                        output,
                        ..
                    },
                ..
            } => match output {
                Some(e) => format!(", expected exit {expected_exit} and {e}"),
                None => format!(", expected exit {expected_exit}"),
            },
            _ => String::new(),
        };
        match last_check(b, ev, false) {
            Some(p) => {
                if let Event::Check { ok, value, .. } = &p.event {
                    let w = value.as_deref().unwrap_or("-");
                    if *ok {
                        reasons.push(format!(
                            "evidence #{enr} ({desc}): last checked successfully on {}, value {w}",
                            p.time
                        ));
                    } else {
                        reasons.push(format!(
                            "evidence #{enr} ({desc}): check on {} FAILED, value {w}{expected}",
                            p.time
                        ));
                    }
                }
            }
            None if matches!(
                &b.objects[ev],
                Object::Evidence {
                    payload: Payload::Derivation { .. },
                    ..
                }
            ) =>
            {
                reasons.push(format!(
                    "evidence #{enr} ({desc}): follows from the premises (no check of its own)"
                ))
            }
            None => reasons.push(format!("evidence #{enr} ({desc}): not checked yet")),
        }
        if let Some(g) = vf.reason(ev) {
            reasons.push(format!("evidence #{enr} stale: {g}"));
        }
    }
    if zs.unsupported {
        reasons.push("no active evidence".into());
    }
    reasons
}
