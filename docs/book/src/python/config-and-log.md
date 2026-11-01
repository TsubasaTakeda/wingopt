# Config と Log

`Config` は求解の設定で、誤りは求解前に `ConfigError` になります。`Log` は 1 回の求解の記録で、ステータス・終了理由・レベルの結果・違反・イベント・実行情報を持ちます。

## Config

| 項目 | 既定 | 内容 |
| --- | --- | --- |
| `threads` | 1 | スレッド数(1 以上) |
| `time_limit` | None | 時間制限(秒) |
| `seed` | 0 | 乱数のシード |
| `constraints` | `{}` | 制約グループ名 → 有効 / 無効。未登録の名前はエラー |
| `objectives` | None | 辞書式レベルの並び(各レベルは 目的項名 → 重み)。未登録の名前・空のレベルはエラー |
| `params` | `{}` | エンジンのパラメータ。未知のキー・型違い・範囲外はエラー([パラメータ一覧](../reference/parameters.md)) |
| `verify` | `"final"` | 検証モード(下の表) |

## 検証モード

| モード | 検証するタイミング | 想定する用途 |
| --- | --- | --- |
| `off` | 検証しない | 検証の時間が無視できない超大規模問題 |
| `final`(既定) | 最終解だけ | 通常の利用。制約行列の非ゼロ要素を 1 回走査するだけ |
| `all` | 暫定解が見つかるたび | テスト、デバッグ、ベンチマーク |

検証はソルバーの外(合成ルート)で行い、かかった時間を `RunInfo.verify_secs` に記録します。`off` のとき、または解が無いとき `Log.violations` は `None`(未検証)で、違反なしの `[]` とは区別します。無効グループの違反も報告し、`Violation.group_active` で区別します。

## ステータスと終了理由

```mermaid
stateDiagram-v2
    [*] --> 求解中
    求解中 --> Completed: 結論に達した
    求解中 --> TimeLimit: 時間制限
    求解中 --> Interrupted: 中断
    求解中 --> SolutionLimit: 解の数の上限
    求解中 --> Failed: エラー
    Completed --> Optimal
    Completed --> OptimalInexact
    Completed --> Infeasible
    Completed --> Unbounded
    Completed --> InfeasibleOrUnbounded
    TimeLimit --> Feasible
    TimeLimit --> NotFound
    Interrupted --> Feasible
    Interrupted --> NotFound
    SolutionLimit --> Feasible
    Failed --> Error
```

この図の読み方:左側の状態が終了理由(なぜ止まったか)、右側がステータス(何が分かったか)です。途中で止まった場合は、暫定解があれば Feasible、無ければ NotFound になります。OptimalInexact は「最適だが、解が上下限か制約を丸め誤差程度(相対 1e-6 以内)破る」で、違反の量は `Log.reason` に入ります(基準は [LP:アルゴリズムの選び方と比べ方](../techniques/lp/algorithms.md) の「最適と申告する条件」)。

## Gap と下界

辞書式目的のレベルごとに、暫定解の値 $v$ と証明済みの限界 $b$(最小化なら下界、最大化なら上界)を `LevelResult` で返します。Gap は次の式で定義します。

$$
\mathrm{gap} = \frac{|v - b|}{|v|}
$$

$v = b$ のときは 0、$v$ か $b$ が有限でないとき、または $v = 0$ で $b \ne 0$ のときは定義できない(`None`)とします。辞書式目的の 2 番目以降のレベルの限界は、それより優先するレベルの値を固定したもとでの限界です。

## Log 変換の 3 段パイプライン

```mermaid
flowchart LR
    raw["ネイティブの結果<br/>(JSON)"] --> common["1. バックエンド共通<br/>JSON → Log"]
    common --> form["2. 定式化の後処理<br/>Formulation.refine_log"]
    form --> custom["3. @log_refiner<br/>(継承をたどって検索)"]
    custom --> log["Log"]
```

この図の読み方:左から順に変換します。3 段目は `@log_refiner(定式化クラス, backend="ID")` で登録し、定式化クラスに無ければ基底クラスへとたどって最初に見つかったものを使います。
