//! Mechanical checks: run commands, fetch and extract sources, hash files.

use crate::model::{Extractor, Hash, OutputExpectation, canonical, hash_bytes};
use crate::store::{Error, Result, err};
use globset::{Glob, GlobSetBuilder};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub const MAX_BYTES: u64 = 5 * 1024 * 1024;

pub struct Run {
    pub exit: Option<i32>,
    pub output: Hash,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// stdout and stderr were captured as one stream (`stdout`; `stderr` is empty)
    pub merged: bool,
}

impl Run {
    fn new(exit: Option<i32>, stdout: Vec<u8>, stderr: Vec<u8>, merged: bool) -> Run {
        Run {
            exit,
            output: output_hash(&stdout, &stderr),
            stdout,
            stderr,
            merged,
        }
    }

    /// Hashes the run's output counts as for `--output-same`. A merged run (attach) also counts with surrounding
    /// whitespace trimmed: Claude Code trims the output it reports to the hook (seen: the trailing newline; which
    /// whitespace exactly is not documented), so the re-run is compared in each of these forms.
    pub fn output_hashes(&self) -> Vec<Hash> {
        let mut v = vec![self.output.clone()];
        if self.merged {
            let s = &self.stdout;
            let end = s
                .iter()
                .rposition(|c| !c.is_ascii_whitespace())
                .map_or(0, |i| i + 1);
            let start = s[..end]
                .iter()
                .position(|c| !c.is_ascii_whitespace())
                .unwrap_or(end);
            let newlines = s
                .iter()
                .rposition(|&c| c != b'\n' && c != b'\r')
                .map_or(0, |i| i + 1);
            for t in [&s[..newlines], &s[..end], &s[start..end]] {
                let h = output_hash(t, b"");
                if !v.contains(&h) {
                    v.push(h);
                }
            }
        }
        v
    }

    /// Text for output matching: stdout, newline, stderr.
    pub fn text(&self) -> String {
        output_text(&self.stdout, &self.stderr)
    }
}

/// Hash over stdout, a 0 byte and stderr (as the hook hashes an observation).
pub fn output_hash(stdout: &[u8], stderr: &[u8]) -> Hash {
    let mut all = stdout.to_vec();
    all.push(0);
    all.extend_from_slice(stderr);
    hash_bytes(&all)
}

pub fn output_text(stdout: &[u8], stderr: &[u8]) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    )
}

fn regex(pattern: &str) -> Result<regex_automata::meta::Regex> {
    regex_automata::meta::Regex::builder()
        .syntax(regex_automata::util::syntax::Config::new().multi_line(true))
        .build(pattern)
        .map_err(|e| Error(format!("--output-regex {pattern}: {e}")))
}

/// A regex that matches the empty string (``, `.*`, `^`, `x?`) holds for any output.
fn regex_for_check(pattern: &str) -> Result<regex_automata::meta::Regex> {
    let r = regex(pattern)?;
    if r.is_match("") {
        return err(format!(
            "--output-regex {pattern}: matches the empty string, so it holds for any output"
        ));
    }
    Ok(r)
}

/// Validates the expectation up front (regex compiles, does not hold for everything), so no uncheckable
/// or vacuous evidence is recorded.
pub fn validate_expectation(e: &OutputExpectation) -> Result<()> {
    match e {
        OutputExpectation::Regex { pattern } => regex_for_check(pattern).map(|_| ()),
        OutputExpectation::Contains { text } if text.trim().is_empty() => {
            err("--output-contains: empty text holds for any output")
        }
        _ => Ok(()),
    }
}

/// The same for an extractor: an empty quote is contained in every page.
pub fn validate_extractor(x: &Extractor) -> Result<()> {
    match x {
        Extractor::Quote { text } if text.trim().is_empty() => {
            err("--quote: empty text is contained in every page")
        }
        _ => Ok(()),
    }
}

/// `text`: output as text (for contains/regex), `hashes`: the forms of the output hash that count (for same,
/// see `Run::output_hashes`). Vacuous expectations (recorded before they were rejected) do not hold.
pub fn output_matches(e: &OutputExpectation, text: Option<&str>, hashes: &[Hash]) -> bool {
    match e {
        OutputExpectation::Same { hash: h } => hashes.contains(h),
        OutputExpectation::Contains { text: t } => {
            !t.trim().is_empty() && text.is_some_and(|x| squash(x).contains(&squash(t)))
        }
        OutputExpectation::Regex { pattern } => {
            text.is_some_and(|x| regex_for_check(pattern).is_ok_and(|r| r.is_match(x)))
        }
    }
}

