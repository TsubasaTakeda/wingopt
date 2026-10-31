// リポジトリ内の全 Markdown の Mermaid 図が、エラーなく SVG に変換できるかを検査する(`just docs-check`)。
// 対象は git が追跡する(.gitignore で除外されない)*.md。失敗した図はファイル名と行番号で報告する。
// 関連:browser.mjs、justfile の docs-check。

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { renderMermaid } from "@mermaid-js/mermaid-cli";
import { launch } from "./browser.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const listed = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "*.md"], {
  cwd: root,
  encoding: "utf8",
});

/** Markdown から ```mermaid ブロックを取り出す。 */
function diagrams(text) {
  const found = [];
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].trim() === "```mermaid") {
      const start = i + 1;
      while (i + 1 < lines.length && lines[i + 1].trim() !== "```") {
        i++;
      }
      found.push({ line: start, body: lines.slice(start, i + 1).join("\n") });
    }
  }
  return found;
}

const browser = await launch();
const failures = [];
let count = 0;
try {
  for (const rel of listed.split("\n").filter(Boolean)) {
    for (const { line, body } of diagrams(readFileSync(path.join(root, rel), "utf8"))) {
      count++;
      try {
        await renderMermaid(browser, body, "svg");
      } catch (e) {
        failures.push(`${rel}:${line}: ${String(e.message ?? e).split("\n")[0]}`);
      }
    }
  }
} finally {
  await browser.close();
}

if (failures.length > 0) {
  console.error(`Mermaid 図の変換に失敗しました:\n  ${failures.join("\n  ")}`);
  process.exit(1);
}
console.log(`check-mermaid: ${count} 個の図を変換できました`);
