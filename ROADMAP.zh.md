# GrazySAI — 开发路线图

[English](ROADMAP.en.md) | [Русский](ROADMAP.md) | [Українська](ROADMAP.uk.md) | [Deutsch](ROADMAP.de.md) | [Français](ROADMAP.fr.md) | [Español](ROADMAP.es.md) | [Português](ROADMAP.pt.md) | [日本語](ROADMAP.ja.md) | **中文** | [한국어](ROADMAP.ko.md)

完整版 · [English](ROADMAP.en.md) · [Русский](ROADMAP.md)

## 已实现的功能

- **1.0** — SAI 2 常用工具和 `.sai2` 文件格式支持
- **1.1** — SAI 2 在 2017 年后新增的功能
- **1.2** — 与 SAI 2 风格相近的界面
- **1.3** — 笔刷库、3D 姿势和数位板支持
- **1.4** — 自动动作、图层样式、时间轴和木偶动画

## 待解决的问题

- [#117](https://github.com/grazyping/GrazySAI/issues/117) — 大画布操作延迟以及使用数位笔时仍显示鼠标指针的问题
- [#118](https://github.com/grazyping/GrazySAI/issues/118) — Windows 11 下的笔输入延迟（Vulkan / DirectX 12）以及删除整套笔刷前的确认功能
- 使用 GPU 加速镜头效果、中值滤波和旋转
- 精简界面需要更具体的反馈，排查笔刷导入问题还需要出错的 `.sut` 样本。
- 二值线稿工具需要兼容的存储格式。直接在 Wayland 下使用数位笔取决于窗口库的支持。

## 相关指南

- [SAI 2 在 2017 年后新增的功能：分析与计划](docs/41-sai2-after-2017.zh.md)
- [1.4.0 计划 — 来自 Clip Studio Paint](docs/44-plan-1.4.zh.md)
- [用户手册](docs/manual.zh.md)

[Milestones](https://github.com/grazyping/GrazySAI/milestones) · [Issues](https://github.com/grazyping/GrazySAI/issues)
