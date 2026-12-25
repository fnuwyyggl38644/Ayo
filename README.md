# Ayo 与 Àwòrán

Ayo 是一门以 Yorùbá 词语书写关键字和用户可见名称的通用编程语言。它支持变量、条件、循环、递归函数、闭包、列表、字符串和 UTF-8 文件读写，并把**有限离散分布**作为语言的一部分：`flip`、`die`、`choose`、`weighted` 构造分布，算术和比较可以提升到分布上，`sample` 抽样，`expect` 求均值，`seed` 让随机序列可复现。

Ayo 自带一个原生自绘浏览器。浏览器界面由另一门小语言 **Àwòrán** 描述：它把主题、品牌、布局、装饰、命令、文案和帮助文字求值成界面模型，再交给浏览器自己的渲染器。仓库按语言分为两个顶层目录：

| 目录 | 语言 | 内容 |
|---|---|---|
| [后端语言/](后端语言/README.md) | Ayo | 语言教程、语法规则、C11 解释器及源码、可运行示例 |
| [前端语言/](前端语言/README.md) | Àwòrán | 前端语言文档与求值器、原生自绘浏览器及源码、界面示例 |

## 快速开始

在仓库根目录执行。解释器只需要 C11 编译器、`make` 和 `libm`：

```bash
make
./后端语言/解释器/ayo
```

会进入 Ayo 交互式 REPL：

```text
$ ./后端语言/解释器/ayo
Ayo C 1.0.0 — interactive interpreter
Type Ayo expressions, or :help for commands. Ctrl-D exits.
ayo> je dice = die(6)
ayo> expect(dice + dice)
7
ayo> :quit
```

运行示例、检查源码：

```bash
./后端语言/解释器/ayo run 后端语言/示例/recursion.ayo
./后端语言/解释器/ayo run 后端语言/示例/io.ayo
./后端语言/解释器/ayo check 后端语言/示例/feature.ayo
```

浏览器的构建需要 macOS 系统图形框架和 `rustc`：

```bash
make browser
./前端语言/浏览器/ayo-browser                              # 打开自绘浏览器
./前端语言/浏览器/ayo-browser render --out frame.ppm        # 离线导出界面帧
./前端语言/浏览器/ayo-browser frontend 前端语言/示例/dawn.ayoui
```

浏览器里的「运行」按钮不内嵌第二套 Ayo 解释器：它调用 `后端语言/解释器/ayo eval`，把编辑器里的源码交给唯一的 C 解释器执行。`AYO_INTERPRETER` 环境变量可以显式指定解释器路径。

## 文档

| 语言 | 文档 | 内容 |
|---|---|---|
| Ayo（后端） | [语言入门](后端语言/文档/语言入门.md) | 从第一行代码开始学习 Ayo |
| Ayo（后端） | [语法规则](后端语言/文档/语法规则.md) | 词法、EBNF、优先级、作用域、内建函数、分布规则 |
| Àwòrán（前端） | [前端语言说明](前端语言/README.md) | 前端语言概览、浏览器与源码入口 |
| Àwòrán（前端） | [Àwòrán 语法规则](前端语言/文档/语法规则.md) | 前端根块、值、函数、界面字段和校验规则 |
| 项目 | [项目架构](文档/项目架构.md) | 两门语言、组件边界、构建方式和依赖 |
| Ayo（后端） | [测试记录](后端语言/文档/测试记录.md) | 命令行、管道和真实终端交互测试 |

各语言目录的 README 是进入该语言的入口：

- [后端语言 README](后端语言/README.md)
- [前端语言 README](前端语言/README.md)
- [浏览器使用说明](前端语言/浏览器/README.md)

## 构建与测试

```bash
make                 # 构建 后端语言/解释器/ayo
make browser         # 构建 前端语言/浏览器/ayo-browser（macOS）
make check           # 运行三个 Ayo 示例
make check-browser   # 校验 Àwòrán 前端并导出测试帧
make clean
```

| 目标 | 要求 |
|---|---|
| Ayo 解释器 | C11 编译器、`make`、`libm`；macOS 与 Linux 均可构建 |
| Àwòrán 与浏览器 | macOS、`rustc`（无 Cargo 依赖）、CoreGraphics / CoreText / AppKit |

解释器和浏览器运行时都不依赖解释型宿主或宿主脚本。浏览器用自建 RGBA 帧缓冲绘制界面，不加载网页、不嵌入浏览器引擎；只有 `readfile`、`:load` 这类用户主动的文件操作才会读取文件。

## 目录

```text
.
├── README.md
├── LICENSE
├── Makefile
├── .gitignore
├── 文档/
│   └── 项目架构.md
├── 后端语言/
│   ├── README.md
│   ├── 文档/
│   │   ├── 语言入门.md
│   │   ├── 语法规则.md
│   │   └── 测试记录.md
│   ├── 解释器/
│   │   ├── README.md
│   │   ├── ayo
│   │   └── 源码/
│   └── 示例/
├── 前端语言/
│   ├── README.md
│   ├── 文档/
│   │   └── 语法规则.md
│   ├── 解释器/
│   │   └── frontend.rs
│   ├── 浏览器/
│   │   ├── README.md
│   │   ├── ayo-browser
│   │   ├── 源码/
│   │   └── 图像/
│   └── 示例/
```

每个目录直接包含的文件都不超过 100 个。

## 许可证

本项目采用 MIT 许可证，全文见 [LICENSE](LICENSE)。
