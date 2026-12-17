# プラン 1.4.0 — Clip Studio Paint から

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | [Deutsch](44-plan-1.4.de.md) | [Français](44-plan-1.4.fr.md) | [Español](44-plan-1.4.es.md) | [Português](44-plan-1.4.pt.md) | **日本語** | [中文](44-plan-1.4.zh.md) | [한국어](44-plan-1.4.ko.md)

作業前の情報（2026年10月）：Clip Studio Paint（CSP）や他のプログラムではどうなっているか、
GrazySAI にすでに何があるか、どう作るか。このセクションのコードはまだない。

## 1. Auto Actions

**CSP** には「Auto Actions」パレット（ウインドウ）がある：録画ボタン、ステップ、停止；
ダブルクリックまたは「開始」で起動し、選んだステップから始めることもできる。ステップは編集
できる：コピー、並べ替え、削除、チェックで無効化。アクションはセット（フォルダのようなもの）
にまとめられ、セットは Clip Studio Assets 経由で共有される。メニューやダイアログのコマンド
（フィルター、レイヤー、選択、変形）は記録される；キャンバスでの描画、ツールの変更、元に戻
す、レイヤーの並べ替えは記録されない。Photoshop の「Actions」に似ている。

**こちら側：**プロセス録画（`.gsrec`）は描画の各ステップを動画のために書き出す但し、コマンドは書き出さない；Lua プラグインはプログラムのコマンドを呼ぶ。

**作り方：**メニューのコマンドそれぞれに名前とパラメータ（プラグインと同じもの）；録画は
「コマンド＋ダイアログのパラメータ」のリストをセットファイル（テキスト、`.gsbrush` のよう
なもの）に書く；アクションパレット（セット、チェック、「選んだものから開始」）；1つの
アクションは1つの履歴エントリ（まとめて元に戻す）。共有はセットファイルで。

## 2. レイヤースタイルと Gradient Map

**CSP：**「Layer Property」：**エッジ**（指定した太さと色の実線、または「水彩のふち」）、
**トーン**（ドットのラスタ）、**レイヤーの色**（1色に再着色）；ベクターレイヤーとフォルダも
同じ。**Gradient Map** は補正レイヤー：下のレイヤーの色が輝度に従ってグラデーションに写像
される（ノードは暗い色から明るい色へ）；グラデーションのセット、ダブルクリックでの編集、
レイヤーマスクがある；「編集」でも同じ — すぐ、戻らず。Photoshop には「レイヤースタイル」
（アウトライン、ドロップシャドウ、インナーシャドウ、グロー、ベベル、色のオーバーレイ/
グラデーション）と「Gradient Map」フィルレイヤーがある。

**こちら側：**SAI のような「レイヤー効果」（テクスチャと効果）、マスク、合成モード、「色調と
彩度」「輝度とコントラスト」フィルター；補正レイヤーはない。

**作り方：**補正レイヤー（新しいレイヤーの種類：ピクセルの代わりにパラメータ、フォルダ内の
下にあるものに効く）— Gradient Map、レベル、カーブ、トーン/彩度；レイヤースタイル —
レイヤー上の効果のリスト、合成時に計算される：エッジ、シャドウ、グロー、色のオーバーレイ、
トーン。SAI 2017 の `.sai2` にこれははない — 独自のブロック（3Dレイヤーのように）に保存し、
レイヤーそのものには出来上がった画像を書いて、SAI に結果を見せる。PSD：レイヤースタイルと
Gradient Map は ネイティブの PSD ブロック（`lfx2`、`grdm`）、読んで書ける。

## 3. 他のプログラムからの持ち込み（3D）

**CSP** が受け付けるもの：独自のフォーマット `cs3c`、`cs3o`、`cs3s`、それに FBX、6KT、6KH
（Shade）、LWO、LWS（LightWave）、OBJ、GLB、glTF、VRM。**Cinema 4D** は独自のフォーマット
`.c4d` を外には出さないが、FBX、glTF、Alembic、COLLADA（1.4/1.5）、OBJ、USD を保存する —
C4D からこちらへの道：**FBX か glTF**。Blender、Maya、3ds Max、Houdini、ZBrush、Daz Studio、
VRoid、MMD も同じ（PMX は Blender 経由）。

**こちら側：**glTF/GLB と OBJ（スケルトン、ポーズ、モーフ、テクスチャ）；1.4.0 に FBX
（ufbx）、VRM、PMX、COLLADA が追加される。

**何を追加するか（有用性の順）：**
1. **FBX** — 主要な交換フォーマット（C4D、Maya、Max、Mixamo、Daz）。リーダー：ufbx ライブラリ
   （C、2ファイルほど、MIT/パブリックドメインのライセンス；Rust のバインディング `ufbx` が
   ある）。
2. **VRM** — 拡張付きの glTF（VRoid、アバター）：スケルトンはすでに読める、VRM の骨の名前、
   顔の表情（blend shapes）、MToon マテリアルを追加 — 簡略形で。
3. **COLLADA（`.dae`）** — XML、古いパッケージと SketchUp。
4. **USD/USDZ**、**Alembic** — 重いライブラリ（C++）、主にアニメーションとキャッシュ用；後回しに
   して、glTF への出力を勧める。
5. **PMX**（MikuMikuDance）— シンプルなバイナリフォーマット、多くのキャラクターモデル。

## 4. 独自のインターフェース設定

**CSP：**「Command Bar」（メニューとツールのコマンドのアイコン）、「Quick Access」（複数の
セット、ラベル付き、動かせる）、ワークスペース（パレットの配置が保存されて変わる）、すべてに
独自のキー組み合わせ（競合あり）、修飾キー（各ツールで Shift/Ctrl/Alt/スペースが何をするか）、
タブレットの側面ボタンの設定。**Krita：**ドックはどんな順番でも、ワークスペースとして保存、
ツールバーは右クリックで編集（順番、ラベル、アイコンのサイズ）、コマンド検索、コマンドごとに2
つの組み合わせ、「キャンバス入力」（ペンとマウスのジェスチャー）。**Photoshop：**ワーク
スペース、独自メニュー（項目を隠す、色を付ける）、独自のツールバー。

**こちら側：**「クイックキー…」（独自の組み合わせ）、パネルの配置（左右、個別のパネル）、
インターフェースのスケール、ダークテーマ、Lua プラグイン。

**作り方：**ワークスペース（名前 → パネルの配置と表示、サイズ、テーマ）；「Quick Access」
パネルに任意のコマンド（メニューの Phosphor アイコン）と複数のセット；コマンド検索（Ctrl+Shift+P のように）；キャンバスジェスチャーの設定（スペース、右ボタン、ペンボタンが何をするか）；
ペンのボタンとタブレットのキー — コマンドを割り当てる（「タブレット」セクションから）。

## 出典

- CSP：[Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm)、[Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm)、[Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm)、[3D インポート](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm)、[ワークスペース](https://tips.clip-studio.com/en-us/articles/4626)、[キーの組み合わせ](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D：[交換フォーマット](https://help.maxon.net/c4d/en-us/)
- FBX：[Rust 用 ufbx](https://docs.rs/crate/ufbx/0.11.0)
- Krita：[ナビゲーションと設定](https://docs.krita.org/Navigation)