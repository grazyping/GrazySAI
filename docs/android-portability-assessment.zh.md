# GrazySAI Android 平台可移植性评估报告

| 项目 | 内容 |
|---|---|
| 评估对象 | `D:\Programming\GrazySAI`，GrazySAI 1.4.11（Cargo workspace） |
| 报告日期 | 2026-12-14 |
| 代码规模 | 65,361 行 Rust，11 个 crate；编辑器 `paint-app` 约 26,904 行 |
| 评估方式 | 静态代码审查、Cargo 依赖/特性核对、上游平台 API 源码核对 |
| 结论 | **核心引擎可移植性高；应用外壳当前不能直接构建为 Android 应用，需要专门的平台层与移动交互层。** |

> 说明：本报告没有在 Android 真机或模拟器上完成构建/运行验证。本机已安装 `aarch64-linux-android` 等 Rust target 和 Android NDK 27/28，但当前环境无法访问 crates.io 缓存中的 eframe/rfd 等依赖，因此没有产出 APK。编译级结论来自 `Cargo.toml`/`Cargo.lock` 和上游 crate 源码；运行级结论标注为“需设备验证”。

---

## 0. 执行摘要

**一句话结论：** GrazySAI 的绘画内核（`paint-core`、`paint-brush`、`paint-formats`、`paint-3d`、`paint-plugin`）几乎不依赖操作系统，Android 移植的主要成本集中在 `paint-app` 这一层：窗口入口、触控笔输入、文件访问、字体、生命周期和桌面式 UI。

按“现状”评估：

| 维度 | 评分（1–5） | 判断 |
|---|---:|---|
| 核心引擎（像素/图层/笔刷/滤镜/动画/木偶） | 5 | 纯 Rust，只有图片编解码依赖；没有 Win32/X11/文件对话框 API |
| 文件格式（sai2/PSD/ORA/.clip/图片） | 4 | 纯 Rust 为主；字体枚举依赖 `fc-list`/`fc-match`，Windows 代码页有 `cfg` |
| 3D 与模型格式 | 4 | 以 CPU 渲染为主，`ufbx` 是 C 库；无桌面窗口依赖 |
| 插件运行时 | 4.5 | Luau/WASM 沙箱，插件不能访问文件/网络；`mlua` 的 C++ 构建是唯一风险 |
| 窗口与 UI 框架 | 2.5 | eframe/egui 0.29 可用，但 Android 官方支持是 eframe 0.30 才加入；UI 是桌面布局 |
| 笔/触摸输入 | 2.5 | 压力可通过触摸 `force` 进来；倾角、旋转、橡皮端、笔侧键、悬停、掌拒全缺 |
| 文件打开/保存 | 1.5 | `rfd` 无 Android 后端；`arboard` 无 Android 实现；没有 SAF/Intent |
| 构建与打包 | 1.5 | 只有 `[[bin]]`，没有 `cdylib`/`android_main`、没有 Android 清单/metadata |
| 生命周期与数据安全 | 2 | 没有暂停保存；Android 后台杀进程会丢未保存内容 |
| 图形与性能 | 3.5 | wgpu 22 的 Vulkan/GLES 可用，有 CPU 回退；ARM 没有 NEON 专用路径 |
| **综合（现状）** | **2.8 / 5** | 不是“改一个 `--target` 就能跑”的移植 |

**阶段判断：**

- **能编译、能启动、能画一笔**：约 1–3 周，前提是先把 `rfd`/`arboard` 摘掉并补上 Android 入口。
- **平板 + 触控笔可日常使用（MVP）**：约 3–5 个月（1 名熟悉 Rust/Android NDK 的开发者），或 2 人约 2–3 个月。必须做文件访问、字体、触控笔输入、暂停保存和移动布局。
- **接近桌面功能完整度、可发布**：约 5–7 个月或更久，主要成本在输入兼容、设备测试和 UI 重做。

**建议目标平台：** Android 平板 + 触控笔（Samsung Galaxy Tab S 系列、Lenovo Tab P11/P12、小米平板等），Android 10+（API 29+），`arm64-v8a`，优先 Vulkan、保留 GLES 回退。不要以“手机 + 手指 + 全功能”作为 v1 目标。

---

## 1. 评估范围、方法与限制

### 1.1 范围

- `crates/paint-core`：17,487 行，像素、tile、图层、混合、笔刷引擎、描边、矢量形状、重采样、动画、木偶。
- `crates/paint-formats`：11,338 行，`.sai2`、PSD/PSB、OpenRaster、Clip Studio、图片格式。
- `crates/paint-app`：26,904 行，egui 编辑器窗口、面板、对话框、输入、设置、文件、更新。
- `crates/paint-3d`：3,985 行，glTF/VRM/OBJ/FBX/PMX/DAE 读取、姿态、CPU 渲染。
- `crates/paint-brush`：1,653 行；`paint-plugin`：758 行；其余为桌面工具/测试工具。

### 1.2 方法

1. 统计 crate、模块、依赖和平台条件编译。
2. 阅读 `Cargo.toml`、`Cargo.lock`、`build.rs`、`.cargo/config.toml` 和 `docs/`。
3. 检查所有 `cfg(windows)`、`cfg(xdg)`、`cfg(unix)`、`extern`、`Command`、`current_exe`、`temp_dir`、`HOME` 用法。
4. 对照上游源码核对：
   - eframe 0.29.1 的 Android 入口支持；
   - rfd 0.17.2 的后端列表；
   - arboard 3.6.1/3.7.0 的平台模块；
   - winit 0.30.13 的 Android 输入与 IME；
   - egui-winit 0.29.1 的触摸和剪贴板处理；
   - wgpu 22.1 的 Android/Vulkan 特性。
5. 给出分级（P0 阻断、P1 高优先、P2 功能缺口）、工作量和路线图。

### 1.3 限制

- 未执行 Android 交叉编译，未在设备上验证 Vulkan、触摸、生命周期和文件权限。
- 未评估具体设备上的帧率、内存峰值和笔延迟；这些必须在 2–3 台目标平板上实测。
- 未评估 Google Play 政策之外的发行渠道差异；文中区分“侧载/F-Droid”和“Play Store”。

### 1.4 评级定义

- **P0（阻断）**：不解决就无法构建或无法启动/无法保存，必须先做。
- **P1（高）**：能启动但目标用户无法正常使用（触控笔、文件、字体、后台保存、布局）。
- **P2（中/低）**：功能缺口或体验问题，可延后或按需关闭。

---

## 2. 仓库结构与平台假设

### 2.1 Crate 一览

| Crate | 行数 | 作用 | Android 判断 |
|---|---:|---|---|
| `paint-core` | 17,487 | 绘画内核、tile、图层、混合、滤镜、动画、木偶 | 可移植；见 4.1 |
| `paint-formats` | 11,338 | `.sai2`/PSD/ORA/Clip/图片读写 | 可移植；字体枚举需改；见 4.2 |
| `paint-app` | 26,904 | egui 编辑器、输入、文件、设置、更新 | 当前不可直接构建；见 4.5/5 |
| `paint-3d` | 3,985 | 3D 模型读取、姿态、CPU 渲染 | 可移植；见 4.3 |
| `paint-brush` | 1,653 | 笔刷参数、SAI 2/PS 笔刷导入 | 可移植 |
| `paint-plugin` | 758 | Luau/WASM 插件 | 可移植；构建风险见 4.4 |
| `paint-studio` | 1,060 | 笔刷/插件工作台（独立程序） | 不在本报告范围；同样依赖 rfd |
| `paint-convert` | 509 | 批处理转换器（独立程序） | 不在范围；同样依赖 rfd |
| `paint-cli` | 408 | 命令行对比/渲染工具 | 可移植，非应用必需 |
| `pen-test` | 1,009 | Windows Ink/WinTab/X11 笔事件记录器 | 仅桌面；非应用必需 |
| `virtual-tablet` | 250 | Linux `/dev/uinput` 虚拟平板 | 仅 Linux；非应用必需 |

### 2.2 平台相关代码分布

| 位置 | 平台耦合 | 对 Android 的影响 |
|---|---|---|
| [`pen.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/pen.rs) | Windows WinTab / X11 XInput 2 | Android 没有这两条路径；走通用 `spawn` 空实现，靠触摸 `force` |
| [`virtual-tablet`](/D:/Programming/GrazySAI/crates/virtual-tablet/src/main.rs) | Linux `uinput` | 不构建、不使用 |
| [`pen-test`](/D:/Programming/GrazySAI/crates/pen-test/src/main.rs) | Win32/X11 窗口 | 不构建、不使用 |
| [`files.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/files.rs) | `rfd` 系统文件对话框 | **Android 无法编译**；见 P0-1 |
| [`clip.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/clip.rs) | `arboard` 系统剪贴板 | **Android 无法编译**；见 P0-2 |
| [`settings.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/settings.rs) | `%APPDATA%`/`XDG_CONFIG_HOME`/`HOME` | Android 没有这些路径；设置/恢复/插件/缩略图全部退化 |
| [`file_viewer.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/file_viewer.rs) | `/`、`HOME`、freedesktop Trash | 根目录不可浏览；无 SAF；删除逻辑退化为直接删除 |
| [`update.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/update.rs) | `curl`、`tar`、`xdg-open`、替换自身 exe | Android 上不可用；自更新必须关闭 |
| [`i18n.rs`](/D:/Programming/GrazySAI/crates/paint-app/src/i18n.rs) | Windows 字体目录、Linux `fc-match`、系统 locale 环境变量 | 中文/日文/韩文 UI 可能显示方块；语言自动选择失效 |
| [`sai2_text.rs`](/D:/Programming/GrazySAI/crates/paint-formats/src/sai2_text.rs) | `fc-list`/`fc-match` | 文本图层找不到字体；已有 `.sai2` 文本可能不显示 |
| [`paint-app/build.rs`](/D:/Programming/GrazySAI/crates/paint-app/build.rs) | 仅 Linux/FreeBSD 设置 `cfg(xdg)` | Android 不设置 `xdg`，代码里已有 `not(any(windows, xdg))` 回退，基本安全 |
| `.cargo/config.toml` | 只配置 Windows gnullvm | Android 不适用，不影响，但也没有 Android 配置 |

### 2.3 已经存在的可移植性设计（加分项）

这个项目并非完全没有考虑非桌面平台，以下设计降低了移植成本：

