# システム

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | [Deutsch](43-systems.de.md) | [Français](43-systems.fr.md) | [Español](43-systems.es.md) | [Português](43-systems.pt.md) | **日本語** | [中文](43-systems.zh.md) | [한국어](43-systems.ko.md)

GrazySAI がどこで動き、どうビルドされ、何が確認されたか（2026年10月）。

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

端末でファイルを開き、インストールを許可します。作品を開くときや保存するときは、システムのファイル選択画面を使います。

2 本指でタップすると取り消し、3 本指でタップするとやり直しができます。キャンバスを長押しするとクイックパレットが開きます。ペンを使う場合は、設定で指による描画を無効にできます。

## 概要

| システム | ビルド | 確認済み |
|---|---|---|
| Linux x86_64（X11、Wayland は XWayland 経由） | main、`cargo build --release` | 開発機（KDE Plasma）、隠し Xvfb ディスプレイ |
| Windows 10 と 11 x86_64 | main、ターゲット `x86_64-pc-windows-gnullvm` | 実物の Windows 11、Wine |
| Windows 7、8、8.1 x86_64 | 個別、`tools/build-win7.sh` | Wine の Windows 7 モード（実物の Windows 7 上ではない） |
| FreeBSD 15 x86_64 | 個別、`tools/build-freebsd.sh`（Linux 上） | FreeBSD 15.1 の仮想マシン、Xvfb：ウインドウ、メニュー、1本の線 |
| Windows Vista と XP | なし | 「Windows XP と Vista」を参照 |

## Linux：デスクトップとウインドウマネージャ

このプログラムは普通の X11 ウインドウである（Wayland セッションでは XWayland 経由 —
そうしてはじめてペンの圧力が効く）。別のウインドウ（フローティングビュー、ブラシライブラリ、パネル）はシステムウインドウである。

隠しディスプレイで確認（`tools/wm-check.sh`：ウインドウ、メニュー、キー）：Openbox（LXDE と
LXQt のベース）、Fluxbox、IceWM、i3、bspwm、Metacity（GNOME Flashback）。KDE Plasma は開発機の
ものである（X11 と Wayland）。GNOME（Mutter）、Xfce（xfwm4）、Cinnamon（Muffin）、MATE（Marco）、awesome、
Sway、Hyprland は完全なセッションなしでは起動できなかった — フィードバック歓迎；Wayland
コンポジタではプログラムは XWayland 経由で動く。

## FreeBSD

Linux 上でビルド：ターゲット `x86_64-unknown-freebsd`、llvm-mingw の clang と lld、sysroot
としての FreeBSD 15.1 の `base.txz`。ペンは XInput 2 経由、Linux と同様（`build.rs` の `xdg` cfg：
Linux と FreeBSD は freedesktop デスクトップ）。必要なパッケージ：`xorg`（または確認用の
`xorg-vfbserver`）、`mesa-dri`、`mesa-libs`、`libxkbcommon`。

インストール：リリースのパッケージ — `pkg add grazysai-VERSION.pkg`（`pkg` が Mesa と
X11 ライブラリを自分自身で取り込む）、または `freebsd-x86_64.tar.gz` アーカイブ。パッケージは
`tools/freebsd/mkpkg.sh` がビルドする（FreeBSD 仮想マシンでの `pkg create`）。

## Windows 7、8、8.1

Rust の標準ライブラリは 1.78 以降 Windows 10 を要求する。Windows 7 には —
ターゲット `x86_64-win7-windows-gnu`（tier 3）：nightly Rust と `-Zbuild-std`。その上：

- インポートテーブルでは `combase.dll` が `ole32.dll` になる（Windows 7 では `CoTaskMemFree` が
  ある場所）、そして `PathCchStripPrefix`（Windows 8 より前に無く、クリップボードが使っている）は、プログラムの隣に置かれた
  極小の `gspathcch.dll` から来る；
- Universal C Runtime が必要（アップデート KB2999226；たいてい更新された Windows 7
  SP1 にある）と、OpenGL 2.0 以上のグラフィックドライバ。

組み込みアップデーター（「ヘルプ → アップデートを確認」）はシステムの `curl` と `tar` を使う：Windows 7/8
と FreeBSD は既定で欠けている — そこではリリースアーカイブを手でダウンロードする。

## Windows XP と Vista

理論、ビルドなし：

- Rust は XP を公式にはサポートしない；rust9x プロジェクト（Rust 1.76 と
  `*-rust9x-windows-*` ターゲット）はあるが、GrazySAI は 1.76 より新しい言語機能を使い、rust9x 自体は
  「不安定」である。
- ウインドウと OpenGL の層（winit、glutin）は Windows 7+ を対象とする：Windows 7 API が必要（タッチ
  入力、DPI、DWM）。XP ではウインドウの層を置き換え、ソフトウェアで描画することになる。
- OpenGL 2.0+ の XP ドライバは稀少である；古いカードには OpenGL 1.1 しかない（Windows のソフトウェアレンダラ）。
- Vista：`win7` ターゲットは場所で Windows 7 API を使う；Vista での動作は確認も保証もされていない。

結論：XP と Vista には別の軽量プログラムが必要（32 ビット、ソフトウェアレンダリング、独自の
Win32 ウインドウ）— 別のプロジェクトであり、GrazySAI のビルドではない。

## 出典

- Rust：[rust9x](https://github.com/rust9x/rust/wiki)、[XP の状況](https://github.com/rust-lang/compiler-team/issues/378)、[議論](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD：[VM イメージと base.txz](https://download.freebsd.org/releases/)