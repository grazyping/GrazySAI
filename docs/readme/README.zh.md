# GrazySAI

[English](../../README.md) | [Русский](README.ru.md) | [Українська](README.uk.md) | [Deutsch](README.de.md) | [Français](README.fr.md) | [Español](README.es.md) | [Português](README.pt.md) | [日本語](README.ja.md) | **中文** | [한국어](README.ko.md)

**一款免费绘画与动画程序，拥有以 PaintTool SAI 2 为蓝本的感觉与笔刷引擎。** 可在 Windows、Linux、FreeBSD 和 Android上运行，支持数位板。可打开 `.sai2` 文件，也能读取 PaintTool SAI 1 的 `.sai` 文件。版本 1.5.1。

![GrazySAI：带有导航器、色轮、图层和工具的绘画窗口](../screenshot.png)

## 一分钟上手

1. 打开 [**Releases**](https://github.com/grazyping/GrazySAI/releases/latest)，选择适合你所用系统的文件。
2. 在电脑上解压并运行程序。在 Android 设备上安装已签名的 APK。
   - **Android 10+ (ARM64)** — [`GrazySAI-1.5.1-android-arm64-signed.apk`](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-android-arm64-signed.apk)
   - **Windows**：`GrazySAI-…-windows-x86_64.zip` → `GrazySAI.exe`（Windows 7 和 8 有专用文件）。
   - **Linux**：`GrazySAI-…-linux-x86_64.tar.gz` → `./GrazySAI` · [AppImage](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-x86_64.AppImage) · [Flatpak](https://github.com/grazyping/GrazySAI/releases/download/v1.5.1/GrazySAI-1.5.1-x86_64.flatpak)。
   - **FreeBSD**：`.pkg` 软件包或文件。
3. **电脑** — 开始绘画。要打开绘画文件，请将文件拖到窗口中。

程序会从 GitHub 自动更新：新版本发布时，菜单栏会出现安静的通知。界面支持 10 种语言，并会自动选择你的语言。

## 你能做什么

**绘画**
- 行为与 SAI 相同的笔刷：铅笔、喷枪、画笔、水彩、马克笔、橡皮。与画布和颜料混合：混合、稀释、持续。平滑线条的手抖修正。
- 图层：文件夹、剪贴、蒙版、28 种颜色混合模式、纸纹质感、图层效果（Fringe、Binary Color）、图层样式（线、阴影、光）。
- 选择（矩形、套索、魔棒）、变换、油漆桶、滤镜、标尺（线、椭圆）、将曲线和图形转为线图层、文本图层。
- 拥有独特形状和质感的笔刷库。可以导入 SAI 2、Photoshop、Krita、Clip Studio 的笔刷。**笔刷工作室**（`GrazySAI-Studio`）是一个独立的程序，帮助你设计笔刷和插件。

**动画**
- 时间轴：动画文件夹与 cel、洋葱皮、播放，导出为 GIF、APNG、PNG 帧、MP4。
- 类似 After Effects 的**木偶**动画：用图钉钉住图像并拖动，整个网格会跟随。图钉可在时间轴上设置关键帧。

**3D 工作**
- 来自 glTF、VRM、OBJ、FBX、PMX、COLLADA 模型的 3D 图层。提供姿势、相机和用于描摹的线框转换。

**打造属于你的窗口**
- 可像 Clip Studio 那样停靠的面板（«窗口 → 可停靠面板»）、工作区、命令搜索（Ctrl+Shift+P）、快速访问栏、自定义快捷键和数位笔按键、自动动作（记录命令序列并用按钮播放）。

**文件交换**
- 读取 PaintTool SAI 1 的 `.sai` 文件。读写 `.sai2`（包括旧的 SAI 2 文件）、带图层的 PSD 和 PSB、OpenRaster、PNG、JPEG、WebP、TIFF、BMP、TGA、QOI。
- 打开 Clip Studio Paint 的 `.clip` 文件：栅格图层和文件夹保持可编辑；嵌入的 3D 模型转换为可编辑的隐藏 3D 图层；无法解码的非栅格对象使用嵌入的预览。更改可保存为 `.sai2`、PSD、OpenRaster。
- **GrazySAI Convert**（`GrazySAI-Convert`）可将图像和 3D 模型批量从一种格式转换为另一种。也包括将嵌入的 `.clip` 3D 模型转换为 OBJ 或 GLB。

**数位板**：数位笔的压力、倾斜和旋转在 Linux（XInput 2）和 Windows（Windows Ink、WinTab）上正常工作。附带虚拟数位笔和虚拟数位板，方便在没有硬件时试用。

## 了解更多

- [**用户手册**](../i18n/manual.zh.md)
- [**开发路线图**](../roadmap/ROADMAP.zh.md) · [Milestones](https://github.com/grazyping/GrazySAI/milestones)
- 发现 bug 或想要某个功能？请打开一个 [issue](https://github.com/grazyping/GrazySAI/issues)。简单的描述，以及能展示问题的文件（如果有的话），会很有帮助。
- 翻译是 `crates/paint-app/lang/` 内的纯文本文件（见下文）。

`docs/` 内的技术文档（文件格式、算法）用俄语写成。

## 从源码构建

```bash
cargo build --release -p paint-app      # 编辑器：target/release/GrazySAI [file.sai2]
cargo build --release -p paint-studio   # 笔刷工作室
cargo build --release -p paint-convert  # 转换器
cargo build --release -p paint-cli      # 命令行：比较、渲染、.sai2 验证
cargo test --workspace --release
```

从 Linux 构建 Windows 版本：目标 `x86_64-pc-windows-gnullvm`，链接器为 llvm-mingw（路径在 `.cargo/config.toml` — 请按你的机器调整）。

使用作者示例文件的测试会查找 `~/SAI2`（或 `SAI2_SAMPLES`）；如果没有文件，这些测试将被跳过。

## 翻译

每种语言是 `crates/paint-app/lang/<code>.txt` 这样的纯文本文件，行格式为 `俄语原文 = 翻译`；`{0}`、`{1}` 是程序插入的值。测试 `every_key_is_translated`（`cargo test -p paint-app`）会确认界面的每个字符串在所有文件中都有翻译。欢迎以 pull request 形式提交修正或添加新语言。

## 项目结构

| 目录 | 内容 |
|---|---|
| `crates/paint-core` | 像素、图块、图层、混合、笔刷引擎、线条、矢量图形、重采样、动画、木偶 |
| `crates/paint-formats` | `.sai2`、PSD、OpenRaster、图像的读写；共享格式表 |
| `crates/paint-app` | 编辑器窗口（egui）、`lang/` 内的翻译 |
| `crates/paint-3d` | 3D 模型：加载、姿势、渲染，导出为 GLB 和 OBJ |
| `crates/paint-studio` | 笔刷和插件的工作室 |
| `crates/paint-convert` | 批量转换器 |
| `crates/paint-cli` | 用于与参照程序比较的命令行 |
| `crates/pen-test` | 数位笔事件记录（Windows Ink、WinTab、XInput 2） |
| `crates/virtual-tablet` | 通过 `/dev/uinput` 的虚拟数位板（Linux） |
| `docs/` | 计划、`.sai2` 格式、程序的工作原理（用我们自己的话）、比较、界面 |
| `tools/` | 发布、虚拟屏幕上的检查、虚拟数位笔 |

## 关于名称和许可证

直到 0.8.42 版本，GrazySAI 都叫 **SOsai**。SOsai 最后一个兼容文件连接到了 [GrazySAI 的新发布](https://github.com/grazyping/GrazySAI/releases/latest)；未来的版本将只使用 GrazySAI 这个名字。

MIT — 参见 [LICENSE](../../LICENSE)。GrazySAI 是一个独立项目，与 PaintTool SAI 的作者 SYSTEMAX Software Development 没有关联；SAI 和 PaintTool SAI 的名称归其所有者所有。代码是基于对程序观察到的行为和文件格式从零编写的；本仓库中没有 PaintTool SAI 的代码。