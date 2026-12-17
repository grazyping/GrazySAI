# GrazySAI 插件：如何编写你自己的

[English](36-plugins.en.md) | [Русский](../36-plugins.md) | [Українська](36-plugins.uk.md) | [Deutsch](36-plugins.de.md) | [Français](36-plugins.fr.md) | [Español](36-plugins.es.md) | [Português](36-plugins.pt.md) | [日本語](36-plugins.ja.md) | **中文** | [한국어](36-plugins.ko.md)

插件是用 **Luau** 语言（Lua 的一种）编写的小程序，它向«插件»菜单添加命令
并修改打开的画作。可以用任何文本编辑器编写；不需要编译器。
示例 — 在 [`plugins/examples/`](../../plugins/examples/) 文件夹中。

最实用的是在工房 **GrazySAI Studio**（«插件»标签）中编写插件：有模板、
在示例图片上的测试（带按行的错误）和«导出到 GrazySAI»按钮 — 插件立即
出现在打开画作的菜单中。下面 — 如何手动做同样的事。

## Android · 1.5.1

插件浏览器支持通过 Android 系统文件选择器（SAF）导入和导出文件。可使用内置剪贴板在文件夹之间复制文件。清除应用的私有缓存前，请先导出需要保留的文件。

## 10 分钟编写第一个插件

1. 创建一个有两个文件的文件夹。

   `plugin.txt`：

   ```
   id=myname.brighten
   name=变亮
   version=1.0
   author=我
   description=让图层更亮。
   api=1
   command.0.menu=我的/变亮
   command.0.function=brighten
   command.0.param.0=amount slider 0 100 1 30 强度, %
   ```

   `main.lua`：

   ```lua
   function brighten(p)
     local k = p.amount / 100
     canvas.map(function(r, g, b, a)
       return r + (255 - r) * k, g + (255 - g) * k, b + (255 - b) * k
     end)
   end
   ```

2. 把两个文件打包成 zip（里面不放文件夹），重命名为 `bianliang.gsplugin`。
3. 在 GrazySAI 中：«打开»这个文件（或拖到窗口）→«安装»。
4. «插件 → 我的 → 变亮» — 打开带«强度, %»滑块的窗口，然后«确定»。

代码错误会显示在状态栏和«插件 → 管理插件…»窗口中，带行号，例如
`myname.brighten/main.lua:3: attempt to index nil`。

## `plugin.txt`

逐行 `键=值` 文本；以 `#` 开头的行是说明。

| 键 | 是什么 |
|---|---|
| `id` | 插件名称，用拉丁字母、数字和 `._-`，最好是«作者.插件»；凭它安装新版本时插件被替换 |
| `name`, `version`, `author`, `description` | 安装时和«插件»窗口中显示 |
| `api` | API 版本（现在 `1`）；更高版本的插件不会启动旧程序 |
| `command.N.menu` | «插件»菜单中的路径：`子菜单/命令`（不同插件的相同子菜单的命令 — 在一起） |
| `command.N.function` | 命令执行的 `main.lua` 中的函数名 |
| `command.N.param.M` | 参数窗口的字段（见下）；没有字段，命令立即执行 |

命令从 0 编号（到 64），字段也从 0（到 32）。

字段：

| 类型 | 输入 | 函数中的值 |
|---|---|---|
| 滑块 | `id slider 最小 最大 步长 默认 标签` | 数字（步长 1 — 整数） |
| 复选框 | `id check 0_或_1 标签` | `0` 或 `1` |
| 选择 | `id choice 编号 选项1\|选项2\|… 标签` | 从 0 起的选项编号 |

函数接收值的表：`p.amount`, `p.mode` …

## API

插件只能看到这些函数和 Luau 标准库的安全部分（`math`, `string`, `table`,
`utf8`, `bit32`）。颜色 — 0..255 的数字，不按透明度预乘；坐标 — 画布像素，
(0, 0) — 左上角。

| 函数 | 做什么 |
|---|---|
| `canvas.width()`, `canvas.height()` | 画布大小 |
| `canvas.get(x, y)` → `r, g, b, a` | 当前图层的点（外面 — 0, 0, 0, 0） |
| `canvas.set(x, y, r, g, b[, a])` | 放一个点（a 默认 255）；小数值四舍五入，多余截断到 0..255 |
| `canvas.map(f[, x0, y0, x1, y1])` | 对边框的每个点调用 `f(r, g, b, a, x, y)`，写入它返回的（`r, g, b[, a]`）；边框默认 — 选区，没有则 — 整个画布。比逐个 `get`/`set` 快 |
| `canvas.selection()` → `x0, y0, x1, y1` 或 `nil` | 选区边框（右和下边界不包括） |
| `canvas.selected(x, y)` → 0..1 | 点被选择的程度（无选区 — 1） |
| `canvas.bounds()` → `x0, y0, x1, y1` 或 `nil` | 图层非空点的边框 |
| `canvas.new_layer([名称])` | 当前图层上的新图层；之后 `get`/`set`/`map` 对它工作 |
| `color.get()` → `r, g, b` | 主色 |
| `color.set(r, g, b)` | 更改主色 |
| `log(…)` | «插件»窗口日志中的一行（每次运行最多 1000 行） |

