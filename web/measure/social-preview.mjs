// Social preview for the GitHub settings (1280×640): mark, name and subtitle on a dark background.
// Usage: measure/with-libs.sh node measure/social-preview.mjs ../docs/images/social-preview.png
// Text in DejaVu Sans, the only font the measurement libraries bring along (see LIBS.md).
import { chromium } from "playwright";
import { readFileSync } from "node:fs";

const [out] = process.argv.slice(2);
const mark = readFileSync(new URL("../../docs/images/logo/mark-dark.svg", import.meta.url), "utf8").replace(/ width="32" height="32"/, ' width="208" height="208"');
const html = `<body style="margin:0;width:1280px;height:640px;display:flex;align-items:center;justify-content:center;gap:44px;
  background:radial-gradient(ellipse 70% 60% at 50% 45%, #1d2530, #10141a 75%);font-family:'DejaVu Sans',sans-serif;color:#e4e8ee">
  ${mark}
  <div>
    <div style="font-size:112px;font-weight:700;letter-spacing:-3px;line-height:1">underpin</div>
    <div style="font-size:31px;color:#a3adbb;margin-top:22px;line-height:1.35">A claim–evidence ledger for AI agents<br>CLI · MCP · hooks</div>
  </div>
</body>`;
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 640 } });
await page.setContent(html);
await page.screenshot({ path: out });
await browser.close();
