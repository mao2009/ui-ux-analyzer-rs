# ui-ux-analyzer-rs (日本語)

Ownerが明文化したUI/UX規約を、決定論的かつ再現可能な方法で検証するRust製CLI静的解析ツールです。
UIの美しさや使いやすさを主観的に評価するツールではありません。

Rust First / Linux First。共通規約検査エンジンはGUIフレームワーク非依存で、フレームワーク固有の解析は
独立adapter crateに分離します。標準adapterは宣言的UIモデルJSONのみです。

## 対象

- 用語・操作文言の統一
- デザイントークン、配色、余白、フォント
- アクセシブル名称、コントラスト比
- コンポーネント規約、画面種別ごとの操作規約
- 破壊的操作の確認、キーボード操作
- 同種画面間の一貫性
- 解析不能（未解決）の明示
- 契約弱体化（信頼済み契約との差分）

Rust First / Linux First。共通規約検査エンジンはGUIフレームワーク非依存で、フレームワーク固有の解析は
独立adapter crateに分離します。標準adapterは宣言的UIモデルJSONのみです。

## 対象外

主観的評価、画像認識・OCR、GUI自動操作、UI自動修正、動的UIの完全解析、
実行時アクセシビリティの完全保証、他Analyzerとの必須依存、MCPサーバー。
R1.1ではWinForms adapterを標準構成から除外しました（実装はGit履歴に保全）。
Rust GUI adapterは需要と公式構文の確認後に追加します。

## ビルド

Rust 1.89以上（MSRV）。

```sh
cargo build --workspace
cargo test --workspace
```

## 使い方

```sh
cargo run -p ui-ux-analyzer-cli -- init
cargo run -p ui-ux-analyzer-cli -- validate-contract
cargo run -p ui-ux-analyzer-cli -- check
cargo run -p ui-ux-analyzer-cli -- check --strict
cargo run -p ui-ux-analyzer-cli -- check --format json
cargo run -p ui-ux-analyzer-cli -- check --format sarif
```

## 終了コード

| コード | 意味 |
| --- | --- |
| 0 | 成功（診断なし） |
| 1 | 規約違反あり（strict以外では未解決診断も含む） |
| 2 | 設定エラー、入力不正、strict時の未解決 |

JSON/SARIFはstdoutのみ、ログと集計はstderrに出力します。

## 契約

`ui-ux.contract.json` が規約の正本です。不明フィールド、未対応schema_version、
不正glob、重複ID、存在しない参照は拒否されます。契約に書けるが検査できない項目を
「検査済み」として扱うことはありません。

詳細は `README.md`、`docs/` を参照してください。ライセンスはMITです。
