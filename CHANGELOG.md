# Changelog

## [0.2.0]

PocketBasic 言語仕様書 v0.2 の最初の実装。

### 追加
- 字句・構文解析、型サフィックス、配列、STRUCT(値型)、辞書(挿入順)、制御構文、関数(OUT / REF / 既定値 / 再帰)、TRY/CATCH/THROW、USE と名前空間、ユーザー定数、OPTION STRICT(ビルド時チェック)
- 標準ライブラリ(文字列・数学・時間・配列・辞書・PREF・ファイル)
- 実行時制限値: 呼び出し深さ 2000、配列 / 辞書 / 文字列の上限、メモリ 128MB(`#E_MEMORY`)、5 秒の強制停止と 100ms 警告
- ソフトウェアフレームバッファによる描画(点・線・矩形・円・文字)と `--screenshot`(PNG / PPM)
- 入力スクリプト `--script`(タッチ・ON PAUSE / RESUME / BACK・キー・加速度)
- `.pbc` バイナリ形式(定数プール・関数テーブル・コード・行番号デバッグ情報)と `pocbc dump`
- `--warn-cycles`(配列・辞書の循環参照の警告)
- CLI: `pocbc new / run / build / pack / dump`
- CI(Linux / macOS / Windows、MSRV 1.75)とタグ push による自動リリース

### 既知の制限
- 実行は構文木の評価で、スタックマシン VM ではありません(`.pbc` は構文木のバイナリ表現)
- スプライト・サウンド・UI 部品は CLI ホストでは何もしません。wgpu / Android / iOS ホストと専用エディタは含みません
