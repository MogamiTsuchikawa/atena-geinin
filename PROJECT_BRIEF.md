# atena-geinin（宛名芸人）

宛名職人の代替になる、Tauriベースのデスクトップアプリを作る。

## 目的
- 住所録の閲覧・追加・編集・削除・検索
- CSVインポート／エクスポート（UTF-8 BOM付きCSVも読めること）
- 宛名職人の住所録ファイル（.ata / バックアップ .a@@）のインポート
  - 中身はJet（Access）DB。ページはRC4エンコードされている（ヘッダ0x18の128バイトを固定キー C7 DA 39 6B で復号し、0x3EのDBキー XOR ページ番号をキーに各ページをRC4復号すると通常のJet DBになる）
  - 住所録テーブルは AdrsItem（ID, Furigana, Name, Title, JointName, HomeZIP, HomeAddress1-3, HomeTEL, HomeEMail, OfficeName, OfficeZIP, OfficeAddress1-3, Memo1-5, GroupName, 年賀状送受履歴 T1..T6/R1..R6 など全135項目）
  - AdrsVer.AppName に「宛名職人2019」等が入る
- はがき（年賀状）宛名面のプレビューと印刷
  - 郵便番号枠への数字配置、住所・氏名の縦書き、差出人表示
  - 印刷対象の選択（チェックボックス）、印刷済みマーク
- データはローカル保存（SQLite等）。個人情報を外部送信しない

## 技術
- Tauri（Rust + フロントエンドは任意。React/TypeScript推奨）
- まず動くMVPを完成させ、ビルド／起動確認まで行う
- READMEに起動方法・機能・未実装事項を書く

## 注意
- 実在の住所録データはリポジトリに含めない。動作確認はダミーデータで行う
- 既存ファイルは上書きしない
