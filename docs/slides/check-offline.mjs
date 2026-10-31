// 生成した HTML をヘッドレスブラウザで開き、外部 URL へのリクエストが無いことを検査する(`just docs-check`)。
// 開発者ツールのネットワーク欄の確認と同じことを自動で行う。file: / data: / blob: 以外の要求は失敗にする。
// 使い方:node check-offline.mjs <HTML のディレクトリ>。関連:browser.mjs。

import { readdirSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { launch } from "./browser.mjs";

const dir = path.resolve(process.argv[2] ?? "target/docs/book");
const LOCAL = /^(file|data|blob|about):/;

/** dir 以下の HTML ファイルを列挙する。 */
function htmlFiles(base) {
  return readdirSync(base, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(base, entry.name);
    if (entry.isDirectory()) {
      return htmlFiles(full);
    }
    return entry.name.endsWith(".html") ? [full] : [];
  });
}

const browser = await launch();
const external = [];
const pages = htmlFiles(dir);
try {
  const page = await browser.newPage();
  let current = "";
  page.on("request", (request) => {
    if (!LOCAL.test(request.url())) {
      external.push(`${path.relative(dir, current)}: ${request.url()}`);
    }
  });
  for (const file of pages) {
    current = file;
    await page.goto(pathToFileURL(file).href, { waitUntil: "networkidle0" });
  }
} finally {
  await browser.close();
}

if (external.length > 0) {
  console.error(`外部 URL へのリクエストがあります:\n  ${external.join("\n  ")}`);
  process.exit(1);
}
console.log(`check-offline: ${pages.length} ページに外部へのリクエストはありません`);
