import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const BUDGET_BYTES = 75 * 1024;
const distDir = resolve(import.meta.dir, "..", "dist");
const html = readFileSync(resolve(distDir, "index.html"), "utf8");

// Collect all initial JS entry/modulepreload scripts referenced by index.html.
const scriptMatches = [
  ...html.matchAll(/<script\b[^>]*\bsrc="([^"]+\.js)"/g),
  ...html.matchAll(/<link\b[^>]*\brel="modulepreload"[^>]*\bhref="([^"]+\.js)"/g),
];

const files = [...new Set(scriptMatches.map((m) => m[1]))];
if (files.length === 0) {
  console.error("bundle-budget: no initial JS scripts found in dist/index.html");
  process.exit(1);
}

let totalGzip = 0;
for (const rel of files) {
  const clean = rel.replace(/^\/+/, "");
  const raw = readFileSync(resolve(distDir, clean));
  const gz = Bun.gzipSync(raw);
  totalGzip += gz.byteLength;
  const rawKb = (raw.byteLength / 1024).toFixed(1);
  const gzKb = (gz.byteLength / 1024).toFixed(1);
  console.log(`  ${clean}: ${rawKb} KB raw / ${gzKb} KB gz`);
}

const totalKb = (totalGzip / 1024).toFixed(1);
const budgetKb = (BUDGET_BYTES / 1024).toFixed(0);

if (totalGzip > BUDGET_BYTES) {
  console.error(`bundle-budget: FAIL ${totalKb} KB gz > ${budgetKb} KB gz budget`);
  process.exit(1);
}

console.log(`bundle-budget: OK ${totalKb} KB gz <= ${budgetKb} KB gz budget`);