- `pen::spawn` 在 `not(any(xdg, windows))` 时有空实现，说明输入层有抽象点（[`pen.rs:78`](/D:/Programming/GrazySAI/crates/paint-app/src/pen.rs#L78)）。
- `Clip::paste_pressed` 在无法直接查询键盘时有 egui 回退（[`clip.rs:117`](/D:/Programming/GrazySAI/crates/paint-app/src/clip.rs#L117)）。
- `file_viewer` 是完整的自绘文件浏览器，不依赖系统对话框，可作为 Android 文件 UI 的基础。
- `show_viewport_immediate` 的调用点处理了 `ViewportClass::Embedded`，系统不支持第二窗口时会退化为内嵌窗口（[`main.rs:4603`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L4603)、[`main.rs:9122`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L9122)）。
- `disk_use`/`memory_use` 在非 Windows/非 xdg 时返回空值，不会崩（[`main.rs:13756`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L13756)）。
- 图标、翻译、Phosphor 字体全部 `include_bytes!`/`include_str!` 进二进制，不需要运行时资源目录。
- 核心/格式/3D/插件 crate 没有平台条件编译（除 Windows 代码页/字体枚举）。

---

## 3. 依赖与构建可移植性

### 3.1 关键依赖矩阵

| 依赖 | 版本（lock） | 用途 | Android | 说明 |
|---|---|---|---|---|
| `eframe` | 0.29.1 | 窗口、事件循环、渲染器 | **有条件可用** | Android 官方支持在 0.30；0.29 需用 `event_loop_builder` 手动接入 `AndroidApp` |
| `egui` | 0.29.1 | UI | 可用 | 纯 Rust；触摸/多指在 egui 层有支持 |
| `winit` | 0.30.13 | 窗口/事件 | 可用但受限 | Android 后端只把 `MotionEvent` 转成 `Touch`；无鼠标悬停/右键/中键、无笔类型 |
| `wgpu` | 22.1.0 | Vulkan/GLES 渲染、GPU 合成/滤镜/3D | 可用（Vulkan/GLES） | Android 上 Vulkan 与 GLES 都会编译；egui-wgpu 0.29 默认 `PRIMARY | GL`，无 Vulkan 时可走 GLES |
| `rfd` | 0.17.2 | 系统文件对话框 | **不可用** | 官方只支持 Windows/macOS/Linux&BSD/WASM；Android 无后端实现 |
| `arboard` | 3.6.1 | 系统剪贴板 | **不可用** | `platform/mod.rs` 只有 linux/windows/osx；`Clipboard` 无条件引用 `platform::Clipboard` |
| `x11rb` | 0.13 | X11 XInput 2 | 已排除 | 只在 `cfg(any(linux, freebsd))` 依赖 |
| `windows-sys` | 0.61/0.59 | Windows 代码页/笔测试 | 已排除 | 只在 `cfg(windows)` 依赖 |
| `raw-window-handle` | 0.6 | Windows HWND | 已排除 | 只在 `cfg(windows)` 依赖 |
| `rusqlite` | 0.39（bundled） | CSP 笔刷/`.clip` | 可用（需 NDK） | 自带 SQLite C 源码，用 NDK clang 编译 |
| `mlua` | 0.12（luau, vendored） | Luau 插件 | 可用（有风险） | `luau0-src` 是 C++；需 NDK clang++/libc++ 打包 |
| `ufbx` | 0.11 | FBX | 可用 | C 源码，用 cc 编译 |
| `resvg`/`usvg` | 0.45 | SVG 笔尖/形状 | 可用 | 纯 Rust |
| `zip`/`gif`/`png`/`tiff`/`zune` | — | 格式 | 可用 | 纯 Rust 或已跨平台 |
| `egui_dock` | 0.14 | 可停靠面板 | 可用 | 与 egui 0.29 匹配；Android 上内嵌窗口 |
| `egui-phosphor` | 0.7.3 | 图标字体 | 可用 | 与 egui 0.29 匹配 |

### 3.2 为什么当前不能直接构建

按静态依赖关系，`cargo build --target aarch64-linux-android -p paint-app` 会先遇到两个 **编译级阻断**：

1. **`rfd` 没有 Android 后端**  
   `rfd` 的 `backend.rs` 用 `cfg(target_os = "linux"/"windows"/"macos"/wasm32)` 选择实现；Android 上 `FilePickerDialogImpl`/`FileSaveDialogImpl` 没有任何实现，而 `FileDialog::pick_file` 等方法直接调用这些 trait（[`file_dialog.rs:120-174`](https://docs.rs/rfd/0.17.2/src/rfd/file_dialog.rs.html)）。因此编译会在 trait 未实现处失败。

2. **`arboard` 没有 Android 平台模块**  
   `arboard 3.6.1` 的 `platform/mod.rs` 只声明 `linux`、`windows`、`osx`；`lib.rs` 的 `Clipboard` 结构体无条件包含 `platform::Clipboard`（[`arboard platform/mod.rs`](https://docs.rs/arboard/3.6.1/src/arboard/platform/mod.rs.html)）。Android 上名称解析失败，编译不通过。

注意：`egui-winit` 自己已经对 Android 排除了 `arboard`（其 `clipboard.rs` 使用 `cfg(all(feature = "arboard", not(target_os = "android")))`），所以 eframe 本身能避开这个问题；出错的是 `paint-app` 对 `arboard` 的直接依赖。

除此之外，还有构建结构问题：

- `paint-app` 只有 `[[bin]]`，没有 `[lib]`/`cdylib`。Android 的 `android-activity` 要求共享库导出 `android_main`，纯 bin 无法满足。
- 没有任何 `[package.metadata.android]`、`AndroidManifest.xml`、Gradle 工程或资源/权限配置。
- 没有 Android CI；`tools/` 只有 Linux/Windows/FreeBSD 打包脚本。

### 3.3 eframe 0.29 的 Android 路线

eframe 0.29.1 的 `NativeOptions` 没有 `android_app` 字段（这是 0.30 加入的），但 `event_loop_builder` 钩子已经存在：

```rust
// eframe 0.29 的可行写法（非官方推荐路径）
let options = eframe::NativeOptions {
    event_loop_builder: Some(Box::new(move |builder| {
        builder.with_android_app(app);
    })),
    ..Default::default()
};
```

这来自 eframe 的 Android 支持 PR #5318：官方在 0.30 之前就提供了 `event_loop_builder`，用于把 `AndroidApp` 交给 winit。**0.30 的 changelog 明确写着 “Android support”**，并新增了 `NativeOptions::android_app`。因此：

- **保守方案**：继续用 eframe 0.29，补 `android-native-activity` 特性 + `event_loop_builder` + 自己的 `android_main`。不触发 egui 0.30 的大规模 API 迁移。
- **稳妥方案**：升级到 eframe/egui 0.30+，使用官方 `android_app` 入口；但需要同步升级 `egui_dock`、`egui-phosphor`，并处理 egui 0.30+ 的破坏性 API 变更（以所选版本的 changelog 为准，升级前先跑一遍编译）。`vendor/egui-wgpu` 的补丁也要重新评估。
- **结论**：先做 0.29 的技术验证最省时间；如果 0.29 在 Android 上遇到 eframe 内部问题，再升级。

### 3.4 当前环境已具备的工具链

本机已安装：

- Rust target：`aarch64-linux-android`、`armv7-linux-androideabi`、`i686-linux-android`、`x86_64-linux-android`。
- Android SDK：`D:\Programming\android-sdk`，platform 36、build-tools 35/36。
- NDK：27.0.12077973、28.2.13676358。
- JDK 19、Gradle 8.13（工作区另有）。

因此“工具链”不是主要障碍；主要障碍是依赖、入口、平台服务和交互。

---

## 4. 分层可移植性分析

### 4.1 `paint-core`：高可移植

**结论：可直接用于 Android，几乎不需要平台条件编译。**

证据：

- 依赖只有 `image-webp`、`jpeg-encoder`、`png`、`tiff`、`zune-core`、`zune-jpeg`，都是纯 Rust/跨平台。
- 没有 `std::process`、窗口、文件对话框或剪贴板调用；只有 `temp_dir`/`current_exe` 这类路径 API（见下面的风险）。
- 线程池用 `std::thread::scope` + `available_parallelism()`，Android 可用；但会按设备核心数并行（[`paint-core/src/lib.rs:47`](/D:/Programming/GrazySAI/crates/paint-core/src/lib.rs#L47)）。
- 撤销历史内存预算默认 1 GiB，可通过设置降低；见 9.3。
- 唯一的性能注意点：合成内核只在 `x86_64` 上有 AVX2 专用实现，其他架构走标量循环（[`simd.rs:76-87`](/D:/Programming/GrazySAI/crates/paint-core/src/simd.rs#L76-L87)）。ARM 上不是“不能跑”，而是没有手写 NEON，依赖编译器自动向量化，CPU 合成可能比桌面慢。

**Android 风险：**

- `/tmp` 通常不存在或不可写，而 `history_disk` 用 `std::env::temp_dir()` 做撤销溢出（[`history_disk.rs:48`](/D:/Programming/GrazySAI/crates/paint-core/src/history_disk.rs#L48)）。需要把 `TMPDIR` 指向应用 cache，或改 `history_disk` 接受注入路径。
- 1 GiB 默认历史 + 大画布在手机上容易被系统 OOM killer 终止；平板建议 128–256 MiB。
- 大画布滤镜/重采样会一次性分配整张图（`MAX_FLAT` 2 GiB 路径），低内存设备上应限制。

### 4.2 `paint-formats`：可移植，字体是主要缺口

**结论：格式读写本身可移植；字体枚举和 MP4 导出是平台缺口。**

- `.sai2`、PSD/PSB、OpenRaster、Clip、PNG/JPEG/WebP/TIFF/BMP/TGA/QOI 都是纯 Rust 实现；`rusqlite`（CSP 笔刷）和 `resvg`（SVG）可用 NDK 编译。
- `sai1.rs` 的 ANSI 层名解码在 Windows 用 `MultiByteToWideChar`，Android 走 `from_utf8_lossy`（[`sai1.rs:249-270`](/D:/Programming/GrazySAI/crates/paint-formats/src/sai1.rs#L249-L270)）；对日文旧文件可能不如 Windows 准确，但不阻断。
- **字体**：`font_files()` 在非 Windows 上执行 `fc-list`，`find_font_file` 用 `fc-match`（[`sai2_text.rs:289-345`](/D:/Programming/GrazySAI/crates/paint-formats/src/sai2_text.rs#L289-L345)）。Android 没有 fontconfig 工具，因此：
  - 文本图层的字体列表为空；
  - 已有 `.sai2` 文本图层按名字找不到字体，`fallback()` 也找不到 `sans-serif`；
  - 结果可能是空白或方块，中文文本尤其明显。
  - **修复建议**：用 `fontdb` 扫描 `/system/fonts`、`/product/fonts`、`/system_ext/fonts` 和应用私有字体目录，按 family/postscript 名匹配；这比 `fc-list` 更可移植，也能同时解决 UI 字体。
- **MP4 导出**：`anim_export.rs` 启动外部 `ffmpeg`（[`anim_export.rs:104-119`](/D:/Programming/GrazySAI/crates/paint-formats/src/anim_export.rs#L104-L119)）。Android 没有 `ffmpeg` 可执行文件；GIF/APNG/PNG 帧可用，MP4 应禁用或改用 `MediaCodec`/`MediaMuxer` JNI。

### 4.3 `paint-3d`：可移植

- `gltf`/`tobj`/`roxmltree` 纯 Rust，`ufbx` 是 C（NDK 可编译）。
- 渲染是 CPU 多线程（`available_parallelism`），不依赖桌面 GPU API；GPU 3D 路径在 `paint-app`，有 CPU 回退。
- Android 风险是模型文件来源（SAF）和大模型内存，不是平台 API。

### 4.4 `paint-plugin`：可移植，构建需验证

- 插件是 `.gsplugin`（zip + `plugin.txt` + `main.lua`/`.wasm`），Luau 沙箱禁用文件/网络/系统 API；WASM 用 `wasmi` 解释执行。设计上适合 Android。
- `mlua` 的 `vendored`/Luau 是 C++；NDK 下需要 `clang++`、正确的 `CXX`/`libc++` 链接。`luau0-src` 构建通常可用，但这是整个依赖树里最值得在 CI 里优先验证的编译点。
- 插件目录来自 `settings::dir()`（[`plugins.rs:17-19`](/D:/Programming/GrazySAI/crates/paint-app/src/plugins.rs#L17-L19)）；设置目录修好后即可用。

### 4.5 `paint-app`：主要工作量所在

**结论：这是桌面应用外壳，平台假设最多；需要“平台层 + 移动交互层”两层改造。**

关键事实：

- 26,904 行，`main.rs` 约 15,522 行、820 KB，是单文件巨型模块；改动风险高，但模块边界还算清楚。
- 启动入口是 `fn main()`（[`main.rs:14679`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14679)），没有 `android_main`。
- 启动时先尝试 wgpu，失败后 `Command::new(current_exe)` 重新拉起自己（[`main.rs:14742-14762`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14742-L14762)）。Android 上 `current_exe` 不是可重新执行的 APK 入口，这段逻辑必须禁用。
- 默认窗口 1360×900（[`main.rs:14774`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14774)）；Android 会忽略尺寸，但布局仍按桌面比例算。
- 菜单栏、固定宽度侧栏、底部标签、状态栏都是桌面布局；见第 10 节。
- 多窗口：`show_viewport_immediate` 有 Embedded 回退，因此笔刷库/分离面板在 Android 上会退化为内嵌 egui 窗口，不是阻断，但 900×560 的库窗口在小屏上仍然过大（[`main.rs:4602`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L4602)）。
- 拖放文件：`raw.dropped_files` 只从 winit 的文件拖放事件来（[`main.rs:13983`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L13983)）；Android 没有这个事件，需要 Intent/SAF。
- 更新、外链、自更新、MP4 都假设桌面命令存在；见 6.7。

### 4.6 桌面工具

`paint-studio`、`paint-convert`、`paint-cli`、`pen-test`、`virtual-tablet` 不是 Android 应用必需。若未来要移植工作台/转换器，它们也依赖 `rfd`，需要同样的平台化改造。

---

## 5. P0：构建/启动/数据路径阻断

### P0-1 `rfd` 导致编译失败

**症状：** `paint-app` 无法为 Android 编译。

**证据：**

- `Cargo.toml` 无条件依赖 `rfd = { version = "0.17.2", default-features = false, features = ["xdg-portal"] }`（[`Cargo.toml:17`](/D:/Programming/GrazySAI/crates/paint-app/Cargo.toml#L17)）。
- `files.rs` 在后台线程里调用 `rfd::FileDialog`（[`files.rs:138`](/D:/Programming/GrazySAI/crates/paint-app/src/files.rs#L138)）。
- rfd 0.17.2 官方支持平台只有 Windows、macOS、Linux & BSDs、WASM32；Android 没有 backend。

**修复：**

1. 把 `rfd` 移到 `[target.'cfg(not(target_os = "android"))'.dependencies]`。
2. 在 `files::native()` 中对 Android 返回 `false`（[`files.rs:64`](/D:/Programming/GrazySAI/crates/paint-app/src/files.rs#L64)），让上层直接走内嵌路径输入/文件浏览器。
3. 后续用 SAF（`ACTION_OPEN_DOCUMENT`/`ACTION_CREATE_DOCUMENT`）替代；见 6.1。

### P0-2 `arboard` 导致编译失败

**症状：** 同上。

**证据：**

- `Cargo.toml` 无条件依赖 `arboard`（[`Cargo.toml:18`](/D:/Programming/GrazySAI/crates/paint-app/Cargo.toml#L18)）。
- `clip.rs` 的 `Clip` 结构体直接保存 `arboard::Clipboard`（[`clip.rs:16`](/D:/Programming/GrazySAI/crates/paint-app/src/clip.rs#L16)）。
- arboard 3.6.1 的 `platform/mod.rs` 没有 Android 分支，`lib.rs` 无条件使用 `platform::Clipboard`。

**修复：**

1. Android 上移除 `arboard` 依赖，给 `Clip` 提供 stub：`set_image` 返回 `false`、`get_image` 返回 `None`。
2. 文本剪贴板：egui-winit 在 Android 上已经退化为应用内剪贴板（`egui_winit::clipboard` 对 Android 排除 arboard），所以应用内的复制/粘贴仍可用；系统级文本复制需要 JNI `ClipboardManager`。
3. 图片剪贴板：用 JNI `ClipboardManager` + `ContentResolver` 读取/写入 URI；或 v1 直接关闭图片剪贴板。

### P0-3 没有 `cdylib`/`android_main`

**症状：** 即使依赖修好，APK 也没有入口。

**证据：**

- `paint-app/Cargo.toml` 只有 `[[bin]] name = "GrazySAI"`，没有 `[lib]`/`crate-type`。
- `main.rs` 只有 `fn main()`；eframe 0.29 没有 `NativeOptions::android_app`，需要自己调用 `event_loop_builder.with_android_app`。

**修复（推荐重构）：**

1. 把 `main.rs` 的内容移动为 `src/lib.rs`（或 `src/app.rs`），保留 `PaintApp` 和模块；`crate::` 路径不变。
2. 新增薄的 `src/main.rs`：`fn main() { grazysai::run_desktop(); }`。
3. `Cargo.toml` 增加：
   ```toml
   [lib]
   name = "grazysai"
   crate-type = ["cdylib", "rlib"]
   ```
   并在 eframe 特性中加入 `android-native-activity`（或 `android-game-activity`）；为 `EventLoopBuilderExtAndroid` 增加与 lock 同版本的 `winit` 直接依赖。
4. 在 `lib.rs` 增加 Android 入口（示意）：
   ```rust
   #[cfg(target_os = "android")]
   #[no_mangle]
   fn android_main(app: winit::platform::android::activity::AndroidApp) {
       // 先初始化路径/环境，再启动 eframe
       android_platform::init(&app);
       eframe::run_native(
           "GrazySAI",
           eframe::NativeOptions {
               renderer: eframe::Renderer::Wgpu,
               run_and_return: false,
               event_loop_builder: Some(Box::new(move |b| {
                   use winit::platform::android::EventLoopBuilderExtAndroid;
                   b.with_android_app(app);
               })),
               ..Default::default()
           },
           Box::new(|cc| { /* 与桌面相同的创建逻辑 */ }),
       )
   }
   ```
5. Android 上不要走“wgpu 失败后重新 spawn 自己”的路径；见 P0-5。

### P0-4 设置/临时/主目录路径在 Android 上不可用

**症状：** 应用能启动，但设置不保存、自动恢复不工作、插件/笔刷库/缩略图/录制全部失效；撤销历史不能落盘。

**证据：**

- `settings::dir()` 依次看 `PAINT_SETTINGS`、`PAINT_VIRTUAL_PEN`、`APPDATA`、`XDG_CONFIG_HOME`、`HOME/.config`（[`settings.rs:39-62`](/D:/Programming/GrazySAI/crates/paint-app/src/settings.rs#L39-L62)）。
- Android 应用通常没有 `APPDATA`/`XDG_CONFIG_HOME`；`HOME` 可能未设置或为 `/`，导致 `/.config/GrazySAI` 不可写。`dir()` 仍可能返回 `Some`，后续写入静默失败。
- `history_disk` 使用 `std::env::temp_dir()/GrazySAI-history`（[`history_disk.rs:48`](/D:/Programming/GrazySAI/crates/paint-core/src/history_disk.rs#L48)），Android 的 `/tmp` 通常不存在或不可写。
- `file_viewer::home()` 用 `HOME`（[`file_viewer.rs:841-843`](/D:/Programming/GrazySAI/crates/paint-app/src/file_viewer.rs#L841-L843)）。
- 恢复/录制/缩略图/插件/笔刷库都挂在 `settings::dir()` 下。

**修复：**

在 `android_main` 的最早阶段设置：

```rust
let files = app.internal_data_path().unwrap();      // /data/user/0/<pkg>/files
let cache = app.internal_data_path().unwrap().join("cache"); // 或 app.internal_data_path 的 cache 变体
std::fs::create_dir_all(&files).ok();
std::fs::create_dir_all(&cache).ok();
std::env::set_var("PAINT_SETTINGS", files.join("GrazySAI/settings.txt"));
std::env::set_var("HOME", &files);
std::env::set_var("TMPDIR", &cache);
```

（Rust 2021 下 `set_var` 仍是安全 API；若升级到 edition 2024，需要 `unsafe` 或改成显式路径注入。）

更好的做法是引入 `platform::paths()`，不依赖环境变量；但环境变量是最小改动，可先用于技术验证。

### P0-5 启动器/渲染器回退逻辑不适用于 Android

**症状：** 应用在 wgpu 初始化失败时不会正确回退，可能黑屏/崩溃/重启失败。

**证据：**

- 非 Windows 默认选择 wgpu（[`main.rs:14722`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14722)）。
- wgpu 失败时保存 `renderer=glow`，然后 `Command::new(current_exe).spawn()` 重新启动（[`main.rs:14742-14762`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14742-L14762)）。Android 上 `current_exe` 不是可执行入口；而且 winit 事件循环通常不能在同一进程里重建两次。
- wgpu 22 在 Android 上同时编译 Vulkan 和 GLES；egui-wgpu 0.29 默认后端集合是 `PRIMARY | GL`，所以没有 Vulkan 时还有 GLES 可用。但 GLES 是否可用取决于 EGL/驱动，且当前回退链路是“重启进程”，仍需改。

**修复：**

- Android 上启动前做一次 `wgpu::Instance` 适配器探测，或直接读取设备能力；失败时在同一进程内选择 `Renderer::Glow`，不要 spawn。
- 或者 v1 固定 `Renderer::Wgpu`，在支持的设备上发布；Vulkan/GLES 都不可用时明确提示。
- 增加 `PAINT_RENDERER=glow` 的 Android 启动参数/设置项。
- Android 上 wgpu 的 GLES 已经由 target 条件启用；用 `WGPU_BACKEND=gl` 可强制验证 GLES 路径，不需要额外打开 `webgl` 特性。

### P0-6 没有 Android 清单/打包配置

**症状：** 没有 APK；即使编译出 `.so` 也不知道怎么装。

**证据：**

- 没有 `AndroidManifest.xml`、Gradle 工程、`[package.metadata.android]`、ABI/权限/Activity 配置。
- `paint-app` 是 bin，不是 cdylib；没有 `android:hasCode`/`NativeActivity`/`GameActivity` 配置。

**修复：** 见第 11 节。

---

## 6. P1：目标用户无法正常使用的问题

### 6.1 文件打开/保存：SAF 与 Intent

**现状：**

- 桌面用 `rfd`；Android 上即使把 `rfd` 摘掉，`files.rs` 的 `Pending` 也没有 Android 实现。
- 内嵌 `file_viewer` 可以浏览路径，但依赖 `HOME`/`/`，而且只能访问应用有权限的路径。
- 保存走 `paint_core::io::write_atomic`，是普通 `std::fs` 路径写；不支持 `content://` URI。
- 打开 `.sai2` 的入口是 `std::env::args()`（[`main.rs:14709`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14709)）；Android 从文件管理器“打开方式”启动时，路径在 Intent 里，不在 argv。
- 没有 `ACTION_VIEW`/`ACTION_SEND` 的 intent filter，也没有 `onNewIntent`。

**Android 的三种可选路径：**

| 方案 | 优点 | 缺点 | 适用 |
|---|---|---|---|
| A. 应用私有目录 + 分享/导入 | 无需权限、最安全、实现快 | 用户不能直接用文件管理器整理；需要通过分享/导入 | v1 MVP、Play Store |
| B. SAF（`ACTION_OPEN_DOCUMENT`/`ACTION_CREATE_DOCUMENT`） | 符合 Android 规范、可访问用户选择的位置 | 需要 JNI/Kotlin；每次打开要把 `content://` 复制到 cache，保存要写回 URI；路径式代码要加一层抽象 | 正式产品 |
| C. `MANAGE_EXTERNAL_STORAGE` + 现有路径代码 | 改动最小，`file_viewer` 几乎可直接用 | Play Store 政策限制；Android 11+ 仍不能访问 `/Android/data`；需要运行时授权 | GitHub/F-Droid 侧载 |

**推荐：** v1 用 A/B 混合（应用内“作品库”目录 + SAF 导入/导出 + 分享），不要一开始就申请 All Files Access。若时间极紧、只做侧载演示，可以先上 C。

**实现要点：**

- Kotlin/Java 侧：
  - `ACTION_OPEN_DOCUMENT` 选择文件，`ContentResolver.openInputStream` 复制到 `cacheDir/import/`，把真实路径交给 Rust。
  - `ACTION_CREATE_DOCUMENT` 选择目标，Rust 先写到 `cacheDir/export/`，Kotlin 再复制到 URI。
  - `ACTION_SEND`/`ACTION_VIEW` 的 intent filter + `onNewIntent`。
- Rust 侧：加一个 `platform::files` trait，桌面用 `rfd`，Android 用 JNI 回调；不要直接在核心格式层引入 URI。
- 应用私有目录：`internal_data_path()`（不可被其他应用访问）或 `external_data_path()`（用户可通过 USB 访问，但 Android 11+ 文件管理器对 `Android/data` 有限制）。

### 6.2 触控笔/触摸输入

**现状数据流：**

```text
Android MotionEvent
  → winit Android 后端：只生成 Touch { location, phase, force }
  → egui-winit：生成 egui::Event::Touch，并把第一根手指模拟成 PointerButton/Moved
  → paint-app：读取 Touch.force 存入 touch_force；pressure() 使用它
```

**已经可用的：**

- **压力**：winit 把 `MotionEvent.getPressure()` 作为 `Force::Normalized` 传出，egui-winit 转成 `Event::Touch.force`，应用在 `pressure()` 中把它当作笔压（[`main.rs:6078-6081`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L6078-L6081)、[`main.rs:11341-11353`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L11341-L11353)）。S Pen/主动笔通常能给出 0..1 的压感，**这是 Android 上唯一“开箱可用”的笔能力**。
- **单指绘画**：egui-winit 会把第一根手指模拟成鼠标左键，画布能开始/结束笔画。
- **长按**：egui 的 `InputOptions` 支持“按住不动 0.8 秒 = 次级点击”，因此上下文菜单理论上可用；但画布在触摸按下时已经开始了笔画，长按可能同时画一个点。
- **双指缩放**：egui 0.29 的 `InputState::zoom_delta()` 支持多点触控；应用在画布中调用了 `i.zoom_delta()`（[`main.rs:11308`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L11308)），所以理论上可以捏合缩放。但应用没有“第二根手指按下就取消当前笔画”的状态机，需设备验证并修正。

**缺失的：**

| 能力 | 桌面来源 | Android 事实 | 影响 |
|---|---|---|---|
| 笔倾角/方位 | WinTab `DVC_ORIENTATION`、XInput `Abs Tilt X/Y` | winit 只传 `Touch.force`，不传 tilt | 依赖倾角的笔刷动态、倾斜阴影等失效 |
| 笔旋转 | WinTab twist、XInput `Abs Rotation` | 同上 | 旋转类动态失效 |
| 橡皮端 | WinTab `TPS_INVERT`、XInput 设备名 | winit 不暴露 `MotionEvent.getToolType()` | 反向笔尖不能当橡皮 |
| 笔侧键 | 中间/右键映射 | winit 不暴露 `getButtonState()` | 笔侧键无法映射 |
| 悬停 | 鼠标/笔 hover | winit Android 不处理 `ACTION_HOVER_MOVE` | 笔尖未接触时不显示笔刷圆圈/预览 |
| 掌拒 | 驱动/系统 | winit 不区分 `TOOL_TYPE_FINGER`/`STYLUS` | 手掌/手指会画线；Samsung 的系统掌拒不一定覆盖第三方应用 |
| 双指平移 | 鼠标中键/空格/手形工具 | 应用只读 `scroll`/`middle`/`space`，不读多点平移 | 触屏上只能先切“手形”工具 |
| 鼠标右键/中键 | winit MouseInput | winit Android 后端把 MotionEvent 只映射为 Touch，没有鼠标事件 | 侧键、右键菜单依赖长按 |

**结论：** 压力够“能画”，但不够“像 SAI”。如果目标用户是 S Pen/主动笔用户，**必须补 Android 原生输入层**，否则只能算“手指画图 Demo”。

**推荐实现（按成本从低到高）：**

1. **先做应用层手势状态机**（1–2 周）：
   - 用 `i.multi_touch()` 判断 ≥2 指，第二指按下时取消/回滚当前笔画；
   - 双指平移/缩放；
   - 长按不画点（延迟 150–250 ms 再落笔，或笔/手指区分后再定）。
2. **用 JNI 读取 `MotionEvent` 扩展轴**（2–4 周）：
   - 在 Kotlin 自定义 `View`/`NativeActivity` 子类里读 `getToolType()`、`getAxisValue(AXIS_TILT)`、`getOrientation()`、`getButtonState()`、`getActionMasked()`；
   - 通过 JNI 把 `(tool, pressure, tilt, orientation, buttons, hover)` 写入一个线程安全队列；
   - Rust 在每帧 `raw_input_hook` 中读取并注入 `egui::Event::Touch`/自定义事件，同时屏蔽 winit 的重复触摸（或只使用自己的事件）。
3. **Fork/patch winit + egui-winit**（4–6 周）：
   - 在 winit Android 后端新增 `WindowEvent::Stylus` 或在 `Touch` 中加 tool/tilt/buttons 字段；
   - egui-winit 透传到 egui 自定义事件；
   - 这是最干净的长期方案，但要维护 fork，升级 winit 时需重新合并。
4. **GameActivity/GameTextInput**：如果后续要认真做文本输入，GameActivity 比 NativeActivity 更合适；但 winit 目前仍不消费 GameTextInput 的文本事件，需要一起改。

### 6.3 文本输入、IME 与文本图层

**现状：**

- 画布/图层名/搜索/文本工具共约 29 处 `TextEdit`（`main.rs`、`file_viewer.rs`、`customize.rs` 等）。
- egui-winit 0.29 能处理 `WindowEvent::Ime`，但从 winit 0.30.13 的 Android 后端源码看，**它没有发出 `WindowEvent::Ime`**；它只处理 `InputEvent::MotionEvent` 和 `InputEvent::KeyEvent`。
- winit 的 Android `set_ime_allowed(true)` 会调用 `show_soft_input(true)`（[winit android/mod.rs](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/android/mod.rs)），但 `set_ime_cursor_area` 是空实现，软键盘可能挡住输入框；且已知在部分 Android 版本上 `showSoftInput` 可能不生效（[winit #4126](https://github.com/rust-windowing/winit/issues/4126)）。
- 中文/日文/韩文输入法通常通过 `InputConnection.commitText` 提交，而不是 `KeyEvent`；winit 没有消费这条路径，所以 **CJK 输入基本不可用**。英文软键盘是否可用取决于输入法是否发 `KeyEvent`，需要实测。
- 文本图层渲染还叠加了 4.2 的字体问题：即使能输入，也可能显示方块。

**这对中文用户是硬伤：** 图层重命名、画布命名、文本图层、命令搜索、设置里的路径输入都依赖软键盘。

**修复建议：**

- 短期：v1 明确“文本输入仅支持硬件键盘/英文软键盘”，把文本图层标记为实验功能；或提供一个简单的应用内 ASCII 输入面板。
- 中期：用 Kotlin `EditText` 弹出系统输入法，提交后把字符串回传 Rust（JNI）。这比修 winit IME 快，但 UI 会短暂离开 egui。
- 长期：patch winit/egui-winit，接入 `InputConnection` 的 `setComposingText`/`commitText`，映射到 `egui::Event::Ime`；或者改用 GameActivity + GameTextInput。
- 字体：见 4.2 的 `fontdb` 方案。

### 6.4 字体与中文界面

**现状：**

- `i18n::install_fonts` 只加载 egui 默认字体 + Phosphor；CJK 字体在 `cjk_font()` 中按 Windows 字体目录或 Linux `/usr/share/fonts/...` 查找，最后用 `fc-match`（[`i18n.rs:181-211`](/D:/Programming/GrazySAI/crates/paint-app/src/i18n.rs#L181-L211)）。
- Android 没有 fontconfig，`/usr/share/fonts` 不存在，`WINDIR` 不存在；因此中文/日文/韩文 UI 会显示为方块（tofu）。
- 语言自动选择读 `LC_ALL`/`LANG` 等环境变量（[`i18n.rs:110-116`](/D:/Programming/GrazySAI/crates/paint-app/src/i18n.rs#L110-L116)）；Android 应用进程通常没有这些变量，默认会落到英文。
- 文本图层的字体枚举同样依赖 `fc-list`（见 4.2）。

**修复建议：**

1. 在 `i18n::cjk_font` 增加 Android 分支，扫描：
   - `/system/fonts/NotoSansCJK-Regular.ttc`（注意 TTC 的 SC/TC/JP/KR index）
   - `/system/fonts/NotoSansSC-Regular.otf`
   - `/system/fonts/DroidSansFallback.ttf`
   - `/product/fonts/...`、`/system_ext/fonts/...`（OEM 差异）
2. 更稳妥：引入 `fontdb`，扫描上述目录，按 family 名查找；同一套逻辑复用到 `sai2_text`，替换 `fc-list`/`fc-match`。
3. 若设备没有合适 CJK 字体，随 APK 打包一个 Noto Sans SC 子集（注意 OFL 许可和 10–20 MB 体积）；或提供“界面字体”设置。
4. 语言自动选择：从 `AndroidApp` 的 `Configuration` 或 JNI `Locale.getDefault()` 读取；不要依赖 `LANG`。
5. 注意：`egui` 默认字体不包含 CJK，必须显式 `FontData` 加载，不能只靠 `fontdb` 查到名字。

### 6.5 生命周期与数据安全

**现状：**

- 自动恢复按时间间隔在 `update()` 中执行（`recovery_min` 默认 3 分钟）；应用进入后台后 winit 停止渲染，计时器不再推进。
- 没有实现 `onPause`/`onStop`/`Suspended` 的保存逻辑；`on_exit` 只在正常退出时调用（[`main.rs:13865`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L13865)）。
- Android 低内存时可直接杀进程，`on_exit` 不保证执行；未保存内容会丢。
- 返回键：winit 将 Android Back 映射为 `BrowserBack`（[winit keycodes.rs](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/android/keycodes.rs)），应用没有处理；可能直接结束 Activity 而不提示保存。

**修复建议：**

- 在 Kotlin `onPause`/`onStop` 中调用 Rust 的“保存恢复快照”函数（JNI），或设置一个原子标志，让下一帧立即执行恢复保存。
- 在 `update()` 中检测 `ctx.input(|i| i.viewport().focused)` 从 true 变 false，立即保存恢复。
- 对返回键：拦截 `BrowserBack`，弹出“保存/放弃/取消”；或使用 Kotlin `OnBackPressedDispatcher`。
- 降低自动恢复间隔（移动端 30–60 秒），使用应用私有目录；恢复文件写入必须原子（现有 `write_atomic` 可用）。
- 处理 `Suspended`/`Resumed`：释放/重建 GPU 资源时确保不丢文档；eframe 会处理 surface，但应用侧的大纹理缓存需要清理。

### 6.6 剪贴板与系统集成

- 文本：egui-winit 的 Android 回退是应用内剪贴板，**不是系统剪贴板**；`Ctrl+C/V` 在应用内可用，跨应用不行。
- 图片：`arboard` 不可用；`Clip::get_image` 在 Android 上应为空。
- 修复：JNI `ClipboardManager` 处理文本；图片用 `ContentResolver`/`ClipData`；或 v1 只保留应用内文本剪贴板。
- 外链（`update::open_url`）在 Android 上调用 `xdg-open` 会失败（[`update.rs:104-118`](/D:/Programming/GrazySAI/crates/paint-app/src/update.rs#L104-L118)）；应改为 `Intent.ACTION_VIEW`。

### 6.7 更新、MP4 与桌面命令

| 功能 | 现状 | Android 结果 | 建议 |
|---|---|---|---|
| 自更新 | `curl` 下载、`tar` 解压、替换自身 exe（[`update.rs:136-140`](/D:/Programming/GrazySAI/crates/paint-app/src/update.rs#L136-L140)、[`update.rs:336`](/D:/Programming/GrazySAI/crates/paint-app/src/update.rs#L336)） | 无 `curl`；APK 不能自我替换 | Android 关闭自更新；用应用商店/F-Droid/GitHub APK |
| 检查更新 | 每次启动 `curl` GitHub API | 失败提示/无意义请求 | Android 默认关闭 `check_updates` |
| 打开链接 | `xdg-open` | 失败 | JNI `ACTION_VIEW` |
| MP4 导出 | 外部 `ffmpeg` | 无 ffmpeg | 禁用 MP4 或 `MediaCodec` |
| 拖放打开 | winit `DroppedFile` | 无事件 | SAF/Intent |
| 文件关联 | 无 | 无 | manifest intent filter + `onNewIntent` |

### 6.8 UI/UX：桌面布局与触控目标

**量化现状：**

- 界面字体 12 pt，按钮内边距 4×1，`interact_size` 18×18（[`sai_ui.rs:80-92`](/D:/Programming/GrazySAI/crates/paint-app/src/sai_ui.rs#L80-L92)）。Android 推荐的触控目标是 48×48 dp；18 dp 只有约 37%。
- 非 dock 布局：图层/导航栏固定 186 dp，颜色/工具固定 236 dp（[`main.rs:14564-14567`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14564-L14567)）；合计 422 dp。
- dock 布局按 1400 px 的 20%/14% 分栏（[`dock.rs:46-48`](/D:/Programming/GrazySAI/crates/paint-app/src/dock.rs#L46-L48)）。
- 默认窗口 1360×900；菜单栏是单行 `egui::menu::bar`，没有换行（[`main.rs:8084`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L8084)）。
- `ui_scale` 可 1.0–2.0（[`main.rs:2296-2297`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L2296-L2297)），但它是 `ctx.set_zoom_factor`，会缩小逻辑可用面积：  
  - 800 dp 宽平板 + 2× UI = 400 逻辑点；186+236=422 点，画布宽度为负；
  - 1280 dp 宽平板 + 2× UI = 640 点，画布只剩 218 点。
- Android 15（target 35）默认 edge-to-edge；当前没有读取系统栏/输入法 insets，顶部菜单和底部状态栏可能被状态栏/手势条/keyboard 遮挡。需要 Kotlin 读取 `WindowInsets` 并给 egui 面板加边距，或针对 Android 使用非 edge-to-edge 主题（后者只是权宜）。
- 因此**不能只靠放大 UI 解决触控**，必须做移动布局。

**建议的平板布局（v1）：**

- 画布全屏；顶部只留一个紧凑菜单/命令按钮；底部或右侧放可收起的工具条（笔刷、颜色、图层、撤销/重做）。
- 图层/颜色/工具改为抽屉/底部面板，而不是固定侧栏；默认隐藏，点按展开。
- 菜单改为“汉堡菜单 + 搜索”，不要一行塞 10 个菜单。
- `interact_size` 至少 44–48 dp；字体 14–16 dp；滑杆加宽。
- 双指平移/缩放；单指绘画；长按出上下文菜单；返回键保存提示。
- 大屏横屏默认；竖屏至少保证画布可用；不要首版支持手机竖屏全功能。
- `ui_scale` 只在 1.0–1.3 范围用于微调，不作为主要适配手段。

**结论：** 手机（< 7 英寸、360–430 dp 宽）不适合当前 UI；7–13 英寸平板横屏可行，但仍需重做面板布局。

### 6.9 P2：可以延后或直接关闭的功能

这些不是 v1 的阻断项，但需要在 Android 构建里明确关闭或标注“暂不支持”：

- 自更新/启动时更新检查（改为商店/F-Droid 更新）。
- MP4 导出（保留 GIF/APNG/PNG 帧）。
- 文件拖放打开（改用 SAF/Intent）。
- 多窗口/分离面板（当前会退化为内嵌窗口，可保留）。
- 3D 大模型、PSD/PSB 大文件、CPS 笔刷导入等重内存功能（按设备限制或延后）。
- `paint-studio`、`paint-convert`、`paint-cli`、`pen-test`、`virtual-tablet`（不属于 Android 应用）。
- 虚拟平板/虚拟笔测试参数（Android 上保留 `PAINT_VIRTUAL_PEN` 可能反而有助于自动化测试，但不是用户功能）。

---

## 7. 输入能力矩阵（桌面 vs Android 现状）

| 能力 | 桌面（Windows/Linux） | Android 现状 | 目标 |
|---|---|---|---|
| 笔压 | Windows Ink / WinTab / XInput 2 | Touch.force 可用 | 保留；标定曲线 |
| 倾角/方位 | WinTab/XInput | 无 | 需 MotionEvent AXIS_TILT/JNI 或 winit patch |
| 笔旋转 | WinTab twist/XInput rotation | 无 | 需 JNI/winit patch |
| 橡皮端 | WinTab/XInput 设备名 | 无 | 需 `getToolType()` |
| 笔侧键 | 中键/右键映射 | 无 | 需 `getButtonState()` |
| 悬停 | 鼠标/笔 hover | 无 | 需 `ACTION_HOVER_MOVE` |
| 掌拒 | 驱动/系统 | 无（依赖 OEM） | 按 tool type 过滤 |
| 单指绘画 | 鼠标左键 | 可用（触摸模拟） | 可用，但需与手势区分 |
| 双指缩放 | Ctrl+滚轮/触控板 | egui 多点 `zoom_delta` 理论可用，未验证；会与绘画冲突 | 加手势状态机 |
| 双指平移 | 中键/空格/手形 | 无 | 用 `multi_touch().translation_delta` |
| 长按菜单 | 右键 | egui 长按 = 次级点击，但会先落笔 | 延迟落笔/笔类型区分 |
| 软键盘文本 | 系统 IME | 无 Ime 事件；CJK 基本不可用 | JNI EditText 或 patch winit |
| 键盘快捷键 | 完整 | 仅硬件键盘；软键盘不完整 | 保留；移动端补按钮 |
| 返回键 | 无 | `BrowserBack` 未处理 | 拦截并提示保存 |

---

## 8. 文件与数据路径专题

### 8.1 应用依赖的路径

| 用途 | 代码位置 | Android 可用路径 | 备注 |
|---|---|---|---|
| 设置 | `settings::dir()` | `<files>/GrazySAI/settings.txt` | 用 `PAINT_SETTINGS` 注入 |
| 撤销溢出 | `history_disk::dir()` | `<cache>/GrazySAI-history` | 注入 `TMPDIR` |
| 恢复快照 | `recovery.rs` | `<files>/GrazySAI/recovery...` | 需在暂停时保存 |
| 录制 | `recording.rs` | `<files>/GrazySAI/recordings` | 未保存时 |
| 缩略图 | `file_viewer::cache_dir()` | `<files>/GrazySAI/thumbnails` | 可清理 |
| 插件 | `plugins::dir()` | `<files>/GrazySAI/plugins` | `.gsplugin` |
| 笔刷库 | `library` | `<files>/GrazySAI/...` | 资源 |
| 笔刷纹理/笔尖 | `paint_core::paper::user_dir` | `<files>/GrazySAI/brushtex` 等 | 从设置目录来 |
| 文件浏览器起点 | `file_viewer::home()` | `<files>` 或 `/storage/emulated/0` | 需权限 |
| 回收站 | `file_viewer::delete` | 无（`cfg(xdg)` 才有 Trash） | Android 直接删除，需确认 |
| 更新临时文件 | `update.rs` | 不适用 | 关闭更新 |
| 崩溃日志 | `main` panic hook | `<files>/GrazySAI/crash.log` | 需设置目录 |

### 8.2 存储访问方案对比

| 方案 | 权限 | 能访问 | 代码改动 | 发行限制 |
|---|---|---|---|---|
| 应用私有目录 | 无 | `<files>`/`<cache>` | 最小 | 用户不易直接管理 |
| `external_data_path()` | 无 | `/sdcard/Android/data/<pkg>/files` | 小 | Android 11+ 文件管理器限制 |
| SAF | 无 | 用户选择的目录/文件 | 中（JNI） | 无 |
| `MANAGE_EXTERNAL_STORAGE` | 运行时“所有文件访问” | 共享存储大部分 | 小 | Play Store 严格限制 |
| MediaStore | `READ_MEDIA_IMAGES` | 图片/视频集合 | 中 | 只适合图片，不适合 `.sai2` |

**推荐：**

- **v1（侧载/F-Droid）**：应用私有目录 + SAF 导入/导出 + 分享；必要时提供“所有文件访问”开关作为高级选项。
- **Play Store**：只用 SAF/MediaStore；不要申请 All Files Access。
- **不要**把 `.sai2` 直接保存到 `content://`；先写临时文件，再由 Kotlin 复制。

### 8.3 Intent 集成

- 打开：`ACTION_VIEW` + MIME（`.sai2` 没有标准 MIME；可用 `application/octet-stream` 或自定义 `application/x-grazysai`），`onNewIntent` 读取 `content://`，复制到 cache 后 `open(path)`。
- 分享：`ACTION_SEND` + `FileProvider` 或 MediaStore；导出 PNG/PSD 时最有用。
- 保存：`ACTION_CREATE_DOCUMENT`，返回 URI，Rust 写 cache，Kotlin 复制。
- 注意 `launchMode="singleTask"`，避免打开多个 Activity 实例；处理 `onNewIntent`。

### 8.4 原子写入与文件锁

- `paint_core::io::write_atomic` 用同目录临时文件 + `sync_all` + `rename`（[`io.rs:30-49`](/D:/Programming/GrazySAI/crates/paint-core/src/io.rs#L30-L49)）。Android 的 FUSE/MediaProvider 上一般可用，但 `sync_all` 可能较慢。
- `recovery` 用 `File::try_lock` 防止多实例（[`recovery.rs:43-58`](/D:/Programming/GrazySAI/crates/paint-app/src/recovery.rs#L43-L58)）；Android 上 `flock` 可用，但要确认多 Activity 实例不会破坏。
- 保存到 SAF 时不要在 URI 上直接 `rename`；先写应用私有临时文件，再复制。

---

## 9. 图形、性能与打包

### 9.1 渲染后端

- `paint-app` 同时启用 `glow` 和 `wgpu`（[`Cargo.toml:16`](/D:/Programming/GrazySAI/crates/paint-app/Cargo.toml#L16)）。
- 非 Windows 默认 wgpu；Windows 默认 glow（[`main.rs:14722`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14722)）。
- wgpu 22.1 默认启用 `dx12`/`metal`/`webgpu`/`wgsl`；在 Windows/Linux/Android 上，Vulkan 和 GLES 后端由 target 条件编译默认启用（wgpu 22 的 `Cargo.toml` 注释明确写了这一点）。egui-wgpu 0.29 的默认 `supported_backends` 是 `PRIMARY | GL`（[`vendor/egui-wgpu/src/lib.rs:290-292`](/D:/Programming/GrazySAI/vendor/egui-wgpu/src/lib.rs#L290-L292)），所以默认有 GLES 回退，不是只有 Vulkan。
- 自定义 GPU 路径：
  - `gpu_composite` 用 compute shader + storage buffer，检查 `max_storage_buffers_per_shader_stage`、纹理尺寸，失败返回 `None` 走 CPU（[`gpu_composite.rs:170-180`](/D:/Programming/GrazySAI/crates/paint-app/src/gpu_composite.rs#L170-L180)）。
  - `gpu_filter` 用 `Rgba32Float` storage texture + `rgba32float` 写入；检查 `max_storage_textures_per_shader_stage`，并用 error scope 回退（[`gpu_filter.rs:164-176`](/D:/Programming/GrazySAI/crates/paint-app/src/gpu_filter.rs#L164-L176)）。
  - `gpu_3d` 使用深度/顶点缓冲，检查纹理尺寸。
- 移动 GPU（Adreno/Mali）对 32 位浮点 storage image、storage buffer 数量、workgroup 大小支持不一；这些检查是好的，但仍需在目标设备上验证“不回退到 CPU 后卡顿”。

### 9.2 ARM 性能

- 合成内核只有 `x86_64` AVX2 专用实现，其他架构走标量（[`simd.rs:76-87`](/D:/Programming/GrazySAI/crates/paint-core/src/simd.rs#L76-L87)）。
- 滤镜、重采样、混合大量使用 `std::thread::scope`，Android 上会按核心数并行；big.LITTLE 上可能需要把线程数限制在 4–6，避免小核拖慢。
- 4K 画布 + 多图层 + 100 步撤销在平板上会很吃内存；GPU 合成能缓解显示，但保存/滤镜仍走 CPU。
- 建议在目标设备上先测：
  - 4K 画布 10 层，画一笔的帧时间；
  - 高斯模糊 50 px；
  - 保存 PSD/SAI2；
  - 100 步撤销后内存。

### 9.3 内存与历史

- 撤销历史 RAM 默认 1 GiB（`Options::default` 的 `history_mb: 1024`，[`main.rs:714`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L714)），并按设置写入 `history_disk`（[`main.rs:2344`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L2344)）。
- Android 上建议：
  - 平板默认 128–256 MiB；
  - 磁盘溢出改到 cache 目录；
  - 画布上限按设备内存动态限制（例如 8K 而不是 30K）；
  - 在 `onTrimMemory`/`Suspended` 时清理缓存和预览纹理。
- `largeHeap="true"` 可作为 v1 权宜，但不是长期方案。

### 9.4 16 KB 页、ABI 与 NDK

- Android 15 开始支持 16 KB 页；Google Play 对 targetSdk 35+ 的新应用/更新有 16 KB 兼容要求。NDK r27+ 支持，r28 默认 16 KB；本机有 NDK 27/28，建议用 28。
- ABI：`arm64-v8a` 必选；`armeabi-v7a` 可选（老平板）；`x86_64` 用于模拟器。
- 32 位设备/模拟器可能内存不足；至少保证 arm64 真机。

### 9.5 依赖构建风险

| 依赖 | 风险 | 验证方式 |
|---|---|---|
| `rusqlite` bundled | NDK clang 编译 SQLite，通常 OK | `cargo ndk -t arm64-v8a build -p paint-app` |
| `ufbx` | C，通常 OK | 同上 |
| `mlua`/`luau0-src` | C++、libc++ 链接 | 先单独构建 `paint-plugin` |
| `resvg`/`usvg` | 纯 Rust，可能较慢 | 同上 |
| `wgpu`/`naga` | 纯 Rust，编译量大 | 同上 |
| `eframe`/`glutin` | Glow 回退需要 EGL；wgpu 的 GLES 也依赖 EGL | 在无 Vulkan 模拟器上测 `WGPU_BACKEND=gl` |

---

## 10. 构建与打包方案

### 10.1 推荐方案：Gradle + `cargo-ndk`

适合需要 Kotlin/JNI（SAF、剪贴板、生命周期、Intent）的正式产品。

```text
android/
  app/
    build.gradle.kts
    src/main/AndroidManifest.xml
    src/main/java/io/github/grazyping/grazysai/MainActivity.kt
    src/main/jniLibs/arm64-v8a/libgrazysai.so   # cargo ndk 产物
```

```bash
rustup target add aarch64-linux-android
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release -p paint-app
cd android && ./gradlew assembleRelease
```

Activity 选择：

- **NativeActivity**：`android:hasCode="false"`，`android:name="android.app.NativeActivity"`，`meta-data android:name="android.app.lib_name" android:value="grazysai"`。最省事，但文本输入/生命周期回调弱。
- **GameActivity**：适合游戏/输入，文本输入 API 更完整，但需要 GameActivity 依赖；winit 的 `android-game-activity` 特性可用。
- **自定义 Activity**：继承 NativeActivity/GameActivity，`hasCode="true"`，在 Kotlin 里做 JNI、SAF、权限、`onPause`、`onNewIntent`、返回键。**正式产品推荐这个。**

### 10.2 快速验证：`cargo-apk` / `xbuild`

如果只是 1–2 周技术验证，可以用 `cargo-apk` 或 `xbuild`：

```bash
cargo install cargo-apk
.\scripts\build-android.ps1 --release
# 或手动:
cargo --config 'patch.crates-io.winit.path="vendor/winit"' apk build -p paint-app --lib
```

注意：

- cargo-apk 对 workspace bin/lib、NDK 版本、libc++ 打包有一些历史坑；正式项目仍建议 Gradle。
- 需要在 `paint-app/Cargo.toml` 加 `[package.metadata.android]`（package name、min/target SDK、icon、activity）。
- 0.29 的 eframe 需要手动 `android_main` + `event_loop_builder`；0.30 可直接用 `android_app` 字段。
- `vendor/winit` 的 Android 输入补丁只在 `scripts/build-android.ps1` 中启用；普通 desktop 的 `cargo build` 不加载它。

### 10.3 Manifest 草稿

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="io.github.grazyping.grazysai">

  <uses-sdk android:minSdkVersion="29" android:targetSdkVersion="35" />

  <!-- 可选：只在需要自更新/外链时；Android 版建议关闭更新检查 -->
  <uses-permission android:name="android.permission.INTERNET" />

  <!-- SAF 方案不需要存储权限；All Files 方案才需要 -->
  <!-- <uses-permission android:name="android.permission.MANAGE_EXTERNAL_STORAGE" /> -->

  <application
      android:label="GrazySAI"
      android:icon="@mipmap/ic_launcher"
      android:hasCode="true"
      android:largeHeap="true"
      android:allowBackup="false"
      android:theme="@style/Theme.GrazySAI">

    <activity
        android:name=".MainActivity"
        android:exported="true"
        android:launchMode="singleTask"
        android:screenOrientation="sensorLandscape"
        android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboardHidden|uiMode|density">

      <intent-filter>
        <action android:name="android.intent.action.MAIN" />
        <category android:name="android.intent.category.LAUNCHER" />
      </intent-filter>

      <intent-filter>
        <action android:name="android.intent.action.VIEW" />
        <category android:name="android.intent.category.DEFAULT" />
        <data android:mimeType="application/octet-stream" />
      </intent-filter>

    </activity>
  </application>
</manifest>
```

说明：

- `configChanges` 避免旋转时 Activity 重建导致 `android_main` 二次进入；同时应用要处理 `Resized`/surface 重建。
- `sensorLandscape` 是 v1 的稳妥选择；竖屏支持需要移动布局。
- `largeHeap` 只是权宜；首版可以开，后续降内存。
- `allowBackup` 关闭，避免把未完成的大文件备份到云端。
- 如果使用 NativeActivity，`hasCode="false"` + `android.app.NativeActivity`；如果用自定义 Activity，`hasCode="true"`。

### 10.4 版本、签名与 CI

- versionCode 建议 `major*10000 + minor*100 + patch`（1.4.11 → 10411）。
- 签名：CI 注入 keystore（base64 + 密码），不要提交到仓库。
- CI：Ubuntu + NDK + Rust target + Gradle；先跑 `cargo test -p paint-core -p paint-formats`（host），再构建 APK；可选 Firebase Test Lab/自建设备跑冒烟。
- 由于 release 使用 `lto = "fat"`、`codegen-units = 1`，Android release 构建会很慢；可以给 Android 单独用 `thin` LTO。

### 10.5 如果升级到 eframe 0.30+

- 入口改用 `NativeOptions { android_app: Some(app), .. }`，不再需要 `event_loop_builder`。
- 需要迁移 egui API 和 `egui_dock`/`egui-phosphor` 版本；`vendor/egui-wgpu` 的补丁可能已上游修复，需重新评估。
- 升级会带来额外 1–3 周迁移和回归测试成本；除非 0.29 的 Android 路径遇到硬问题，否则不建议在移植初期同时升级。

---

## 11. 工作量与路线图

### 11.1 分阶段估算

假设：1 名熟悉 Rust + Android NDK 的开发者，3 台目标平板，不含美术/翻译；估算为“人周”。

| 阶段 | 内容 | 估算 |
|---|---|---:|
| 0. 技术验证 | 目录重构、`android_main`、gating rfd/arboard、`cargo-apk` 跑通、触摸画一笔 | 1–2 周 |
| 1. 可启动 + 可保存 | 路径注入、设置/恢复/历史目录、禁用自更新、返回键、启动器回退 | 2–3 周 |
| 2. 文件访问 | SAF 打开/保存、导入/导出、Intent、分享；或 All Files + 权限 | 2–4 周 |
| 3. 触控笔输入 | 手势状态机、JNI MotionEvent 扩展、掌拒、笔侧键/橡皮/倾角（按范围） | 3–5 周 |
| 4. 移动 UI | 平板布局、工具条/抽屉、触控目标、菜单、状态栏 insets、字体缩放 | 3–5 周 |
| 5. 文本/字体 | fontdb、CJK UI、文本图层、IME/JNI EditText | 2–3 周 |
| 6. 性能/兼容 | Vulkan/GLES 回退、内存上限、NEON/线程、16 KB、设备矩阵 | 2–3 周 |
| 7. 测试/发布 | 真机回归、崩溃/恢复、签名、CI、文档 | 2–3 周 |
| **合计** | MVP（0–5，部分 6） | **13–22 人周** |
| **合计** | 接近完整（0–7，含缓冲） | **20–30 人周** |

### 11.2 三种目标的判断

| 目标 | 估算 | 结论 |
|---|---|---|
| 技术演示（能启动、能画、能打开应用目录里的 `.sai2`） | 3–5 周 | **可行**，先做 |
| 平板 + 笔 MVP（SAF、压感、基本手势、平板布局、暂停保存） | 3–5 个月（1 人）/ 2–3 个月（2 人） | **有条件可行**，建议 |
| 手机 + 手指 + 桌面全功能 + Play Store | 6 个月以上，且 UI 需重写 | **不建议** |

### 11.3 前 10 个任务（按顺序）

1. 在 `paint-app` 建立 `[lib]` + `crate-type = ["cdylib", "rlib"]`，把入口拆成 `run_desktop`/`android_main`。
2. 把 `rfd`、`arboard` 改为非 Android 依赖；Android 上 `files::native()` 返回 false，`Clip` 用 stub。
3. 在 `android_main` 注入 `PAINT_SETTINGS`/`HOME`/`TMPDIR`，验证设置、恢复、历史、插件目录。
4. 用 `cargo-apk`/`xbuild` 构建最小 APK，在模拟器上启动，确认 wgpu 的 Vulkan/GLES 适配器是否可用；不可用则试 Glow。
5. 用触摸画一笔，确认 `touch_force` 压力进入笔刷；在状态栏显示来源（把 “Windows Ink” 改成 “Android”）。
6. 加“加载/保存到应用目录”的最小文件浏览路径；先不做 SAF，验证格式读写。
7. 加 `fontdb` 扫描 `/system/fonts`，修中文 UI 和文本图层字体。
8. 加暂停保存（`onPause` JNI 或焦点丢失触发），验证后台杀进程后恢复。
9. 做平板布局 v1（隐藏侧栏/底部工具条/大触控目标），在 11 英寸平板上试画。
10. 再做 SAF/Intent/JNI 输入扩展；每步在真机上回归，不要最后一次性集成。

---

## 12. 验收与测试清单

### 12.1 构建/启动

- [ ] `aarch64-linux-android` release 构建成功；APK 安装启动。
- [ ] `arm64-v8a` 真机 + `x86_64` 模拟器都能启动。
- [ ] Vulkan 设备走 wgpu；无 Vulkan 设备能 GLES/Glow 回退或明确提示。
- [ ] 16 KB 页对齐检查通过（Android 15 设备）。
- [ ] 旋转屏幕不崩、不丢文档；分屏/窗口模式不崩。

### 12.2 绘画/笔

- [ ] S Pen/主动笔画线，压力曲线可见（状态栏/日志）。
- [ ] 手指画线与掌拒（若实现）。
- [ ] 橡皮端/笔侧键（若实现）。
- [ ] 双指缩放/平移不与绘画冲突。
- [ ] 长按菜单不产生意外笔画。
- [ ] 撤销/重做 100 步，内存可接受。
- [ ] 4K 画布 10 层画一笔，帧率可接受。

### 12.3 文件/数据

- [ ] 打开应用目录中的 `.sai2`、PSD、PNG。
- [ ] 保存 `.sai2`/PNG 到应用目录，重新打开一致。
- [ ] SAF 打开/保存（若实现）。
- [ ] 分享/导出（若实现）。
- [ ] 后台 5 分钟后回来，文档还在；强杀后恢复快照可用。
- [ ] 旋转/分屏后路径/恢复不丢。
- [ ] 中文文件名、中文图层名正常。

### 12.4 UI/字体/输入

- [ ] 中文界面无方块；日文/韩文可选。
- [ ] 文本图层能显示已有文件中的文字（字体匹配）。
- [ ] 软键盘能输入图层名（至少英文；CJK 看方案）。
- [ ] 触控目标 ≥ 44 dp；菜单不溢出。
- [ ] 返回键提示保存。
- [ ] 系统状态栏/导航栏不遮挡内容（insets）。

### 12.5 性能/稳定性

- [ ] `adb shell dumpsys meminfo` 峰值可接受；无 OOM。
- [ ] `dumpsys gfxinfo` 无持续 jank。
- [ ] 低内存设备/模拟器不崩。
- [ ] 崩溃日志写入应用目录；`--self-test` 可在设备上运行（建议加菜单入口）。

---

## 13. 风险登记

| 风险 | 概率 | 影响 | 缓解 |
|---|---|---|---|
| eframe 0.29 的 Android 非官方路径遇到内部问题 | 中 | 高 | 先 1–2 周 spike；必要时升级 0.30（预留 1–3 周迁移） |
| winit 不暴露笔倾角/橡皮/侧键，需要 fork | 高 | 高 | 先做 JNI MotionEvent 旁路；长期 patch/上游 |
| SAF/JNI 工作量大、易出兼容问题 | 高 | 高 | 先应用目录 MVP；SAF 分阶段 |
| Android 后台杀进程/旋转重建丢数据 | 高 | 高 | 暂停保存 + 恢复快照 + configChanges |
| 无 NEON/移动 GPU 兼容导致卡顿 | 中 | 中 | 目标设备实测；限制画布/历史；GPU 回退 |
| `mlua`/`luau0-src` NDK 构建失败 | 中 | 中 | 先单独构建 `paint-plugin`；必要时 Android 禁用插件 |
| CJK 字体缺失/体积大 | 中 | 中 | fontdb 扫系统字体；必要时打包子集 |
| 软键盘/IME 不可用 | 高 | 中 | JNI EditText；文本图层标实验 |
| Play Store 政策（All Files/自更新） | 高 | 高 | 用 SAF、关闭自更新；侧载/F-Droid 另说 |
| 设备碎片化/测试不足 | 高 | 高 | 3 台目标平板 + 模拟器；CI |
| `main.rs` 820 KB 单文件，改动回归风险 | 中 | 中 | 先做平台层，不重排 UI；逐步拆模块 |

---

## 14. 结论与建议

### 14.1 结论

- **核心引擎是高质量的可移植资产**：`paint-core`/`paint-formats`/`paint-3d`/`paint-plugin` 几乎不依赖桌面平台，Android 上主要要解决 C 依赖构建和字体/临时目录。
- **应用外壳当前不是 Android 应用**：`rfd`/`arboard` 直接导致编译失败；没有 `cdylib`/`android_main`/清单；路径、字体、文件访问、输入、生命周期都按桌面假设写。
- **“改编译目标”不可行**；但“保留核心 + 新写/改造平台层与移动 UI”是可行的，且不需要重写绘画引擎。
- **最大的不确定性不是 Rust 编译，而是输入与交互**：压感可用，但倾角/橡皮/掌拒/侧键/文本输入都需要 Android 原生层；这决定了它能否成为“平板绘画工具”而不是“手指画图 Demo”。

### 14.2 建议

1. **先做 1–2 周 spike**：目录重构 + gating rfd/arboard + `android_main` + `cargo-apk` + 触摸画一笔。这个 spike 会暴露 80% 的未知。
2. **目标锁定平板 + 笔，锁定 Android 10+、arm64，优先 Vulkan、保留 GLES**；不要首版追手机全功能。
3. **文件先应用私有目录 + SAF 导入/导出**；不要在 v1 申请 All Files Access（除非只做侧载）。
4. **输入先做应用层手势状态机，再做 JNI 扩展**；不要一开始 fork winit，先用 JNI 旁路验证需求。
5. **UI 新建移动布局**（底部工具条/抽屉/大触控目标），不要用 2× `ui_scale` 硬撑。
6. **数据安全优先**：暂停保存、恢复快照、返回键提示；Android 杀进程是常态。
7. **如果目标是长期产品**：考虑“共享核心 + 新移动壳”（新 crate，复用 `paint-core`/`paint-formats`/`paint-brush`/`paint-3d`/`paint-plugin`），而不是把 26.9k 行桌面壳硬改成移动 UI。这样输入、生命周期和布局可以一开始就按 Android 设计，代价是部分桌面功能（dock、时间线、3D 面板）需要重做。

### 14.3 最终判断

| 问题 | 回答 |
|---|---|
| GrazySAI 能移植到 Android 吗？ | **能，核心引擎可复用；但不是直接编译。** |
| 现在能编译吗？ | **不能**：rfd/arboard + 没有 `android_main`/cdylib。 |
| 最快能跑起来要多久？ | **1–3 周**（技术验证，能画一笔、能读写应用目录）。 |
| 平板 + 笔可用要多久？ | **3–5 个月**（1 人）或 **2–3 个月**（2 人）。 |
| 手机 + 全功能 + Play Store？ | **不建议**，需要重写 UI 和输入，周期 6 个月以上。 |
| 最值得先做的三件事 | ① 平台入口/依赖 gating；② 路径/字体/文件；③ 触控笔与手势。 |

---

## 附录 A：证据索引

| 事实 | 证据 |
|---|---|
| `rfd`/`arboard` 是 `paint-app` 的直接依赖 | [`crates/paint-app/Cargo.toml:17-18`](/D:/Programming/GrazySAI/crates/paint-app/Cargo.toml#L17-L18) |
| rfd 调用点 | [`files.rs:138`](/D:/Programming/GrazySAI/crates/paint-app/src/files.rs#L138) |
| arboard 调用点 | [`clip.rs:16`](/D:/Programming/GrazySAI/crates/paint-app/src/clip.rs#L16) |
| 只有 bin，没有 lib/cdylib | [`crates/paint-app/Cargo.toml`](/D:/Programming/GrazySAI/crates/paint-app/Cargo.toml)（`[[bin]]` 段） |
| 桌面入口 | [`main.rs:14679`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14679) |
| 默认渲染器 wgpu | [`main.rs:14722`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14722) |
| wgpu 失败后 spawn 自身 | [`main.rs:14742-14762`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14742-L14762) |
| 默认窗口 1360×900 | [`main.rs:14774`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14774) |
| 设置目录逻辑 | [`settings.rs:39-62`](/D:/Programming/GrazySAI/crates/paint-app/src/settings.rs#L39-L62) |
| 撤销历史用 temp_dir | [`history_disk.rs:48`](/D:/Programming/GrazySAI/crates/paint-core/src/history_disk.rs#L48) |
| 文件浏览器 home/roots | [`file_viewer.rs:833-843`](/D:/Programming/GrazySAI/crates/paint-app/src/file_viewer.rs#L833-L843) |
| 字体搜索 | [`i18n.rs:173-211`](/D:/Programming/GrazySAI/crates/paint-app/src/i18n.rs#L173-L211) |
| 文本图层字体 fc-list/fc-match | [`sai2_text.rs:289-345`](/D:/Programming/GrazySAI/crates/paint-formats/src/sai2_text.rs#L289-L345) |
| UI 尺寸 12 pt/18 dp | [`sai_ui.rs:80-92`](/D:/Programming/GrazySAI/crates/paint-app/src/sai_ui.rs#L80-L92) |
| 固定侧栏 186/236 | [`main.rs:14564-14567`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L14564-L14567) |
| 触摸 force 处理 | [`main.rs:11295-11353`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L11295-L11353) |
| 压力来源选择 | [`main.rs:6078-6081`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L6078-L6081) |
| 拖放文件 | [`main.rs:13983`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L13983) |
| 更新用 curl/tar/xdg-open | [`update.rs:104-118`](/D:/Programming/GrazySAI/crates/paint-app/src/update.rs#L104-L118)、[`update.rs:136-140`](/D:/Programming/GrazySAI/crates/paint-app/src/update.rs#L136-L140) |
| 历史默认 1 GiB | [`main.rs:714`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L714) |
| x86_64 AVX2，其他标量 | [`simd.rs:76-87`](/D:/Programming/GrazySAI/crates/paint-core/src/simd.rs#L76-L87) |
| `cfg(xdg)` 只给 Linux/FreeBSD | [`build.rs:12-13`](/D:/Programming/GrazySAI/crates/paint-app/build.rs#L12-L13) |
| 多窗口 Embedded 回退 | [`main.rs:4603`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L4603)、[`main.rs:9122`](/D:/Programming/GrazySAI/crates/paint-app/src/main.rs#L9122) |

## 附录 B：依赖速查

| 依赖 | Android 结论 | 处理 |
|---|---|---|
| `eframe` 0.29 | 有条件 | 0.29 用 `event_loop_builder`；0.30+ 用 `android_app` |
| `rfd` | 不可用 | 改 target 依赖 + Android 回退 |
| `arboard` | 不可用 | 改 target 依赖 + stub/JNI |
| `x11rb` | 已排除 | 保持 |
| `windows-sys` | 已排除 | 保持 |
| `raw-window-handle` | 已排除 | 保持 |
| `rusqlite` | 可用 | NDK 编译 |
| `mlua`/`luau0-src` | 可用但有风险 | 单独构建验证 |
| `ufbx` | 可用 | NDK 编译 |
| `resvg` | 可用 | 纯 Rust |
| `wgpu` 22 | 可用（Vulkan/GLES） | 优先 Vulkan；GLES 回退 |
| `winit` 0.30 | 可用但输入受限 | 见第 7 节 |

## 附录 C：参考链接

- eframe 0.30 changelog / Android support：<https://github.com/emilk/egui/blob/0.30.0/crates/eframe/CHANGELOG.md>
- eframe Android PR #5318（说明 0.30 前可用 `event_loop_builder`）：<https://github.com/emilk/egui/pull/5318>
- eframe 0.29.1 特性（含 `android-game-activity`/`android-native-activity`）：<https://docs.rs/crate/eframe/0.29.1/features>
- rfd 0.17.2 支持平台：<https://docs.rs/rfd/0.17.2/rfd/>
- rfd `file_dialog.rs`（trait 调用）：<https://docs.rs/rfd/0.17.2/src/rfd/file_dialog.rs.html>
- arboard 3.6.1 平台模块（无 Android）：<https://docs.rs/arboard/3.6.1/src/arboard/platform/mod.rs.html>
- winit 0.30.13 Android 后端源码（MotionEvent→Touch、IME）：<https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/android/mod.rs>
- winit Android 软键盘问题 #4126：<https://github.com/rust-windowing/winit/issues/4126>
- egui-winit 0.29.1 剪贴板（Android 排除 arboard）：<https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/clipboard.rs>
- egui-winit 0.29.1 触摸处理：<https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs>
- wgpu 22.1.0 特性与 target 后端（Android 上 Vulkan/GLES 默认编译）：<https://docs.rs/crate/wgpu/22.1.0/features>
- Android Scoped Storage / SAF：<https://developer.android.com/training/data-storage>
- Android 16 KB 页大小：<https://developer.android.com/guide/practices/page-sizes>
- Android 触控/笔 `MotionEvent`：<https://developer.android.com/reference/android/view/MotionEvent>
- Android GameActivity/GameTextInput：<https://developer.android.com/games/agdk/game-activity>

---

*报告结束。建议先执行第 11.3 节的前 5 个任务，用真实构建结果修正本报告的编译级结论。*
