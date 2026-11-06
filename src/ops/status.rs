//! Read-only commands: status, show, log, fsck, graph.

use super::*;

pub fn status(ctx: &Ctx, claim: Option<&str>) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let z = states(&b, ctx.now);
    let mut hs: Vec<Hash> = match claim {
        Some(r) => vec![claim_ref(&b, r)?],
        None => z.keys().cloned().collect(),
    };
    hs.sort_by_key(|h| b.number(h));
    ok(
        hs.iter()
            .map(|h| claim_line(&b, h, &z[h]))
            .collect::<Vec<_>>()
            .join("\n"),
        json!(
            hs.iter()
                .map(|h| claim_json(&b, h, &z[h]))
                .collect::<Vec<_>>()
        ),
    )
}

pub fn show(ctx: &Ctx, object: &str) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let h = b.resolve(object)?;
    let events: Vec<&Entry> = b.entries.iter().filter(|z| concerns(z, &h)).collect();
    let j = json!({ "hash": h, "object": b.objects[&h], "events": events });
    ok(serde_json::to_string_pretty(&j).unwrap_or_default(), j)
}

pub fn log(ctx: &Ctx) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let mut t = vec![];
    for z in &b.entries {
        let e = match &z.event {
            Event::Record { nr, object } => {
                format!("record   #{nr} {}  {}", &object[..8], text_of(&b, object))
            }
            Event::Check {
                evidence,
                ok,
                value,
                ..
            } => {
                format!(
                    "check    {} {} value={}",
                    &evidence[..8],
                    if *ok { "ok" } else { "FAIL" },
                    value.as_deref().unwrap_or("-")
                )
            }
            Event::Retract { object, reason } => format!("retract  {}  {reason}", &object[..8]),
            Event::Observation { command, exit, .. } => {
                let ex = exit.map(|c| c.to_string()).unwrap_or("?".into());
                format!("observation exit={ex}  {command}")
            }
            Event::Attach {
                observation,
                evidence,
            } => {
                format!("attach   {} -> {}", &observation[..8], &evidence[..8])
            }
        };
        t.push(format!("{} {:<10} {:?}  {e}", z.time, z.author, z.channel));
    }
    ok(t.join("\n"), json!(b.entries))
}

pub fn fsck(ctx: &Ctx) -> Result<Reply> {
    let findings = Ledger::fsck(&ctx.root)?;
    Ok(Reply {
        code: if findings.is_empty() { 0 } else { 1 },
        text: if findings.is_empty() {
            "ok".into()
        } else {
            findings.join("\n")
        },
        json: json!({ "findings": findings }),
    })
}

/// `html = false`: DOT. The text of the reply is the file content.
pub fn graph(ctx: &Ctx, html: bool) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let z = states(&b, ctx.now);
    let vf = Expiry::new(&b, ctx.now);
    let content = if html {
        crate::graph::html(&b, &z, &vf)
    } else {
        crate::graph::dot(&b, &z)
    };
    let n = z.len();
    Ok(Reply {
        code: 0,
        text: content,
        json: json!({ "claims": n, "format": if html { "html" } else { "dot" } }),
    })
}
