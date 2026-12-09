---
layout: page
title: PocketBasic
---

**スマホ向けのゲーム・ツールを、BASIC 風の言語で手軽に作れる処理系 `pocbc`。**
大文字キーワードのプチコン風構文で書いて、ターミナルやブラウザで動かし、Android アプリ(APK)にして配れます。

<p>
<img src="{{ site.baseurl }}/assets/calculator.png" width="150"> <img src="{{ site.baseurl }}/assets/tetris.png" width="150"> <img src="{{ site.baseurl }}/assets/tapbubbles.png" width="150"> <img src="{{ site.baseurl }}/assets/uidemo.png" width="150">
</p>

## まず動かす

```
pocbc new hello
cd hello
pocbc run          # ターミナルで実行
pocbc run --web    # ブラウザで実行(http://127.0.0.1:8080/)
```

インストールは [Releases](https://github.com/rimsky-yamatov/pocbc/releases) からバイナリをダウンロードするだけです。

## ドキュメント

| ページ | 内容 |
|---|---|
| [言語ガイド](guide.md) | 例を動かしながら言語を一通り学ぶ |
| [言語仕様 v0.3](spec.md) | 規則を厳密に定めた仕様(型・式・関数と命令・イベント・エラー・文法) |
| [UI 部品](ui.md) | ボタン・入力ボックス・ダイアログと、ポーリング / コールバックの 2 つの使い方 |
| [組み込み命令リファレンス](reference.md) | すべての組み込み命令・関数・定数・予約語(自動生成) |
| [Android アプリにする](android.md) | `pocbc android`、アイコン、署名 |

ソースコード・サンプル・Issue は [GitHub](https://github.com/rimsky-yamatov/pocbc) にあります。サンプル(電卓・テトリスなど)は
[examples/](https://github.com/rimsky-yamatov/pocbc/tree/main/examples) を見てください。