// ---------- Output cache (only after consent; only output matching reads it) ----------

pub const CACHE_MAX_BYTES: usize = 64 * 1024;
pub const CACHE_MAX_FILES: usize = 200;

fn cache_dir(root: &Path) -> std::path::PathBuf {
    root.join(crate::store::DIR).join("cache").join("outputs")
}

fn hash_ok(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit())
}

/// Stores an output (mode 600, directories 700) and evicts the oldest beyond 200.
pub fn keep_output(root: &Path, hash: &str, text: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    if text.len() > CACHE_MAX_BYTES || !hash_ok(hash) {
        return Ok(());
    }
    let dir = cache_dir(root);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let top = dir.parent().expect("cache");
    for d in [top, dir.as_path()] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700))?;
    }
    let gi = top.join(".gitignore");
    if !gi.exists() {
        std::fs::write(&gi, "*\n")?;
    }
    let target = dir.join(hash);
    let tmp = dir.join(format!(".{hash}.tmp"));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(text.as_bytes())?;
    drop(f);
    std::fs::rename(&tmp, &target)?;
    let mut all: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| hash_ok(&e.file_name().to_string_lossy()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if all.len() > CACHE_MAX_FILES {
        all.sort();
        for (_, p) in &all[..all.len() - CACHE_MAX_FILES] {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

pub fn read_output(root: &Path, hash: &str) -> Option<String> {
    if !hash_ok(hash) {
        return None;
    }
    std::fs::read_to_string(cache_dir(root).join(hash)).ok()
}

/// Deletes all stored outputs; returns their number.
pub fn clear_cache(root: &Path) -> Result<usize> {
    let dir = cache_dir(root);
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Ok(0);
    };
    let mut n = 0;
    for e in rd {
        let e = e?;
        std::fs::remove_file(e.path())?;
        n += 1;
    }
    Ok(n)
}

/// Runs argv directly (no shell). Whoever needs a shell writes `sh -c '…'`.
pub fn command(root: &Path, cwd: &str, argv: &[String]) -> Result<Run> {
    Ok(capture(root, cwd, argv, false, None)?.expect("no timeout"))
}

/// Runs argv like `command`, at most for `timeout` (`None`: no limit). `merged`: stdout and stderr go into one
/// pipe, as Claude Code captures a Bash call. With a timeout the command runs in its own process group, and when
/// the time is up (including its output pipes being closed) the whole group is killed and the result is `Ok(None)`;
/// Ctrl+C and termination signals are passed on to the group while it runs.
pub fn command_for_check(
    root: &Path,
    cwd: &str,
    argv: &[String],
    merged: bool,
    timeout: Option<Duration>,
) -> Result<Option<Run>> {
    capture(root, cwd, argv, merged, timeout)
}

fn capture(
    root: &Path,
    cwd: &str,
    argv: &[String],
    merged: bool,
    timeout: Option<Duration>,
) -> Result<Option<Run>> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Instant;
    let (prog, args) = argv
        .split_first()
        .ok_or_else(|| Error("empty command".into()))?;
    let deadline = timeout.map(|t| Instant::now() + t);
    let mut c = Command::new(prog);
    c.args(args)
        .current_dir(root.join(cwd))
        .stdin(Stdio::null());
    let mut one = None;
    if merged {
        let (r, w) = std::io::pipe()?;
        c.stdout(w.try_clone()?).stderr(w);
        one = Some(r);
    } else {
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    if timeout.is_some() {
        c.process_group(0);
    }
    let mut child = c.spawn().map_err(|e| Error(format!("{prog}: {e}")))?;
    drop(c); // closes our copies of the write end, so the reader sees the end of the output
    let group = child.id() as i32;
    let _forward = timeout.map(|_| signals::Forward::new(group));
    fn reader(mut r: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut v = vec![];
            let _ = r.read_to_end(&mut v);
            let _ = tx.send(v);
        });
        rx
    }
    let (out, err) = match one {
        Some(r) => (reader(r), None),
        None => (
            reader(child.stdout.take().expect("piped")),
            Some(reader(child.stderr.take().expect("piped"))),
        ),
    };
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break Some(s);
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let get = |rx: &mpsc::Receiver<Vec<u8>>| match deadline {
        Some(d) => rx
            .recv_timeout(d.saturating_duration_since(Instant::now()))
            .ok(),
        None => rx.recv().ok(),
    };
    let done = status.and_then(|s| {
        let stdout = get(&out)?;
        let stderr = match &err {
            Some(rx) => get(rx)?,
            None => vec![],
        };
        Some((s, stdout, stderr))
    });
    let Some((status, stdout, stderr)) = done else {
        // Before the first process is reaped, or while others still hold its pipes, the group id is in use
        signals::kill_group(group);
        let _ = child.wait();
        return Ok(None);
    };
    Ok(Some(Run::new(status.code(), stdout, stderr, merged)))
}

