use clap::{Parser, Subcommand};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use underpin::model::{Channel, Extractor};
use underpin::ops::{self, AuditArgs, Ctx, OutputSpec, Reply, RunArgs};
use underpin::store::{self, Error, Result};

#[derive(Parser)]
#[command(
    name = "underpin",
    version,
    about = "A claim–evidence ledger for AI agents (CLI · MCP · hooks)"
)]
struct Cli {
    /// Output as JSON
    #[arg(long, global = true)]
    json: bool,
    /// Author of the record (default: $UNDERPIN_AUTHOR, else $USER)
    #[arg(long, global = true)]
    author: Option<String>,
    /// Set the clock (replay ledger only), RFC 3339 or YYYY-MM-DD
    #[arg(long, global = true, env = "UNDERPIN_NOW")]
    now: Option<String>,
    /// Read sources from an archive instead of the network (replay ledger only)
    #[arg(long, global = true, env = "UNDERPIN_ARCHIVE")]
    archive: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create a ledger in the current directory
    Init {
        /// Replay ledger: allows --now and --archive
        #[arg(long)]
        replay: bool,
        /// Merge the project-local .mcp.json and .claude/settings.json (hooks); shows a diff first
        #[arg(long)]
        claude: bool,
        /// with --claude: actually write
        #[arg(long, requires = "claude")]
        yes: bool,
        /// with --claude: register the path of this binary instead of `underpin` (if PATH is missing, e.g. fish)
        #[arg(long, requires = "claude")]
        absolute: bool,
        /// with --claude: the hook stores command outputs (for attach with output matching). Risk: outputs may contain secrets
        #[arg(long, requires = "claude")]
        keep_outputs: bool,
    },
    /// Record a claim
    Claim {
        text: String,
        /// Premises, comma-separated (#n or hash prefix)
        #[arg(long, value_delimiter = ',')]
        on: Vec<String>,
        /// Topic (free tag)
        #[arg(long)]
        topic: Option<String>,
        /// Do not record if a premise is not green (exit 2)
        #[arg(long)]
        strict: bool,
    },
    /// Run a command and record it as evidence
    Run {
        /// The claim: #n or a hash prefix
        claim: String,
        /// Expected exit code: a number or `nonzero`
        #[arg(long, default_value = "0")]
        exit: String,
        /// File patterns whose hashes belong to the evidence (expiry `files`); several with commas or repeated
        #[arg(long, value_delimiter = ',')]
        files: Vec<String>,
        /// never | files | ttl:<n>[dhms] | until:<date> (default ttl:7d, with --files: files)
        #[arg(long)]
        expiry: Option<String>,
        /// Who wrote the check: self | other | unknown
        #[arg(long, default_value = "unknown")]
        checker: String,
        #[command(flatten)]
        output: OutputOpt,
        #[arg(last = true, required = true)]
        argv: Vec<String>,
    },
    /// Fetch a source and record it as evidence
    Cite {
        /// The claim: #n or a hash prefix
        claim: String,
        /// http(s) URL of the source
        url: String,
        /// Verbatim quote that must appear in the content (whitespace collapsed)
        #[arg(
            long,
            conflicts_with = "json_path",
            required_unless_present = "json_path"
        )]
        quote: Option<String>,
        /// JSON path such as .tag_name or .[0].commit.committer.date
        #[arg(long = "json-path", value_name = "PATH")]
        json_path: Option<String>,
        /// Map a number to an interval, e.g. 1000,5000,20000
        #[arg(long, value_delimiter = ',', requires = "json_path")]
        buckets: Vec<f64>,
        /// Cut an ISO timestamp down to the date
        #[arg(long, requires = "json_path")]
        date_only: bool,
        /// never | ttl:<n>[dhms] | until:<date> (default ttl:30d)
        #[arg(long)]
        expiry: Option<String>,
        /// Who wrote the check: self | other | unknown
        #[arg(long, default_value = "unknown")]
        checker: String,
    },
    /// Record derivation evidence (the claim needs premises)
    Derive {
        /// The claim with premises (claim --on): #n or a hash prefix
        claim: String,
        /// Why the claim follows from its premises, in words
        #[arg(long)]
        rule: String,
        /// Default never; until:<date> for conclusions bound to a date
        #[arg(long)]
        expiry: Option<String>,
        /// Do not record if a premise is not green (exit 2)
        #[arg(long)]
        strict: bool,
    },
    /// Retract a claim or a single piece of evidence
    Retract {
        /// The claim or piece of evidence: #n or a hash prefix
        object: String,
        /// Why it is withdrawn (shown in why, status and the web UI)
        #[arg(long)]
        reason: String,
    },
    /// Re-check evidence (default: only stale)
    Audit {
        /// all active evidence instead of only stale evidence
        #[arg(long, conflicts_with = "stale")]
        all: bool,
        /// only stale evidence (default)
        #[arg(long)]
        stale: bool,
        /// do not run or fetch anything, only report
        #[arg(long)]
        dry_run: bool,
        /// run commands from CLI evidence without asking (never for mcp/hook evidence)
        #[arg(long, conflicts_with = "allowed_only")]
        yes: bool,
        /// only run commands from .underpin/allow, never ask (git hook, watch)
        #[arg(long)]
        allowed_only: bool,
        /// do not fetch sources
        #[arg(long)]
        offline: bool,
        /// exit 3 if a check fails (1 if a command timed out)
        #[arg(long)]
        strict: bool,
        /// kill a command after this long and do not count it (0s: no limit)
        #[arg(long, env = "UNDERPIN_AUDIT_TIMEOUT", default_value = ops::DEFAULT_TIMEOUT)]
        timeout: String,
    },
    /// Explain a state
    Why { claim: String },
    /// Commands observed by the hook (@n)
    Observations {
        #[arg(long, default_value = "20")]
        limit: usize,
    },
    /// Attach observation @n as command evidence to a claim
    Attach {
        /// The observation: @n (see `underpin observations`)
        observation: String,
        /// The claim: #n or a hash prefix
        claim: String,
        /// Expected exit code: a number or `nonzero`
        #[arg(long, default_value = "0")]
        exit: String,
        /// File patterns as in `run`
        #[arg(long, value_delimiter = ',')]
        files: Vec<String>,
        /// never | files | ttl:<n>[dhms] | until:<date> (default ttl:7d, with --files: files)
        #[arg(long)]
        expiry: Option<String>,
        /// Who wrote the check: self | other | unknown
        #[arg(long, default_value = "unknown")]
        checker: String,
        #[command(flatten)]
        output: OutputOpt,
    },
    /// Graph as DOT or as a self-contained HTML file
    Graph {
        /// Graphviz DOT
        #[arg(long, conflicts_with = "html", required_unless_present = "html")]
        dot: bool,
        /// a self-contained HTML file with the interactive graph
        #[arg(long)]
        html: bool,
        /// write to a file instead of stdout
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
    },
    /// MCP server over stdio (for Claude Code and others)
    Mcp,
    /// Web UI on 127.0.0.1 (read-only)
    Serve {
        /// Port (0: pick a free one)
        #[arg(long, default_value = "7878")]
        port: u16,
    },
    /// Claude Code hook: reads the hook input from stdin (SessionStart, PostToolUse, PostToolUseFailure, Stop)
    Hook,
    /// Set up hooks outside Claude Code
    Hooks {
        #[command(subcommand)]
        what: HooksCmd,
    },
    /// Watch the working tree and re-check stale evidence (allowlist only)
    Watch {
        /// how long the tree must be quiet after a change
        #[arg(long, default_value = "2s")]
        settle: String,
        /// do not fetch sources
        #[arg(long)]
        offline: bool,
        /// kill a command after this long and do not count it (0s: no limit)
        #[arg(long, env = "UNDERPIN_AUDIT_TIMEOUT", default_value = ops::DEFAULT_TIMEOUT)]
        timeout: String,
    },
    /// Cache for command outputs
    Cache {
        #[command(subcommand)]
        what: CacheCmd,
    },
    /// States of all claims or of one claim
    Status { claim: Option<String> },
    /// An object and its events
    Show { object: String },
    /// Events in order
    Log,
    /// Check the integrity of objects and log
    Fsck,
}

