// docs/slides/*.md(README.md を除く)を target/slides/*.pdf に変換する(`just slides`)。
// Marp は Mermaid を直接描画しないため、先に mermaid-cli で図を SVG に置き換えた Markdown を作る。
// 関連:browser.mjs、package.json。

import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { run } from "@mermaid-js/mermaid-cli";
import { browserPath, launch } from "./browser.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const outDir = path.resolve(here, "../../target/slides");
const workDir = path.join(outDir, "build");
mkdirSync(workDir, { recursive: true });

const marpCli = createRequire(import.meta.url).resolve("@marp-team/marp-cli/marp-cli.js");
const decks = readdirSync(here).filter((f) => f.endsWith(".md") && f !== "README.md");

const browser = await launch();
try {
  for (const deck of decks) {
    const converted = path.join(workDir, deck);
    await run(path.join(here, deck), converted, { browser, outputFormat: "svg", quiet: true });
    const pdf = path.join(outDir, deck.replace(/\.md$/, ".pdf"));
    const args = [marpCli, converted, "--pdf", "--allow-local-files", "--browser-path", browserPath(), "-o", pdf];
    const result = spawnSync(process.execPath, args, { stdio: "inherit" });
    if (result.status !== 0) {
      throw new Error(`Marp の変換に失敗しました: ${deck}`);
    }
    console.log(`slides: ${path.relative(process.cwd(), pdf)}`);
  }
} finally {
  await browser.close();
}