/// Passing signals on to the process group of a running command, and killing it.
mod signals {
    use std::sync::Once;
    use std::sync::atomic::{AtomicI32, Ordering};

    static GROUP: AtomicI32 = AtomicI32::new(0);
    static INSTALL: Once = Once::new();

    /// Passes the signal on to the running group, then ends underpin as the signal would have.
    /// Only async-signal-safe calls.
    extern "C" fn pass_on(sig: libc::c_int) {
        let g = GROUP.load(Ordering::SeqCst);
        // SAFETY: kill, signal and raise are async-signal-safe and take plain integers.
        unsafe {
            if g > 0 {
                libc::kill(-g, sig);
            }
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }

    /// While it lives, SIGINT, SIGTERM and SIGHUP are passed on to `group`.
    pub struct Forward;

    impl Forward {
        pub fn new(group: i32) -> Forward {
            INSTALL.call_once(|| {
                for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
                    // SAFETY: installs a handler that only makes async-signal-safe calls.
                    unsafe {
                        libc::signal(sig, pass_on as *const () as libc::sighandler_t);
                    }
                }
            });
            GROUP.store(group, Ordering::SeqCst);
            Forward
        }
    }

    impl Drop for Forward {
        fn drop(&mut self) {
            GROUP.store(0, Ordering::SeqCst);
        }
    }

    pub fn kill_group(group: i32) {
        // SAFETY: sends SIGKILL to the process group the command was started in (its own, never ours).
        unsafe {
            libc::kill(-group, libc::SIGKILL);
        }
    }
}

/// Hash value of a listed file that cannot be read (broken symlink, no permission): differs from every content hash,
/// so the evidence counts as changed.
pub const UNREADABLE: &str = "unreadable";

/// Hashes of all files under the root that match one of the patterns (relative paths, with `/`).
/// Like `file_hashes`, but every pattern must match at least one file when recording, and every matching file
/// must be readable. Otherwise the evidence would never expire (a pattern without matches stays without matches).
pub fn file_hashes_for_record(root: &Path, patterns: &[String]) -> Result<BTreeMap<String, Hash>> {
    let m = file_hashes(root, patterns)?;
    if let Some((f, _)) = m.iter().find(|(_, h)| *h == UNREADABLE) {
        return err(format!(
            "file {f} matches a file pattern but cannot be read (broken symlink or no permission)"
        ));
    }
    for g in patterns {
        let single = Glob::new(g)
            .map_err(|e| Error(format!("pattern {g}: {e}")))?
            .compile_matcher();
        if !m.keys().any(|k| single.is_match(k)) {
            return err(format!(
                "file pattern {g} matches no file (relative to the ledger root)"
            ));
        }
    }
    Ok(m)
}

/// Only the matching files count: a path that does not match is never read, so an unreadable directory or a broken
/// symlink elsewhere changes nothing. A matching file that cannot be read gets the hash `UNREADABLE`.
pub fn file_hashes(root: &Path, patterns: &[String]) -> Result<BTreeMap<String, Hash>> {
    let mut m = BTreeMap::new();
    walk_files(root, patterns, |rel, p| {
        let h = std::fs::read(p).map_or_else(|_| UNREADABLE.to_string(), |c| hash_bytes(&c));
        m.insert(rel, h);
    })?;
    Ok(m)
}

