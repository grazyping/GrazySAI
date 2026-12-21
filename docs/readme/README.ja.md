# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [Português](README.pt.md) | **日本語** | [中文](README.zh.md) | [한국어](README.ko.md)

**PaintTool SAI 2 をモデルにした感覚とブラシエンジンを備えた、無料の描画・アニメーションプログラム。** Windows、Linux、FreeBSD、Androidで動作し、グラフィックタブレットに対応します。`.sai2` ファイルを開き、PaintTool SAI 1 の `.sai` ファイルも読み込めます。バージョン 1.5.2。

![GrazySAI：ナビゲーター、カラーホイール、レイヤー、ツールを備えた描画ウィンドウ](../screenshot.png)

## 1 分で試す

1. [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest) を開き、お使いの環境に合ったファイルを選びます。
2. パソコンではアーカイブを展開してプログラムを起動します。Android では署名済みの APK をインストールします。
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.2-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.2/GrazySAI-1.5.2-android-arm64-signed.apk)
   - **Windows**：`GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe`（Windows 7 と 8 には専用のファイルがあります）。
   - **Linux**：`GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.2/GrazySAI-1.5.2-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.2/GrazySAI-1.5.2-x86_64.flatpak)。
   - **FreeBSD**：`.pkg` パッケージまたはファイル。
3. **パソコン** — 描きます。描画ファイルを開くには、ファイルをウィンドウにドラッグします。

プログラムは GitHub から自動で更新されます：新しいバージョンが出ると、メニューバーに静かな通知が表示されます。インターフェースは 10 言語に対応し、自動的にあなたの言語を選びます。

## できること

**お絵かき**
- SAI と同じように挙動するブラシ：鉛筆、エアーブラシ、ブラシ、水彩、マーカー、消しゴム。キャンバスと絵の具を混ぜます：まぜる、薄める、持続。滑らかな線のための手震い補正。
- フォルダ、切り抜き、マスク、28 種類の色混合モード、用紙の質感、レイヤー効果（Fringe、Binary Color）、レイヤースタイル（線、影、光）を備えたレイヤー。
- 選択（長方形、なわ、マジックワード）、変形、paint バケツ、フィルター、定規（線、楕円）、曲線と図形を線レイヤーに、テキストレイヤー。
- その独自の形と質感を持つブラシライブラリ。SAI 2、Photoshop、Krita、Clip Studio のブラシをインポートできます。**ブラシ工房**（`GrazySAI-Studio`）という別プログラムが、ブラシとプラグインの設計を助けます。

**アニメーション**
- アニメーションフォルダとセル、オニオンスキン、再生、GIF・APNG・PNG フレーム・MP4 への書き出しを備えたタイムライン。
- After Effects のような**パペット**アニメーション：画像をピンで留めてドラッグすると、メッシュ全体がついてきます。ピンはタイムラインにキーを受けます。

**3D で作業**
- glTF、VRM、OBJ、FBX、PMX、COLLADA モデルからの 3D レイヤー。ポーズ、カメラ、トレース用の線変換を備えます。

**ウィンドウを自分好みに**
- Clip Studio のようにドッキングするパネル（«ウィンドウ → ドッキングパネル»）、ワークスペース、コマンド検索（Ctrl+Shift+P）、クイックアクセスバー、独自のショートカットとペンボタン、自動アクション（コマンドシーケンスを記録してボタンで再生）。

**ファイルのやり取り**
- PaintTool SAI 1 の `.sai` ファイルを読み込みます。`.sai2`（古い SAI 2 ファイルを含む）、レイヤー付き PSD と PSB、OpenRaster、PNG、JPEG、WebP、TIFF、BMP、TGA、QOI を読み書きします。
- Clip Studio Paint の `.clip` ファイルを開きます：ラスタレイヤーとフォルダは編集可能なまま；埋め込まれた 3D モデルは編集可能な非表示の 3D レイヤーに変換；デコードできないラスター以外のオブジェクトは埋め込まれたプレビューを使用します。変更は `.sai2`、PSD、OpenRaster として保存できます。
- **GrazySAI Convert**（`GrazySAI-Convert`）は、画像と 3D モデルのバッチをある形式から別形式へ変換します。埋め込まれた `.clip` 3D モデルの OBJ や GLB への変換も含みます。

**タブレット**：ペンの圧力、傾き、回転が Linux（XInput 2）と Windows（Windows Ink、WinTab）で動作します。ハードウェアなしで試すための仮想ペンと仮想タブレットが付属します。

## 詳しくは

- [**ユーザーマニュアル**](../i18n/manual.ja.md)
- [**ロードマップ**](../roadmap/ROADMAP.ja.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- バグを見つけた、または機能が欲しい？ [issue](https://github.com/grazyping/GrazySAI/issues) を開いてください。簡単な説明と、可能なら問題を示すファイルがあると助かります。
- 翻訳は `crates/paint-app/lang/` 内のプレーンテキストファイルです（以下参照）。

`docs/` 内の技術文書（ファイル形式、アルゴリズム）はロシア語で書かれています。

## ソースコードからビルド

```bash
cargo build --release -p paint-app      # エディター：target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # ブラシ工房
cargo build --release -p paint-convert  # コンバーター
cargo build --release -p paint-cli      # コマンドライン：比較、レンダリング、.sai2 検証
cargo test --workspace --release
```

Linux から Windows 用ビルド：ターゲット `x86_64-pc-windows-gnullvm`、リンカーは llvm-mingw（パスは `.cargo/config.toml` — マシンに合わせてください）。

著者のサンプルファイルを使うテストは `~/SAI2`（または `SAI2_SAMPLES`）を探します；ファイルがなければそのテストはスキップされます。

## 翻訳

各言語は `crates/paint-app/lang/<code>.txt` というプレーンテキストファイルで、行の形式は `ロシア語原文 = 翻訳`；`{0}`、`{1}` はプログラムが挿入する値です。テスト `every_key_is_translated`（`cargo test -p paint-app`）は、インターフェースの各文字列がすべてのファイルに翻訳を持っていることを確認します。修正や新しい言語の追加は pull request として歓迎します。

## プロジェクト構成

| ディレクトリ | 内容 |
|---|---|
| `crates/paint-core` | ピクセル、タイル、レイヤー、混ぜる、ブラシエンジン、線、ベクター図形、リサンプリング、アニメーション、パペット |
| `crates/paint-formats` | `.sai2`、PSD、OpenRaster、画像の読み書き；共有形式テーブル |
| `crates/paint-app` | エディターウィンドウ（egui）、`lang/` 内の翻訳 |
| `crates/paint-3d` | 3D モデル：読み込み、ポーズ、レンダリング、GLB と OBJ への書き出し |
| `crates/paint-studio` | ブラシとプラグインの工房 |
| `crates/paint-convert` | バッチコンバーター |
| `crates/paint-cli` | 参照プログラムとの比較用コマンドライン |
| `crates/pen-test` | ペンイベントの記録（Windows Ink、WinTab、XInput 2） |
| `crates/virtual-tablet` | `/dev/uinput` 経由の仮想タブレット（Linux） |
| `docs/` | 計画、`.sai2` 形式、プログラムの仕組み（私たちの言葉で）、比較、インターフェース |
| `tools/` | リリース、仮想画面でのチェック、仮想ペン |

## 名前とライセンスについて

バージョン 0.8.42 まで、GrazySAI は **SOsai** と呼ばれていました。SOsai の最後の互換ファイルは [GrazySAI の新しいリリース](https://github.com/grazyping/GrazySAI/releases/latest) につながっています；今後のバージョンは GrazySAI の名前のみを使います。

MIT — [LICENSE](../../LICENSE) を参照。GrazySAI は独立したプロジェクトで、PaintTool SAI の作者である SYSTEMAX Software Development とは提携していません；SAI と PaintTool SAI の名称はその所有者に帰属します。コードはプログラムの観察された挙動とファイル形式に基づいてゼロから書かれています；このリポジトリに PaintTool SAI のコードはありません。