// UI test of the 3D camera on a live ledger that starts empty and grows while the page is open; then a timeline and back.
// The canvas has `underpinView()` with ?e2e: share of the nodes inside the picture, and how much of it they span.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import * as lib from "./lib.mjs";

const { dir, q } = lib.ledger();
let page, errors, close;

before(async () => ({ page, errors, close } = await lib.open(dir, "?e2e")));
after(() => close?.());

/** Waits for the camera to come to rest, then checks that the whole graph is in the picture and not a speck in it. */
async function inPicture(step) {
  const v = await page.waitForFunction(() => document.querySelector("canvas").underpinView(), null, { timeout: 10000 }).then((h) => h.jsonValue());
  assert.equal(v.inside, 1, `${step}: only ${Math.round(100 * v.inside)} % of the nodes in the picture`);
  assert.ok(v.spread > 0.3, `${step}: the graph spans only ${Math.round(100 * v.spread)} % of the picture`);
  assert.deepEqual(errors, [], `console errors after: ${step}`);
}

test("a ledger that grows from empty stays in the picture", async () => {
  await page.waitForTimeout(3000); // fly-in on the empty ledger
  for (let i = 0; i < 12; i++) {
    q("agent", "claim", `Claim ${i}`, ...(i ? ["--on", `#${2 * i - 1}`] : []));
    q("agent", "run", `#${2 * i + 1}`, "--", "true");
  }
  await lib.waitForNodes(page, 24);
  await page.waitForTimeout(1200);
  await inPicture("growth");
});

test("overview and timeline keep the graph in the picture", async () => {
  // the user turns the camera away; then the graph grows: no automatic flight, but the overview (Home) fits it
  const box = await page.locator("canvas").boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 400, box.y + box.height / 2 - 200, { steps: 8 });
  await page.mouse.up();
  for (let i = 12; i < 24; i++) {
    q("agent", "claim", `Claim ${i}`, "--on", `#${2 * i - 1}`);
    q("agent", "run", `#${2 * i + 1}`, "--", "true");
  }
  await lib.waitForNodes(page, 48);
  await lib.button(page, "Overview").click();
  await page.waitForTimeout(1200);
  await inPicture("overview after growth");
  await lib.button(page, "Play the log").click();
  await page.locator('select[title="Steps per second"]').selectOption("100");
  await page.waitForFunction(() => /Step (\d+)\/\1 /.test(document.body.innerText), null, { timeout: 10000 });
  await lib.button(page, "Back to the current state").click();
  await page.waitForTimeout(600);
  await inPicture("live after the timeline");
});
