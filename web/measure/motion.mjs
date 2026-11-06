// Checks the motion behavior of the 3D view: short fly-in, then calm; no fly-in with prefers-reduced-motion;
// key R rotates and stops again; hover emphasizes without dimming, does not flicker when wiggling at the edge and
// disappears after leaving; a selection shows labels; no console or CSP errors.
// Usage: measure/with-libs.sh node measure/motion.mjs http://127.0.0.1:7891 '#811'
import { chromium } from "playwright";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const search = process.argv[3] ?? "#3";
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const result = { errors: [] };
const same = (a, b) => a.equals(b);
// mean brightness of a screenshot (decoded in the browser)
const brightness = (page, png) =>
  page.evaluate(async (b64) => {
    const img = new Image();
    img.src = "data:image/png;base64," + b64;
    await img.decode();
    const c = new OffscreenCanvas(img.width, img.height);
    const x = c.getContext("2d");
    x.drawImage(img, 0, 0);
    const d = x.getImageData(0, 0, img.width, img.height).data;
    let s = 0;
    for (let k = 0; k < d.length; k += 4) s += d[k] + d[k + 1] + d[k + 2];
    return s / (d.length / 4) / 3;
  }, png.toString("base64"));

for (const motion of ["no-preference", "reduce"]) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, reducedMotion: motion, colorScheme: "dark" });
  page.on("console", (m) => m.type() === "error" && result.errors.push(m.text()));
  page.on("pageerror", (e) => result.errors.push(String(e)));
  const canvas = async () => page.locator("canvas").screenshot();
  await page.goto(url);
  await page.waitForSelector("canvas", { timeout: 60000 });
  await page.waitForTimeout(700);
  const early = await canvas();
  await page.waitForTimeout(4000);
  const late = await canvas();
  await page.waitForTimeout(2500);
  const later = await canvas();
  const r = { fly_in: !same(early, late), calm_afterwards: same(late, later) };
  if (motion === "no-preference") {
    await page.keyboard.press("r");
    await page.waitForTimeout(1500);
    const d1 = await canvas();
    await page.waitForTimeout(1500);
    r.key_r_rotates = !same(d1, await canvas());
    await page.keyboard.press("r");
    await page.waitForTimeout(1000);
    const s1 = await canvas();
    await page.waitForTimeout(2000);
    r.key_r_stops = same(s1, await canvas());
    await page.keyboard.press("/");
    await page.keyboard.type(search);
    await page.waitForTimeout(400);
    await page.locator("header ul button").first().click();
    await page.waitForTimeout(2500);
    r.labels_visible = await page.evaluate(() => [...document.querySelectorAll(".label")].filter((e) => getComputedStyle(e).opacity === "1").length);
    // Hover without selection: after the flight the node is in the middle of the picture
    await page.mouse.move(5, 400);
    await page.keyboard.press("Escape");
    await page.waitForTimeout(1500);
    const rest = await canvas();
    const c = await page.locator("canvas").boundingBox();
    const mx = c.x + c.width / 2;
    const my = c.y + c.height / 2;
    await page.mouse.move(mx, my);
    await page.waitForTimeout(800);
    const hov = await canvas();
    r.hover_detected = (await page.evaluate(() => window.__underpinHover?.i ?? null)) !== null;
    r.hover_brightness_rest_to_hover = [await brightness(page, rest), await brightness(page, hov)].map((x) => +x.toFixed(2));
    r.hover_does_not_dim = r.hover_brightness_rest_to_hover[1] >= r.hover_brightness_rest_to_hover[0] - 0.5;
    // Wiggling across the edge of the node: 40 small steps in 2 s
    const w0 = await page.evaluate(() => window.__underpinHover?.changes ?? 0);
    for (let k = 0; k < 40; k++) {
      await page.mouse.move(mx + 14 * Math.sin(k * 1.3), my + 10 * Math.cos(k * 0.9));
      await page.waitForTimeout(50);
    }
    await page.mouse.move(mx, my);
    await page.waitForTimeout(600);
    r.hover_changes_while_wiggling = (await page.evaluate(() => window.__underpinHover?.changes ?? 0)) - w0;
    await page.mouse.move(5, 400);
    await page.waitForTimeout(1200);
    r.hover_disappears = same(rest, await canvas());
    await page.keyboard.press("/");
    await page.keyboard.type(search);
    await page.waitForTimeout(400);
    await page.locator("header ul button").first().click();
    await page.waitForTimeout(2500);
    // The flow animates (the picture changes) while the camera stays put
    const f1 = await canvas();
    await page.waitForTimeout(700);
    r.flow_animates = !same(f1, await canvas());
  } else {
    r.fly_in = !same(early, late);
  }
  result[motion] = r;
  await page.close();
}
console.log(JSON.stringify(result, null, 1));
await browser.close();