插件在当前图层上工作，如果它是普通图层（不是文件夹也不是轮廓图层）。

## 自己的笔动态

插件可以给笔自己的动态 — 每次印下笔画时调用的函数。在 `plugin.txt` 中：

```
dynamics.0.name=抖动
dynamics.0.function=jitter
```

在 `main.lua` 中：

```lua
function jitter(i)
  return { size = 0.6 + i.random * 0.6, angle = (i.random2 - 0.5) * 120, scatter = (i.random - 0.5) * 0.8 }
end
```

| 输入（`i.…`） | 是什么 |
|---|---|
| `pressure` | 压力 0..1 |
| `speed` | 每个输入事件笔尖走过的路程，px |
| `direction` | 笔画方向 0..1（0 — 向右，0,25 — 向下） |
| `distance` | 从笔画开始走过的路程，px |
| `random`, `random2` | 每次印下的两个随机数 0..1（笔画重复相同） |

| 输出 | 是什么 |
|---|---|
| `size`, `density`, `ratio` | 印下的大小、密度和厚度的乘数 |
| `angle` | 印下的旋转，度 |
| `scatter` | 垂直于笔画的位移，以直径的分数（带符号） |

返回值中没有的 — 不变。选择动态：笔的设置 →«动态»→«来自插件»（在绘画程序和
工房中）；选择保存在笔中（`brush.txt` 中的 `dyn_plugin=id/名称`）并在«输入 →
曲线 → 参数»链接之上工作。包中可以只有动态，没有命令。调用花费微秒的一小
部分；每笔画 — 隔离区域自己的实例（最多 10 秒和 64 MB）；错误后动态在笔画结
束前禁用，错误 — 在状态栏和日志中。

## 插件不能做什么

代码在隔离区域中执行：

- 没有对文件、网络、系统、其他程序的访问（`io`, `os`, `debug`, `require`,
  `dofile`, `load` 缺失）；
- 公共表（`math`, `string` …）只读；
- 内存 — 最多 256 MB，时间 — 最多 60 秒，之后插件被停止；
- 每次运行 — 从初始状态：插件在运行之间不保存任何东西。

插件在画作中做的所有事都会被撤销（«编辑 → 撤销»）：每个图层的更改 — 在一步
中，新图层 — 在另一步中。

## 速度

Luau 是解释语言：通过 `canvas.map` 每秒约一百万点。对大画布的全部滤镜需要几
秒；重滤镜用 WebAssembly 编写（见下）。

## WebAssembly 滤镜

为了处理每个点（模糊、卷积、自己的效果），命令可以是 WebAssembly 模块 —
它从 Rust、C、Zig 等语言编译。程序把区域（选区或整个画布）切成 256×256 的
块，在多个线程中同时处理，并按选区把结果与原始混合。带 Rust 源代码的示例 —
[`plugins/examples/wasm-blur/`](../../plugins/examples/wasm-blur/)（模糊 1200×900 — 约 0,2 秒）。

在 `plugin.txt` 中：

```
command.0.menu=我的/模糊
command.0.function=blur        # 模块中的函数名
command.0.wasm=filter.wasm     # 包中的模块文件
command.0.margin=32            # 块周围的边距（相邻点）, 0..64
command.0.param.0=radius slider 1 32 1 6 半径, px
```

模块导出：

| 导出 | 做什么 |
|---|---|
| `memory` | 模块的内存 |
| `gs_alloc(bytes: u32) -> u32` | 分配内存；程序每线程调用一次并把块和参数放进去 |
| `名称(像素: u32, 宽度: u32, 高度: u32, 参数: u32, 编号: u32)` | 就地处理块：8 位 RGBA，不按预乘，逐行；参数 — 按命令字段顺序的 f64 数组 |

块带有在画布上存在的所有边的边距（`margin`）；回来只取内部部分 — 所以带邻居
的滤镜不留接缝。模块不应有导入（没有程序函数、文件和网络），内存 — 最多
256 MB，每块的步数受限：进入循环的模块被停止。

Rust 示例的编译：

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/gs_blur.wasm filter.wasm
```

在工房：«插件»标签 →«添加 .wasm…»（或把 `.wasm` 文件拖到窗口）— 模块在保存
和导出时进入包；«▶ 在示例图片上测试»也对 WebAssembly 滤镜工作。

## 检查和更新

- 插件在设置文件夹 `plugins/` 中（按钮«插件 → 打开插件文件夹»）。
- `plugins/dev/` 文件夹的包替换相同 `id` 的已安装插件，并在标记文件
  `plugins/dev/.changed` 改变时即时被接受；工房 GrazySAI Studio 就是这样
  与插件一起工作的。
- 新版本：提高 `version` 并再安装一次包 — 它替换之前的。