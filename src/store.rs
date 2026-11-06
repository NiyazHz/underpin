//! The ledger on disk: `.underpin/objects/<hash>.json`, `.underpin/log.jsonl` (hash chain), file lock.

use crate::model::{Channel, Entry, Event, Hash, Object, canonical, hash_bytes};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const DIR: &str = ".underpin";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Config {
    pub version: u32,
    #[serde(default)]
    pub replay: bool,
    /// The hook stores command outputs in `.underpin/cache/outputs/` (only after consent, v0.2b)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_outputs: bool,
}

pub struct Ledger {
    pub root: PathBuf,
    pub config: Config,
    pub objects: HashMap<Hash, Object>,
    pub entries: Vec<Entry>,
    /// Hash of every entry (chain)
    pub entry_hashes: Vec<Hash>,
    /// #n → object hash
    pub numbers: Vec<Hash>,
    /// object hash → first number
    first: HashMap<Hash, usize>,
    /// @n → index of the log entry
    pub observations: Vec<usize>,
}

#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error(e.to_string())
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub fn err<T>(s: impl Into<String>) -> Result<T> {
    Err(Error(s.into()))
}

/// Searches `.underpin` from the start directory upwards (like git).
pub fn find_root(start: &Path) -> Option<PathBuf> {
    let mut p = start.to_path_buf();
    loop {
        if p.join(DIR).is_dir() {
            return Some(p);
        }
        if !p.pop() {
            return None;
        }
    }
}

pub fn init(root: &Path, replay: bool) -> Result<bool> {
    let q = root.join(DIR);
    if q.join("config.json").exists() {
        return Ok(false);
    }
    fs::create_dir_all(q.join("objects"))?;
    let c = Config {
        version: 1,
        replay,
        keep_outputs: false,
    };
    fs::write(q.join("config.json"), canonical(&c) + "\n")?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(q.join("log.jsonl"))?;
    Ok(true)
}

pub fn config(root: &Path) -> Result<Config> {
    serde_json::from_str(&fs::read_to_string(root.join(DIR).join("config.json"))?)
        .map_err(|e| Error(format!("config.json: {e}")))
}

/// Exclusive lock for the duration of a write operation.
pub struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Lock first and open afterwards, so the writer sees the newest log.
pub fn lock(root: &Path) -> Result<(Lock, Ledger)> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(DIR).join("lock"))?;
    f.lock()?;
    Ok((Lock(f), Ledger::open(root)?))
}

/// Opens the ledger under the lock and releases it again: a consistent read for planning slow work
/// (commands, fetches) that must not hold the lock. Whoever appends afterwards locks and reopens.
pub fn read(root: &Path) -> Result<Ledger> {
    Ok(lock(root)?.1)
}

impl Ledger {
    pub fn open(root: &Path) -> Result<Ledger> {
        let q = root.join(DIR);
        let config: Config = serde_json::from_str(&fs::read_to_string(q.join("config.json"))?)
            .map_err(|e| Error(format!("config.json: {e}")))?;
        let mut b = Ledger {
            root: root.to_path_buf(),
            config,
            objects: HashMap::new(),
            entries: vec![],
            entry_hashes: vec![],
            numbers: vec![],
            first: HashMap::new(),
            observations: vec![],
        };
        let log = fs::read_to_string(q.join("log.jsonl"))?;
        for (i, l) in log.lines().enumerate() {
            let e: Entry = serde_json::from_str(l)
                .map_err(|err| Error(format!("log.jsonl line {}: {err}", i + 1)))?;
            if let Event::Record { object, .. } = &e.event {
                if !b.objects.contains_key(object) {
                    let o = b.read_object(object)?;
                    b.objects.insert(object.clone(), o);
                }
                b.numbers.push(object.clone());
                b.first.entry(object.clone()).or_insert(b.numbers.len());
            }
            if matches!(e.event, Event::Observation { .. }) {
                b.observations.push(b.entries.len());
            }
            b.entry_hashes.push(hash_bytes(l.as_bytes()));
            b.entries.push(e);
        }
        Ok(b)
    }

    fn object_path(&self, h: &str) -> PathBuf {
        self.root
            .join(DIR)
            .join("objects")
            .join(format!("{h}.json"))
    }

    fn read_object(&self, h: &str) -> Result<Object> {
        let s = fs::read_to_string(self.object_path(h))
            .map_err(|e| Error(format!("object {h}: {e}")))?;
        serde_json::from_str(&s).map_err(|e| Error(format!("object {h}: {e}")))
    }

    /// Appends events. The caller holds the lock and opened the ledger after taking it.
    pub fn append(
        &mut self,
        author: &str,
        channel: Channel,
        time: &str,
        events: Vec<Event>,
    ) -> Result<()> {
        let mut f = OpenOptions::new()
            .append(true)
            .open(self.root.join(DIR).join("log.jsonl"))?;
        let mut buf = String::new();
        for ev in events {
            let e = Entry {
                prev: self.entry_hashes.last().cloned(),
                time: time.to_string(),
                author: author.to_string(),
                channel,
                event: ev,
            };
            let l = canonical(&e);
            if let Event::Record { object, .. } = &e.event {
                self.numbers.push(object.clone());
                self.first
                    .entry(object.clone())
                    .or_insert(self.numbers.len());
            }
            if matches!(e.event, Event::Observation { .. }) {
                self.observations.push(self.entries.len());
            }
            self.entry_hashes.push(hash_bytes(l.as_bytes()));
            self.entries.push(e);
            buf.push_str(&l);
            buf.push('\n');
        }
        f.write_all(buf.as_bytes())?;
        f.sync_all()?;
        Ok(())
    }