/// Length and modification time of the matching files (watch: cheaper than hashes); unreadable ones are left out.
pub fn file_stamps(
    root: &Path,
    patterns: &[String],
) -> Result<BTreeMap<String, (u64, Option<std::time::SystemTime>)>> {
    let mut m = BTreeMap::new();
    walk_files(root, patterns, |rel, p| {
        if let Ok(md) = std::fs::metadata(p) {
            m.insert(rel, (md.len(), md.modified().ok()));
        }
    })?;
    Ok(m)
}

/// Calls `f` for every non-directory entry that matches a pattern. Directories that cannot be read are skipped
/// (files in them count as missing); symlinks are not followed into directories.
fn walk_files(root: &Path, patterns: &[String], mut f: impl FnMut(String, &Path)) -> Result<()> {
    if patterns.is_empty() {
        return Ok(());
    }
    let mut b = GlobSetBuilder::new();
    for g in patterns {
        b.add(Glob::new(g).map_err(|e| Error(format!("pattern {g}: {e}")))?);
    }
    let set = b.build().map_err(|e| Error(e.to_string()))?;
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            if d == root {
                return err(format!("cannot read the ledger root {}", root.display()));
            }
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                if name != ".git" && name != crate::store::DIR {
                    stack.push(p);
                }
                continue;
            }
            if t.is_symlink() && std::fs::metadata(&p).is_ok_and(|m| m.is_dir()) {
                continue;
            }
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            if set.is_match(&rel) {
                f(rel, &p);
            }
        }
    }
    Ok(())
}

/// Where sources come from: the network, or in a replay ledger an archive (URL × time → response).
pub enum Fetch {
    Net,
    /// `<dir>/index.jsonl`: lines `{"url":…, "from":"<time>", "file":"<relative path>"}`.
    /// The entry with the latest `from` ≤ now applies.
    Archive {
        dir: std::path::PathBuf,
        now: i64,
    },
}

impl Fetch {
    /// `reach` applies to the network; an archive is read as it is.
    pub fn get(&self, url: &str, reach: Reach) -> Result<Vec<u8>> {
        match self {
            Fetch::Net => fetch(url, reach),
            Fetch::Archive { dir, now } => {
                let index = std::fs::read_to_string(dir.join("index.jsonl"))
                    .map_err(|e| Error(format!("archive: {e}")))?;
                let mut best: Option<(i64, String)> = None;
                for (i, l) in index
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| !l.trim().is_empty())
                {
                    let v: serde_json::Value = serde_json::from_str(l)
                        .map_err(|e| Error(format!("archive line {}: {e}", i + 1)))?;
                    let (Some(u), Some(from), Some(f)) =
                        (v["url"].as_str(), v["from"].as_str(), v["file"].as_str())
                    else {
                        return err(format!("archive line {}: url, from, file required", i + 1));
                    };
                    let from = crate::time::parse(from)
                        .ok_or_else(|| Error(format!("archive line {}: time {from}", i + 1)))?;
                    if u == url && from <= *now && best.as_ref().is_none_or(|(b, _)| from >= *b) {
                        best = Some((from, f.to_string()));
                    }
                }
                let (_, f) = best.ok_or_else(|| {
                    Error(format!(
                        "archive: no response for {url} at {}",
                        crate::time::format(*now)
                    ))
                })?;
                if f.contains("..") || f.starts_with('/') {
                    return err(format!("archive: path not allowed: {f}"));
                }
                Ok(std::fs::read(dir.join(&f)).map_err(|e| Error(format!("archive {f}: {e}")))?)
            }
        }
    }
}

/// Which hosts a fetch may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// any host: the human chose the URL (CLI)
    Any,
    /// no loopback, link-local or unspecified address: an agent chose the URL (MCP, and audits of what it recorded)
    Public,
}

/// Whether the URL's host is a loopback, link-local or unspecified address, `localhost`, or an unusual numeric form
/// (such as `127.1` or `2130706433`) that resolvers may map to one. Literal hosts only; `fetch` also checks
/// every address a name resolves to.
pub fn local_host(url: &str) -> bool {
    use std::net::IpAddr;
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    }
    .trim_end_matches('.')
    .to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(ip) => local_ip(ip),
        Err(_) => {
            host == "localhost"
                || host.ends_with(".localhost")
                || host
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() || c == '.' || c == 'x')
                    && host.chars().any(|c| c.is_ascii_digit())
        }
    }
}

