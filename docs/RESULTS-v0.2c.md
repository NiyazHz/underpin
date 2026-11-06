This project was called quipu until 2026-11-06; commands here use the old name.

# quipu v0.2c – Visualization reworked (round 1)

As of 2026-10-26. Commissioned by the author: no permanent rotation, a calm camera, more modern and nicer in 3D and 2D,
keep the performance with 10,000 nodes, CSP as before. The screenshots of rounds 1 and 2 (demo 1, 1,002 nodes, German UI of the time) were removed for v0.2.0; they are in the git history.

> Translated from German for v0.2.0; numbers unchanged. Script names and URL parameters are the current ones
> (`web/measure/motion.mjs`, `?style=matte|satin|flat`).

## What changed

- **Camera:**
  - A short fly-in, 2.6 s with easing. Afterwards it rests in the overview: the whole graph is in the picture, from the front and 24° above the plane.
  - After that it only moves through the user, by double click (1 s flight to the node) or by `Home` (back to the overview).
  - Rotation with `R` or a button, off by default. It rotates without damping; switched off, it stops immediately.
  - `prefers-reduced-motion`: no fly-in, flights jump, no pulses.
- **Palette:** one palette with CSS variables for 3D, 2D, legend and sidebar (green, amber, grey, red), each for light and dark.
  The background is slate with a light spot and a vignette, not pure black.
- **3D nodes:**
  - Claims are spheres, evidence faceted diamonds.
  - Shading with a highlight, a bright rim and a fine outline.
  - Size by the number of conclusions (logarithmic, at most 1.9×).
  - A soft glow in a pass of its own. From 4,000 nodes on only emphasized nodes glow.
- **3D edges:**
  - Cubic curves that rise vertically from the premise and enter the conclusion vertically.
  - They get stronger towards the conclusion, which shows the direction.
  - A cascade (premise not green → amber or red conclusion) appears in the state color, everything else faint.
  - On selection bright pulses run up along the why path.
- **Hover and selection:** the surroundings are emphasized, the rest dimmed and shrunk.
  Labels show the node under the pointer, the selection and up to 8 direct neighbors (non-green first), without overlap.
- **2D:**
  - Cards with a state stripe, evidence as pills with a diamond.
  - Soft curves with arrowheads, a calm dot grid and shadows (up to 250 cards).
  - The why path flows, hover emphasizes the direct neighbors.
- **Controls:** consistent spacing and radii, counters as pills, legend and camera buttons in 3D.
  System font, because an embedded font would be a new dependency.

## Performance (software rendering, SwiftShader, 1600×900, scene rotating, median over 8 s)

Old (the v0.2b commit) and new were measured one after the other on the same machine:

| Ledger | old | new | nodes only old → new | edges only old → new |
|---|---|---|---|---|
| synthetic, 10,000 nodes | 2.8 | **2.9** | 4.7 → 4.6 | 7.0 → 6.2 |
| demo 1, 1,002 nodes | 21 | **12** | 27 → 16 | 34 → 26 |

- **10k:** equally fast. A correction was needed for that:
  - At first the glow ran over all 10,000 instances, even with size 0 (1.8 fps).
  - Now it has a geometry of its own that only contains the glowing nodes.
- **1k:** slower with software rendering. About half of it is the glow (18 fps without it), plus larger nodes and curves.
  - On a real GPU 1,000 quads with glow are little work, but that is **not** measured.
  - Drawing only happens on movement, not continuously.
- Without rotation and without a selection the scene does not render. With a selection that has a why path it renders continuously (pulses), with reduced motion it does not.

## Checked

- **`web/measure/motion.mjs` (Chromium headless, demo 1):**
  - fly-in yes, calm afterwards (two pictures 2.5 s apart identical);
  - with reduced motion no fly-in;
  - `R` rotates, `R` again stands still after 1 s;
  - the selection shows 6 labels, the flow animates;
  - no console or CSP errors.
- **`web/measure/compare.mjs`:** pictures light and dark, without errors.
- **Rust tests:** all 50 green, Clippy without warnings. The test that the sources contain no `innerHTML` still applies unchanged.
  Labels only set text.
- **Fixed on the side:** when the v0.2b test about the secret via `serve` failed, it left the server running.
  Two such processes from 10-25 were still running and have been stopped.
  `serve` and `watch` now run in a drop guard in the tests.

## Unchecked

- fps on a real GPU.
- Whether fly-in, pulses and colors feel as calm on the notebook as intended. That is the question to the author.

# Round 2 (2026-10-26)

The author's feedback on round 1: background and 2D grid are liked. To change: the glow does not look modern,
the hover in 3D flickers, a click in 2D re-centers immediately, the 2D grid is cut off on the left and right.

## What changed

