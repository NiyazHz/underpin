// Empty ledger: the scene shows a hint with the number of observations, in 3D and 2D, without console errors.
// Usage: node measure/empty.mjs [port]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const port = process.argv[2] ?? "7878";
const out = new URL("./results/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1200, height: 760 } });
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(`http://127.0.0.1:${port}/`);
await page.getByText("No claims yet").waitFor();
const text = await page.getByText("commands observed by the hook").textContent();
await page.screenshot({ path: out + "empty-3d.png" });
await page.getByRole("button", { name: "2D" }).click();
await page.waitForTimeout(300);
await page.getByText("No claims yet").waitFor();
await page.screenshot({ path: out + "empty-2d.png" });
console.log(JSON.stringify({ text, errors }));
await browser.close();
if (errors.length) process.exit(1);