/// Loopback, link-local or unspecified (also as an IPv4-mapped IPv6 address).
pub fn local_ip(ip: std::net::IpAddr) -> bool {
    use std::net::{IpAddr, Ipv4Addr};
    let v4 = |a: Ipv4Addr| a.is_loopback() || a.is_link_local() || a.is_unspecified();
    match ip {
        IpAddr::V4(a) => v4(a),
        IpAddr::V6(a) => {
            a.is_loopback()
                || a.is_unspecified()
                || (a.segments()[0] & 0xffc0) == 0xfe80
                || a.to_ipv4_mapped().is_some_and(v4)
        }
    }
}

/// Reach for a fetch on behalf of a channel: only the human (CLI) may fetch local addresses.
pub fn reach(channel: crate::model::Channel) -> Reach {
    match channel {
        crate::model::Channel::Cli => Reach::Any,
        _ => Reach::Public,
    }
}

/// At most this many redirects are followed; each one is checked like the first URL.
pub const MAX_REDIRECTS: usize = 5;

/// Resolves names like ureq does, but with `Reach::Public` refuses names that resolve to a local address.
/// The connection uses exactly the addresses checked here, so a second lookup cannot swap them.
#[derive(Debug)]
struct Resolver(Reach);

impl ureq::unversioned::resolver::Resolver for Resolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> std::result::Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let addrs = ureq::unversioned::resolver::DefaultResolver::default()
            .resolve(uri, config, timeout)?;
        if self.0 == Reach::Public && addrs.iter().any(|a| local_ip(a.ip())) {
            return Err(ureq::Error::Io(std::io::Error::other(format!(
                "cite via MCP does not fetch local or link-local addresses: {} resolves to one (use the CLI)",
                uri.host().unwrap_or("")
            ))));
        }
        Ok(addrs)
    }
}

/// Scheme and literal host of one hop.
fn hop_allowed(url: &str, reach: Reach) -> Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return err(format!("only http/https allowed: {url}"));
    }
    if reach == Reach::Public && local_host(url) {
        return err(format!(
            "cite via MCP does not fetch local or link-local addresses: {url} (use the CLI)"
        ));
    }
    Ok(())
}

/// Fetches without automatic redirects: every hop is checked by `hop_allowed` and, for `Reach::Public`,
/// every resolved address by the resolver.
pub fn fetch(url: &str, reach: Reach) -> Result<Vec<u8>> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!("underpin/", env!("CARGO_PKG_VERSION")))
        .max_redirects(0)
        .build();
    let agent = ureq::Agent::with_parts(
        config,
        ureq::unversioned::transport::DefaultConnector::new(),
        Resolver(reach),
    );
    fetch_hops(&agent, url, &|u| hop_allowed(u, reach))
}

fn fetch_hops(
    agent: &ureq::Agent,
    url: &str,
    allowed: &dyn Fn(&str) -> Result<()>,
) -> Result<Vec<u8>> {
    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        allowed(&url)?;
        let mut r = agent
            .get(&url)
            .call()
            .map_err(|e| Error(format!("{url}: {e}")))?;
        if r.status().is_redirection() {
            let to = r
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error(format!("{url}: redirect without a Location header")))?;
            url = join_url(&url, to);
            continue;
        }
        return r
            .body_mut()
            .with_config()
            .limit(MAX_BYTES)
            .read_to_vec()
            .map_err(|e| Error(format!("{url}: {e}")));
    }
    err(format!("{url}: more than {MAX_REDIRECTS} redirects"))
}

