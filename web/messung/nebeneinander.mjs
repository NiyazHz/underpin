// Setzt Vorher- und Nachher-Bild nebeneinander (verkleinert) zu einem Vergleichsbild zusammen.
// Aufruf: node messung/nebeneinander.mjs vorher.png nachher.png ziel.png "Titel"
import { chromium } from "playwright";
import { readFileSync } from "node:fs";

const [vorher, nachher, ziel, titel = ""] = process.argv.slice(2);
const b64 = (p) => `data:image/png;base64,${readFileSync(p).toString("base64")}`;
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1600, height: 560 } });
await page.setContent(`<!doctype html><body style="margin:0;background:#0b0e12;font:15px system-ui;color:#cfd6df">
<div style="display:flex;gap:16px;padding:14px 16px">
${[["vorher", vorher], ["nachher", nachher]]
  .map(([t, p]) => `<figure style="margin:0;flex:1"><figcaption style="margin-bottom:6px">${t} · ${titel}</figcaption><img src="${b64(p)}" style="width:100%;border-radius:6px;display:block"></figure>`)
  .join("")}
</div></body>`);
await page.locator("div").first().screenshot({ path: ziel });
await browser.close();
