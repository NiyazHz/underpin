//! Objects (immutable, content-addressed) and log events. See docs/dev/SPEC-v0.1.md §3.

use serde::{Deserialize, Serialize};

pub type Hash = String;

/// Canonical JSON: sorted keys (serde_json::Map is a BTreeMap without `preserve_order`), no whitespace.
pub fn canonical<T: Serialize>(value: &T) -> String {
    let v = serde_json::to_value(value).expect("serializable");
    serde_json::to_string(&v).expect("serializable")
}

pub fn hash_bytes(b: &[u8]) -> Hash {
    blake3::hash(b).to_hex().to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "object", rename_all = "snake_case")]
pub enum Object {
    Claim {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        /// Sorted and deduplicated, so that equal content yields an equal hash.
        depends_on: Vec<Hash>,
    },
    Evidence {
        claim: Hash,
        #[serde(flatten)]
        payload: Payload,
        expiry: String,
        checker: Origin,
    },
}

impl Object {
    pub fn hash(&self) -> Hash {
        hash_bytes(canonical(self).as_bytes())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Payload {
    Command {
        argv: Vec<String>,
        /// relative to the ledger root, "." for the root
        cwd: String,
        expected_exit: Exit,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
        /// Expectation about the output (v0.2b). Without it the object stays as before (same hash).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<OutputExpectation>,
        /// The output was recorded the way Claude Code reports a Bash call (attach): stdout and stderr in one stream,
        /// surrounding whitespace trimmed. The audit captures the re-run the same way.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        merged_output: bool,
    },
    Source {
        url: String,
        extractor: Extractor,
        expected: String,
    },
    Derivation {
        rule: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    Code(i32),
    Nonzero,
}

impl Exit {
    pub fn matches(&self, code: Option<i32>) -> bool {
        match (self, code) {
            (Exit::Code(e), Some(c)) => *e == c,
            (Exit::Nonzero, Some(c)) => c != 0,
            (_, None) => false,
        }
    }
}

impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Exit::Code(c) => write!(f, "{c}"),
            Exit::Nonzero => f.write_str("nonzero"),
        }
    }
}

/// Checked against stdout + newline + stderr (contains, regex) or against the output hash (same).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OutputExpectation {
    Contains { text: String },
    Regex { pattern: String },
    Same { hash: Hash },
}

impl std::fmt::Display for OutputExpectation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputExpectation::Contains { text } => write!(f, "output contains {text:?}"),
            OutputExpectation::Regex { pattern } => write!(f, "output matches /{pattern}/"),
            OutputExpectation::Same { hash } => {
                write!(f, "output same as {}", &hash[..8.min(hash.len())])
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Extractor {
    Quote {
        text: String,
    },
    Json {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        buckets: Option<Vec<f64>>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        date_only: bool,
    },
}

/// Who wrote the check (only recorded, not evaluated).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    #[serde(rename = "self")]
    Own,
    Other,
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Cli,
    Mcp,
    Hook,
}

impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Channel::Cli => "cli",
            Channel::Mcp => "mcp",
            Channel::Hook => "hook",
        }
    }
}

/// One line in `.underpin/log.jsonl`. `prev` is the hash of the previous line (canonical, without line ending).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub prev: Option<Hash>,
    pub time: String,
    pub author: String,
    pub channel: Channel,
    pub event: Event,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// `nr` is the running number #n over all records.
    Record {
        nr: u64,
        object: Hash,
    },
    Check {
        evidence: Hash,
        ok: bool,
        /// Exit code (command) or extracted value (source)
        value: Option<String>,
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        files: std::collections::BTreeMap<String, Hash>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<Hash>,
    },
    Retract {
        object: Hash,
        reason: String,
    },
    /// Shell command observed by the hook (not yet attached to a claim). Numbered @n in log order.
    Observation {
        command: String,
        /// relative to the ledger root
        cwd: String,
        /// `None`: unknown (background, interrupted, shell not started)
        exit: Option<i32>,
        /// Hash over stdout, 0 byte, stderr (as in `run`); on failure over the error text
        output: Hash,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
    },
    /// Observation (hash of its log line) attached as evidence
    Attach {
        observation: Hash,
        evidence: Hash,
    },
}
