//! Graph view: DOT and a self-contained HTML file (Cytoscape.js embedded, no network access).
//! Edges point from the premise to the claim that depends on it.

use crate::eval::{Color, State};
use crate::expiry::Expiry;
use crate::model::{Hash, Object};
use crate::ops::{reasons, text_of};
use crate::store::Ledger;
use serde_json::json;
use std::collections::HashMap;

const CYTOSCAPE: &str = include_str!("../vendor/cytoscape/cytoscape-3.30.2.min.js");

pub fn color_value(f: Color) -> &'static str {
    match f {
        Color::Green => "#2e7d32",
        Color::Amber => "#f9a825",
        Color::Grey => "#9e9e9e",
        Color::Red => "#c62828",
    }
}

fn short(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        t.to_string()
    } else {
        t.chars().take(n - 1).collect::<String>() + "…"
    }
}

/// Claims in record order with their premises
fn nodes<'a>(b: &'a Ledger, z: &HashMap<Hash, State>) -> Vec<(&'a Hash, &'a Vec<Hash>)> {
    let mut v: Vec<(&Hash, &Vec<Hash>)> = b
        .objects
        .iter()
        .filter_map(|(h, o)| match o {
            Object::Claim { depends_on, .. } if z.contains_key(h) => Some((h, depends_on)),
            _ => None,
        })
        .collect();
    v.sort_by_key(|(h, _)| b.number(h));
    v
}

pub fn dot(b: &Ledger, z: &HashMap<Hash, State>) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    };
    let mut s = String::from(
        "digraph underpin {\n  rankdir=LR;\n  node [shape=box, style=\"rounded,filled\", fontname=\"sans-serif\", fontcolor=\"white\"];\n",
    );
    for (h, premises) in nodes(b, z) {
        let zs = z[h];
        let label = format!(
            "#{} {}\\n[{}]",
            b.number(h).unwrap_or(0),
            esc(&short(&text_of(b, h), 50)),
            zs.describe()
        );
        s.push_str(&format!(
            "  \"{}\" [label=\"{label}\", fillcolor=\"{}\"];\n",
            &h[..12],
            color_value(zs.color())
        ));
        for g in premises {
            s.push_str(&format!("  \"{}\" -> \"{}\";\n", &g[..12], &h[..12]));
        }
    }
    s.push_str("}\n");
    s
}

pub fn html(b: &Ledger, z: &HashMap<Hash, State>, vf: &Expiry) -> String {
    let mut elements = vec![];
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (h, premises) in nodes(b, z) {
        let zs = z[h];
        *counts.entry(zs.color().name()).or_default() += 1;
        let nr = b.number(h).unwrap_or(0);
        elements.push(json!({ "data": {
            "id": &h[..12], "nr": nr, "label": format!("#{nr} {}", short(&text_of(b, h), 40)),
            "text": text_of(b, h), "color": color_value(zs.color()), "state": zs.describe(),
            "reasons": reasons(b, &zs, vf, h), "hash": h,
        }}));
        for g in premises {
            elements.push(json!({ "data": { "id": format!("{}>{}", &g[..12], &h[..12]), "source": &g[..12], "target": &h[..12] } }));
        }
    }
    let data = serde_json::to_string(&elements)
        .unwrap_or_default()
        .replace("</", "<\\/");
    let summary = ["green", "amber", "grey", "red"]
        .iter()
        .map(|f| format!("{f}: {}", counts.get(f).unwrap_or(&0)))
        .collect::<Vec<_>>()
        .join(" · ");
    TEMPLATE
        .replace("{{SUMMARY}}", &summary)
        .replace("{{TIME}}", &crate::time::format(vf.now()))
        .replace(
            "{{CYTOSCAPE}}",
            &CYTOSCAPE.replace("</script", "<\\/script"),
        )
        .replace("{{DATA}}", &data)
}

const TEMPLATE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>underpin graph</title>
<style>
  :root { --bg: #ffffff; --fg: #1c1c1c; --panel: #f4f4f2; --line: #d6d6d0; }
  @media (prefers-color-scheme: dark) { :root { --bg: #161616; --fg: #e8e8e4; --panel: #222220; --line: #3a3a36; } }
  html, body { margin: 0; height: 100%; background: var(--bg); color: var(--fg); font: 14px/1.4 system-ui, sans-serif; }
  #head { padding: 8px 16px; border-bottom: 1px solid var(--line); display: flex; gap: 16px; flex-wrap: wrap; align-items: baseline; }
  #head b { font-size: 15px; }
  .leg span { display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin: 0 4px 0 10px; vertical-align: -1px; }
  #main { display: flex; height: calc(100% - 42px); }
  #cy { flex: 1; min-width: 0; }
  #panel { width: 340px; max-width: 45%; overflow: auto; padding: 12px 16px; background: var(--panel); border-left: 1px solid var(--line); }
  #panel h2 { font-size: 15px; margin: 0 0 6px; }
  #panel ul { padding-left: 18px; }
  #panel code { font-size: 12px; word-break: break-all; }
  @media (max-width: 700px) { #main { flex-direction: column; } #panel { width: auto; max-width: none; height: 40%; border-left: 0; border-top: 1px solid var(--line); } }
</style>
</head>
<body>
<div id="head"><b>underpin</b><span>{{SUMMARY}}</span><span class="leg"><span style="background:#2e7d32"></span>verified<span style="background:#f9a825"></span>stale/at-risk<span style="background:#9e9e9e"></span>unsupported<span style="background:#c62828"></span>retracted/refuted</span><span>as of {{TIME}}</span></div>
<div id="main"><div id="cy"></div><div id="panel"><p>Click a node for its state and reasons. Edges point from the premise to the conclusion. Green means backed and re-checkable, not true.</p></div></div>
<script>{{CYTOSCAPE}}</script>
<script>
const elements = {{DATA}};
const cy = cytoscape({
  container: document.getElementById('cy'),
  elements: elements,
  wheelSensitivity: 0.3,
  style: [
    { selector: 'node', style: { 'background-color': 'data(color)', 'label': 'data(label)', 'color': getComputedStyle(document.body).color,
      'font-size': 10, 'text-wrap': 'wrap', 'text-max-width': 140, 'text-valign': 'bottom', 'text-margin-y': 4, 'width': 18, 'height': 18 } },
    { selector: 'edge', style: { 'width': 1.2, 'line-color': '#999', 'target-arrow-color': '#999', 'target-arrow-shape': 'triangle', 'curve-style': 'bezier' } },
    { selector: ':selected', style: { 'border-width': 3, 'border-color': '#1565c0' } }
  ],
  layout: { name: 'breadthfirst', directed: true, spacingFactor: 1.1, avoidOverlap: true }
});
const esc = s => String(s).replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
cy.on('tap', 'node', ev => {
  const d = ev.target.data();
  const premises = ev.target.incomers('node').map(n => '#' + n.data('nr')).join(', ') || 'none';
  const conclusions = ev.target.outgoers('node').map(n => '#' + n.data('nr')).join(', ') || 'none';
  document.getElementById('panel').innerHTML =
    '<h2>#' + d.nr + ' ' + esc(d.text) + '</h2><p><b>' + esc(d.state) + '</b></p>' +
    '<ul>' + d.reasons.map(g => '<li>' + esc(g) + '</li>').join('') + '</ul>' +
    '<p>depends on: ' + premises + '<br>premise for: ' + conclusions + '</p><p><code>' + esc(d.hash) + '</code></p>' +
    '<p>More: <code>underpin why #' + d.nr + '</code></p>';
});
</script>
</body>
</html>
"#;
