# docs/adr

設計判断記録(ADR)です。設計に関わる判断をしたら、テンプレートに沿って 1 ページ以内で書きます(skill: write-adr)。番号は連番です。

| ファイル | 題名 |
| --- | --- |
| `0000-template.md` | テンプレート(状態・背景・決定・結果) |
| `0001-monorepo-layout.md` | モノレポと階層ディレクトリ構成 |
| `0002-local-only.md` | 完全ローカル(通信なし)方針と、その検査方法 |
| `0003-ir-contract.md` | IR を契約とするモデラーとソルバーの分離 |
| `0004-ir-container.md` | IR コンテナ形式(セクション、符号化 ID、圧縮 ID、チェックサム) |
| `0005-formulation-backend.md` | 定式化×バックエンドの分離と、3 段の Log 変換パイプライン |
| `0006-param-registry.md` | パラメータレジストリを唯一の情報源とする |
| `0007-toolchain.md` | 開発ツールチェーン(just、mise、uv、mdBook、Marp) |
| `0008-dev-dependencies.md` | 開発用依存の追加と、ライセンス例外 |
| `0009-ir-v2-columnar.md` | IR v2(列指向の IR と、圧縮に備えたコンテナ v2) |
| `0010-lp-algorithms-switchable.md` | LP のアルゴリズムを 1 つのエンジンで切り替え、実際の選択を記録する |
| `0011-mip-depends-on-lp.md` | MIP エンジンは LP エンジンのメモリ上の API に直接依存する |
| `0012-chained-comparisons.md` | 連鎖比較を __bool__ で預かってつなぐ |
| `0013-node-count-in-events.md` | イベントと統計に探索ノード数を持たせる |
| `0014-lp-speedups-selectable.md` | LP の高速化の工夫を 1 つずつパラメータにし、auto の既定は実測で決める |
| `0015-lp-warm-start-basis.md` | 基底から解き直す LP の API(`solve_lp_from`・`LpBasis`) |
| `0016-lp-optimal-claim-check.md` | 最適と申告する前に、元の問題で違反を測る |
| `0017-optimal-inexact-status.md` | 丸め誤差程度の違反がある最適解を `optimal_inexact` で返す |
| `0018-lp-sparse-basis-factorization.md` | 単体法の基底を疎な LU 分解で持ち、疎行列の部品を LP クレートの中に置く |
| `0019-ipm-sparse-cholesky.md` | 内点法の正規方程式を疎な Cholesky 分解で解き、部品は LP クレートの `sparse/` に置いたままにする |
| `0020-simplex-hypersparse-vectors.md` | 双対単体法のベクトルを疎に持ち、LU 分解を三角の部分・密な残り・超疎な解き方にする(パラメータにしない) |
| `0021-mip-accepts-lp-params.md` | MIP エンジンは LP のパラメータを同じ ID のまま受け付け、LP 緩和に渡す |
| `0022-dual-leaving-heap-and-adaptive-refactor.md` | 双対単体法の出る変数を優先度つきの集まりから選び、分解し直す時期を eta の非ゼロで決める(パラメータにしない) |
| `0023-mip-node-propagation.md` | MIP のノードで上下限を伝播し、暫定値より良い解の条件を目的の行として使う(`mip.propagation`) |
| `0024-ir-v3-cp-constraints.md` | IR スキーマ版 3:大域制約・論理制約・区間を種類ごとの表として足し、セクション 18・20・22 に入れる |
| `0025-cp-engine.md` | CP エンジン(`wingopt.cp`):取りうる値の集合の伝播と深さ優先の探索。dom/wdeg と Luby 列の再出発を選べる |
| `0026-ls-engine.md` | 局所探索エンジン(`wingopt.ls`):制約の違反量の重み付きの和を減らし、局所最小で重みを増やす |
| `0027-numerical-robustness-of-lp-relaxations.md` | LP 緩和の数値の失敗で止まらない:双対単体法の費用の摂動(`lp.simplex.dual_perturbation`)と、MIP の未解決のノード |
| `0028-ls-lookups-and-stopping.md` | 局所探索:表引きの決まる変数・違反量の差分の計算・局所最小で悪くなる手を打つ条件・目的の下界での終了 |
| `0029-mip-primal-heuristics.md` | MIP の暫定解を探すヒューリスティック:ロックの丸め・整数変数を固定して解き直す・1-opt |
| `0030-mip-reliability-branching.md` | MIP の分枝変数の選び方に擬似費用と信頼度分枝を足し、`auto` を `reliability` にする |
| `0031-cp-edge-finding.md` | CP の no_overlap に edge finding を足し(`cp.no_overlap`)、手間の大きい伝播子を後回しの待ち行列で呼ぶ |
| `0032-cp-precedence-branching.md` | CP で no_overlap の区間の組の順序の変数を足し、開始時刻より先に順序で分ける(`cp.precedence_branching`) |
| `0033-cp-all-different-and-value-selection.md` | CP の all_different の伝播を選べるようにし(`cp.all_different`、既定は決まった値の除去だけ)、値の選び方(`cp.value_selection`)を足す |
| `0034-feasibility-only-problems.md` | 実行可能解を探すだけの問題:費用 0 の LP は主単体法、目的が定数なら強い分枝をしない、飛び込み(`mip.diving`) |
| `0035-cp-cost-bound-with-cover-rows.md` | CP の目的と費用の上限の行の下限を被覆の行で強める(`cp.cost_bound`)。下限が選ぶ変数から試す値の選び方(`cp.value_selection = objective`)を既定にする |
| `0036-cp-cost-bound-shared-costs.md` | CP の費用の上限の下限で、変数の費用を被覆の行に分けて持たせ、変数を共有する行も使う(`cp.cost_bound = shared` を既定にする) |
| `0037-cp-shift-costs-on-exactly-one-rows.md` | CP の費用の上限の下限で、割当の等式ごとに費用を最小の費用だけずらす(`cp.shift_costs`) |
| `0038-cp-large-neighbourhood-search.md` | CP の再出発のたびに、暫定解の変数の大半を固定して残りを探す大近傍探索(`cp.lns`) |
| `0039-mip-rins.md` | MIP に RINS(暫定解と LP 緩和の解で値が同じ整数変数を固定した部分問題で、暫定解を良くする。`mip.rins`)を足す |
| `0040-cp-all-different-incremental.md` | CP の all_different の決まった値の除去を扱い直しにし、Hall 区間をまとめて外す。`auto` を説明どおり `forward_checking` にする |
| `0041-cp-geometric-restarts.md` | CP の再出発の間隔を、暫定解が見つかってからは 1.5 倍ずつ伸ばす等比の間隔に変える(`cp.restart_interval`) |
| `0042-mip-exactly-one-and-dive-backtracking.md` | MIP の伝播で「ちょうど 1 つが 1」の組を使い(`mip.exactly_one`)、飛び込みで前の歩へ戻る(`mip.dive_backtracking`)。双対単体法に Harris の規則を足す |
| `0043-mip-root-cut-loop.md` | MIP に根の切除平面の枠組みを足し、最初の種類として被覆の切除平面を選べるようにする(`mip.cover_cuts`、既定 off) |
| `0044-mip-clique-cuts.md` | MIP の根の切除平面にクリークの切除平面を足し(`mip.clique_cuts`、既定 off)、効いていない切除平面を捨てる |
| `0045-mip-mir-cuts-and-cover-lifting.md` | MIP の根の切除平面に混合整数丸め(`mip.mir_cuts`、既定 auto)と被覆の持ち上げ(`mip.cover_lifting`)を足し、整数になった LP の解を仕上げる |
| `0046-mip-stock-path-cuts.md` | MIP の根の切除平面に在庫の経路の (l, S) 不等式を足し(`mip.path_cuts`、既定 on)、`mip.mir_cuts` の auto を経路の無い問題に絞る |
| `0047-mip-assignment-symmetry.md` | MIP で割り当て型の対称性を見つけ、列の並べ方を固定して崩す(`mip.symmetry`、既定 on) |
| `0048-mip-fix-and-propagate.md` | MIP に、LP を解き直さない固定と伝播のヒューリスティックを足す(`mip.fix_propagate`、既定 on) |
| `0049-mip-work-budgets.md` | MIP の RINS・強い分枝の手間を反復回数の予算で抑え、混合整数丸めの auto を根の限界の上がり幅で決める(MIP-13) |
| `0050-mip-order-rows-and-infinite-bounds.md` | MIP の伝播で無限の上下限を詰め、割り当て型の対称性に列の並びの行を足す(`mip.symmetry_rows`、既定 on。MIP-3) |
| `0051-primal-devex-candidate-list.md` | 主単体法の Devex を軽くし(候補の一覧 `lp.simplex.candidate_list`・疎な枢軸行)、主単体法の既定を Devex にする(LP-14) |
| `0052-cp-restart-stall.md` | CP で、暫定解が続けて良くならなければ再出発をやめる(`cp.restart_stall`、既定 on。CP-4) |
| `0053-ipm-cache-friendly-cholesky.md` | 内点法の正規方程式の分解をキャッシュに沿わせる(隣のビットの集合・塊の更新の束・内積の部分和・列の CSC。パラメータは足さない。LP-7) |
| `0054-mip-restart-with-tightening.md` | MIP で、暫定解が十分良くなったら暫定値で上下限と大きな M を締め、根から解き直す(`mip.restart`、既定 on。MIP-10) |
| `0055-mip-reduced-cost-fixing.md` | MIP で、ノードの LP 緩和の被約費用と暫定値で整数変数の上下限を詰める(`mip.reduced_cost_fixing`、既定 on。LP の解に被約費用を足す。LP-15 の調査から) |
| `0056-time-indexed-cliques-and-probing.md` | 時刻添字型で、根の探りの衝突からクリークの切除平面を足す(`mip.clique_probing`、`mip.clique_cuts` の auto)。組の行に無い変数の伝播と、双対単体法の費用の補正も直す(LP-15) |
