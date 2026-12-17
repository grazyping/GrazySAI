# GrazySAI — ロードマップ

[English](ROADMAP.en.md) | [Русский](../../ROADMAP.md) | [Українська](ROADMAP.uk.md) | [Deutsch](ROADMAP.de.md) | [Français](ROADMAP.fr.md) | [Español](ROADMAP.es.md) | [Português](ROADMAP.pt.md) | **日本語** | [中文](ROADMAP.zh.md) | [한국어](ROADMAP.ko.md)

全文 · [English](ROADMAP.en.md) · [Русский](../../ROADMAP.md)

## 実装済みの機能

- **1.0** — SAI 2 で日常的に使うツールと `.sai2` 形式への対応
- **1.1** — 2017 年以降の SAI 2 の新機能
- **1.2** — SAI 2 に準じた操作画面
- **1.3** — ブラシライブラリ、3D ポーズ、ペンタブレット対応
- **1.4** — オートアクション、レイヤースタイル、タイムライン、パペットアニメーション

- **1.5.0** — Android でペンとタッチに対応。選択、塗りつぶし、投げ縄、グラデーション、変形を高速化し、大きなブラシや水彩のストロークを分割処理します。スプライトシートの PNG と JSON への書き出し、AppImage の自動更新、10 言語のリリースノートに対応しました。
- **[1.5.1](https://github.com/grazyping/GrazySAI/releases/tag/v1.5.1)** — モバイル用のツールバー、コンパクトなメニュー、引き出し式パネル、パームリジェクション、SAF 経由のプラグイン読み込みを追加。複数レイヤーの一括操作、文字サイズのプリセット、文字体系別のフォント表示に対応しました。色のアイコン、ズームの基準点、線の終端、ファイル復元も改善しました。

## 今後の課題

- [#126](https://github.com/grazyping/GrazySAI/issues/126) — ペンからマウスに切り替えたときのカーソルの飛び、ズーム時の揺れ、描画の遅延を検証中です。
- [#117](https://github.com/grazyping/GrazySAI/issues/117) — 大きなキャンバスでの遅延とペン使用時にマウスポインターが表示される問題
- [#118](https://github.com/grazyping/GrazySAI/issues/118) — Windows 11（Vulkan / DirectX 12）でのペンの遅延と、確認画面付きのブラシセット削除機能
- レンズ効果、メディアンフィルター、回転の GPU 処理
- 画面をコンパクトにするための具体的な要望と、読み込みに失敗する `.sut` ブラシのサンプルを募集中です。
- 二値の線画には互換性のある保存形式が必要です。Wayland でのペン入力の直接対応はウィンドウライブラリに依存します。

## 関連ガイド

- [2017 年以降に SAI 2 に追加された機能：分析と計画](../i18n/41-sai2-after-2017.ja.md)
- [プラン 1.4.0 — Clip Studio Paint から](../i18n/44-plan-1.4.ja.md)
- [ユーザーマニュアル](../i18n/manual.ja.md)

[Milestones](https://github.com/grazyping/GrazySAI/milestones) · [Issues](https://github.com/grazyping/GrazySAI/issues)
