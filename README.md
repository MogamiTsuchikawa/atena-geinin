# 宛名芸人（atena-geinin）

![宛名芸人のアイコンと、サンプルの住所録・はがき宛名プレビュー](docs/images/atena-geinin.png)

はがき・年賀状の宛名印刷のための住所録アプリです。Tauri 2（Rust）+ React / TypeScript製で、データはこのコンピューターの中だけに保存します。

## 起動方法

ツールチェーン（Rust・Node.js）は [mise](https://mise.jdx.dev/) で管理しています。macOSではXcode（またはCommand Line Tools）も必要です。

```sh
mise trust && mise install   # 初回のみ
mise exec -- npm install     # 初回のみ
mise exec -- npm run tauri dev     # 開発起動
mise exec -- npm run tauri build   # アプリを作成
```

ビルドしたアプリは `src-tauri/target/release/bundle/macos/atena-geinin.app` にできます。

テスト:

```sh
mise exec -- npm test
cd src-tauri && mise exec -- cargo test
```

### Windows（PowerShell）

[TauriのWindows向け要件](https://v2.tauri.app/start/prerequisites/#windows)に沿って、Visual Studio Build Toolsの「C++によるデスクトップ開発」（MSVC、Windows SDK）とMicrosoft Edge WebView2 Runtimeを用意してください。Node.jsとRustは `mise.toml` の指定に従います。

リポジトリのルートで実行します。

```powershell
mise trust
mise install
mise exec -- npm.cmd ci
mise exec -- npm.cmd test
mise exec -- npm.cmd run build
mise exec -- cargo test --locked --manifest-path src-tauri/Cargo.toml
mise exec -- npm.cmd run tauri -- build --debug --no-bundle
```

本番の住所録を使わずに起動するには、検証用のPowerShellで `ATENA_DB` を指定します。

```powershell
$env:ATENA_DB = Join-Path $env:TEMP "atena-geinin-$([guid]::NewGuid()).sqlite3"
& .\src-tauri\target\debug\atena-geinin.exe
```

開発起動は `mise exec -- npm.cmd run tauri -- dev` です。上のデバッグビルドからNSISインストーラーを生成するには `mise exec -- npm.cmd run tauri -- bundle --debug --bundles nsis --no-sign --no-binary-patching` を実行します。出力先は `src-tauri/target/debug/bundle/nsis/` です。

Windows 11 x64で、架空データによる住所録の追加・編集・削除・検索と再起動後のデータ保持、CSV入出力、縦書きのプレビュー、印刷ダイアログの表示を確認しました。インストーラーは生成のみで、インストールと実際のはがきへの印刷は未確認です。

#### インストーラーなしの単体EXE

上記の初回セットアップ（`mise install` と `mise exec -- npm.cmd ci`）を済ませてから、Windowsで実行します。

```powershell
mise run build-win-exe
```

出力は `src-tauri/target/release/atena-geinin.exe` です。実行ファイルだけを別のフォルダーにコピーして起動できます。起動先にはMicrosoft Edge WebView2 Runtimeが必要です。

## 機能

- **住所録**: 閲覧・追加・編集・削除。検索は氏名・住所・電話・メモなどが対象で、ひらがな/カタカナ・全角/半角・ハイフンの違いを無視します（空白区切りでAND検索）。グループと未印刷での絞り込みもできます
  - 「＋ 連名を追加」で一人ずつ名前と敬称を入力できます。初期値は「様」で、「見本 太郎 先生」「花子 様」のように使い分けられます。以前の住所録では元の敬称を各人に引き継ぎます。
  - 自宅・会社・差出人の住所欄がすべて空欄なら、7桁の郵便番号を入力すると住所1を町域まで補完します。番地・建物名や、町域を特定できない番号の住所は手入力してください。
  - 日本郵便の町域データを開発・ビルド時に取得して同梱します。アプリで入力した郵便番号は外部へ送信しません。開発環境でデータを更新するには `npm run postal-data -- --refresh` を実行します。[日本郵便の郵便番号データ](https://www.post.japanpost.jp/service/search/zipcode/download/utf-zip.html)
  - 一覧の行を右クリック（または行にフォーカスして `Shift+F10`）すると、その宛先の編集・印刷対象の切り替え・削除ができます
- **取り込み**: 「取り込み」からCSV、または宛名職人の `.ata` / `.a@@` を選びます
  - CSVはUTF-8（BOM有無とも）・UTF-16（BOM付き）・Shift_JISに対応。1行目に「氏名」「郵便番号」「住所1」などの見出しが必要です
  - 「連名」と「連名敬称」は同じ順に「、」で区切ります。例えば「花子、次郎」に「先生、様」を指定すると、花子先生と次郎様になります。「連名敬称」がない場合は「敬称」を全員に使います。
  - 対応する欄のない列（年賀状送受履歴 T1〜T6 / R1〜R6 など）も捨てず、「取り込み元のその他の項目」に元の列名のまま残します
  - 既にある人と全項目が同じ行は取り込みません
- **CSV書き出し**: 全件をBOM付きUTF-8で書き出します。そのまま取り込み直せます
- **はがき宛名面**: 郵便番号、縦書きの住所・氏名・連名・会社名、差出人のプレビュー。「差出人を空欄にする」で、入力内容を残したまま差出人だけを印刷しないこともできます
- **設定**: 差出人、差出人を空欄にするか、フォント・太字・文字の大きさ、漢数字、印刷位置。フォントはこのMacに入っている日本語フォントから選べます
- **印刷 / PDF保存**: チェックした人だけを、はがきサイズ（100×148mm）で出力します。印刷後に印刷済みの印を付けられます

### 実際のはがきに印刷する前に

普通紙に試し刷りし、はがきに重ねて位置を確認してください。ずれは「設定」でmm単位で直せます。

Windowsでは、用紙「はがき」を選んだ状態で印刷ダイアログが開き、縮小せず実寸で印刷します。給紙トレイや用紙の種類（インクジェット紙など）は、プリンターのプロパティで選んでください。

郵便番号の間隔が枠より詰まり、全体が内側に寄るときは、プリンターが余白に収めるために縮小しています。印刷ダイアログやプリンターの設定で等倍を選ぶか、選べない場合は「設定」の「縮んで印刷されるのを補正する」をオンにしてください（両方行うと大きくなりすぎます）。

差出人の郵便番号枠は、はがきの種類によって位置が違うため、初期値は目安です。

## データの保存場所

macOS: `~/Library/Application Support/jp.atena-geinin.desktop/atena.sqlite3`

Windows: `%APPDATA%\jp.atena-geinin.desktop\atena.sqlite3`

暗号化はしていません。外部への通信機能はなく、画面側もCSPで外部接続を禁止しています。環境変数 `ATENA_DB` に別のパスを指定すると、本番の住所録に触れずに動作確認できます。

## 未実装・制限

- 実際の宛名職人が作ったファイルでの確認はしていません。検証に使ったのは、仕様に合わせて別の実装（Jackcess）で生成したダミーです
- 対応するJetはバージョン4形式のみ。それ以外はエラーを表示します
- 宛名職人の外字、画像、レイアウト、差出人情報は取り込みません
- 印刷済みの印は手動で付けます。macOSでは、印刷をキャンセルしたかどうかを自動判定しません
- アプリ内の「PDF保存」と日本語フォントの一覧取得はmacOSのみ。Windowsでは、PDFに出力する場合は「印刷」からPDF対応の出力先を選びます
- LinuxはCI（GitHub Actions）でテストとビルドだけを確認しており、画面や印刷の動作は未確認です
- 裏面（文面）のデザイン、レイアウトの自由な変更、横書き、郵便番号からの住所検索、送受履歴の編集はありません
- 配布用の署名・公証はしていません

## 構成

| 場所 | 内容 |
| --- | --- |
| `src/layout.ts`, `src/Postcard.tsx` | 宛名面の組版 |
| `src/App.tsx`, `src/SettingsScreen.tsx` | 住所録画面と設定画面 |
| `src-tauri/app-icon.png`, `src-tauri/icons/` | アプリアイコンの原本とTauri用の各形式 |
| `src-tauri/src/jet.rs` | Jet DBの復号と読み取り |
| `src-tauri/src/model.rs` | 住所録の項目と、宛名職人・CSVの列の対応 |
| `src-tauri/src/fonts.rs` | 日本語フォントの一覧 |
| `src-tauri/src/print.rs`, `print_windows.rs` | はがきサイズの印刷 |
| `src-tauri/tests/fixtures/dummy.ata` | 架空データだけのダミー（`tools/MakeDummyAta.java` で生成） |

実在の住所録はリポジトリに入れないでください。`.gitignore` で `.ata` / `.a@@` / `.csv` / `.sqlite3` を除外しています（ダミーを除く）。
