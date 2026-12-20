#!/usr/bin/env node
// Stages one platform-specific npm package containing a prebuilt binary.
// Used by .github/workflows/npm.yml.
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const args = new Map();
const argv = process.argv.slice(2);
for (let i = 0; i + 1 < argv.length; i += 2) {
  args.set(argv[i].replace(/^--/, ""), argv[i + 1]);
}

const name = args.get("name");
const version = args.get("version");
const os = args.get("os");
const cpu = args.get("cpu");
const binary = args.get("binary");
const out = args.get("out");

if (!name || !version || !os || !cpu || !binary || !out) {
  console.error(
    "usage: stage-platform.mjs --name <pkg> --version <ver> --os <os> --cpu <cpu> --binary <path> --out <dir>",
  );
  process.exit(1);
}

const binName = os === "win32" ? "marks-entry-vit.exe" : "marks-entry-vit";
mkdirSync(out, { recursive: true });
copyFileSync(binary, join(out, binName));
writeFileSync(
  join(out, "package.json"),
  JSON.stringify(
    {
      name,
      version,
      description: `Prebuilt marks-entry-vit binary for ${os}-${cpu}.`,
      os: [os],
      cpu: [cpu],
      files: [binName],
      repository: {
        type: "git",
        url: "git+https://github.com/aurghya-0/marks-entry-vit.git",
      },
      publishConfig: {
        registry: "https://npm.pkg.github.com",
      },
      license: "UNLICENSED",
      preferUnplugged: true,
    },
    null,
    2,
  ) + "\n",
);
console.log(`staged ${name}@${version} in ${out}`);
