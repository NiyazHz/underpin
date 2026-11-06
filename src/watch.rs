//! underpin speaks up outside Claude Code: pre-commit hook and `watch`. Both run commands only via the
//! allowlist (`audit --allowed-only`), like evidence from MCP and hooks.

use crate::check::{self, Fetch};
use crate::model::{Object, Payload};
use crate::ops::{self, AuditArgs, Ctx, Reply};
use crate::store::{self, Error, Ledger, Result, err};
use crate::time;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Marker line: only a hook containing this line is replaced.
pub const MARKER: &str = "# underpin-pre-commit";

/// Exit codes of `audit`: 0 ran (with `--strict`: and no check failed), 1 could not run (error),
/// 3 with `--strict`: at least one check failed. (2 is "rejected", from recording commands.)
pub const CODE_FAILED: u8 = 3;

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let o = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| Error(format!("git: {e}")))?;
    if !o.status.success() {
        return err(format!(
            "no git repository at {} ({})",
            root.display(),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The pre-commit hook. Reporting (`block = false`): never stops a commit. Blocking: stops it when a check
/// failed and also when the audit could not run or underpin is missing (fail closed).
pub fn hook_script(rel: &str, block: bool) -> String {
    let target = if rel.is_empty() {
        "\"$(git rev-parse --show-toplevel)\"".to_string()
    } else {
        format!("\"$(git rev-parse --show-toplevel)\"/{}", sh_quote(rel))
    };
    let stop = if block {
        "  echo \"underpin: commit aborted. Skip the check with: git commit --no-verify\" >&2\n  exit 1"
    } else {
        "  echo \"underpin: committing anyway (to block: underpin hooks install-git --block)\" >&2"
    };
    [
        "#!/bin/sh".to_string(),
        format!("{MARKER}: created by `underpin hooks install-git`, replaced there."),
        "# Checks stale evidence; runs only commands from .underpin/allow. Checks the working tree, not the index.".into(),
        format!("# audit exit codes: 0 ran, {CODE_FAILED} a check failed, anything else: the audit could not run."),
        "Q=${UNDERPIN:-underpin}".into(),
        "fail() {".into(),
        "  echo \"underpin: $1\" >&2".into(),
        stop.into(),
        "}".into(),
        "if ! command -v \"$Q\" >/dev/null 2>&1; then fail \"$Q not found, the audit could not run\"; exit 0; fi".into(),
        format!("cd {target} || {{ fail \"ledger directory not found, the audit could not run\"; exit 0; }}"),
        "\"$Q\" audit --allowed-only --strict >&2".into(),
        "s=$?".into(),
        format!("if [ $s -eq {CODE_FAILED} ]; then"),
        "  fail \"at least one check failed (see above).\"".into(),
        "elif [ $s -ne 0 ]; then".into(),
        "  fail \"the audit could not run (exit $s, see above).\"".into(),
        "fi".into(),
        "exit 0\n".into(),
    ]
    .join("\n")
}

/// Writes `pre-commit` into the hooks directory (`git rev-parse --git-path hooks`). Leaves a foreign hook alone.
pub fn install_git(root: &Path, block: bool) -> Result<Reply> {
    use std::os::unix::fs::PermissionsExt;
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    let hooks = PathBuf::from(git(root, &["rev-parse", "--git-path", "hooks"])?);
    let hooks = if hooks.is_absolute() {
        hooks
    } else {
        root.join(hooks)
    };
    let rel = root
        .canonicalize()?
        .strip_prefix(top.canonicalize()?)
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|_| Error("the ledger is not inside the git repository".into()))?;
    let target = hooks.join("pre-commit");
    let replaced = match std::fs::read_to_string(&target) {
        Ok(old) if old.contains(MARKER) => true,
        Ok(_) => {
            return err(format!(
                "{} exists and was not created by underpin; nothing changed. \
Add by hand: UNDERPIN=underpin; \"$UNDERPIN\" audit --allowed-only",
                target.display()
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    std::fs::create_dir_all(&hooks)?;
    std::fs::write(&target, hook_script(&rel, block))?;
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))?;
    let how = if block {
        "aborts the commit if a check fails"
    } else {
        "reports only, does not block"
    };
    Ok(Reply {
        code: 0,
        text: format!(
            "pre-commit {}: {} ({how})",
            if replaced { "replaced" } else { "created" },
            target.display()
        ),
        json: json!({ "path": target, "replaced": replaced, "block": block }),
    })
}

/// File patterns of all command evidence (only these files can make evidence stale).
fn patterns(b: &Ledger) -> Vec<String> {
    let mut m: Vec<String> = b
        .objects
        .values()
        .filter_map(|o| match o {
            Object::Evidence {
                payload: Payload::Command { files, .. },
                ..
            } => Some(files.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    m.sort();
    m.dedup();
    m
}

fn log_stamp(root: &Path) -> Option<(u64, std::time::SystemTime)> {
    let md = std::fs::metadata(root.join(store::DIR).join("log.jsonl")).ok()?;
    Some((md.len(), md.modified().ok()?))
}

/// Polls the working tree every 500 ms (length and modification time of the files behind file evidence).
/// Once it has been quiet for `settle` after a change, `audit --allowed-only` runs for the stale evidence.
/// Ends only when interrupted.
pub fn watch(
    ctx: &Ctx,
    settle: &str,
    offline: bool,
    timeout: Option<Duration>,
) -> Result<std::convert::Infallible> {
    let settle = Duration::from_secs(
        time::duration(settle)
            .filter(|&s| s >= 0)
            .ok_or_else(|| Error(format!("--settle: invalid duration {settle} (e.g. 2s)")))?
            as u64,
    );
    let mut log = None;
    let mut m = vec![];
    let mut state = None;
    let mut changed: Option<Instant> = None;
    loop {
        let l = log_stamp(&ctx.root);
        if l != log {
            log = l;
            m = patterns(&Ledger::open(&ctx.root)?);
        }
        let s = check::file_stamps(&ctx.root, &m).unwrap_or_default();
        match &state {
            None => {
                println!(
                    "underpin watch: {} file(s) behind {} pattern(s), settle {}s. Stop with Ctrl+C.",
                    s.len(),
                    m.len(),
                    settle.as_secs()
                );
                state = Some(s);
            }
            Some(old) if *old != s => {
                state = Some(s);
                changed = Some(Instant::now());
            }
            _ => {}
        }
        if changed.is_some_and(|t| t.elapsed() >= settle) {
            changed = None;
            let c = Ctx {
                root: ctx.root.clone(),
                author: ctx.author.clone(),
                channel: ctx.channel,
                now: time::now_secs(),
                time_set: false,
                fetch: Fetch::Net,
            };
            let args = AuditArgs {
                all: false,
                dry_run: false,
                yes: false,
                allowed_only: true,
                offline,
                strict: false,
                timeout,
            };
            match ops::audit(&c, args, &mut |_| false) {
                Ok(a) => println!("{} change detected\n{}", time::format(c.now), a.text),
                Err(Error(e)) => eprintln!("underpin watch: audit: {e}"),
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
