// UI tests of `underpin serve` in Chromium: timeline, filters and live updates, against a small ledger built here.
// Usage (from web/): npm run e2e   (needs the release binary, or UNDERPIN=<path to underpin>; locally via measure/with-libs.sh)
// The scene container carries data-nodes / data-recorded / data-shown: nodes in the snapshot, nodes recorded at the
// current timeline step, nodes the filters let through. "All visible" means shown == recorded == nodes.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import * as lib from "./lib.mjs";

const { dir, q } = lib.ledger();
let page, errors, close;

before(async () => {
  q("agent", "claim", "The tests pass");
  q("agent", "run", "#1", "--", "true");
  q("agent", "claim", "The build is reproducible");
  q("agent", "run", "#3", "--", "true");
  q("agent", "claim", "The release can ship", "--on", "#1", "--on", "#3");
  q("agent", "derive", "#5", "--rule", "tests and build are fine");
  q("agent", "claim", "The changelog is complete", "--on", "#5");
  q("agent", "derive", "#7", "--rule", "written after the release check");
  q("reviewer", "retract", "#1", "--reason", "the tests ran on a stale build");
  q("reviewer", "claim", "The docs build");
  q("reviewer", "run", "#9", "--", "true");
  ({ page, errors, close } = await lib.open(dir));
  await settled();
});

after(() => close?.());

const counts = () => lib.counts(page);
const button = (title) => lib.button(page, title);
const waitForNodes = (n) => lib.waitForNodes(page, n);

/** No console errors so far (checked after every step). */
function clean(step) {
  assert.deepEqual(errors, [], `console errors after: ${step}`);
}

async function allVisible(step) {
  // the scene updates after the next render (and after a reload on new log lines), so wait for it
  await page
    .waitForFunction(
      () => {
        const e = document.querySelector("[data-testid=scene]");
        return e && e.dataset.nodes !== "0" && e.dataset.shown === e.dataset.nodes && e.dataset.recorded === e.dataset.nodes;
      },
      null,
      { timeout: 5000 },
    )
    .catch(() => {});
  const c = await counts();
  assert.ok(c.nodes > 0, `${step}: no nodes`);
  assert.equal(c.shown, c.nodes, `${step}: ${c.shown} of ${c.nodes} nodes shown`);
  assert.equal(c.recorded, c.nodes, `${step}: ${c.recorded} of ${c.nodes} nodes recorded`);
  assert.equal(await page.getByTestId("filtered").count(), 0, `${step}: filter note still shown`);
  clean(step);
}

/** Lets pending renders, flights and reloads finish. */
const settled = (ms = 400) => page.waitForTimeout(ms);

async function step() {
  const t = await page.getByText(/^Step \d+\/\d+/).innerText();
  const [, s, of] = /^Step (\d+)\/(\d+)/.exec(t);
  return { s: Number(s), of: Number(of) };
}

async function startTimeline() {
  await button("Play the log").click();
  await page.getByText(/^Step \d+\/\d+/).waitFor();
}

async function live() {
  await button("Back to the current state").click();
  await settled();
}

/** The two thumbs of "Recorded in": move the right one n steps to the left. */
async function narrowRange(n) {
  await page.getByRole("slider").nth(1).focus();
  for (let i = 0; i < n; i++) await page.keyboard.press("ArrowLeft");
  await settled();
}

test("the ledger is shown in full", async () => {
  const c = await counts();
  assert.equal(c.nodes, 10);
  await allVisible("load");
});

test("timeline: play, scrub, pause, step forward, back to live", async () => {
  await startTimeline();
  await page.waitForFunction(() => /^Step ([3-9]|\d\d)/.test(document.body.innerText.match(/Step \d+\/\d+/)?.[0] ?? ""), null, { timeout: 10000 });
  clean("play");
  await button("Pause").click();
  const paused = await step();
  await settled(600);
  assert.equal((await step()).s, paused.s, "pause stops the timeline");
  clean("pause");
  await page.getByRole("slider").focus();
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowRight");
  assert.equal((await step()).s, 2, "scrubbed to step 2");
  const c = await counts();
  assert.ok(c.recorded < c.nodes, "at step 2 not every node is recorded yet");
  assert.equal(c.shown, c.recorded);
  clean("scrub");
  await button("One step forward").click();
  assert.equal((await step()).s, 3);
  clean("step forward");
  await live();
  await allVisible("live after the timeline");
});

