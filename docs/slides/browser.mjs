// スライドの PDF 化とドキュメント検査で使う、ローカルのブラウザ(Chrome / Edge / Chromium)を探して起動する。
// 環境変数 CHROME_PATH で場所を指定できる。npm でブラウザを取得しない(install スクリプトに頼らない)。
// 関連:build.mjs、check-mermaid.mjs、check-offline.mjs。

import { existsSync } from "node:fs";
import puppeteer from "puppeteer";

const CANDIDATES = {
  win32: [
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
  ],
  darwin: [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
  ],
  linux: [
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/microsoft-edge",
  ],
};

/** 使うブラウザの実行ファイルのパス。見つからなければ手順を添えて例外を投げる。 */
export function browserPath() {
  const fromEnv = process.env.CHROME_PATH;
  if (fromEnv) {
    return fromEnv;
  }
  const found = (CANDIDATES[process.platform] ?? []).find((p) => existsSync(p));
  if (!found) {
    throw new Error(
      "Chrome / Edge / Chromium が見つかりません。インストールするか、環境変数 CHROME_PATH に実行ファイルのパスを指定してください",
    );
  }
  return found;
}

/** ヘッドレスでブラウザを起動する。 */
export function launch() {
  return puppeteer.launch({
    executablePath: browserPath(),
    headless: true,
    // Linux の CI(root で実行されることがある)ではサンドボックスを使えないため
    args: process.platform === "linux" ? ["--no-sandbox"] : [],
  });
}
