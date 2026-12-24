# 数位板

[English](42-tablets.en.md) | [Русский](../42-tablets.md) | [Українська](42-tablets.uk.md) | [Deutsch](42-tablets.de.md) | [Français](42-tablets.fr.md) | [Español](42-tablets.es.md) | [Português](42-tablets.pt.md) | [日本語](42-tablets.ja.md) | **中文** | [한국어](42-tablets.ko.md)

GrazySAI 如何获取笔，以及驱动程序需要什么。根据制造商文档、Linux 内核和用户讨论整理（2026 年
10 月）。

## 程序从哪里获取笔

| 系统 | 方式 | 得到什么 | 如何启用 |
|---|---|---|---|
| Windows | **WinTab**（驱动程序安装 `Wintab32.dll`） | 压感、倾斜、旋转、笔尾 | 「设置 → Windows：通过 WinTab 使用笔」（目前默认关闭：尚未在真实数位板上测试——如果你能用，请告诉我们） |
| Windows | **Windows Ink**（系统） | 压感 | 默认；驱动程序中的「Windows Ink」复选框 |
| Linux、X11 和 XWayland | **XInput 2** | 压感、倾斜、旋转、笔尾 | 无需操作 |
| Linux、Wayland 直连 | `zwp_tablet_v2` | — | 暂不支持：窗口通过 XWayland 打开 |
| FreeBSD | XInput 2（同 Linux） | 压感、倾斜 | 见「系统」主题（43-systems.zh.md） |

如果 Windows 的两种方式都可用，只要在发送数据包就用 WinTab；没有就用 Windows Ink。状态栏会显示
压感来源：「笔（WinTab）」「笔（Windows Ink）」「笔（XInput 2）」或「鼠标」。

倾斜和旋转进入笔刷动态：输入项「笔倾斜」「笔倾斜方向」「笔旋转」（笔刷面板 →「动态」）。

在画布上方，当启用笔刷大小圆或点光标时，系统箭头会被隐藏：程序绘制的指针在使用数位板通过 XInput 2
工作时仍保持可见。

## 品牌和驱动

| 品牌 | 产品线 | Windows：WinTab / Ink | Linux |
|---|---|---|---|
| Wacom | One、Intuos、Intuos Pro、Cintiq、Cintiq Pro、Movink | 两者（WinTab 是 Wacom 原生的） | 内核驱动 `wacom` 和 `xf86-input-wacom` / libinput |
| XP-Pen | Deco、Deco Pro、Artist、Artist Pro、Innovator | 两者；Ink 是驱动程序中的复选框 | 内核中的 `hid-uclogic`（UGEE v2、Artist 24 Pro 自 6.19 起）和 XP-Pen 自己的驱动 |
| Huion | Inspiroy、Kamvas、Kamvas Pro | 两者；Huion 建议驱动模式与程序模式一致 | `hid-uclogic` / DIGImend 和 Huion 自己的驱动 |
| Gaomon | S、M、PD | 两者 | `hid-uclogic`（许多型号与 Huion 共用控制器） |
| UGEE | M、S、U、Ugee 2150 | 两者 | `hid-uclogic`（Linux 5.1 及更新） |
| Veikk | A、VK、Studio | 两者 | Veikk 自己的驱动；内核中部分支持 |
| Xencelabs | Pen Tablet、Pen Display | 两者 | Xencelabs 自己的驱动 |
| Parblo、Artisul、Simbans、BOSTO | 各种 | 通常两者 | 多为 `hid-uclogic` 或通用 HID |

Windows 提示：如果没有压感，请在驱动中切换「Windows Ink」（开/关）并重启驱动和 GrazySAI；在
GrazySAI 中可以在设置里关闭 WinTab。

## 驱动安装了什么（根据驱动本身验证，2026 年 10 月）

下载并剖析了官方 Linux 驱动：XP-Pen 4.0.15、Huion 15.0.0.162、UGEE 4.3.4、Veikk 3.5.10、Xencelabs
1.3.0（Gaomon 16.0.0.49 的链接没有返回文件）。它们都自己读取数位板并通过 `/dev/uinput` 创建虚拟笔；
在 X11 中其轴称为「Abs Pressure」「Abs Tilt X」「Abs Tilt Y」——正是 GrazySAI 读取的。因此，无论
有无制造商驱动（内核驱动 `wacom` / `hid-uclogic`），压感和倾斜的到达方式相同。

Windows：在测试 PC 上安装了 XP-Pen 4.0.19 驱动——它放置 `Wintab32.dll`；启用 WinTab 的 GrazySAI 会
加载它，未连接数位板时写「WinTab 存在但未找到数位板——Windows Ink」。

不运行而解包的 Windows 驱动：Wacom 6.4.12-3、Gaomon 16.0.0.194、XP-Pen 4.0.19。在 Wacom 和 Gaomon
中，`Wintab32.dll`（x86 和 x64；Wacom 还有 ARM64）提供 GrazySAI 调用的所有函数，包括 `WTInfoW` 和
`WTOpenW`；XP-Pen 4.0.19 安装程序中库打包得更深，只在测试 PC 上读取。Gaomon 驱动在
`WintabMapMode.ini` 中保存程序列表（有 SAI 和 SAI2，没有 GrazySAI——因此应用默认模式）。倾斜单位由
驱动设定，所以 GrazySAI 现在从 `DVC_ORIENTATION` 获取，而不是假设为十分之一度；笔尾也通过
`TPS_INVERT` 检测。这些尚未在 Windows 真实数位板上测试。Huion 的 Windows 驱动没有下载：页面不返回
直接链接。

Wacom：X11 驱动 `xf86-input-wacom` 1.2.3（根据源码验证）以相同方式标记轴——「Abs Pressure」「Abs
Tilt X/Y」，以及 Art Pen 的旋转和滚轮「Abs Rotation Z」「Abs Wheel」，GrazySAI 也读取它们。Wacom、
Huion 和 Gaomon 的 Windows 驱动只能从型号选择页面下载，没有直接链接，因此未剖析。

## 已验证的型号

| 型号 | 系统 | 方式 | 验证了什么 |
|---|---|---|---|
| XP-Pen Artist 24 Pro | Linux（X11、XWayland） | XInput 2 | 压感、笔尾 |
| 虚拟笔（`PAINT_VIRTUAL_PEN`） | Linux、Windows（Wine） | Windows Ink | 压感、触摸、橡皮 |
| — | Wine 上的 Windows、无数位板 | WinTab | 启动；无数位板时保持 Windows Ink；WinTab 尚未在真实数位板上测试 |

其他型号——根据反馈：请在 [Issues](https://github.com/grazyping/GrazySAI/issues) 中告诉我们哪个型号
以及状态栏显示什么。

## 来源

- Huion：[压感在程序中无法工作](https://support.huion.com/en/support/solutions/articles/44002618549)、[V15 驱动设置](https://support.huion.com/en/support/solutions/articles/44002356041)
- Krita：[WinTab 和 Windows Ink](https://krita-artists.org/t/difference-between-wintab-and-windows-ink-input/12781)
- Linux 内核：[6.19 中的 XP-Pen Artist 24 Pro](https://www.phoronix.com/news/Linux-6.19-XP-PEN-Artist-24-Pro)、[5.1 中的 UC-Logic 补充](https://www.phoronix.com/news/Linux-5.1-UC-Logic-Additions)、[XP-Pen Deco L](https://www.phoronix.com/news/Linux-5.20-XP-PEN-Deco-L)、[DIGImend](https://github.com/DIGImend/digimend-kernel-drivers/releases)