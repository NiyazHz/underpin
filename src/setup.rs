//! `underpin init --claude`: create the ledger and merge the project-local Claude Code configuration
//! (`.mcp.json`, `.claude/settings.json`). Shows a diff first; writes only with `--yes`.
//! The global configuration (`~/.claude`, `$CLAUDE_CONFIG_DIR`) is never read or written.

use crate::model::canonical;
use crate::ops::Reply;
use crate::store::{self, Error, Result, err};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub struct Options {
    pub replay: bool,
    pub yes: bool,
    pub absolute: bool,
    pub keep_outputs: bool,
}

/// Events and matchers for which `underpin hook` is registered.
const HOOKS: [(&str, Option<&str>); 4] = [
    ("SessionStart", None),
    ("PostToolUse", Some("Bash")),
    ("PostToolUseFailure", Some("Bash")),
    ("Stop", None),
];

fn real(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// Rejects if a target file would lie in the global configuration: root = `$HOME`, root inside `~/.claude`
/// or `$CLAUDE_CONFIG_DIR`, or `.claude` or a target file is a link to one of those.
fn not_global(root: &Path, targets: &[PathBuf]) -> Result<()> {
    let w = real(root);
    let mut global = vec![];
    if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        let h = real(Path::new(&h));
        if w == h {
            return err(format!(
                "ledger root is $HOME ({}): .claude/settings.json would be the global configuration; rejected",
                h.display()
            ));
        }
        global.push(real(&h.join(".claude")));
    }
    if let Some(c) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|c| !c.is_empty()) {
        global.push(real(Path::new(&c)));
    }
    let mut check = vec![w.clone(), real(&root.join(".claude"))];
    check.extend(targets.iter().map(|z| real(z)));
    for p in &check {
        if let Some(g) = global.iter().find(|g| p.starts_with(g)) {
            return err(format!(
                "{} lies in the global Claude configuration ({}); rejected",
                p.display(),
                g.display()
            ));
        }
    }
    for z in targets {
        if !real(z).starts_with(&w) {
            return err(format!(
                "{} points outside the project; rejected",
                z.display()
            ));
        }
    }
    Ok(())
}

/// Does the command already call `underpin hook`? (last word `hook`, before it a file named `underpin`)
pub fn is_underpin_hook(command: &str) -> bool {
    let w: Vec<&str> = command
        .split_whitespace()
        .map(|t| t.trim_matches(|c| c == '"' || c == '\''))
        .collect();
    matches!(w.as_slice(), [.., q, "hook"] if Path::new(q).file_name().is_some_and(|n| n == "underpin"))
}

fn object<'a>(
    v: &'a mut Value,
    key: &str,
    file: &str,
) -> Result<&'a mut serde_json::Map<String, Value>> {
    let o = v
        .as_object_mut()
        .ok_or_else(|| Error(format!("{file}: top level is not an object")))?;
    o.entry(key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| Error(format!("{file}: `{key}` is not an object")))
}

pub fn merge_settings(v: &mut Value, command: &str) -> Result<()> {
    let hooks = object(v, "hooks", ".claude/settings.json")?;
    for (event, matcher) in HOOKS {
        let groups = hooks
            .entry(event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                Error(format!(
                    ".claude/settings.json: hooks.{event} is not a list"
                ))
            })?;
        let present = groups.iter().any(|g| {
            g["hooks"].as_array().is_some_and(|hs| {
                hs.iter()
                    .any(|h| h["command"].as_str().is_some_and(is_underpin_hook))
            })
        });
        if !present {
            let mut g =
                json!({ "hooks": [{ "type": "command", "command": format!("{command} hook") }] });
            if let Some(m) = matcher {
                g["matcher"] = json!(m);
            }
            groups.push(g);
        }
    }
    Ok(())
}

pub fn merge_mcp(v: &mut Value, command: &str) -> Result<()> {
    let s = object(v, "mcpServers", ".mcp.json")?;
    s.entry("underpin")
        .or_insert_with(|| json!({ "type": "stdio", "command": command, "args": ["mcp"] }));
    Ok(())
}

