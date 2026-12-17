# 1.4.0 计划 — 来自 Clip Studio Paint

[English](44-plan-1.4.en.md) | [Русский](../44-plan-1.4.md) | [Українська](44-plan-1.4.uk.md) | [Deutsch](44-plan-1.4.de.md) | [Français](44-plan-1.4.fr.md) | [Español](44-plan-1.4.es.md) | [Português](44-plan-1.4.pt.md) | [日本語](44-plan-1.4.ja.md) | **中文** | [한국어](44-plan-1.4.ko.md)

工作前的信息（2026 年 10 月）：Clip Studio Paint（CSP）和其他程序中这是怎么实现的，
GrazySAI 已经有什么，怎么做。本节还没有代码。

## 1. Auto Actions

**CSP** 有「Auto Actions」面板（窗口）：录制按钮、步骤、停止；双击或「开始」启动，
可以从选定的步骤开始。步骤可以编辑：复制、重新排列、删除、用勾号禁用。动作被收集到
集合中（像文件夹），集合通过 Clip Studio Assets 共享。记录菜单和对话框的命令（滤镜、
图层、选区、变换）；在画布上绘制、更换工具、撤销和重新排列图层不被记录。类似于
Photoshop 的「动作」（Actions）。

**我们这边：**进程录制（`.gsrec`）为视频记录每个绘制步骤，但不记录命令；Lua 插件调用
程序的命令。

**怎么做：**菜单的每个命令都有自己的名称和参数（插件看到的相同）；录制是「命令 + 对话框
参数」的列表，写在集合文件（文本，像 `.gsbrush`）中；动作面板，带集合、勾号、「从选定
开始」；一个动作是一条历史记录（完全撤销）。共享通过集合文件。

## 2. 图层样式和 Gradient Map

**CSP：**「Layer Property」：**边缘**（给定厚度和颜色的实线，或「水彩边」）、**色调**
（点阵光栅）、**图层颜色**（重新着色为一种颜色）；矢量图层和文件夹也一样。**Gradient
Map** 是调整图层：下层颜色按亮度映射到渐变（节点——从暗到亮的颜色）；有渐变集合、双击
编辑、图层蒙版；「编辑」中也一样——立即、不返回。Photoshop 有「图层样式」（描边、投影、
内阴影、外发光、斜面和浮雕、颜色/渐变叠加）和「Gradient Map」填充图层。

**我们这边：**像 SAI 一样的「图层效果」（纹理和效果）、蒙版、混合模式、「色相和饱和度」
「亮度和对比度」滤镜；没有调整图层。

**怎么做：**调整图层（一种新图层类型：用参数代替像素，作用于文件夹中它下面的所有内容）
——Gradient Map、色阶、曲线、色调/饱和度；图层样式——图层上的效果列表，在合成时计算：
边缘、阴影、发光、颜色叠加、色调。SAI 2017 的 `.sai2` 中没有这个——保存到自己的块中
（像 3D 图层那样），并在图层本身写入成品图像，让 SAI 看到结果。PSD：图层样式和
Gradient Map 是原生 PSD 块（`lfx2`、`grdm`），可以读取和写入。

## 3. 从其他程序导入（3D）

**CSP** 接受：自有格式 `cs3c`、`cs3o`、`cs3s`，以及 FBX、6KT、6KH（Shade）、LWO、LWS
（LightWave）、OBJ、GLB、glTF、VRM。**Cinema 4D** 不向外提供自己的 `.c4d` 格式，但保存
FBX、glTF、Alembic、COLLADA（1.4/1.5）、OBJ 和 USD——从 C4D 到我们的路径：**FBX 或
glTF**。Blender、Maya、3ds Max、Houdini、ZBrush、Daz Studio、VRoid、MMD 也是如此
（PMX——通过 Blender）。

**我们这边：**glTF/GLB 和 OBJ（骨骼、姿势、变形、纹理）；1.4.0 中添加了 FBX（ufbx）、
VRM、PMX 和 COLLADA。

**要添加什么（按有用程度）：**
1. **FBX**——主要交换格式（C4D、Maya、Max、Mixamo、Daz）。读取器：ufbx 库（C，一对文件，
   MIT/公共领域许可；有 Rust 绑定 `ufbx`）。
2. **VRM**——带扩展的 glTF（VRoid、虚拟形象）：骨骼已经能读取，添加 VRM 骨骼名称、面部
   表情（blend shapes）、MToon 材质——简化形式。
3. **COLLADA（`.dae`）**——XML、旧包和 SketchUp。
4. **USD/USDZ**、**Alembic**——沉重的库（C++），主要用于动画和缓存；推迟，建议输出到
   glTF。
5. **PMX**（MikuMikuDance）——简单的二进制格式，许多角色模型。

## 4. 自定义界面设置

**CSP：**「Command Bar」（菜单和工具命令的图标）、「Quick Access」（多个集合、带标签、
可移动）、工作区（调色板布局被保存和更改）、一切的自定义键组合（有冲突）、「修饰键」
（Shift/Ctrl/Alt/空格在每个工具中做什么）、数位板侧面按键的设置。**Krita：**可停靠面板
任意排列、保存为工作区、工具栏用右键编辑（顺序、标签、图标大小）、按命令搜索、每个命令
两个组合、「画布输入」（笔和鼠标手势）。**Photoshop：**工作区、自定义菜单（隐藏项目、
着色）、自定义工具栏。

**我们这边：**「快捷键…」（自定义组合）、面板排列（左/右、单独面板）、界面缩放、深色
主题、Lua 插件。

**怎么做：**工作区（名称 → 面板排列和可见性、大小、主题）；「Quick Access」面板，带任意
命令（菜单的 Phosphor 图标）和多个集合；按命令搜索（像 Ctrl+Shift+P）；画布手势设置
（空格、右键、笔按钮做什么）；笔按钮和数位板按键——分配命令（来自「数位板」一节）。

## 来源

- CSP：[Auto Actions](https://help.clip-studio.com/en-us/manual_en/720_preferences/Auto_Actions.htm)、[Layer Property](https://help.clip-studio.com/en-us/manual_en/180_layers/Layer_properties.htm)、[Gradient Map](https://www.clip-studio.com/site/gd_en/csp/userguide/csp_userguide/500_menu/500_menu_layer_shikichou_gradation.htm)、[3D 导入](https://help.clip-studio.com/en-us/manual_en/660_3d/Importing_3D_Files.htm)、[工作区](https://tips.clip-studio.com/en-us/articles/4626)、[键组合](https://tips.clip-studio.com/en-us/articles/5167)
- Cinema 4D：[交换格式](https://help.maxon.net/c4d/en-us/)
- FBX：[Rust 的 ufbx](https://docs.rs/crate/ufbx/0.11.0)
- Krita：[导航和设置](https://docs.krita.org/Navigation)