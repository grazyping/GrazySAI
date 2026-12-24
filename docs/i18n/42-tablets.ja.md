# グラフィックタブレット

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | [Deutsch](42-tablets.de.md) | [Français](42-tablets.fr.md) | [Español](42-tablets.es.md) | [Português](42-tablets.pt.md) | **日本語** | [中文](42-tablets.zh.md) | [한국어](42-tablets.ko.md)

GrazySAI がペンを受け取る方法と、ドライバーが何を必要とするかをまとめる。メーカーのドキュメント、
Linux カーネル、ユーザーの議論に基づく（2026 年 10 月）。

## プログラムはペンをどこから得るか

| システム | 方法 | 何を得るか | 有効にする方法 |
|---|---|---|---|
| Windows | **WinTab**（`Wintab32.dll` をドライバーが設置） | 圧力、傾き、回転、ペンの後端 | 「設定 → Windows: ペンを WinTab 経由」（現時点でデフォルトでは無効：実際のタブレットではまだ確認していない — 動作したら教えてほしい） |
| Windows | **Windows Ink**（システム） | 圧力 | デフォルト；ドライバーの「Windows Ink」チェックボックス |
| Linux、X11 と XWayland | **XInput 2** | 圧力、傾き、回転、ペンの後端 | 何もしない |
| Linux、Wayland 直結 | `zwp_tablet_v2` | — | まだ：ウィンドウは XWayland 経由で開く |
| FreeBSD | XInput 2（Linux と同じ） | 圧力、傾き | 「システム」のトピックを参照（43-systems.ja.md） |

Windows の両方が動作するなら、WinTab からのパケットがある間は WinTab を使い、なければ Windows Ink。
ステータスバーに圧力の発生源が出る：「ペン（WinTab）」「ペン（Windows Ink）」「ペン（XInput 2）」
「マウス」。

傾きと回転はブラシのダイナミクスに流れる：入力「ペンの傾き」「ペンの傾き方向」「ペンの回転」
（ブラシパネル →「ダイナミクス」）。

キャンバスの上では、ブラシサイズ円やドットカーソルが有効なときにシステム矢印が隠れる：プログラムが
描くポインターは、タブレット経由で XInput 2 で作業していても表示されたままになる。

## ブランドとドライバー

| ブランド | ラインアップ | Windows: WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One、Intuos、Intuos Pro、Cintiq、Cintiq Pro、Movink | 両方（WinTab は Wacom の独得） | カーネルドライバー `wacom` と `xf86-input-wacom` / libinput |
| XP-Pen | Deco、Deco Pro、Artist、Artist Pro、Innovator | 両方；Ink はドライバーのチェックボックス | カーネルの `hid-uclogic`（UGEE v2、Artist 24 Pro は 6.19 から）と XP-Pen 独自のドライバー |
| Huion | Inspiroy、Kamvas、Kamvas Pro | 両方；Huion はドライバーのモードをプログラムに合わせることを勧める | `hid-uclogic` / DIGImend と Huion 独自のドライバー |
| Gaomon | S、M、PD | 両方 | `hid-uclogic`（多くのモデルが Huion と同じコントローラー） |
| UGEE | M、S、U、Ugee 2150 | 両方 | `hid-uclogic`（Linux 5.1 以降） |
| Veikk | A、VK、Studio | 両方 | Veikk 独自のドライバー；カーネルには部分的に |
| Xencelabs | Pen Tablet、Pen Display | 両方 | Xencelabs 独自のドライバー |
| Parblo、Artisul、Simbans、BOSTO | いろいろ | たいてい両方 | 多くは `hid-uclogic` または汎用 HID |

Windows 向けの助言：圧力がなければドライバーの「Windows Ink」を切り替え（オン/オフ）して、
ドライバーと GrazySAI を再起動；GrazySAI では設定で WinTab を無効にできる。

## ドライバーが何を設置するか（ドライバー本体で確認、2026 年 10 月）

公式の Linux ドライバーをダウンロードして解明した：XP-Pen 4.0.15、Huion 15.0.0.162、UGEE 4.3.4、
Veikk 3.5.10、Xencelabs 1.3.0（Gaomon 16.0.0.49 のリンクはファイルを返さなかった）。すべてが自身で
タブレットを読み取り、`/dev/uinput` 経由で仮想ペンを作る；X11 ではその軸は「Abs Pressure」「Abs
Tilt X」「Abs Tilt Y」と呼ばれる — まさに GrazySAI が読むもの。つまり、メーカードライバーがあっても
なくても（カーネルドライバー `wacom` / `hid-uclogic`）、圧力と傾きは同じように届く。

Windows：XP-Pen 4.0.19 ドライバーをテスト PC に設置 — `Wintab32.dll` を置く；WinTab を有効にした
GrazySAI はそれを読み込み、タブレット未接続だと「WinTab はあるがタブレットが見つからない — Windows
Ink」と書く。

起動せずに解凍した Windows ドライバー：Wacom 6.4.12-3、Gaomon 16.0.0.194、XP-Pen 4.0.19。Wacom と
Gaomon では `Wintab32.dll`（x86 と x64；Wacom では ARM64 も）が GrazySAI が呼ぶすべての関数を返し、
`WTInfoW` と `WTOpenW` も含む；XP-Pen 4.0.19 のインストーラーではライブラリがより奥に包まれていて、
テスト PC でのみ読まれた。Gaomon ドライバーは `WintabMapMode.ini` にプログラム一覧を持つ（SAI と SAI2
はあるが GrazySAI はない — デフォルトモードが働く）。傾きの単位はドライバーが定めるので、GrazySAI は
もはや 10 分之 1 度と仮定せず `DVC_ORIENTATION` から取る；ペンの後端は `TPS_INVERT` でも判定される。
Windows 実機でのタブレットではこれらを確認していない。Huion の Windows ドライバーはダウンロードして
いない：ページが直接リンクを返さない。

Wacom：X11 ドライバー `xf86-input-wacom` 1.2.3（ソースで確認）は軸を同じようにラベル付けする —
「Abs Pressure」「Abs Tilt X/Y」、そして Art Pen の回転とホイールは「Abs Rotation Z」「Abs Wheel」、
これらも GrazySAI が読む。Wacom、Huion、Gaomon の Windows ドライバーはモデル選択ページからしか
ダウンロードできず、直接リンクがないので解明していない。

## 確認済みのモデル

| モデル | システム | 方法 | 確認したこと |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux（X11、XWayland） | XInput 2 | 圧力、ペンの後端 |
| 仮想ペン（`PAINT_VIRTUAL_PEN`） | Linux、Windows（Wine） | Windows Ink | 圧力、タッチ、消しゴム |
| — | Wine 上の Windows、タブレットなし | WinTab | 起動する；タブレットがなければ Windows Ink のまま；WinTab は実機タブレットでまだ未確認 |

その他のモデルはレビューに基づく：[Issues](https://github.com/grazyping/GrazySAI/issues) に、どの
モデルでステータスバーに何が出るかを書いてほしい。

## 出典

- Huion：[アプリで圧力が動作しない](https://support.huion.com/en/support/solutions/articles/44002618549)、[V15 ドライバーの設定](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita：[WinTab と Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Linux カーネル：[6.19 の XP-Pen Artist 24 Pro](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro)、[5.1 の UC-Logic 追加](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions)、[XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L)、[DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)