- **3D nodes without glow:**
  - The second pass with the glow is removed.
  - Clear state colors with a fine dark outline, a Fresnel edge and haze towards the back (up to 50 % background color).
  - Edges with haze as well.
  - Anti-aliasing by alpha-to-coverage.
  - Three styles to choose from (`?style=`):
    - **matte:** soft light, bright edge;
    - **satin:** slight gloss and a clearer Fresnel edge (default; confirmed by the author for v0.2.0);
    - **flat:** surface with a slight gradient, softer edges at the back as depth of field.
  - Comparison images: in the git history (removed for v0.2.0).
- **Hover in 3D without flicker:**
  - **Cause:** on hover the rest was dimmed and *shrunk*. This changed the hit area under the pointer, and the hover target jumped back and forth.
  - **Emphasize instead of dim:**
    - The node grows and brightens and gets a ring in the foreground color.
    - Its direct neighbors are slightly emphasized and get a faint ring.
    - The edges to the neighborhood become bright and calm. That sets them apart from the moving, colored flow.
  - Dimming now only happens on selection (click) or search.
  - **Against flicker:**
    - The hit area follows the base size, not the emphasized one.
    - The current node has a 1.5× catch radius and priority.
    - A change is reported after 90 ms of rest, leaving after 250 ms.
    - The emphasis levels of nodes and edges glide in 150 ms. Labels fade in 150 ms via CSS.
    - With reduced motion they jump.
  - With a new snapshot from the live update the values are set without a transition, so nothing flashes.
- **2D navigation:**
  - A click only selects, the sidebar shows the details, the center stays.
  - Re-centering happens by double click, by the focus button (⌖ top right on the card under the pointer and on the selection) or from outside (search, sidebar, selection outside the subgraph).
  - A history of up to 50 centers: button `Back`, Backspace or Alt+←.
  - Hover emphasizes without dimming (border, edges in the foreground color), with a 150 ms CSS transition.
  - The wheel zooms around the pointer.
- **2D grid:**
  - **Cause of the cut-off:** the viewBox had the aspect ratio of the content, and the grid only filled it.
  - Now the view box has the aspect ratio of the area.
  - The grid is a CSS layer of its own over the whole area. It follows pan and zoom; the grid spacing doubles or halves (looks infinite).
  - At the edge the grid fades softly to 30 %.
  - A large fit is at most 1:1, so small subgraphs do not become huge.

## Performance (SwiftShader, 1600×900, scene rotating, median over 10 s)

| Ledger | old (v0.2b) | round 1 | round 2 |
|---|---|---|---|
| synthetic, 10,000 nodes | 2.8 – 3.0 | 2.9 | **2.7 – 2.9** |
| demo 1, 1,002 nodes | 21 | 12 | **17.7** |

- **10k:**
  - Old and new were measured alternately in the same session, twice each. The difference of about 3 % lies within the variation.
  - A first version with `fwidth` and two edge attributes was at 2.5 – 2.6. That is why the vertex shader now computes the pixel size, and flow and hover share one attribute.
  - Alpha-to-coverage costs nothing measurable here (2.90 with, 2.74 without).
- **1k:** without the glow pass it is clearly faster again than in round 1. The curved edges still cost something compared with the old version.
- The three styles are equally fast (1k: 17.5 – 17.7; 10k: 2.6 – 2.7).
- Real GPU: still unchecked.

## Checked

- **`web/measure/motion.mjs`:**
  - fly-in, calm, R and reduced motion as in round 1.
  - New: hover is detected and does not dim (mean brightness 37.3 → 37.7).
  - **No change when wiggling:** 40 steps of up to 14 px around the node in 2 s gave 0 changes.
  - After leaving, the picture is identical to the resting picture again.
- **`web/measure/twod.mjs` (light and dark):**
  - A click leaves the center in place.
  - The focus button appears.
  - Double click and focus button re-center.
  - `Back` and Backspace return.
  - No console or CSP errors.
- **`web/measure/styles.mjs`:** pictures of all styles light and dark, without errors.
- **Rust:** 50 tests green, Clippy without warnings.

## Unchecked

- How it feels on a real GPU and with a real mouse, in particular the hover delay (90 ms / 250 ms).
- The depth of field (style flat) shows visible steps with alpha-to-coverage at 4× MSAA. It would probably only look good with real blending, which costs more.

# v0.2.0 (2026-11-03)

- UI translated to English; screenshots in the README are new.
- Fixed: in 3D the sidebar was pushed out of view after a selection (the scene container lacked `min-width: 0`). The bug was visible
  in the round 1 and 2 screenshots of the selection (git history).
- Re-checked with the English UI on a synthetic ledger: `motion.mjs`, `twod.mjs` and `views.mjs` all pass without console errors.
