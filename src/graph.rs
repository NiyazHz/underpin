//! Graph-Ansicht: DOT und eine eigenständige HTML-Datei (Cytoscape.js eingebettet, kein Netzzugriff).
//! Kanten zeigen von der Grundlage zur Aussage, die auf ihr beruht.

use crate::eval::{Farbe, Zustand};
use crate::model::{Hash, Objekt};
use crate::ops::{gruende, text_von};
use crate::store::Buch;
use crate::verfall::Verfall;
use serde_json::json;
use std::collections::HashMap;

const CYTOSCAPE: &str = include_str!("../vendor/cytoscape/cytoscape-3.30.2.min.js");

pub fn farbwert(f: Farbe) -> &'static str {
    match f {
        Farbe::Gruen => "#2e7d32",
        Farbe::Gelb => "#f9a825",
        Farbe::Grau => "#9e9e9e",
        Farbe::Rot => "#c62828",
    }
}

fn kurz(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        t.to_string()
    } else {
        t.chars().take(n - 1).collect::<String>() + "…"
    }
}

/// Aussagen in Buchungsreihenfolge mit ihren Grundlagen
fn knoten<'a>(b: &'a Buch, z: &HashMap<Hash, Zustand>) -> Vec<(&'a Hash, &'a Vec<Hash>)> {
    let mut v: Vec<(&Hash, &Vec<Hash>)> = b
        .objekte
        .iter()
        .filter_map(|(h, o)| match o {
            Objekt::Aussage { beruht_auf, .. } if z.contains_key(h) => Some((h, beruht_auf)),
            _ => None,
        })
        .collect();
    v.sort_by_key(|(h, _)| b.nummer(h));
    v
}

pub fn dot(b: &Buch, z: &HashMap<Hash, Zustand>) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    };
    let mut s = String::from(
        "digraph quipu {\n  rankdir=LR;\n  node [shape=box, style=\"rounded,filled\", fontname=\"sans-serif\", fontcolor=\"white\"];\n",
    );
    for (h, grundlagen) in knoten(b, z) {
        let zs = z[h];
        let label = format!(
            "#{} {}\\n[{}]",
            b.nummer(h).unwrap_or(0),
            esc(&kurz(&text_von(b, h), 50)),
            zs.beschreibung()
        );
        s.push_str(&format!(
            "  \"{}\" [label=\"{label}\", fillcolor=\"{}\"];\n",
            &h[..12],
            farbwert(zs.farbe())
        ));
        for g in grundlagen {
            s.push_str(&format!("  \"{}\" -> \"{}\";\n", &g[..12], &h[..12]));
        }
    }
    s.push_str("}\n");
    s
}

pub fn html(b: &Buch, z: &HashMap<Hash, Zustand>, vf: &Verfall) -> String {
    let mut elemente = vec![];
    let mut zaehler: HashMap<&str, usize> = HashMap::new();
    for (h, grundlagen) in knoten(b, z) {
        let zs = z[h];
        let farbe = match zs.farbe() {
            Farbe::Gruen => "grün",
            Farbe::Gelb => "gelb",
            Farbe::Grau => "grau",
            Farbe::Rot => "rot",
        };
        *zaehler.entry(farbe).or_default() += 1;
        let nr = b.nummer(h).unwrap_or(0);
        elemente.push(json!({ "data": {
            "id": &h[..12], "nr": nr, "label": format!("#{nr} {}", kurz(&text_von(b, h), 40)),
            "text": text_von(b, h), "farbe": farbwert(zs.farbe()), "zustand": zs.beschreibung(),
            "gruende": gruende(b, &zs, vf, h), "hash": h,
        }}));
        for g in grundlagen {
            elemente.push(json!({ "data": { "id": format!("{}>{}", &g[..12], &h[..12]), "source": &g[..12], "target": &h[..12] } }));
        }
    }
    let daten = serde_json::to_string(&elemente)
        .unwrap_or_default()
        .replace("</", "<\\/");
    let zusammenfassung = ["grün", "gelb", "grau", "rot"]
        .iter()
        .map(|f| format!("{f}: {}", zaehler.get(f).unwrap_or(&0)))
        .collect::<Vec<_>>()
        .join(" · ");
    VORLAGE
        .replace("{{ZUSAMMENFASSUNG}}", &zusammenfassung)
        .replace("{{ZEIT}}", &crate::zeit::format(vf.jetzt()))
        .replace(
            "{{CYTOSCAPE}}",
            &CYTOSCAPE.replace("</script", "<\\/script"),
        )
        .replace("{{DATEN}}", &daten)
}

