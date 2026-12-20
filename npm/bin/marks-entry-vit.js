#!/usr/bin/env node
// Launcher for the platform-specific marks-entry-vit binary.
// npm installs the right binary as an optional dependency (see package.json).
"use strict";

const { spawn } = require("node:child_process");
const path = require("node:path");

const exe = process.platform === "win32" ? "marks-entry-vit.exe" : "marks-entry-vit";
// Prefer the native build; on arm64 Windows/macOS an x64 binary also runs
// (Windows emulation / Rosetta) when no arm64 package is available.
const candidates = [`@aurghya-0/marks-entry-vit-${process.platform}-${process.arch}`];
if (process.arch === "arm64" && (process.platform === "win32" || process.platform === "darwin")) {
  candidates.push(`@aurghya-0/marks-entry-vit-${process.platform}-x64`);
}

let binary;
for (const pkg of candidates) {
  try {
    binary = path.join(path.dirname(require.resolve(`${pkg}/package.json`)), exe);
    break;
  } catch {
    // try the next candidate
  }
}
if (!binary) {
  console.error(
    `marks-entry-vit: no prebuilt binary for ${process.platform}-${process.arch}.\n` +
      `Expected the optional dependency "${candidates[0]}" to be installed.\n` +
      `If you used --omit=optional or --no-optional, reinstall without it.`,
  );
  process.exit(1);
}

const child = spawn(binary, process.argv.slice(2), { stdio: "inherit" });
child.on("error", (err) => {
  console.error(`marks-entry-vit: failed to start ${binary}: ${err.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  process.exit(code ?? (signal ? 1 : 0));
});
