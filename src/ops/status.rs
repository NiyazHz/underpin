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
    let z = states(&b, ctx.now);
    let mut t = vec![];
    match &b.objects[&h] {
        Object::Claim { depends_on, .. } => {
            t.push(claim_line(&b, &h, &z[&h]));
            if !depends_on.is_empty() {
                let on: Vec<String> = depends_on
                    .iter()
                    .map(|g| format!("#{}", b.number(g).unwrap_or(0)))
                    .collect();
                t.push(format!("  on {}", on.join(", ")));
            }
        }
        Object::Evidence { claim, expiry, .. } => {
            t.push(format!(
                "evidence #{} {}  {}  (expiry {expiry})",
                b.number(&h).unwrap_or(0),
                &h[..8],
                text_of(&b, &h)
            ));
            t.push(format!("  for {}", claim_line(&b, claim, &z[claim])));
        }
    }
    t.push(format!("{} event(s):", events.len()));
    t.extend(events.iter().map(|z| format!("  {}", log_line(&b, z))));
    t.push(format!("full object: underpin --json show {object}"));
    ok(t.join("\n"), j)
}

pub fn log(ctx: &Ctx) -> Result<Reply> {
    let b = Ledger::open(&ctx.root)?;
    let t: Vec<String> = b.entries.iter().map(|z| log_line(&b, z)).collect();
    ok(t.join("\n"), json!(b.entries))
}

/// One event as `log` prints it: time, author, channel, event.
fn log_line(b: &Ledger, z: &Entry) -> String {
    let e = match &z.event {
        Event::Record { nr, object } => {
            format!("record   #{nr} {}  {}", &object[..8], text_of(b, object))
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
    format!("{} {:<10} {:<4}  {e}", z.time, z.author, z.channel.name())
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
