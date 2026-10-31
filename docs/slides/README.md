# docs/slides

Marp で書くスライドと、ドキュメント検査用のスクリプトです。npm の依存はこのディレクトリの `package.json` で固定します。

```mermaid
flowchart LR
    md["00-overview.md"] --> mmdc["mermaid-cli<br/>図を SVG に"] --> marp["Marp CLI"] --> pdf["target/slides/00-overview.pdf"]
```

この図の読み方:Marp は Mermaid を直接描画しないため、先に図を SVG に置き換えてから PDF にします(`just slides`)。

| ファイル | 役割 |
| --- | --- |
| `00-overview.md` | 概要スライド(概要・アーキテクチャ・ロードマップ) |
| `package.json` | Marp CLI・mermaid-cli・puppeteer の版の固定 |
| `package-lock.json` | npm 依存の固定 |
| `browser.mjs` | ローカルのブラウザを探して起動する |
| `build.mjs` | スライドの PDF 化(`just slides`) |
| `check-mermaid.mjs` | 全 Markdown の Mermaid 図の変換検査(`just docs-check`) |
| `check-offline.mjs` | 生成 HTML が外部 URL を読み込まないことの検査(`just docs-check`) |

## ブラウザについて

PDF 化と検査はローカルの Chrome / Edge / Chromium を使います(npm ではブラウザを取得しません)。見つからない場合は、いずれかをインストールするか、環境変数 `CHROME_PATH` に実行ファイルのパスを指定してください。Linux の CI では `google-chrome` を想定しています。
