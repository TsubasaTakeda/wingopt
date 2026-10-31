# CLI

コマンド `wingopt`(クレート wingopt-cli)の一覧です。エラーは標準エラー出力に書き、終了コード 1 で終わります。

| コマンド | 動作 |
| --- | --- |
| `wingopt --version` | バージョンと IR スキーマ版を表示 |
| `wingopt solve <file>` | `.wopt` / `.wopt.json` を読み、解いて結果を JSON で出力 |
| `wingopt ir info <file>` | コンテナのヘッダとセクション表を表示 |
| `wingopt ir convert <in> <out>` | `.wopt` ⇔ `.wopt.json` の変換(形式は拡張子で決まる) |
| `wingopt params [--format md\|json]` | 全エンジンの登録パラメータを一覧表示 |

## wingopt solve のオプション

| オプション | 既定 | 内容 |
| --- | --- | --- |
| `--engine` | `wingopt.lp` | エンジン ID |
| `--verify` | `final` | 検証モード(`off` / `final` / `all`) |
| `--threads` | 1 | スレッド数 |
| `--time-limit` | なし | 時間制限(秒) |
| `--seed` | 0 | 乱数のシード |
| `--param ID=値` | なし | パラメータ(複数指定可)。Feature は `on` / `off` |

設定の誤りとエンジンの非対応(Capability 照合)は求解前にエラーになります。

## 出力の JSON

| キー | 内容 |
| --- | --- |
| `status` | ステータス(`optimal`・`error` など) |
| `termination` | 終了理由(`completed`・`failed` など) |
| `reason` | エラーや中断の理由 |
| `solution` | 解(`{"values": [...]}`)。無ければ `null` |
| `levels` | レベルごとの `value` と `bound` |
| `work` | エンジンの作業量カウンタ |
| `violations` | 最終解の違反。未検証なら `null` |
| `events` | 求解中のイベント |
| `run_info` | 実行情報(エンジン ID・求解時間・検証モード・検証時間など) |