/// Line diff (LCS) with two lines of context.
pub fn diff(old: &str, new: &str) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] {
                l[i + 1][j + 1] + 1
            } else {
                l[i + 1][j].max(l[i][j + 1])
            };
        }
    }
    let mut lines: Vec<(char, &str)> = vec![];
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            lines.push((' ', a[i]));
            i += 1;
            j += 1;
        } else if j < m && (i == n || l[i][j + 1] >= l[i + 1][j]) {
            lines.push(('+', b[j]));
            j += 1;
        } else {
            lines.push(('-', a[i]));
            i += 1;
        }
    }
    let near = |k: usize| {
        lines[k.saturating_sub(2)..(k + 3).min(lines.len())]
            .iter()
            .any(|z| z.0 != ' ')
    };
    let mut out = vec![];
    let mut gap = false;
    for (k, (c, t)) in lines.iter().enumerate() {
        if near(k) {
            out.push(format!("{c} {t}"));
            gap = false;
        } else if !gap {
            out.push("  …".into());
            gap = true;
        }
    }
    out.join("\n")
}

struct Plan {
    path: PathBuf,
    old: Option<String>,
    new: String,
}

fn plan(path: PathBuf, f: impl Fn(&mut Value) -> Result<()>) -> Result<Plan> {
    let old = match std::fs::read_to_string(&path) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let mut v = match &old {
        Some(s) => serde_json::from_str(s).map_err(|e| {
            Error(format!(
                "{}: not valid JSON ({e}); nothing written",
                path.display()
            ))
        })?,
        None => json!({}),
    };
    let before = v.clone();
    f(&mut v)?;
    let new = if old.is_some() && v == before {
        old.clone().unwrap_or_default()
    } else {
        serde_json::to_string_pretty(&v).map_err(|e| Error(e.to_string()))? + "\n"
    };
    Ok(Plan { path, old, new })
}

pub fn init_claude(here: &Path, o: Options) -> Result<Reply> {
    let root = here.to_path_buf();
    let mcp = root.join(".mcp.json");
    let settings = root.join(".claude").join("settings.json");
    not_global(&root, &[mcp.clone(), settings.clone()])?;
    let command = if o.absolute {
        let p = std::env::current_exe()?.canonicalize()?;
        let s = p.to_string_lossy().to_string();
        if s.contains(char::is_whitespace) {
            format!("\"{s}\"")
        } else {
            s
        }
    } else {
        "underpin".to_string()
    };
    let plans = vec![
        plan(mcp, |v| merge_mcp(v, &command))?,
        plan(settings, |v| merge_settings(v, &command))?,
    ];
    let ledger_exists = root.join(store::DIR).join("config.json").exists();
    let old_config = if ledger_exists {
        Some(store::config(&root)?)
    } else {
        None
    };
    let keep_new = o.keep_outputs && !old_config.as_ref().is_some_and(|k| k.keep_outputs);

    let mut t = vec![];
    let mut changed = vec![];
    if !ledger_exists {
        t.push(format!(
            "ledger will be created: {}",
            root.join(store::DIR).display()
        ));
    }
    if keep_new {
        t.push(
            "config.json: keep_outputs = true (the hook stores command outputs in .underpin/cache/; \
they may contain secrets; delete them with underpin cache clear)"
                .into(),
        );
    }
    for p in &plans {
        let rel = p
            .path
            .strip_prefix(&root)
            .unwrap_or(&p.path)
            .display()
            .to_string();
        if p.old.as_deref() == Some(p.new.as_str()) {
            t.push(format!("{rel}: already set up, unchanged"));
            continue;
        }
        changed.push(rel.clone());
        let how = if p.old.is_some() { "merged" } else { "new" };
        t.push(format!(
            "--- {rel} ({how})\n{}",
            diff(p.old.as_deref().unwrap_or(""), &p.new)
        ));
    }
    let needed = !ledger_exists || keep_new || !changed.is_empty();
    if !o.yes {
        if needed {
            t.push("Nothing written. Run again with --yes to write.".into());
        }
        return Ok(Reply {
            code: 0,
            text: t.join("\n"),
            json: json!({ "written": false, "changes": changed, "ledger_new": !ledger_exists, "keep_outputs": keep_new }),
        });
    }
    if !ledger_exists {
        store::init(&root, o.replay)?;
    }
    if keep_new {
        let mut k = store::config(&root)?;
        k.keep_outputs = true;
        std::fs::write(
            root.join(store::DIR).join("config.json"),
            canonical(&k) + "\n",
        )?;
    }
    for p in &plans {
        if p.old.as_deref() != Some(p.new.as_str()) {
            if let Some(d) = p.path.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&p.path, &p.new)?;
        }
    }
    t.push(if needed { "written." } else { "nothing to do." }.into());
    Ok(Reply {
        code: 0,
        text: t.join("\n"),
        json: json!({ "written": needed, "changes": changed, "ledger_new": !ledger_exists, "keep_outputs": keep_new }),
    })
}
