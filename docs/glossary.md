# 用語集

wingopt のドキュメント・コード・図で使う用語の正本です。新しい用語は使う前にここへ追加します。mdBook の「用語集」ページはこのファイルを取り込みます。

<!-- ANCHOR: body -->

| 用語 | 定義 | コード上の名前 | 使ってはいけない言い換え |
| --- | --- | --- | --- |
| モデル | 変数・制約・目的からなる最適化問題 | `Model`(IR)、`wingopt.Model`(Python の組み立て役) | 問題インスタンス、プロブレム |
| IR | モデラーとソルバーの契約となる中間表現 | `wingopt-ir` クレート | 内部形式、スキーマ(版を指すときは「IR スキーマ版」) |
| 定式化(Formulation) | 入力データからモデルを作り、解から出力を作るクラス | `Formulation[In, Out]` | モデル(モデルは定式化が作る結果) |
| バックエンド(Backend) | Python から見た求解の実行役。ID で選ぶ | `Backend`、`BackendFactory` | ソルバー(ソルバーは Rust 側の総称) |
| エンジン(Engine) | アルゴリズムを実装した Rust のクレート(LP・MIP など) | `SolverFactory`、`Solver`、`wingopt.lp` | バックエンド、ソルバーライブラリ |
| 制約グループ | 制約のまとまり。グループ単位で有効・無効を切り替える | `ConstraintGroup`、`@constraint` | 制約セット、制約カテゴリ |
| 目的項(Term) | 名前の付いた線形式。レベルから重み付きで参照される | `ObjectiveTerm`、`TermId`、`@objective_term` | 目的関数(目的関数は全体を指す) |
| レベル(Level) | 目的項の重み付き和で表す、辞書式目的の 1 段 | `ObjectiveLevel`、`LevelResult` | 優先度、ステージ |
| 辞書式目的 | レベルを優先順に並べ、先のレベルを優先して最適化する目的 | `Objective::levels` | 多目的(重み付き和と紛らわしい) |
| ステータス | 求解の結論(何が分かったか) | `Status` | 結果、終了状態 |
| 終了理由 | 求解が止まった理由(なぜ止まったか) | `Termination` | ステータス |
| 暫定解 | 求解中に見つかった最良の実行可能解 | `EventKind::Incumbent` | 途中解、候補解 |
| 下界・上界 | 証明済みの限界。最小化なら下界、最大化なら上界 | `LevelResult::bound` | 推定値、bound 値 |
| Gap | 暫定解の値と限界の相対差 `\|v − b\| / \|v\|` | `gap()`、`LevelResult.gap` | 誤差、精度 |
| 検証器 | 解がモデルを満たすかを評価する仕組み | `wingopt-verify`、`check`、`VerifyMode` | チェッカー、バリデータ(IR の不変条件の検査と区別する) |
| パラメータ | エンジンの挙動を変える設定項目。レジストリが唯一の情報源 | `ParamSpec`、`ParamRegistry` | オプション(求解オプションは threads 等を指す) |
| Capability | エンジンが対応する変数種別・制約種別・目的の形 | `Capabilities` | 機能、サポート範囲 |
| Log 変換(refine) | ネイティブの結果を Log にする 3 段の変換 | `refine`、`@log_refiner` | 後処理、パース |
| コンテナ | `.wopt` ファイルの外枠(ヘッダ・セクション表・セクション) | `ContainerInfo`、`Header` | アーカイブ、パッケージ |
| セクション | コンテナ内の 1 つのデータ塊。種別・符号化 ID・圧縮 ID・チェックサムを持つ | `SectionEntry`、`SectionKind` | チャンク、ブロック |
| 列指向 | 同じ型の値を配列(列)で並べて持つ形。IR はメモリ上もファイル上も列指向 | `VarTable`、`LinearBlock` | カラムナ(表記を揃える) |
| CSR | 疎な行の並び。行ごとの開始位置・変数・係数の 3 つの列で持つ | `SparseRows` | 疎行列クラス、行列オブジェクト |
| 正規形 | CSR の各行で変数 ID が狭義単調増加、係数が有限かつ 0 でない形 | `SparseRows::push_row` | 整列済み、クリーン |
| 符号化 | 構造をバイト列にする段。JSON と列指向バイナリ | `EncodingId` | シリアライズ(圧縮と混同しない) |
| 列の前処理 | 符号化の中で列ごとに選ぶ変換(差分+可変長整数・バイトの並べ替え・ランレングス) | `ColumnCodec` | 圧縮(圧縮はバイト列全体にかける別の段) |
| 圧縮 | バイト列を小さくする段。符号化の後にかける | `CompressionId` | 符号化、エンコード |

<!-- ANCHOR_END: body -->