    /// Writes the object (if new) and returns the record event with the next number.
    /// `pending`: records not yet appended in the same batch.
    pub fn store(&mut self, o: Object, pending: u64) -> Result<(Hash, Event)> {
        let h = o.hash();
        let p = self.object_path(&h);
        if !p.exists() {
            let tmp = p.with_extension("tmp");
            fs::write(&tmp, canonical(&o))?;
            fs::rename(&tmp, &p)?;
        }
        self.objects.insert(h.clone(), o);
        let nr = self.numbers.len() as u64 + 1 + pending;
        Ok((h.clone(), Event::Record { nr, object: h }))
    }

    /// `#n` or a unique hash prefix (at least 4 characters).
    pub fn resolve(&self, r: &str) -> Result<Hash> {
        if let Some(n) = r.strip_prefix('#') {
            let n: usize = n
                .parse()
                .map_err(|_| Error(format!("invalid number: {r}")))?;
            return self
                .numbers
                .get(n.wrapping_sub(1))
                .cloned()
                .ok_or_else(|| Error(format!("unknown: {r}")));
        }
        if r.len() < 4 || !r.chars().all(|c| c.is_ascii_hexdigit()) {
            return err(format!("neither #n nor a hash prefix: {r}"));
        }
        let mut hits = self.objects.keys().filter(|h| h.starts_with(r));
        match (hits.next(), hits.next()) {
            (Some(h), None) => Ok(h.clone()),
            (None, _) => err(format!("unknown: {r}")),
            _ => err(format!("ambiguous: {r}")),
        }
    }

    /// First number under which an object was recorded.
    pub fn number(&self, h: &str) -> Option<usize> {
        self.first.get(h).copied()
    }

    /// Checks object hashes, chain, numbers and references. Returns all findings.
    pub fn fsck(root: &Path) -> Result<Vec<String>> {
        let q = root.join(DIR);
        let mut findings = vec![];
        let mut known = HashMap::new();
        for e in fs::read_dir(q.join("objects"))? {
            let p = e?.path();
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            let content = fs::read(&p)?;
            if hash_bytes(&content) != name {
                findings.push(format!("object {name}: content does not match its hash"));
                continue;
            }
            match serde_json::from_slice::<Object>(&content) {
                Ok(o) if canonical(&o).as_bytes() == content.as_slice() => {
                    known.insert(name, o);
                }
                Ok(_) => findings.push(format!("object {name}: not canonical")),
                Err(err) => findings.push(format!("object {name}: {err}")),
            }
        }
        let log = fs::read_to_string(q.join("log.jsonl"))?;
        let (mut prev, mut nr) = (None::<Hash>, 0u64);
        let mut seen_entries = std::collections::HashSet::new();
        for (i, l) in log.lines().enumerate() {
            let at = format!("log.jsonl line {}", i + 1);
            let e: Entry = match serde_json::from_str(l) {
                Ok(e) => e,
                Err(err) => {
                    findings.push(format!("{at}: {err}"));
                    prev = Some(hash_bytes(l.as_bytes()));
                    continue;
                }
            };
            if canonical(&e) != l {
                findings.push(format!("{at}: not canonical"));
            }
            if e.prev != prev {
                findings.push(format!("{at}: chain broken (prev does not match)"));
            }
            let refs: Vec<&Hash> = match &e.event {
                Event::Record { nr: n, object } => {
                    nr += 1;
                    if *n != nr {
                        findings.push(format!("{at}: number {n}, expected {nr}"));
                    }
                    vec![object]
                }
                Event::Check { evidence, .. } => vec![evidence],
                Event::Retract { object, .. } => vec![object],
                Event::Observation { .. } => vec![],
                Event::Attach {
                    observation,
                    evidence,
                } => {
                    if !seen_entries.contains(observation) {
                        findings.push(format!(
                            "{at}: reference to unknown observation {observation}"
                        ));
                    }
                    vec![evidence]
                }
            };
            for h in refs {
                if !known.contains_key(h) {
                    findings.push(format!("{at}: reference to missing or broken object {h}"));
                }
            }
            prev = Some(hash_bytes(l.as_bytes()));
            seen_entries.insert(hash_bytes(l.as_bytes()));
        }
        for (h, o) in &known {
            let refs: Vec<&Hash> = match o {
                Object::Claim { depends_on, .. } => depends_on.iter().collect(),
                Object::Evidence { claim, .. } => vec![claim],
            };
            for r in refs {
                if !known.contains_key(r) {
                    findings.push(format!("object {h}: refers to missing object {r}"));
                }
            }
        }
        Ok(findings)
    }
}
