# 系统

[English](43-systems.en.md) | [Русский](../43-systems.md) | [Українська](43-systems.uk.md) | [Deutsch](43-systems.de.md) | [Français](43-systems.fr.md) | [Español](43-systems.es.md) | [Português](43-systems.pt.md) | [日本語](43-systems.ja.md) | **中文** | [한국어](43-systems.ko.md)

GrazySAI 在哪里运行、如何构建以及检查了什么（2026 年 10 月）。

## Android 10+ (ARM64) · 1.5.1

[`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)

在设备上打开该文件并确认安装。使用系统文件选择器打开和保存作品。

双指轻点可撤销，三指轻点可重做。长按画布可打开快捷调色板。使用手写笔时，可以在设置中关闭手指绘画。

## 摘要

| 系统 | 构建 | 已检查 |
|---|---|---|
| Linux x86_64（X11，Wayland 通过 XWayland） | main，`cargo build --release` | 开发者机器（KDE Plasma），隐藏的 Xvfb 显示器 |
| Windows 10 和 11 x86_64 | main，目标 `x86_64-pc-windows-gnullvm` | 真正的 Windows 11，Wine |
| Windows 7、8、8.1 x86_64 | 单独，`tools/build-win7.sh` | Wine 的 Windows 7 模式（不在真正的 Windows 7 上） |
| FreeBSD 15 x86_64 | 单独，`tools/build-freebsd.sh`（在 Linux 上） | FreeBSD 15.1 虚拟机，Xvfb：窗口、菜单、一笔 |
| Windows Vista 和 XP | 无 | 参见「Windows XP 和 Vista」 |

## Linux：桌面和窗口管理器

这个程序是普通的 X11 窗口（在 Wayland 会话中——通过 XWayland：只有这样
笔才带压感）。单独的窗口（浮动视图、画笔库、面板）是系统窗口。

在隐藏的显示器上检查（`tools/wm-check.sh`：窗口、菜单、按键）：Openbox（LXDE 和
LXQt 的基础）、Fluxbox、IceWM、i3、bspwm、Metacity（GNOME Flashback）。KDE Plasma 是开发者的
机器（X11 和 Wayland）。GNOME（Mutter）、Xfce（xfwm4）、Cinnamon（Muffin）、MATE（Marco）、awesome、
Sway 和 Hyprland 没有完整会话就无法启动——欢迎反馈；在 Wayland
合成器上程序通过 XWayland 运行。

## FreeBSD

在 Linux 上构建：目标 `x86_64-unknown-freebsd`，llvm-mingw 的 clang 和 lld，FreeBSD 15.1 的
`base.txz` 作为 sysroot。笔通过 XInput 2，像在 Linux 上一样（`build.rs` 中的 `xdg` cfg：
Linux 和 FreeBSD 是 freedesktop 桌面）。需要的包：`xorg`（或用于检查的
`xorg-vfbserver`）、`mesa-dri`、`mesa-libs`、`libxkbcommon`。

安装：发布中的包——`pkg add grazysai-VERSION.pkg`（`pkg` 自己拉入 Mesa 和
X11 库），或 `freebsd-x86_64.tar.gz` 归档。包由 `tools/freebsd/mkpkg.sh` 构建
（在 FreeBSD 虚拟机中的 `pkg create`）。

## Windows 7、8 和 8.1

Rust 标准库自 1.78 起要求 Windows 10。对于 Windows 7——
目标 `x86_64-win7-windows-gnu`（tier 3）：nightly Rust 和 `-Zbuild-std`。此外：

- 在导入表中 `combase.dll` 变成 `ole32.dll`（`CoTaskMemFree` 在 Windows
  7 上所在之处），而 `PathCchStripPrefix`（Windows 8 之前缺失，剪贴板使用它）来自放在程序旁边的一个极小的
  `gspathcch.dll`；
- 需要 Universal C Runtime（更新 KB2999226；通常存在于更新过的 Windows 7
  SP1 上）以及带有 OpenGL 2.0 或更新版本的图形驱动。

内置更新程序（「帮助 → 检查更新」）使用系统的 `curl` 和 `tar`：Windows 7/8
和 FreeBSD 默认缺少它们——在那里手动下载发布归档。

## Windows XP 和 Vista

理论，没有构建：

- Rust 不正式支持 XP；有 rust9x 项目（Rust 1.76 和
  `*-rust9x-windows-*` 目标），但 GrazySAI 使用比 1.76 更新的语言特性，而 rust9x 本身
  是「不稳定」。
- 窗口和 OpenGL 层（winit、glutin）面向 Windows 7+：它们需要 Windows 7 API（触摸
  输入、DPI、DWM）。在 XP 上必须替换窗口层并用软件绘图。
- 带有 OpenGL 2.0+ 的 XP 驱动很少见；旧显卡只有 OpenGL 1.1（Windows 软件渲染器）。
- Vista：`win7` 目标在某些地方使用 Windows 7 API；在 Vista 上运行既未检查也未承诺。

结论：XP 和 Vista 需要一个单独的轻量程序（32 位、软件渲染、自己的
Win32 窗口）——一个单独的项目，而不是 GrazySAI 构建。

## 来源

- Rust：[rust9x](https://github.com/rust9x/rust/wiki)、[XP 状态](https://github.com/rust-lang/compiler-team/issues/378)、[讨论](https://internals.rust-lang.org/t/is-there-a-timeline-for-officially-ending-xp-support/11109)
- FreeBSD：[VM 镜像和 base.txz](https://download.freebsd.org/releases/)