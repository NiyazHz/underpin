// Plain-language helpers for the UI: relative times, durations, author names, evidence lines.
import type { EvidenceInfo } from "./api";

const rtf = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 86400],
  ["month", 30 * 86400],
  ["week", 7 * 86400],
  ["day", 86400],
  ["hour", 3600],
  ["minute", 60],
];

function seconds(iso: string) {
  return Date.parse(iso) / 1000;
}

/** "7 months ago", "in 3 days", measured against `now` (the server's clock: the replay time in a replay ledger). */
export function ago(iso: string, now: string) {
  const d = seconds(iso) - seconds(now);
  for (const [unit, s] of UNITS) if (Math.abs(d) >= s) return rtf.format(Math.trunc(d / s), unit);
  return "just now";
}

/** A duration in words: "90 days", "7 months". */
export function span(sec: number) {
  for (const [unit, s] of UNITS) {
    const n = Math.floor(Math.abs(sec) / s);
    if (n >= 1) return `${n} ${unit}${n === 1 ? "" : "s"}`;
  }
  return "less than a minute";
}

export function since(iso: string, now: string) {
  return span(seconds(now) - seconds(iso));
}

/** "claude:c1ea6a3f" → "Claude (session c1ea6a3f)"; other authors unchanged. */
export function authorName(a: string) {
  const m = /^claude:([\w-]+)$/.exec(a);
  return m ? `Claude (session ${m[1]})` : a;
}

function shortUrl(url: string) {
  const t = url.replace(/^https?:\/\//, "");
  return t.length > 72 ? `${t.slice(0, 71)}…` : t;
}

/** What a piece of evidence is, in a few words. */
export function evidenceLabel(e: EvidenceInfo) {
  switch (e.kind) {
    case "command":
      return `Command \`${e.label}\``;
    case "source":
      return `Source ${shortUrl(e.label)}`;
    default:
      return `Derivation "${e.label}"`;
  }
}

/** Expiry class in words ("re-check every 7 days"). */
export function expiryWords(expiry: string) {
  if (expiry === "never") return "does not expire";
  if (expiry === "files") return "expires when its files change";
  const ttl = /^ttl:(\d+)([dhms])$/.exec(expiry);
  if (ttl) {
    const unit = { d: "day", h: "hour", m: "minute", s: "second" }[ttl[2] as "d"];
    return ttl[1] === "1" ? `re-check every ${unit}` : `re-check every ${ttl[1]} ${unit}s`;
  }
  if (expiry.startsWith("until:")) return `valid until ${expiry.slice(6)}`;
  return expiry;
}
