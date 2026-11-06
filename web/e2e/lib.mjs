// Shared setup of the UI tests: a ledger in a temporary directory, `underpin serve` on a free port, Chromium.
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium } from "playwright";

const UNDERPIN = resolve(process.env.UNDERPIN ?? "../target/release/underpin");

/** A replay ledger whose clock moves one minute per underpin call (deterministic). */
export function ledger() {
  const dir = mkdtempSync(join(tmpdir(), "underpin-e2e-"));
  let minute = 0;
  const q = (author, ...args) => {
    const now = new Date(Date.UTC(2026, 10, 1, 10, minute++)).toISOString().replace(".000", "");
    return execFileSync(UNDERPIN, args, {
      cwd: dir,
      encoding: "utf8",
      env: { ...process.env, UNDERPIN_NOW: now, UNDERPIN_AUTHOR: author, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" },
    });
  };
  q("agent", "init", "--replay");
  return { dir, q };
}

/** Serves the ledger and opens it in Chromium; collects console errors. */
export async function open(dir, query = "") {
  const server = spawn(UNDERPIN, ["serve", "--port", "0"], { cwd: dir, env: { ...process.env, UNDERPIN_NOW: "2026-11-01T12:00:00Z" } });
  const url = await new Promise((ok, fail) => {
    let out = "";
    server.stdout.on("data", (d) => {
      out += d;
      const m = /http:\/\/127\.0\.0\.1:\d+\//.exec(out);
      if (m) ok(m[0]);
    });
    server.on("exit", (c) => fail(new Error(`underpin serve exited (${c}): ${out}`)));
  });
  const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  const errors = [];
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(url + query);
  await page.waitForSelector("canvas", { timeout: 60000 });
  const close = async () => {
    await browser.close();
    server.kill();
    rmSync(dir, { recursive: true, force: true });
  };
  return { page, errors, close };
}

/** Node counts of the scene: in the snapshot, recorded at the current timeline step, let through by the filters. */
export function counts(page) {
  return page.getByTestId("scene").evaluate((e) => ({
    nodes: Number(e.dataset.nodes),
    recorded: Number(e.dataset.recorded),
    shown: Number(e.dataset.shown),
  }));
}

export async function waitForNodes(page, n) {
  await page.waitForFunction((n) => Number(document.querySelector("[data-testid=scene]")?.dataset.nodes) === n, n, { timeout: 10000 });
  await page.waitForTimeout(400);
}

export const button = (page, title) => page.locator(`button[title^="${title}"]`);
