//! Evidence with a first check: run (command) and cite (source).

use super::*;
use crate::model::Extractor;

/// Records evidence plus an optional first check and reports the state of the claim.
pub(super) fn record_evidence(
    ctx: &Ctx,
    mut b: Ledger,
    evidence: Object,
    check: Option<Event>,
) -> Result<Reply> {
    let Object::Evidence { claim, .. } = &evidence else {
        unreachable!()
    };
    let claim = claim.clone();
    let (h, e) = b.store(evidence, 0)?;
    let nr = record_nr(&e);
    let mut ev = vec![e];
    let mut checked = None;
    if let Some(Event::Check {
        ok,
        value,
        files,
        content,
        ..
    }) = check
    {
        checked = Some(ok);
        ev.push(Event::Check {
            evidence: h.clone(),
            ok,
            value,
            files,
            content,
        });
    }
    ctx.append(&mut b, ev)?;
    let z = states(&b, ctx.now)[&claim];
    let pr = match checked {
        Some(true) => "check passed",
        Some(false) => "check FAILED",
        None => "derivation, no check of its own",
    };
    ok(
        format!(
            "evidence #{nr} {}: {pr}\n{}",
            &h[..8],
            claim_line(&b, &claim, &z)
        ),
        json!({ "nr": nr, "hash": h, "ok": checked, "claim": claim_json(&b, &claim, &z) }),
    )
}

pub struct RunArgs {
    pub claim: String,
    pub exit: Exit,
    pub files: Vec<String>,
    pub expiry: Option<String>,
    pub checker: Origin,
    /// relative to the root
    pub cwd: String,
    pub argv: Vec<String>,
    pub output: Option<OutputSpec>,
}

/// The command's output (stdout, stderr) is returned so the CLI can show it.
pub fn run(ctx: &Ctx, a: RunArgs) -> Result<(Reply, Vec<u8>)> {
    let expiry = parse_expiry(a.expiry.as_deref().unwrap_or(if a.files.is_empty() {
        "ttl:7d"
    } else {
        "files"
    }))?;
    if expiry == "files" && a.files.is_empty() {
        return err("expiry `files` needs --files");
    }
    // The command runs without the lock (see audit); the claim exists for good once it is recorded
    let claim = claim_ref(&store::read(&ctx.root)?, &a.claim)?;
    let run = check::command(&ctx.root, &a.cwd, &a.argv)?;
    let hashes = check::file_hashes_for_record(&ctx.root, &a.files)?;
    let ok = a.exit.matches(run.exit);
    let mut output = run.stdout.clone();
    output.extend_from_slice(&run.stderr);
    let expectation = a.output.as_ref().map(|w| w.expectation(&run.output));
    if let Some(e) = &expectation
        && !check::output_matches(e, Some(&run.text()), &run.output)
    {
        return Ok((
            rejected(
                format!("{e} does not hold even when recording"),
                "output does not match",
            ),
            output,
        ));
    }
    let evidence = Object::Evidence {
        claim,
        payload: Payload::Command {
            argv: a.argv,
            cwd: a.cwd,
            expected_exit: a.exit,
            files: a.files,
            output: expectation,
        },
        expiry,
        checker: a.checker,
    };
    let p = Event::Check {
        evidence: String::new(),
        ok,
        value: run.exit.map(|c| c.to_string()),
        files: hashes,
        content: Some(run.output),
    };
    let (_l, b) = store::lock(&ctx.root)?;
    Ok((record_evidence(ctx, b, evidence, Some(p))?, output))
}

pub fn cite(
    ctx: &Ctx,
    claim: &str,
    url: String,
    x: Extractor,
    expiry: Option<String>,
    checker: Origin,
) -> Result<Reply> {
    let expiry = parse_expiry(expiry.as_deref().unwrap_or("ttl:30d"))?;
    if expiry == "files" {
        return err("expiry `files` only applies to command evidence");
    }
    if ctx.channel == Channel::Mcp && check::local_host(&url) {
        return err(format!(
            "cite via MCP does not fetch local or link-local addresses: {url} (use the CLI)"
        ));
    }
    // Fetched without the lock, as in run
    let a = claim_ref(&store::read(&ctx.root)?, claim)?;
    let content = ctx.fetch.get(&url)?;
    let Some(value) = check::extract(&x, &content)? else {
        return Ok(Reply {
            code: 2,
            text: format!("rejected: extractor does not apply (quote or path missing in {url})"),
            json: json!({ "rejected": true, "reason": "extractor does not apply" }),
        });
    };
    let evidence = Object::Evidence {
        claim: a,
        payload: Payload::Source {
            url,
            extractor: x,
            expected: value.clone(),
        },
        expiry,
        checker,
    };
    let content = Some(hash_bytes(&content));
    let p = Event::Check {
        evidence: String::new(),
        ok: true,
        value: Some(value),
        files: Default::default(),
        content,
    };
    let (_l, b) = store::lock(&ctx.root)?;
    record_evidence(ctx, b, evidence, Some(p))
}