test("time filter: note with reset, and live resets it", async () => {
  await narrowRange(4);
  const c = await counts();
  assert.ok(c.shown < c.nodes, `narrowed range hides nodes (${c.shown} of ${c.nodes})`);
  const note = page.getByTestId("filtered");
  assert.match(await note.innerText(), new RegExp(`Filtered: ${c.shown} of ${c.nodes} shown`));
  clean("narrow");
  await note.getByRole("button", { name: "Reset" }).click();
  await allVisible("reset");

  await narrowRange(4);
  await startTimeline();
  assert.equal(await page.getByTestId("filtered").count(), 1, "the note stays visible during playback");
  await live();
  await allVisible("live after a narrowed range");
});

test("filters that hide everything: hint with reset", async () => {
  for (const name of ["verified", "stale/at-risk", "unsupported", "retracted/refuted"]) await page.locator("header button", { hasText: name }).click();
  await settled();
  assert.equal((await counts()).shown, 0);
  const hint = page.getByTestId("filtered-out");
  await hint.waitFor();
  clean("all states hidden");
  await hint.getByRole("button", { name: "Reset filters" }).click();
  await allVisible("reset after hiding everything");
});

test("author filter keeps its author when a new author appears", async () => {
  const select = page.locator('select[title^="Show only what this author"]');
  await select.selectOption({ label: "Author: reviewer" });
  await settled();
  const before = await counts();
  assert.equal(before.shown, 2, "reviewer recorded #9 and its evidence");
  // "aaa" sorts before "agent" and "reviewer": the index of every author shifts
  const n = before.nodes;
  q("aaa", "claim", "Recorded by a third author");
  await waitForNodes(n + 1);
  assert.equal((await counts()).shown, 2, "still the reviewer's two nodes");
  assert.equal(await select.inputValue(), "2", "the select still shows the reviewer");
  clean("new author");
  await page.getByTestId("filtered").getByRole("button", { name: "Reset" }).click();
  await allVisible("reset of the author filter");
});

test("a new log entry during playback is visible in live", async () => {
  await startTimeline();
  await page.locator('select[title="Steps per second"]').selectOption("1");
  const n = (await counts()).nodes;
  q("agent", "claim", "Recorded while the timeline plays");
  await waitForNodes(n + 1);
  assert.ok((await page.getByText(/^Step \d+\/\d+/).count()) === 1, "still in playback");
  clean("new entry during playback");
  await live();
  await allVisible("live after a new entry");
  assert.equal((await counts()).nodes, n + 1);
});

test("playback in 2D and 3D, switching while it plays", async () => {
  // 2D shows the surroundings of the selection: select #5 first
  await page.keyboard.press("/");
  await page.keyboard.type("#5");
  await page.locator("header ul button").first().click();
  await settled();
  await page.getByRole("button", { name: "2D" }).click();
  await page.locator("svg g title").first().waitFor({ state: "attached" });
  await startTimeline();
  await page.locator('select[title="Steps per second"]').selectOption("2");
  await settled(800);
  clean("playback in 2D");
  await page.getByRole("button", { name: "3D" }).click();
  await page.waitForSelector("canvas");
  await settled(800);
  clean("switch to 3D while playing");
  await page.getByRole("button", { name: "2D" }).click();
  await settled(800);
  clean("switch to 2D while playing");
  await live();
  await allVisible("live in 2D");
  const titles = await page.locator("svg g title").allTextContents();
  assert.ok(titles.some((t) => t.startsWith("#5 claim")), "2D shows the selected claim again");
  await page.getByRole("button", { name: "3D" }).click();
  await page.waitForSelector("canvas");
  await allVisible("live in 3D");
});
