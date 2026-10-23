//! Akzeptanzkriterien M4: graph --dot und --html (eigenständig, kein Netzzugriff, Farben).

use std::process::Command;

fn quipu(dir: &std::path::Path, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_quipu"))
        .args(args)
        .current_dir(dir)
        .env("QUIPU_AUTOR", "t")
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into()
}

fn beispiel() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    quipu(d.path(), &["init"]);
    quipu(d.path(), &["claim", "Basis"]);
    quipu(d.path(), &["run", "#1", "--", "true"]);
    quipu(
        d.path(),
        &[
            "claim",
            "Folgerung </script><img src=x onerror=alert(1)>",
            "--auf",
            "#1",
        ],
    );
    quipu(d.path(), &["derive", "#3", "--regel", "r"]);
    quipu(d.path(), &["claim", "unbelegt"]);
    quipu(d.path(), &["claim", "storniert"]);
    quipu(d.path(), &["retract", "#6", "--grund", "g"]);
    d
}

#[test]
fn dot_hat_knoten_kanten_und_farben() {
    let d = beispiel();
    let dot = quipu(d.path(), &["graph", "--dot"]);
    assert!(dot.starts_with("digraph quipu {"));
    assert_eq!(dot.matches(" -> ").count(), 1);
    for farbe in ["#2e7d32", "#9e9e9e", "#c62828"] {
        assert!(dot.contains(farbe), "{farbe}: {dot}");
    }
}

#[test]
fn html_eigenstaendig_und_sicher() {
    let d = beispiel();
    quipu(d.path(), &["graph", "--html", "-o", "g.html"]);
    let h = std::fs::read_to_string(d.path().join("g.html")).unwrap();
    // eigenständig: keine nachgeladenen Skripte, Stile oder Schriften
    for verboten in ["<script src", "<link", "@import", "url(http"] {
        assert!(!h.contains(verboten), "{verboten}");
    }
    // genau zwei schließende script-Tags: Benutzertext kann den Block nicht beenden
    assert_eq!(h.matches("</script").count(), 2);
    // Daten sind gültiges JSON mit 4 Knoten und 1 Kante, Kanten verweisen auf Knoten
    let start = h.find("const elemente = ").unwrap() + "const elemente = ".len();
    let ende = start + h[start..].find(";\nconst cy").unwrap();
    let daten: serde_json::Value =
        serde_json::from_str(&h[start..ende].replace("<\\/", "</")).unwrap();
    let el = daten.as_array().unwrap();
    let knoten: Vec<&str> = el
        .iter()
        .filter(|e| e["data"]["source"].is_null())
        .map(|e| e["data"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(knoten.len(), 4);
    for k in el.iter().filter(|e| !e["data"]["source"].is_null()) {
        assert!(
            knoten.contains(&k["data"]["source"].as_str().unwrap())
                && knoten.contains(&k["data"]["target"].as_str().unwrap())
        );
    }
    assert!(
        h.contains("grün: 2 · gelb: 0 · grau: 1 · rot: 1"),
        "Zusammenfassung"
    );
}
