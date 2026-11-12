//! Claims: claim, derive, retract.

use super::evidence::record_evidence;
use super::*;

pub fn claim(
    ctx: &Ctx,
    text: String,
    on: &[String],
    topic: Option<String>,
    strict: bool,
) -> Result<Reply> {
    if text.trim().is_empty() {
        return err("the claim text is empty");
    }
    let (_l, b) = store::lock(&ctx.root)?;
    let mut depends_on = on
        .iter()
        .map(|r| claim_ref(&b, r))
        .collect::<Result<Vec<_>>>()?;
    depends_on.sort();
    depends_on.dedup();
    let w = premise_warning(&b, ctx.now, &depends_on);
    with_warning(w, strict, || record_claim(ctx, b, text, topic, depends_on))
}

fn record_claim(
    ctx: &Ctx,
    mut b: Ledger,
    text: String,
    topic: Option<String>,
    depends_on: Vec<Hash>,
) -> Result<Reply> {
    let (h, e) = b.store(
        Object::Claim {
            text,
            topic,
            depends_on,
        },
        0,
    )?;
    let nr = record_nr(&e);
    let revived = revival_warning(&b, &h);
    ctx.append(&mut b, vec![e])?;
    let z = states(&b, ctx.now)[&h];
    let mut j = claim_json(&b, &h, &z);
    j["nr"] = json!(nr);
    let first = b
        .number(&h)
        .filter(|&n| n as u64 != nr)
        .map(|n| format!(" (same content as #{n})"))
        .unwrap_or_default();
    let a = ok(format!("#{nr}{first}\n{}", claim_line(&b, &h, &z)), j)?;
    Ok(with_revival(revived, a))
}

/// Expiry of a derivation: default `never` (follows the premises), `until:` for claims that become false with time.
pub fn derive(
    ctx: &Ctx,
    claim: &str,
    rule: String,
    expiry: Option<String>,
    strict: bool,
) -> Result<Reply> {
    let expiry = parse_expiry(expiry.as_deref().unwrap_or("never"))?;
    if expiry == "files" {
        return err("expiry `files` only applies to command evidence");
    }
    let (_l, b) = store::lock(&ctx.root)?;
    let a = claim_ref(&b, claim)?;
    let premises = match &b.objects[&a] {
        Object::Claim { depends_on, .. } => depends_on.clone(),
        _ => vec![],
    };
    if premises.is_empty() {
        return err(format!(
            "{claim} has no premises (claim --on); derivation not possible"
        ));
    }
    let w = premise_warning(&b, ctx.now, &premises);
    let evidence = Object::Evidence {
        claim: a,
        payload: Payload::Derivation { rule },
        expiry,
        checker: Origin::Unknown,
    };
    with_warning(w, strict, || record_evidence(ctx, b, evidence, None))
}

pub fn retract(ctx: &Ctx, object: &str, reason: String) -> Result<Reply> {
    let (_l, mut b) = store::lock(&ctx.root)?;
    let h = b.resolve(object)?;
    let before = states(&b, ctx.now);
    ctx.append(
        &mut b,
        vec![Event::Retract {
            object: h.clone(),
            reason,
        }],
    )?;
    let after = states(&b, ctx.now);
    let (t, j) = changes(&b, &before, &after);
    ok(
        format!(
            "Retracted: {object} {}\nChanged ({}):\n{}",
            &h[..8],
            t.len(),
            t.join("\n")
        ),
        json!({ "retracted": h, "changed": j }),
    )
}