#[derive(Subcommand)]
enum HooksCmd {
    /// pre-commit hook: `underpin audit --allowed-only` before every commit
    InstallGit {
        /// abort the commit if a check fails (default: report only)
        #[arg(long)]
        block: bool,
    },
}

#[derive(Subcommand)]
enum CacheCmd {
    /// delete all stored outputs
    Clear,
}

/// At most one output expectation (run, attach)
#[derive(clap::Args)]
struct OutputOpt {
    /// Output (stdout + stderr) must contain the text (whitespace collapsed)
    #[arg(long, value_name = "TEXT")]
    output_contains: Option<String>,
    /// Output must match the pattern (^ and $ per line)
    #[arg(long, value_name = "PATTERN")]
    output_regex: Option<String>,
    /// Output must stay the same (hash at recording time)
    #[arg(long)]
    output_same: bool,
}

impl OutputOpt {
    fn spec(self) -> Result<Option<OutputSpec>> {
        OutputSpec::from_options(self.output_contains, self.output_regex, self.output_same)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    let hook = matches!(cli.command, Cmd::Hook);
    match execute(cli) {
        Ok(a) => {
            let mut o = std::io::stdout().lock();
            let _ = if hook {
                // Hook: only JSON or nothing at all on stdout
                if a.text.is_empty() {
                    Ok(())
                } else {
                    writeln!(o, "{}", a.text)
                }
            } else if json {
                writeln!(o, "{}", a.json)
            } else {
                writeln!(o, "{}", a.text)
            };
            ExitCode::from(a.code)
        }
        Err(Error(m)) => {
            eprintln!("underpin: {m}");
            ExitCode::from(if hook { 0 } else { 1 })
        }
    }
}

fn execute(cli: Cli) -> Result<Reply> {
    let here = std::env::current_dir()?;
    if let Cmd::Init {
        replay,
        claude: true,
        yes,
        absolute,
        keep_outputs,
    } = cli.command
    {
        return underpin::setup::init_claude(
            &here,
            underpin::setup::Options {
                replay,
                yes,
                absolute,
                keep_outputs,
            },
        );
    }
    if let Cmd::Init { replay, .. } = cli.command {
        let new = store::init(&here, replay)?;
        let t = if new {
            "ledger created"
        } else {
            "ledger already exists, nothing changed"
        };
        return Ok(Reply {
            code: 0,
            text: format!("{t}: {}", here.join(store::DIR).display()),
            json: serde_json::json!({ "new": new }),
        });
    }
    if let Cmd::Hook = cli.command {
        // A hook must never disturb Claude Code: errors only on stderr, exit always 0 (see main)
        let mut input = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut input)?;
        let payload: serde_json::Value =
            serde_json::from_str(&input).map_err(|e| Error(format!("hook input: {e}")))?;
        let out = underpin::hook::hook(&payload)?;
        return Ok(Reply {
            code: 0,
            text: out.as_ref().map(|v| v.to_string()).unwrap_or_default(),
            json: out.unwrap_or(serde_json::Value::Null),
        });
    }
    if let Cmd::Mcp = cli.command {
        let session = std::env::var("CLAUDE_CODE_SESSION_ID").ok();
        let author = cli
            .author
            .clone()
            .unwrap_or_else(|| underpin::hook::author_from_session(session.as_deref()));
        underpin::mcp::Server::new(here, author, cli.now, cli.archive).run()?;
        std::process::exit(0);
    }
    let author = cli
        .author
        .or_else(|| std::env::var("UNDERPIN_AUTHOR").ok())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "unknown".into());
    let ctx = Ctx::open(&here, author, Channel::Cli, cli.now, cli.archive)?;
    match cli.command {
        Cmd::Init { .. } => unreachable!(),
        Cmd::Claim {
            text,
            on,
            topic,
            strict,
        } => ops::claim(&ctx, text, &on, topic, strict),
        Cmd::Run {
            claim,
            exit,
            files,
            expiry,
            checker,
            output,
            argv,
        } => {
            let cwd = here
                .strip_prefix(&ctx.root)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let cwd = if cwd.is_empty() { ".".to_string() } else { cwd };
            let args = RunArgs {
                claim,
                exit: ops::parse_exit(&exit)?,
                files,
                expiry,
                checker: ops::parse_checker(&checker)?,
                cwd,
                argv,
                output: output.spec()?,
            };
            let (a, output) = ops::run(&ctx, args)?;
            let _ = std::io::stderr().write_all(&output);
            Ok(a)
        }
        Cmd::Cite {
            claim,
            url,
            quote,
            json_path,
            buckets,
            date_only,
            expiry,
            checker,
        } => {
            let x = match (quote, json_path) {
                (Some(text), _) => Extractor::Quote { text },
                (None, Some(path)) => Extractor::Json {
                    path,
                    buckets: (!buckets.is_empty()).then_some(buckets),
                    date_only,
                },
                (None, None) => return Err(Error("--quote or --json-path required".into())),
            };
            ops::cite(&ctx, &claim, url, x, expiry, ops::parse_checker(&checker)?)
        }
        Cmd::Derive {
            claim,
            rule,
            expiry,
            strict,
        } => ops::derive(&ctx, &claim, rule, expiry, strict),
        Cmd::Retract { object, reason } => ops::retract(&ctx, &object, reason),
        Cmd::Audit {
            all,
            stale: _,
            dry_run,
            yes,
            allowed_only,
            offline,
            strict,
            timeout,
        } => {
            let timeout = ops::parse_timeout(&timeout)?;
            let mut ask = |command: &str| {
                if !std::io::stdin().is_terminal() {
                    return false;
                }
                eprint!("Run? {command}  [y/N] ");
                let mut s = String::new();
                std::io::stdin().read_line(&mut s).is_ok() && matches!(s.trim(), "y" | "Y" | "yes")
            };
            ops::audit(
                &ctx,
                AuditArgs {
                    all,
                    dry_run,
                    yes,
                    allowed_only,
                    offline,
                    strict,
                    timeout,
                },
                &mut ask,
            )
        }
        Cmd::Why { claim } => ops::why(&ctx, &claim),
        Cmd::Observations { limit } => underpin::hook::observations(&ctx, limit),
        Cmd::Attach {
            observation,
            claim,
            exit,
            files,
            expiry,
            checker,
            output,
        } => {
            let args = underpin::hook::AttachArgs {
                observation,
                claim,
                exit: ops::parse_exit(&exit)?,
                files,
                expiry,
                checker: ops::parse_checker(&checker)?,
                output: output.spec()?,
            };
            underpin::hook::attach(&ctx, args)
        }
        Cmd::Graph {
            dot: _,
            html,
            output,
        } => {
            let a = ops::graph(&ctx, html)?;
            match output {
                Some(p) => {
                    std::fs::write(&p, &a.text)?;
                    Ok(Reply {
                        code: 0,
                        text: format!("written: {}", p.display()),
                        json: a.json,
                    })
                }
                None => Ok(a),
            }
        }
        Cmd::Serve { port } => {
            underpin::serve::start(underpin::serve::Options {
                root: ctx.root.clone(),
                port,
                fixed_now: ctx.time_set.then_some(ctx.now),
            })?;
            Ok(Reply {
                code: 0,
                text: String::new(),
                json: serde_json::Value::Null,
            })
        }
        Cmd::Hooks {
            what: HooksCmd::InstallGit { block },
        } => underpin::watch::install_git(&ctx.root, block),
        Cmd::Watch {
            settle,
            offline,
            timeout,
        } => {
            match underpin::watch::watch(&ctx, &settle, offline, ops::parse_timeout(&timeout)?)? {}
        }
        Cmd::Cache {
            what: CacheCmd::Clear,
        } => {
            let n = underpin::check::clear_cache(&ctx.root)?;
            Ok(Reply {
                code: 0,
                text: format!("{n} stored output(s) deleted"),
                json: serde_json::json!({ "deleted": n }),
            })
        }
        Cmd::Mcp | Cmd::Hook => unreachable!(),
        Cmd::Status { claim } => ops::status(&ctx, claim.as_deref()),
        Cmd::Show { object } => ops::show(&ctx, &object),
        Cmd::Log => ops::log(&ctx),
        Cmd::Fsck => ops::fsck(&ctx),
    }
}