const VORLAGE: &str = r#"<!doctype html>
<html lang="de">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>quipu Graph</title>
<style>
  :root { --bg: #ffffff; --fg: #1c1c1c; --panel: #f4f4f2; --rand: #d6d6d0; }
  @media (prefers-color-scheme: dark) { :root { --bg: #161616; --fg: #e8e8e4; --panel: #222220; --rand: #3a3a36; } }
  html, body { margin: 0; height: 100%; background: var(--bg); color: var(--fg); font: 14px/1.4 system-ui, sans-serif; }
  #kopf { padding: 8px 16px; border-bottom: 1px solid var(--rand); display: flex; gap: 16px; flex-wrap: wrap; align-items: baseline; }
  #kopf b { font-size: 15px; }
  .leg span { display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin: 0 4px 0 10px; vertical-align: -1px; }
  #haupt { display: flex; height: calc(100% - 42px); }
  #cy { flex: 1; min-width: 0; }
  #tafel { width: 340px; max-width: 45%; overflow: auto; padding: 12px 16px; background: var(--panel); border-left: 1px solid var(--rand); }
  #tafel h2 { font-size: 15px; margin: 0 0 6px; }
  #tafel ul { padding-left: 18px; }
  #tafel code { font-size: 12px; word-break: break-all; }
  @media (max-width: 700px) { #haupt { flex-direction: column; } #tafel { width: auto; max-width: none; height: 40%; border-left: 0; border-top: 1px solid var(--rand); } }
</style>
</head>
<body>
<div id="kopf"><b>quipu</b><span>{{ZUSAMMENFASSUNG}}</span><span class="leg"><span style="background:#2e7d32"></span>gültig<span style="background:#f9a825"></span>fällig/gefährdet<span style="background:#9e9e9e"></span>unbelegt<span style="background:#c62828"></span>storniert/widerlegt</span><span>Stand {{ZEIT}}</span></div>
<div id="haupt"><div id="cy"></div><div id="tafel"><p>Knoten anklicken für Zustand und Gründe. Kanten zeigen von der Grundlage zur Folgerung. Grün heißt belegt und nachprüfbar, nicht wahr.</p></div></div>
<script>{{CYTOSCAPE}}</script>
<script>
const elemente = {{DATEN}};
const cy = cytoscape({
  container: document.getElementById('cy'),
  elements: elemente,
  wheelSensitivity: 0.3,
  style: [
    { selector: 'node', style: { 'background-color': 'data(farbe)', 'label': 'data(label)', 'color': getComputedStyle(document.body).color,
      'font-size': 10, 'text-wrap': 'wrap', 'text-max-width': 140, 'text-valign': 'bottom', 'text-margin-y': 4, 'width': 18, 'height': 18 } },
    { selector: 'edge', style: { 'width': 1.2, 'line-color': '#999', 'target-arrow-color': '#999', 'target-arrow-shape': 'triangle', 'curve-style': 'bezier' } },
    { selector: ':selected', style: { 'border-width': 3, 'border-color': '#1565c0' } }
  ],
  layout: { name: 'breadthfirst', directed: true, spacingFactor: 1.1, avoidOverlap: true }
});
const esc = s => String(s).replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
cy.on('tap', 'node', ev => {
  const d = ev.target.data();
  const grundlagen = ev.target.incomers('node').map(n => '#' + n.data('nr')).join(', ') || 'keine';
  const folgen = ev.target.outgoers('node').map(n => '#' + n.data('nr')).join(', ') || 'keine';
  document.getElementById('tafel').innerHTML =
    '<h2>#' + d.nr + ' ' + esc(d.text) + '</h2><p><b>' + esc(d.zustand) + '</b></p>' +
    '<ul>' + d.gruende.map(g => '<li>' + esc(g) + '</li>').join('') + '</ul>' +
    '<p>beruht auf: ' + grundlagen + '<br>Grundlage für: ' + folgen + '</p><p><code>' + esc(d.hash) + '</code></p>' +
    '<p>Mehr: <code>quipu why #' + d.nr + '</code></p>';
});
</script>
</body>
</html>
"#;
