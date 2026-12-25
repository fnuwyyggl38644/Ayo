# Ayo 专用浏览器

`ayo-browser` 是 Ayo 语言自带的桌面浏览器。它不是网页浏览器：窗口、源码面板、输出面板、工具栏、浮层和文字排版全部由本目录的 Rust 代码在自建 RGBA 帧缓冲上绘制，再经过 CoreGraphics / CoreText 和 AppKit 显示。

![Ayo 浏览器主界面](图像/浏览器主界面.png)

## 构建与启动

浏览器需要 macOS 和 `rustc`。在仓库根目录执行：

```bash
make browser
```

产物是 `前端语言/浏览器/ayo-browser`，不依赖 Cargo 或第三方 crate。直接运行会打开窗口：

```bash
./前端语言/浏览器/ayo-browser
```

浏览器内嵌了默认的 `frontend.ayoui`（源码在 `前端语言/示例/frontend.ayoui`），所以不需要额外的前端文件。也可以从命令行检查前端、导出帧：

```text
./前端语言/浏览器/ayo-browser [browser] [--frontend FILE]
./前端语言/浏览器/ayo-browser render --out FILE [--width N --height N] [--example N] [--keys TEXT] [--frontend FILE]
./前端语言/浏览器/ayo-browser frontend [FILE]
./前端语言/浏览器/ayo-browser --help
```

- `browser`：打开带窗口的浏览器；省略命令名时同样进入窗口。
- `render --out FILE`：不开窗口，把同一套绘制结果导出为 PPM 帧。
- `frontend [FILE]`：校验 Àwòrán 前端。不给文件时校验内嵌的默认前端。
- `--frontend FILE`：为窗口或 `render` 换用自定义前端。

`--keys TEXT` 按字符回放键盘命令，支持 `\n`、`\t`、`\b`、`\e`、`\\` 和 `\uXXXX` / `\u{...}` 转义。它和真实窗口共享同一套事件处理。当前操作是键盘命令，没有可点击热区。

## 窗口

界面由 Àwòrán 前端求值出的 `Ui` 模型决定，默认布局是 `Tabs`、背景装饰是 `Dots`，窗口标题为 `Ayo — Yorùbá`。主要区域包括：

- 顶部品牌、副标题和 `ayo://example/N` 示例指示；
- 带本地语言动词的工具栏；
- 带行号、注释和关键字的源码面板；
- 运行结果面板；
- 示例列表与当前示例指示；
- 内建函数/语法速查和帮助浮层；
- 底部命令输入行与状态栏。

底部命令由选中的前端定义，默认前端使用：

| 命令 | 动作 |
|---|---|
| `ṣiṣẹ́` | 运行当前源码 |
| `àpẹẹrẹ N` | 切换到第 N 个示例 |
| `nu` | 清空输出 |
| `ìrànwọ́` | 打开或关闭帮助浮层 |
| `ṣàtúnṣe` | 进入多行编辑；以 `parí` 结束 |
| `jáde` | 退出 |

`Tab` 或上下方向键切换示例，`Esc` 清空输入或关闭帮助，`Ctrl-Q` 或窗口关闭按钮退出。这些命令词与动作映射写在 `../示例/frontend.ayoui` 中，不是硬编码在渲染代码里的。

窗口和 `render --out` 使用同一个 `paint()`：`源码/gfx.rs` 将矩形、圆角、线、圆、弧环、渐变和 CoreText 文字写入 `FrameBuffer`；`源码/browser.rs` 负责布局和状态；`源码/main.rs` 负责命令入口。窗口只是把同一个帧缓冲放进 AppKit 的 `NSWindow`。

## 文件

| 路径 | 内容 |
|---|---|
| `ayo-browser` | 构建好的原生浏览器可执行文件 |
| `源码/main.rs` | 命令行入口、帧导出和帮助 |
| `源码/browser.rs` | 浏览器布局、状态、键盘事件和 `paint()` |
| `源码/gfx.rs` | FrameBuffer、绘图原语、CoreText 排版、窗口和 PPM 导出 |
| `../解释器/frontend.rs` | Àwòrán 词法分析、解析器、求值器和 `Ui` 模型校验 |
| `../示例/frontend.ayoui` | 默认界面，编译时嵌入浏览器 |
| `../示例/dawn.ayoui` | 使用 `Deck`、`Rings` 和暖色主题的第二套前端 |
| `图像/` | 界面截图 |

浏览器不包含另一套 Ayo 解释器。窗口中的「运行」按钮调用 `后端语言/解释器/ayo eval`，把编辑器里的源码交给 C 解释器执行并显示输出。浏览器按自身可执行文件的位置寻找 `后端语言/解释器/ayo`；也可以用环境变量 `AYO_INTERPRETER` 指向解释器。因此请保持 `后端语言/` 和 `前端语言/` 的相对布局。

## 界面主题

除了默认主题，`../示例/dawn.ayoui` 把界面换成暖色配色、`Deck` 布局和 `Rings` 装饰，用来证明前端语言能重新求值出整套界面模型：

![暖色主题界面](图像/暖色主题.png)

```bash
./前端语言/浏览器/ayo-browser render --out dawn.ppm \
  --frontend 前端语言/示例/dawn.ayoui
```

前端语言本身的语法、函数和值类型见 [Àwòrán 语法规则](../文档/语法规则.md)，语言概览见 [前端语言说明](../README.md)。

## 边界

- 浏览器只支持 macOS；依赖 AppKit、CoreGraphics、CoreText 和 Objective-C 运行时。
- 自绘引擎固定提供现有控件和布局原语；Àwòrán 能改主题、品牌、布局、装饰、命令动作与全部界面文案，但不能从零定义任意新控件树或任意新交互逻辑。
- 没有标签页、HTTP 导航、DOM 或网页运行时；这是 Ayo 自己的代码编辑器式浏览器，不是互联网浏览器。
- 文字的字形和复杂文字连写由系统字体决定。
- 没有鼠标点击热区，交互通过语言命令、键盘和窗口关闭按钮完成。

## 相关文档

- [项目架构](../../文档/项目架构.md)
- [语言入门](../../后端语言/文档/语言入门.md)
- [语法规则](../../后端语言/文档/语法规则.md)
- [前端语言说明](../README.md)
- [Àwòrán 语法规则](../文档/语法规则.md)
