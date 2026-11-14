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
| 最適(微小な違反あり) | 最適解に達したが、解が上下限か制約を丸め誤差程度(相対 1e-6 以内)破るステータス | `Status::OptimalInexact`、`"optimal_inexact"` | 近似最適(目的値が最適に近いと誤読される) |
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
| 単体法 | LP を、基底を 1 つずつ入れ替えながら解くアルゴリズム | `wingopt.lp`、`simplex.rs` | シンプレックス法(表記を揃える) |
| 基底 | 単体法で値を連立方程式から決める変数の組(行の数だけある) | `Basis`、`VarState::Basic` | ベース、基本解 |
| スラック | 各行に足す変数 `s = a·x`。行の上下限を持つ | 標準形の変数 `n..n+m` | 余裕変数、ダミー変数 |
| 被約費用 | 非基底変数を 1 動かしたときの目的値の変化 `d_j = c_j − y·a_j` | `pricing.rs` | 限界費用、勾配 |
| 第 1 段階・第 2 段階 | 実行可能解を探す段階と、目的を最小化する段階 | `simplex.phase1` などのイベント | 前処理(presolve と混同しない) |
| 内点法 | 実行可能領域の内側を通って最適解へ近づく LP のアルゴリズム | `lp.algorithm = ipm`、`ipm/` | 内部点法、バリア法(バリア法は内点法の一種として区別する) |
| 相補性 | 最適解で $z_j s_j = 0$(主変数と双対スラックの積が 0)となる性質 | `ipm/path.rs` の `products` | 相補条件(表記を揃える) |
| 中心パス | $z_j s_j = \mu$ を全成分で満たす点の軌跡。$\mu \to 0$ で最適解に近づく | パス追跡法 | 中心曲線 |
| エンベロープ | 対称行列の各行で、最初の非ゼロから対角までの範囲。Cholesky 分解はこの外を埋めない | `sparse/dense_cholesky.rs` の `first` | プロファイル(同じ意味だが表記を揃える) |
| 上限の対角の扱い | 内点法で、上限 $z \le u$ を行で足さず、上限までの余裕とその双対を正規方程式の対角 $D$ に入れる扱い | `lp.ipm.upper_bounds = implicit`、`ipm/primal_dual.rs` | implicit upper bounds |
| 最小次数の並べ替え | 対称な疎行列の Cholesky 分解の前に、消去のグラフで隣の数が最小の行から消す順に並べ替え、埋まりを減らす規則 | `lp.ipm.linear_solver = sparse`、`sparse/ordering.rs` | minimum degree ordering |
| 正規方程式 | 内点法の 1 反復で解く $M D M^\top \Delta y = r$ | `normal_matrix`、`ipm/normal.rs` | 法線方程式 |
| 双対ギャップ | 主問題と双対問題の目的値の差 $c^\top z - b^\top y$ | 停止条件 | Gap(Gap は暫定解と限界の相対差) |
| ベース・発展形 | アルゴリズムの最も単純な形と、工夫を 1 つずつ足した形 | `lp.ipm.method` など | 標準版・改良版 |
| 式(Expr) | 形を持つ線形式の配列。演算子で組み立て、比較すると制約になる | `wingopt.Expr`、`ExprArray` | 変数オブジェクト、テンソル |
| presolve・postsolve | 解き始める前に LP を等価な小さな LP に変換する前処理と、その解を元の変数へ戻す後処理 | `lp.presolve`、`presolve/` | 前処理だけ(第 1 段階と混同しない) |
| 暗黙の整数変数 | 連続変数だが、最適解では必ず整数を取れる変数(箱詰めの最大の積載量など)。目的値の整数性の判定に数える | `mip/src/implied.rs` | implied integer |
| 平行な行 | 項が定数倍の 2 行。範囲を重ねて 1 行にまとめられる(presolve の規則) | `lp.presolve.parallel_rows`、`prepare/parallel.rs` | parallel rows |