/// Resolves a Location header against the URL that sent it (absolute, `//host…`, `/path` or a relative path).
fn join_url(base: &str, to: &str) -> String {
    let absolute = to.split_once("://").is_some_and(|(s, _)| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if absolute {
        return to.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("http", base));
    if let Some(r) = to.strip_prefix("//") {
        return format!("{scheme}://{r}");
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    if to.starts_with('/') {
        return format!("{scheme}://{authority}{to}");
    }
    let path = path.split(['?', '#']).next().unwrap_or("");
    let dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    format!("{scheme}://{authority}{dir}{to}")
}

/// Collapses whitespace.
fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extracts the value that is stored as `expected` and compared on checks.
/// `Ok(None)`: the extractor does not apply (quote missing, path missing, wrong type).
pub fn extract(x: &Extractor, content: &[u8]) -> Result<Option<String>> {
    let text = String::from_utf8_lossy(content);
    match x {
        Extractor::Quote { text: quote } => {
            let q = squash(quote);
            Ok((!q.is_empty() && squash(&text).contains(&q)).then_some(q))
        }
        Extractor::Json {
            path,
            buckets,
            date_only,
        } => {
            let v: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| Error(format!("not JSON: {e}")))?;
            let Some(w) = json_path(&v, path)? else {
                return Ok(None);
            };
            if let Some(st) = buckets {
                return Ok(w.as_f64().map(|x| bucket(x, st)));
            }
            if *date_only {
                return Ok(w
                    .as_str()
                    .and_then(|s| crate::time::parse(s.get(..10)?).map(|_| s[..10].to_string())));
            }
            Ok(Some(canonical(w)))
        }
    }
}

/// Paths like `.tag_name`, `.[0].commit.date`, `.items[2].name`, `.` for the root.
pub fn json_path<'a>(
    v: &'a serde_json::Value,
    path: &str,
) -> Result<Option<&'a serde_json::Value>> {
    let rest = path
        .strip_prefix('.')
        .ok_or_else(|| Error(format!("path must start with .: {path}")))?;
    let mut cur = v;
    for seg in rest.split('.').filter(|s| !s.is_empty()) {
        let (name, mut idx) = match seg.find('[') {
            Some(i) => (&seg[..i], &seg[i..]),
            None => (seg, ""),
        };
        if !name.is_empty() {
            match cur.get(name) {
                Some(n) => cur = n,
                None => return Ok(None),
            }
        }
        while let Some(r) = idx.strip_prefix('[') {
            let end = r
                .find(']')
                .ok_or_else(|| Error(format!("missing ] in {path}")))?;
            let i: usize = r[..end]
                .parse()
                .map_err(|_| Error(format!("invalid index in {path}")))?;
            match cur.get(i) {
                Some(n) => cur = n,
                None => return Ok(None),
            }
            idx = &r[end + 1..];
        }
        if !idx.is_empty() {
            return err(format!("invalid segment {seg} in {path}"));
        }
    }
    Ok(Some(cur))
}

