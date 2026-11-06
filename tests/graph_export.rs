//! Acceptance criteria M4: graph --dot and --html (self-contained, no network access, colors).

use std::process::Command;

fn underpin(dir: &std::path::Path, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_underpin"))
        .args(args)
        .current_dir(dir)
        .env("UNDERPIN_AUTHOR", "t")
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into()
}

fn example() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    underpin(d.path(), &["init"]);
    underpin(d.path(), &["claim", "base"]);
    underpin(d.path(), &["run", "#1", "--", "true"]);
    underpin(
        d.path(),
        &[
            "claim",
            "conclusion </script><img src=x onerror=alert(1)>",
            "--on",
            "#1",
        ],
    );
    underpin(d.path(), &["derive", "#3", "--rule", "r"]);
    underpin(d.path(), &["claim", "unsupported"]);
    underpin(d.path(), &["claim", "retracted"]);
    underpin(d.path(), &["retract", "#6", "--reason", "g"]);
    d
}

#[test]
fn dot_has_nodes_edges_and_colors() {
    let d = example();
    let dot = underpin(d.path(), &["graph", "--dot"]);
    assert!(dot.starts_with("digraph underpin {"));
    assert_eq!(dot.matches(" -> ").count(), 1);
    for color in ["#2e7d32", "#9e9e9e", "#c62828"] {
        assert!(dot.contains(color), "{color}: {dot}");
    }
}

#[test]
fn html_self_contained_and_safe() {
    let d = example();
    underpin(d.path(), &["graph", "--html", "-o", "g.html"]);
    let h = std::fs::read_to_string(d.path().join("g.html")).unwrap();
    // self-contained: no scripts, styles or fonts loaded from elsewhere
    for forbidden in ["<script src", "<link", "@import", "url(http"] {
        assert!(!h.contains(forbidden), "{forbidden}");
    }
    // exactly two closing script tags: user text cannot end the block
    assert_eq!(h.matches("</script").count(), 2);
    // The data is valid JSON with 4 nodes and 1 edge; edges refer to nodes
    let start = h.find("const elements = ").unwrap() + "const elements = ".len();
    let end = start + h[start..].find(";\nconst cy").unwrap();
    let data: serde_json::Value =
        serde_json::from_str(&h[start..end].replace("<\\/", "</")).unwrap();
    let el = data.as_array().unwrap();
    let nodes: Vec<&str> = el
        .iter()
        .filter(|e| e["data"]["source"].is_null())
        .map(|e| e["data"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(nodes.len(), 4);
    for k in el.iter().filter(|e| !e["data"]["source"].is_null()) {
        assert!(
            nodes.contains(&k["data"]["source"].as_str().unwrap())
                && nodes.contains(&k["data"]["target"].as_str().unwrap())
        );
    }
    assert!(
        h.contains("green: 2 · amber: 0 · grey: 1 · red: 1"),
        "summary"
    );
}