| 双対単体法 | 最適性条件(双対実行可能性)を保ったまま、上下限を外れた基底変数を 1 つずつ戻していく単体法 | `lp.simplex.method = dual`、`simplex/dual.rs` | 双対シンプレックス(表記を揃える) |
| 双対実行可能 | 全ての非基底変数の被約費用が、置き場所(下限・上限・自由)に合った符号を持つこと | `dual_feasible` | 最適基底(主実行可能でもあるとは限らない) |
| 基底からの解き直し | 上下限だけを変えた LP を、前の最適基底から解くこと(warm start) | `solve_lp_from`、`LpBasis` | ホットスタート |
| 尺度の調整(scaling) | 行と列に正の倍率を掛けて、係数の大きさを 1 の近くにそろえる前処理 | `lp.scaling`、`prepare/scaling.rs` | 正規化(別の意味で使う) |
| 部分 pricing | 列を区間に分け、改善する変数が見つかった区間の中だけで入る変数を選ぶ規則 | `lp.simplex.pricing = partial` | 部分価格付け |
| Devex | 辺の長さを重みで近似し、正規化した被約費用で入る変数を選ぶ規則 | `lp.simplex.pricing = devex` | 近似最急辺(steepest edge と区別する) |
| 基準の枠組み | Devex の重みが測る辺の長さの成分を決める変数の集合。張ったときの非基底変数で、近似が崩れたら張り直す | `simplex/pricing.rs` の `reference` | reference framework |
| LU 分解(基底の) | 基底 B を下三角 L と上三角 U の積に分けたもの。B⁻¹ を作らずに FTRAN・BTRAN を解く | `lp.simplex.factorization = lu`、`sparse/lu.rs` | LU 分解(行列一般と区別しないときはそのまま) |
| 列の 1 要素・行の 1 要素 | LU 分解の途中の行列で、非ゼロが 1 つだけ残った列・行。枢軸にしても埋まりも値の更新も起きないので、数え上げだけで先に取る(三角の部分) | `sparse/lu_triangular.rs` | column singleton・row singleton |
| 密な残り(LU 分解の) | LU 分解の消去で残った行列が密になった部分。密な行列に写して部分ピボットで消去する | `sparse/lu_dense.rs`、`LU_DENSE_PERCENT` | dense window |
| 超疎(な解き方) | 右辺の非ゼロから L・U のグラフをたどり、答えの非ゼロになりうる位置だけを解く FTRAN・BTRAN | `sparse/lu_solve.rs`、`HYPERSPARSE_DIVISOR` | hypersparse(Gilbert–Peierls) |
| FTRAN・BTRAN | 基底 B について `B x = b`(FTRAN)と `Bᵀ y = c`(BTRAN)を解く操作 | `Basis::ftran`・`Basis::btran` | 前進代入・後退代入(三角行列の解き方と区別する) |
| 長い歩幅の比の検定 | 双対単体法の比の検定で、双対の目的の傾きが正の間は折れ点を越え、越えた変数を反対の上下限へ移す規則 | `lp.simplex.dual_ratio = bound_flipping`、`simplex/dual_ratio.rs` | bound flipping ratio test |
| 双対の最急辺 | 双対単体法で、はみ出しの 2 乗を B⁻¹ の行のノルムの 2 乗で割った値が最大の基底変数を出す規則 | `lp.simplex.dual_pricing = steepest_edge`、`simplex/dual_pricing.rs` | dual Devex(近似とは区別する) |
| 費用の補正 | 双対単体法を渡された基底から始めるとき、被約費用の符号が置き場所に合わない非基底変数の費用を、合う分だけ変えること。最適になったら元の費用で仕上げる | `simplex/perturbation.rs` の `shift`、`lp.simplex.dual_perturbation` | 費用の摂動とは別の工夫(摂動は退化が続いたときに全ての非基底変数をずらす) |
| 費用の摂動 | 双対単体法で退化した枢軸が続いたとき、非基底変数の費用を双対実行可能性を保つ向きに少しずつ違う量だけずらし、被約費用の同点を崩す工夫 | `lp.simplex.dual_perturbation`、`simplex/perturbation.rs` | コストシフト(表記を揃える) |
| 未解決のノード | 分枝限定法で、解き直しても LP 緩和が数値の問題で解けず、親の下界のまま残したノード。残れば最適性は示せない | `Search::unresolved`(`mip/src/branch.rs`) | 失敗ノード |
| ロック | MIP で、変数を下げる(上げる)と破れうる行の数。ロックの無い向きに丸めても、どの行も新たに破れない | `Locks`(`mip/src/locks.rs`)、`mip.lock_rounding` | 制約数 |
| 1-opt | 実行可能な点の整数変数を 1 つずつ、行と上下限を満たす限り目的が良くなる向きへ動かす改善 | `Columns::improve`(`mip/src/one_opt.rs`)、`mip.one_opt` | 局所探索(エンジン `wingopt.ls` と紛らわしい) |
| 飛び込み | MIP で、分数の整数変数を 1 つずつ固定して上下限を伝播し、LP を解き直すことを繰り返して実行可能解を探すヒューリスティック | `dive`(`mip/src/dive.rs`)、`mip.diving` | ダイビング(表記を揃える) |
| 擬似費用 | MIP で、変数で分枝したとき子の LP 緩和の値が 1 単位あたりどれだけ上がったかの平均(下向き・上向きで別々) | `PseudoCosts`(`mip/src/pseudocost.rs`)、`mip.branching = pseudocost` | 疑似コスト(表記を揃える) |
| 強い分枝 | 分枝の候補の変数で 2 つの子の LP 緩和を実際に解き、下界の増え幅を測ること | `Selector::strong`(`mip/src/select.rs`) | strong branching(表記を揃える) |
| 信頼度分枝 | 擬似費用で選び、記録の少ない(信頼できない)変数だけ強い分枝で測る分枝変数の選び方 | `mip.branching = reliability` | — |
| edge finding | CP の no_overlap で、区間の集まり Ω と区間 i が Ω の最も遅い終了までに収まらなければ、i を Ω の全ての後(前)に置くと推論して開始を詰める規則 | `cp.no_overlap = edge_finding`、`prop/edge_finding.rs` | 辺の発見(訳さない) |
| 後回しの待ち行列 | CP の伝播で、手間の大きい伝播子を、安い伝播子が不動点に達してから呼ぶための待ち行列 | `Engine::deferred`、`Propagator::deferred` | 優先度付きキュー |
| 順序の変数 | CP で、no_overlap の常に存在する区間の組ごとにエンジンが足す 0-1 変数(0 なら前の区間が先)。探索は開始時刻より先にこれを決める | `Precedence`(`prop/precedence.rs`)、`cp.precedence_branching` | 選言変数 |
| 目的値の整数性 | 整数変数の費用が全て整数で連続変数の費用が 0 のとき、目的値が「定数項 + 整数」に限られる性質。限界の切り上げに使う | `mip.objective_integrality`、`bound.rs` | 目的の整数化 |
| 枢軸行 | 基底逆行列の行 r と係数行列の積 $\alpha_{r\cdot} = (B^{-1})_{r\cdot} \bar A$ | `pivot_row` | ピボット行 |
| 行の取りうる範囲 | 変数の上下限の範囲で、行の値が取りうる最小と最大 $[L_i, U_i]$ | `activity` | 活動範囲 |
| 上下限の伝播 | MIP のノードで、行の取りうる範囲から変数の上下限を詰めること。範囲が空になればノードを捨てる | `mip.propagation`、`mip/src/propagate.rs` | domain propagation・bound tightening(presolve の同名の規則と区別する) |
| 分枝限定法 | 整数条件を外した LP を解き、整数でない変数で問題を 2 つに分け、限界で調べなくてよい部分を捨てる MIP のアルゴリズム | `wingopt.mip`、`branch.rs` | 分岐限定法(漢字を揃える)、全探索 |
| LP 緩和 | MIP の整数条件を外した LP。その最適値は部分問題の下界(最小化) | `branch.rs` の `relaxation` | 連続緩和(同じ意味だが表記を揃える) |
| ノード | 分枝限定法の探索木の部分問題。変数の上下限で表す | `branch.rs` の `Node` | 子問題、サブ問題 |
| 最良優先・深さ優先・hybrid | 分枝限定法で次に調べるノードを、下界が最小のものにするか、最後に作ったものにするか(hybrid は暫定解が出るまで深さ優先、その後は最良優先) | `mip.node_selection` | 幅優先(別の規則) |
| 分枝変数 | 分枝限定法で 2 つに分けるときに使う、緩和の解で整数でない整数変数 | `mip.branching`、`fractional` | 分岐変数(漢字を揃える) |
| 丸めのヒューリスティック | 緩和の解の整数変数を丸めた点が実行可能なら暫定解にする工夫 | `mip.rounding`、`heuristic.rs` | 丸め法 |
| 枝刈り(限定) | 緩和が実行不能か、下界が暫定値以上のノードを調べずに捨てること | `pruned` | カット(カットは切除平面を指す) |
| Pricing | 単体法で入る変数を選ぶ規則(Bland・Dantzig など) | `lp.simplex.pricing`、`simplex/pricing.rs` | 価格付け |
| 予測子・修正子法 | 中心化しない方向で中心化の強さを決め、2 次の補正項を足して進む内点法(Mehrotra 法) | `lp.ipm.method = mehrotra`、`ipm/mehrotra.rs` | 予測修正法 |
| 大域制約 | 複数の整数変数の関係を 1 本で表す制約(all_different・element・table・no_overlap・cumulative)。線形制約に直すより強く伝播できる | `GlobalConstraints`、`ConstraintKind` | グローバル制約 |
| 大近傍探索 | 暫定解の変数の大半を暫定解の値に固定し、残り(近傍)だけを探して暫定解を良くすること。CP では再出発のたびに行う | `lns.rs` の `Neighbourhood`、`cp.lns` | LNS(略語は括弧で添える) |
| ちょうど 1 つが 1 の組 | 係数が全て 1 で右辺が 1 の 0-1 変数の等式(`Σ x = 1`)の変数の集まり。MIP の上下限の伝播では、組の全ての変数を含む行で組の寄与を 1 つの係数として数える | `mip/src/exactly_one.rs` の `ExactlyOne`、`mip.exactly_one` | SOS1(順序を使わないので別のもの) |
| RINS | 暫定解と LP 緩和の解で値が同じ整数変数を暫定解の値に固定した部分問題を、小さな分枝限定法で解いて暫定解を良くするヒューリスティック(relaxation induced neighbourhood search) | `mip/src/rins.rs` の `Rins`、`mip.rins` | — |
| リテラル | 0-1 変数か、その否定。節・指示制約・区間の存在に使う | `Literal` | ブール変数(否定を含まない) |
| 節 | リテラルの並びで、どれか 1 つ以上が真という制約 | `ClauseTable` | 句、OR 制約 |
| 指示制約 | リテラルが真のときだけ線形の 1 行が成り立つという制約 | `IndicatorBlock` | 条件付き制約、big-M 制約(書き換えの方法と区別する) |
| 区間 | 開始の変数と長さ(整数の定数)で表す時間の幅 $[s, s + \ell)$。存在のリテラルが偽なら制約から外れる | `IntervalTable`、`IntervalId` | 区間変数(変数の表とは別の表) |
| 取りうる値の集合 | CP で、変数がまだ取りうる整数の値の集合 $D(x)$。伝播で値を外し、探索で戻す | `cp/src/domain.rs` の `Domains` | ドメイン(IR の予約セクション domains と紛らわしい) |
| 伝播子 | 制約 1 本ぶんの、取りうる値を狭める規則。解を失わない | `cp/src/prop/` の `Propagator` | プロパゲータ |
| 不動点(伝播の) | どの伝播子を呼んでも取りうる値が変わらなくなった状態 | `Engine::propagate` | 収束(反復法の収束と区別する) |
| 戻し用の記録 | 探索で戻るために、取りうる値の変更を積んでおく記録 | `Domains` の `trail` | トレイル |
| 段の印 | 探索のある時点の段の深さと、その段の通し番号の組。その段が残っていれば、その時点のあとの変更は戻されていない(伝播子が前の結果を使い回せるかの判定に使う) | `domain.rs` の `Stamp`・`Domains::alive` | — |
| Hall 区間 | all_different で、取りうる値がその中に収まる変数がちょうど区間の幅だけある区間。その値は他の変数が取れない | `prop/all_different.rs` | — |
| 必ず使う部分 | 区間の開始がどこでも覆う時刻 $[\mathrm{lst}, \mathrm{est} + \ell)$。cumulative の山に積む | `prop/cumulative.rs` の `compulsory` | compulsory part |
| dom/wdeg | 取りうる値の数を、変数を見張る伝播子の失敗の数の和で割った値が最小の変数から分ける選び方 | `cp.variable_selection = dom_wdeg` | — |
| 再出発 | 探索を根に戻すこと。CP では失敗の数が上限(Luby 列 × 100)に達したら戻し、暫定解と重みは残す。MIP では暫定解が十分良くなったら、暫定値で問題を締め直して根から解き直す | `cp.restarts`、`mip.restart` | リスタート |
| 被約費用による固定 | 暫定解があるとき、ノードの LP 緩和の値と暫定値の差を被約費用の絶対値で割った幅まで、非基底の整数変数の上下限を詰めること | `mip/src/reduced_fix.rs`、`mip.reduced_cost_fixing` | reduced cost fixing |
| 根の探り | 根の上下限で 0-1 変数を 1 つずつ 1 に固定して上下限を伝播し、0 に決まった変数との衝突(両方を 1 にできない組)を集めること | `mip/src/probing.rs` の `Prober`、`mip.clique_probing` | probing |
| 係数の締め | 0-1 変数を 1 つ含む行で、その変数が行を緩める側の余裕だけ係数を 0 に近づけること。整数の点の可否は変えず、LP 緩和を締める(選言型の大きな M など) | `mip/src/restart.rs` の `tighten_coefficients` | coefficient tightening |
| 切除平面 | 整数の点を 1 つも切らずに、今の LP 緩和の解を切る不等式。MIP では根で行として足す | `mip/src/cuts.rs`、`mip.cover_cuts` | カット(表記を揃える) |
| 衝突グラフ | 0-1 変数のリテラル(x か 1 − x)を頂点にし、両方を 1 にできない組を辺で結んだグラフ。そのクリークからクリークの切除平面を作る | `mip/src/clique_cut.rs` の `ConflictGraph`、`mip.clique_cuts` | コンフリクトグラフ |
| 持ち上げ(被覆の切除平面の) | 被覆の切除平面に、被覆の外の変数を重みに応じた係数で加えて強めること。被覆の重い方から h 個の重みの和以上に重い変数の係数を h にする | `mip/src/cover_cut.rs` の `lifting`、`mip.cover_lifting` | リフティング |
| 混合整数丸め | 整数変数と 0 以上の連続変数の不等式を δ で割り、右辺の端数 f で係数を丸めて作る切除平面 $\sum F(a_j/\delta) x_j - s/(\delta(1-f)) \le \lfloor \beta/\delta \rfloor$。流れの被覆や (l, S) 不等式を含む | `mip/src/mir_round.rs`、`mip.mir_cuts` | MIR、c-MIR |
| 変数の上下限 | 連続変数の上下限が整数変数で決まる 2 変数の行 $x \le d + e y$(か $x \ge d + e y$)。ロットサイジングの $x_t \le M y_t$ など | `mip/src/var_bound.rs` の `VarBound` | 変数上限(VUB)・変数下限(VLB) |
| (l, S) 不等式 | ロットサイジングの在庫の経路で、期 l までの期の集まり S について $\sum_{t \in S} x_t \le \sum_{t \in S} d_{tl} y_t + s_l$($d_{tl}$ は t〜l 期の需要の和)。生産する最初の期から l 期までの需要しか、在庫に残さず作れないことを表す | `mip/src/path_cut.rs`、`mip.path_cuts` | — |
| 在庫の経路 | 在庫の行 $s_{t-1} + x_t - s_t = d_t$(生産量に $x_t \le M y_t$)が在庫の変数でつながった行の並び | `mip/src/path_cut.rs` の `PathSeparator` | — |
| 列の並びの行 | 割り当て型の表で、列 c を初めて使う行より前に列 c − 1 が使われることを表す行 $x_{vc} \le \sum_{u<v} x_{u,c-1}$。列を入れ替えた同じ解を除く | `mip/src/orbitope.rs`、`mip.symmetry_rows` | orbitope の列の順(column ordering) |
| 割り当て型の表 | 各行で係数 1 の 0-1 変数のちょうど 1 つが 1 になる等式が、同じ長さで並んだもの。列(色・箱)を入れ替えても問題が変わらなければ対称性を崩せる | `mip/src/orbitope.rs`、`mip.symmetry` | オービトープ(orbitope) |
| 固定と伝播 | LP を解き直さずに、LP 緩和の解を手がかりに整数変数を 1 つずつ固定しては上下限を伝播して、実行可能解を探すヒューリスティック | `mip/src/fix_propagate.rs`、`mip.fix_propagate` | fix-and-propagate |
| 被覆の行 | 係数が全て等しい 0-1 変数の行で、k 個(k ≥ 1)以上を 1 にするもの(シフト計画の必要人数の行など) | `cover.rs` の `Cardinality`、`prop/budget.rs` の `Cover` | カバー制約 |
| 詰め込みの行 | 係数が全て等しい 0-1 変数の行で、高々 1 つを 1 にするもの(割当の等式を含む) | `cover.rs`(`Covers` の `packing`) | パッキング制約、SOS1 |
| 費用の上限の行 | 係数が 0 以上の項を持ち、上限のある線形の行(目的の上限を含む)。CP では被覆の行で左辺の下限を強める | `prop/budget.rs` の `Budget`、`cp.cost_bound` | 予算制約(表記を揃える) |
| 費用の持ち分 | 費用の上限の行の 1 つの変数の費用を、その変数を含む被覆の行ごとに分けた分(0 以上、和が費用)。行の下限は持ち分で求める | `cover.rs` の `Covers::split`、`cp.cost_bound = shared` | 費用の割り当て(割当と紛らわしい) |
| 費用をずらす | 割当の等式(ちょうど 1 つが 1)の変数の費用から最小の費用を引き、その分を定数に足すこと。どの解でも値は変わらない | `cover.rs` の `Covers::shifted`、`cp.shift_costs` | 費用の正規化 |
| 局所探索 | 全ての変数に値を入れた状態から、値を少しずつ変えて制約の違反量を減らす解き方。最適性は証明しない | `wingopt.ls` | ローカルサーチ |
| 違反量 | 局所探索で、制約を満たすまでの距離を表す 0 以上の量(0 なら満たす) | `ls/src/violation.rs` | ペナルティ(重みを掛けた和と区別する) |
| 制約の重み(breakout) | 局所最小で違反している制約の重みを増やし、重み付きの違反量の和の形を変えて抜ける工夫 | `ls.weighting` | ペナルティ法 |
| タブー | 局所探索で、動かした変数をしばらく動かさないこと。行ったり来たりを防ぐ | `TABU_TENURE` | タブーサーチ(探索法全体と区別する) |
| 決まる変数 | 局所探索で、線形の等式 $y = \sum a_j x_j + c$ の入力から計算し直す変数。探索で直接は動かさない | `ls/src/compile.rs` の `Definition` | 従属変数 |

<!-- ANCHOR_END: body -->