/// Maps a number to its interval, e.g. bounds 1000,5000 → "<1000", "1000..5000", ">=5000".
pub fn bucket(x: f64, bounds: &[f64]) -> String {
    let mut g = bounds.to_vec();
    g.sort_by(f64::total_cmp);
    match g.iter().position(|&b| x < b) {
        Some(0) => format!("<{}", g[0]),
        Some(i) => format!("{}..{}", g[i - 1], g[i]),
        None => format!(">={}", g.last().copied().unwrap_or(f64::NAN)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(
        path: &str,
        buckets: Option<Vec<f64>>,
        date_only: bool,
        content: &str,
    ) -> Option<String> {
        extract(
            &Extractor::Json {
                path: path.into(),
                buckets,
                date_only,
            },
            content.as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn extractors() {
        let gh = r#"[{"commit":{"committer":{"date":"2026-10-20T08:15:00Z"}}}]"#;
        assert_eq!(
            json(".[0].commit.committer.date", None, true, gh).as_deref(),
            Some("2026-10-20")
        );
        assert_eq!(
            json(".tag_name", None, false, r#"{"tag_name":"v1.2"}"#).as_deref(),
            Some("\"v1.2\"")
        );
        assert_eq!(
            json(".a.b[1]", None, false, r#"{"a":{"b":[1,{"y":2,"x":1}]}}"#).as_deref(),
            Some(r#"{"x":1,"y":2}"#)
        );
        assert_eq!(json(".missing", None, false, "{}"), None);
        let st = Some(vec![5000.0, 1000.0, 20000.0]);
        assert_eq!(
            json(".n", st.clone(), false, r#"{"n":12345}"#).as_deref(),
            Some("5000..20000")
        );
        assert_eq!(
            json(".n", st.clone(), false, r#"{"n":12999}"#).as_deref(),
            Some("5000..20000")
        );
        assert_eq!(
            json(".n", st.clone(), false, r#"{"n":999}"#).as_deref(),
            Some("<1000")
        );
        assert_eq!(
            json(".n", st, false, r#"{"n":20000}"#).as_deref(),
            Some(">=20000")
        );
        let z = Extractor::Quote {
            text: "Hello   world".into(),
        };
        assert_eq!(
            extract(&z, b"<p>Hello\n world</p>").unwrap().as_deref(),
            Some("Hello world")
        );
        assert_eq!(extract(&z, b"Hello earth").unwrap(), None);
    }

    /// Serves `responses` in order, one per connection; returns the base URL.
    fn server(responses: Vec<String>) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for r in responses {
                let (mut s, _) = l.accept().unwrap();
                let _ = s.read(&mut [0u8; 4096]);
                let _ = s.write_all(r.as_bytes());
            }
        });
        url
    }

    fn redirect(to: &str) -> String {
        format!(
            "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn redirects_are_followed_by_hand_and_each_hop_is_checked() {
        let agent = |reach| {
            ureq::Agent::with_parts(
                ureq::Agent::config_builder().max_redirects(0).build(),
                ureq::unversioned::transport::DefaultConnector::new(),
                Resolver(reach),
            )
        };
        // relative Location, then an absolute one
        let u = server(vec![redirect("next"), redirect("/b/end"), ok("done")]);
        let seen = std::cell::RefCell::new(vec![]);
        let got = fetch_hops(&agent(Reach::Any), &format!("{u}/a/start"), &|x| {
            seen.borrow_mut().push(x.to_string());
            Ok(())
        });
        assert_eq!(got.unwrap(), b"done");
        assert_eq!(
            *seen.borrow(),
            [
                format!("{u}/a/start"),
                format!("{u}/a/next"),
                format!("{u}/b/end")
            ]
        );
        // a hop that the check refuses is not requested
        let target = server(vec![ok("secret")]);
        let u = server(vec![redirect(&format!("{target}/"))]);
        let e = fetch_hops(&agent(Reach::Any), &u, &|x| {
            if x.starts_with(&target) {
                err("refused")
            } else {
                Ok(())
            }
        });
        assert_eq!(e.unwrap_err().0, "refused");
        // at most MAX_REDIRECTS redirects
        let u = server(vec![redirect("/x"); MAX_REDIRECTS + 1]);
        let e = fetch_hops(&agent(Reach::Any), &u, &|_| Ok(())).unwrap_err();
        assert!(e.0.contains("more than 5 redirects"), "{e}");
        // the resolver refuses a name that resolves to a local address, even if the literal check let it through
        let u = server(vec![ok("secret")]);
        let port = u.rsplit(':').next().unwrap();
        let e = fetch_hops(
            &agent(Reach::Public),
            &format!("http://localhost:{port}/"),
            &|_| Ok(()),
        )
        .unwrap_err();
        assert!(e.0.contains("resolves to one"), "{e}");
        // non-http schemes are refused on every hop
        assert!(hop_allowed("file:///etc/passwd", Reach::Any).is_err());
        assert!(hop_allowed("http://127.0.0.1/", Reach::Public).is_err());
        assert!(hop_allowed("http://127.0.0.1/", Reach::Any).is_ok());
    }

    #[test]
    fn location_headers_are_resolved_against_the_url() {
        let b = "https://h.example:8443/a/b?q=1";
        assert_eq!(join_url(b, "http://x.example/y"), "http://x.example/y");
        assert_eq!(join_url(b, "//x.example/y"), "https://x.example/y");
        assert_eq!(join_url(b, "/y"), "https://h.example:8443/y");
        assert_eq!(join_url(b, "y"), "https://h.example:8443/a/y");
        assert_eq!(join_url("https://h.example", "y"), "https://h.example/y");
        assert_eq!(join_url(b, "file:///etc/passwd"), "file:///etc/passwd");
    }

    #[test]
    fn local_hosts() {
        for u in [
            "http://localhost:8080/x",
            "http://LOCALHOST./",
            "http://a.localhost/",
            "http://127.0.0.1/",
            "https://user@127.0.0.2:9/",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]:7878/",
            "http://[fe80::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://0.0.0.0/",
            "http://127.1/",
            "http://2130706433/",
            "http://0x7f000001/",
        ] {
            assert!(local_host(u), "{u}");
        }
        for u in [
            "https://api.github.com/repos/o/r",
            "https://example.org:8443/a",
            "http://192.0.2.1/",
            "https://deadbeef.example/",
        ] {
            assert!(!local_host(u), "{u}");
        }
    }
}
