# drawnw-core

[drawnw](https://github.com/drawnw/spec) ファイルと、その見せ方のファイル (drawnw-layout ファイル、ビュー) を扱う処理 (読み込み・検査・編集) の実装。
drawnw を扱うツールや各言語の SDK は、ここの実装をバインディング経由で使い、仕様の解釈を 1 か所に揃える。

現在提供しているもの:

- **drawnw-check**: drawnw ファイルが仕様を満たしているかを、スキーマ (`drawnw/drawnw.schema.yaml`) による検証と、
  `docs/spec.md` の制約による整合性チェックで検査する。
  Windows / macOS / Linux のネイティブ CLI、WASI、ブラウザ / Node.js (wasm-bindgen) で動く
- **drawnw-edit**: drawnw ファイルの文字列を、JSON Pointer で指した値ごとに書き換える (`applyEdits`)。
  書き換えた値の文字だけを変え、それ以外のコメント・空行・並び順・書式は残す
- **drawnw-layout**: drawnw-layout ファイル (ビュー) のスキーマ・書き方・事実との照合。
  検査 (`check_layout`) はスキーマ (`layout/drawnw-layout.schema.yaml`) と、drawnw ファイルとの照合 (`LW-*`) を行う
- **drawnw-model**: 事実の読み方 (ID の索引、IP アドレスとネットワーク、IF のセグメントへの所属)。検査と図 (BUS図の接続線・色の領域) が同じ読み方をするよう、ここにまとめる

旧リポジトリ名は `drawnw-checker` (GitHub 上の旧 URL はこのリポジトリへリダイレクトされる)。

## 使い方 (CLI)

```console
$ cargo install --path crates/drawnw-cli
$ drawnw-check network.yaml
error[R-1]: "osaka" は areas[].id に存在しません
 --> network.yaml:7:11
  |
7 |     area: osaka
  |           ^^^^^
  = /devices/0/area

1 個のファイルを検査しました: 1 件のエラー
```

| オプション | 説明 |
|---|---|
| `<FILE>...` | 検査するファイル。`-` で標準入力。drawnw-layout ファイル (先頭に `drawnwLayout` があるもの) はビューとして検査する (下記) |
| `--format human\|json` | 出力形式 (既定: `human`) |
| `--lang auto\|ja\|en` | メッセージの言語 (既定: `LC_ALL` / `LC_MESSAGES` / `LANG` / OS の設定から判定) |
| `--color auto\|always\|never` | 色付け (`NO_COLOR` にも従う) |
| `--print-schema` | 埋め込みのスキーマを JSON で出力 |
| `--print-layout-schema` | 埋め込みの drawnw-layout のスキーマを JSON で出力 |

終了コード: `0` エラーなし (警告のみの場合も含む) / `1` 違反あり / `2` 読み込み・使い方のエラー

## 検査の流れ

1. **YAML** — 位置情報付きで読む。YAML 1.2 core schema で解釈する (`yes` は文字列、`0.1` は数値)。
   重複キー・複数文書・未対応のタグ・アンカー (`&`) とエイリアス (`*`) はエラー (ルール ID `YAML`)。
   アンカーとエイリアスは drawnw では使わない (spec ADR-0006)。スクリプトで YAML を書き出す道具の中には、
   同じオブジェクトを 2 回書くときに自動でアンカーとエイリアスを付けるものがある
   (Python の PyYAML など。PyYAML では `Dumper.ignore_aliases` が常に真を返すようにすると付かない)
2. **スキーマ** — JSON Schema 2020-12 で検証する (ルール ID `SCHEMA`)。違反があればここで終了する
3. **整合性チェック** — スキーマでは表せない、要素どうしの矛盾 (ID の重複、存在しない ID の参照、組み合わせてはいけない項目など) を検査する。
   spec.md の U-1〜A-1 (spec.md では「意味的制約」と呼ぶ。ルール ID は spec.md のもの)
4. **警告** — チェッカー独自の注意通知 (ルール ID `W-*`)。エラーではなく、終了コードにも影響しない

整合性チェックの解釈:

- `null` は省略と同じ扱い。`carrier` で `circuit: null` は F-1 違反、`cable` で `circuit: null` は違反ではない
- `{ unknown: true }` / `{ none: true }` に関する違反はすべて L-5 として報告する
  (両端とも不明・なしの cable は L-1 ではなく L-5。wireless に書いた場合も L-3 ではなく L-5)
- L-4 は両端ともクラウドの場合に報告する (unknown / none を含む場合は L-5 のみ)
- F-3 は `cable` の link のみ対象 (他の type の `speed` は F-2 で報告済み)
- 参照が壊れている場合 (R-1 / R-3 など)、それに依存する P-1 などは報告しない
- drawnw 0.4.0 で、IF の `segments` の参照とエリアの条件の規則 (0.3.x の R-3・R-7) がなくなり、残る参照の規則の番号が詰まった
  (0.3.x の R-4 → R-3、R-5 → R-4、R-6 → R-5、R-8 → R-6)。IF のセグメントへの所属は、アドレスから計算する (spec.md §7)
- A-1 は循環 1 つにつき 1 件、循環に含まれる area のうち最初に書かれたものの `parent` に報告する。循環に入り込むだけの area は報告しない
- P-1 は同じ link 内の重複を数えない (L-1 で報告済み)。IF の id は完全一致で比較する
- P-2 / R-5 は `carrier` の link のみ対象 (他の type の `circuit` は F-1 で報告済み)

警告 (spec.md にはない、チェッカー独自のもの):

| ID | 内容 |
|---|---|
| W-1 | `interfaces` を宣言している機器で、link 端点の `interface` が `interfaces[].id` の宣言にない (表記の揺れ・書き間違いの可能性)。仕様では宣言は不要なので、`interfaces` を書いていない機器は対象外 |
| W-2 | IF / セグメントの `ipv4` / `ipv6` が CIDR 形式 (`アドレス/プレフィックス長`) として正しくない。欄と異なる種類のアドレスも含む。IF ではプレフィックス長を省略してアドレスだけを書いてもよい (セグメントは省略不可) |
| W-3 | IF の `ipv6` に IPv6 リンクローカルアドレス (fe80::/10) が書かれている (reference.md: 書かない)。ゾーン ID 付き (`fe80::1%eth0/64`、`fe80::1%eth0`) も W-2 ではなくこちらで報告する |
| W-4 | セグメントの `ipv4` / `ipv6` にホスト部がある (`10.0.10.1/24` など。ネットワークアドレスを書く欄) |
| W-5 | IF のアドレスが複数のセグメントの範囲内にあるため、どのセグメントにも属さない (spec.md §7 の M-3。同じネットワークのセグメントが複数ある、範囲が重なる、`ipv4` と `ipv6` が別のセグメントの範囲内にある)。報告は IF に付ける。**0.3.x までの W-5 (IF の `segments` の範囲外) とは別の意味** |
| W-6 | link が解約済み (`status: decommissioned`) の回線を参照している |
| W-7 | cable が同じ機器の異なる IF 同士を結んでいる (同じ IF 同士は L-1) |
| W-8 | IF のアドレスが、どのセグメントの範囲にも入らない (その IF はどのセグメントにも属さない)。読めないアドレス (W-2) とリンクローカルアドレス (W-3) には出さない |

## ビュー (drawnw-layout ファイル) の検査

ファイル名ではなく中身 (先頭の `drawnwLayout`) でビューと見分ける (spec の layout/spec.md)。

1. **YAML** — drawnw ファイルと同じ (ルール ID `YAML`)
2. **スキーマ** — `layout/drawnw-layout.schema.yaml` で検証する (ルール ID `SCHEMA`)
3. **事実との照合** — `source` の drawnw ファイルが読めるときだけ (CLI はビューのファイルの場所から `source` をたどる。
   `checkLayout` は drawnw ファイルの文字列を受け取る)。drawnw ファイルはスキーマ違反を含む下書きでもよい。
   spec ではどれも誤りではない (無視される) ので、警告にする

| ID | 内容 |
|---|---|
| LW-1 | 同じ要素を指す 2 つ目以降の cell (spec の P-1: 先に書いた cell を使い、残りは無視する) |
| LW-2 | drawnw ファイルにない要素を指す cell (spec の P-2: 無視する)。drawnw ファイルで ID を変えた、要素を消した、などの取り残し。`unknown` / `none` の cell は、その端点を持つ link がないとき |

- `LW` は drawnw-layout の L と warning の W。drawnw ファイルの L-* (link の端点) とは別のもの
- `show` に書いた ID が drawnw ファイルになくても警告しない (spec の S-6 が許している)
- drawnw-layout の spec に誤りの規則を足すときは、spec で `LE-*` と番号を付け、そのまま ID に使う (drawnw の spec の番号とぶつけない)

## ブラウザ / Node.js から使う (npm: `@drawnw/core`)

```console
$ npm install @drawnw/core
```

```js
// ブラウザ / バンドラ (Vite など): 最初に init() で .wasm を読み込む
import init, { applyEdits, check, checkText, parse, schema } from "@drawnw/core";
await init();

const result = check(yamlText, navigator.language); // { ok, errorCount, warningCount, diagnostics: [...] }
for (const d of result.diagnostics) {
  console.log(d.rule, d.span?.start.line, d.message);
}
console.log(checkText(yamlText, "network.yaml", "ja")); // CLI と同じ表示

// エディタなどに読み込むとき (スキーマは検証しない)
const parsed = parse(yamlText, "ja"); // { ok, value, hasComments, diagnostics: [...] }

// コメントを残して書き換える
const edited = applyEdits(yamlText, [
  { op: "set", pointer: "/devices/0/area", value: "hq" },
  { op: "insert", pointer: "/devices/-", value: { id: "r1", role: "router" } },
  { op: "remove", pointer: "/links/3" },
], "ja"); // { ok, src, value, diagnostics: [...] }
```

```js
// Node.js: init() は不要 (import でも require でもよい)
import { check } from "@drawnw/core";
```

| 関数 | 内容 |
|---|---|
| `check(src, lang?)` | 検査する。`{ ok, errorCount, warningCount, diagnostics }` |
| `checkText(src, fileName?, lang?)` | 検査して、CLI と同じ表示の文字列を返す (色なし) |
| `parse(src, lang?)` | YAML として読み、JSON 値を返す。スキーマは検証しないので、違反を含む内容もそのまま返る。`{ ok, value, hasComments, diagnostics }` (YAML として読めなければ `ok: false`、`value: null`) |
| `applyEdits(src, edits, lang?)` | `edits` を順に適用した文字列と値を返す。`{ ok, src, value, diagnostics }`。drawnw ファイルにも drawnw-layout ファイルにも使える (中身で見分ける)。下記 |
| `checkLayout(src, facts?, lang?)` | drawnw-layout ファイルを検査する。`facts` (drawnw ファイルの文字列) を渡すと事実と照合する (`LW-*`)。戻り値は `check` と同じ |
| `memberships(facts)` | アドレスを書いた IF ごとに、属するセグメントを返す (spec.md §7)。`[{ interface, segment?, candidates }]` (`segment` は候補がちょうど 1 つのときだけ、`candidates` は範囲内のセグメント)。`facts` は `parse` の値。スキーマ違反を含む下書きでも、読めるところだけで判定する |
| `taps(facts)` | BUS図の接続線 (layout の spec §4 bus の B-4) を返す: セグメントに属する IF (`memberships` で決まったもの) と、そのセグメント。`[{ interface, segment, addresses }]` (`interface` は IF の JSON Pointer、`addresses` は範囲内のアドレスのホスト部 (H-1〜H-3) を `ipv4`・`ipv6` の順に)。`facts` は `parse` の値。スキーマ違反を含む下書きでも、読めるところだけで判定する |
| `hostPart(address, network, family)` | IF のアドレス `address` の、ネットワーク `network` の中でのホスト部 (`.1`、`::1`)。範囲内になければ (どちらかが読めなければ) `undefined`。`family` は `"ipv4"` か `"ipv6"` |
| `schema()` | 埋め込みのスキーマ (JSON) |
| `layoutSchema()` | 埋め込みの drawnw-layout のスキーマ (JSON) |
| `version()` | このパッケージのバージョン |

`parse` の値は `check` と同じ規則 (YAML 1.2 core schema) で読む。`hasComments` は YAML にコメントが 1 つでもあれば `true`。

`applyEdits` の `edits` は、JSON Pointer (RFC 6901) で場所を指す変更の並び:

| op | 内容 |
|---|---|
| `{ op: "set", pointer, value }` | 配列の既存の要素を置き換える。オブジェクトの項目を足す・置き換える |
| `{ op: "insert", pointer, value }` | 配列の指定の位置に差し込む。`-` (`/devices/-`) なら末尾に足す |
| `{ op: "remove", pointer }` | 配列の要素・オブジェクトの項目を消す |

- 書き換えた値の文字だけを変える。それ以外のコメント・空行・並び順・書式は残る (消した値・置き換えた値の中のコメントは消える)
- 新しく書く値は、drawnw のリファレンスの書き方にする (キーの順番、`segments` / `areas` と端点は 1 行、版はクォート)。
  drawnw-layout ファイルは layout のリファレンスの書き方 (キーの順番、`show` の中と cell は 1 行、版はクォート)。
  新しい項目は、その順番の位置に入れる。足した要素・消した要素の前後は、隣の要素の書き方 (インデント、ブロックか 1 行か) に合わせる
- 前から順に適用し、後ろの edit の pointer は前の edit を適用した後の内容を指す (配列の要素を消すときは、番号の大きい方から)
- 全部か何もしないか: 存在しない場所を指す edit があれば、何も変えずに `ok: false` (`src` は渡した文字列のまま、`value` は `null`、
  `diagnostics` にルール ID `EDIT` で何番目の edit か)。YAML として読めない文字列も同じく `ok: false` (ルール ID `YAML`)
- 正しいかどうかは判定しない。スキーマ違反を含む文書も書き換えられる。判定は `check` で行う

`memberships`・`taps`・`hostPart` は、アドレスを `check` と同じに読む (W-2 で正しくないとする値は読めない、W-5・W-8 と同じ範囲の判定)。
そのため、`check` が W-5 (決まらない) や W-8 (範囲に入らない) を出す IF からは線が出ず、どのセグメントにも属さない。

TypeScript の型:

- 関数の引数・戻り値 (`CheckResult` / `ParseResult` / `ApplyEditsResult` / `Edit` / `Diagnostic`) は `@drawnw/core` から
- drawnw の内容 (`DrawnwDocument` / `Device` / `Link` / `Endpoint` など) は `@drawnw/core/types` から。スキーマから生成している
- drawnw-layout ファイルの内容 (`DrawnwLayoutDocument` / `Cell` / `Show` など) は `@drawnw/core/layout/types` から。同じくスキーマから生成している

```ts
import type { DrawnwDocument } from "@drawnw/core/types";
const doc = parse(yamlText).value as DrawnwDocument; // スキーマ違反があっても値は返るので、型は目安
```

パッケージの中身は `bindings/ts/` にある (wasm-bindgen の `nodejs` 版と `web` 版を、`exports` の `node` 条件で振り分ける)。

```console
$ cd bindings/ts
$ npm ci
$ npm run build   # cargo build (wasm32) → wasm-bindgen → dist/。wasm-bindgen-cli は Cargo.lock と同じバージョンが必要
$ npm test        # Node.js 版・web 版のテストと、型の解決 (nodenext / bundler) の確認
```

`.wasm` のサイズ (0.3.2 時点。`npm run build` の最後に表示される):

| | サイズ |
|---|---|
| そのまま | 3,753 KiB |
| gzip (レベル 9) | 1,118 KiB |
| brotli (品質 11) | 802 KiB |
| 参考: `wasm-opt -Oz` 後 | 2,423 KiB (gzip 881 KiB / brotli 620 KiB) |

`wasm-opt` はまだビルドに入れていない (binaryen が必要になるため)。

### 公開

`v0.1.0` のようなタグを push すると、`.github/workflows/release.yml` がビルド・テストして npm に公開し、
同じ tarball を GitHub Release に添付する。npm の Trusted Publishing を使うので、npm のトークンは GitHub に置かない。
タグは GitHub の画面 (Release の作成) からでも、`git push` からでも作れる。

- 公開前に、`bindings/ts/package.json` と Cargo ワークスペース (`Cargo.toml`) のバージョンを揃えて上げる
  (`npm run check:version` が確かめる。タグとも一致しないと公開しない)

手順 (例: 0.2.2 を公開する):

1. 変更の PR をマージする。spec を変える場合は、先に drawnw/spec の PR をマージし、`spec` サブモジュールの参照を進める
2. バージョンを上げる PR をマージする (1 の PR に含めてもよい)
   ```console
   $ sed -i '' 's/^version = "0.2.1"/version = "0.2.2"/' Cargo.toml   # [workspace.package]
   $ # crates/*/Cargo.toml の crate 間の依存 (version = "0.2.1", path = ...) も 0.2.2 にする
   $ cargo build                                                    # Cargo.lock を更新
   $ cd bindings/ts && npm version 0.2.2 --no-git-tag-version       # package.json / package-lock.json
   $ npm run check:version
   ```
3. マージ後の main にタグを付ける。バージョンを上げる前のコミットに付けると、タグとバージョンが一致せず公開されない。
   次のどちらかで行う
   - GitHub の画面: Releases → 「Draft a new release」で、タグに `v0.2.2` (新規作成)、Target に `main` を選び、
     「Generate release notes」でリリースノートを作って Publish する
   - コマンド:
     ```console
     $ git checkout main && git pull
     $ git tag v0.2.2
     $ git push origin v0.2.2
     ```
4. あとは `release.yml` が、ビルド・テスト → `npm publish` → tarball の GitHub Release への添付まで行う。
   Release がまだなければ (コマンドでタグを push した場合)、リリースノートを自動生成して Release も作る

画面から作る場合、Release はワークフローより先に公開される。ワークフローが途中 (バージョンの確認・ビルド・テスト) で
失敗すると、npm に公開されていない Release とタグが残るので、Release とタグを削除して直してから作り直す。

## WASI

```console
$ cargo build -p drawnw-cli --target wasm32-wasip1 --profile wasm-release
$ wasmtime run --dir . target/wasm32-wasip1/wasm-release/drawnw-check.wasm network.yaml
```

## 構成

| クレート | 内容 |
|---|---|
| `crates/drawnw-syntax` | YAML の読み込み。YAML 1.2 core schema で値を作り、JSON Pointer → 位置の対応表を持つ。I/O を持たない |
| `crates/drawnw-model` | 事実の読み方 (ID の索引、IP アドレスとネットワーク、IF のセグメントへの所属、BUS図の接続線)。スキーマ違反を含む下書きからでも読める。I/O を持たない |
| `crates/drawnw-check` | 検査本体 (スキーマ・整合性チェック・警告・メッセージ)。I/O を持たない (`check(&str) -> Report`) |
| `crates/drawnw-edit` | 文字列の書き換え (`applyEdits`)。コメントと書式を残す。形式を知らず、書き方 (`Shape`) は呼ぶ側が渡す (drawnw ファイルの書き方だけはここにある)。I/O を持たない |
| `crates/drawnw-layout` | drawnw-layout ファイルのスキーマ (埋め込み)・書き方・事実との照合。syntax・model・edit だけに依存し、検査本体には依存しない (後でリポジトリを分けられるように)。文言は `drawnw-check` にある |
| `crates/drawnw` | 窓口。`drawnw::syntax`・`drawnw::model`・`drawnw::check`・`drawnw::edit`・`drawnw::layout` として上のクレートを再公開し、形式を見分けて書き換える (`drawnw::apply_edits`)。バインディングはここに依存する |
| `crates/drawnw-cli` | CLI (コマンド名 `drawnw-check`) |
| `crates/drawnw-wasm` | wasm-bindgen のバインディング |

スキーマは [drawnw/spec](https://github.com/drawnw/spec) を git submodule としてリポジトリ直下の `spec/` に置き、
`spec/drawnw/drawnw.schema.yaml` を `drawnw-check` の、`spec/layout/drawnw-layout.schema.yaml` を `drawnw-layout` のビルド時に埋め込んでいる。使うコミットは submodule の参照で固定する。

## 開発

```console
$ git clone --recurse-submodules <このリポジトリ>
$ cargo test --workspace
```

既に clone 済みなら `git submodule update --init` で取得する。
スキーマを更新するときは submodule を進めてコミットする。

```console
$ git -C spec fetch
$ git -C spec checkout <コミット>
$ git add spec
```

スキーマを更新したら、TypeScript の型 (`bindings/ts/types/drawnw.d.ts`) も生成し直してコミットする
(CI は型が最新でないと失敗する)。

```console
$ cd bindings/ts && npm ci && npm run gen:types
```

テスト用のファイルは `crates/drawnw-check/tests/fixtures/` にある。

- `valid/`: エラーがないこと (警告は出てもよい)
- `invalid/`: 1 行目の `# expect: R-1, ...` と、報告されたルール ID の一覧が一致すること
- `warning/`: `invalid/` と同じ形式で、報告されるのが警告だけであること
