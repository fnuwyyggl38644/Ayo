# 前端语言 Àwòrán

Àwòrán 是描述 Ayo 自绘浏览器界面的前端语言，源码扩展名 `.ayoui`。它不是 Ayo 的方言：`解释器/frontend.rs` 有独立的词法分析、递归下降解析、表达式求值和界面模型校验；求值结果是一份 `Ui`，由浏览器绘制成主题、品牌、布局、装饰、命令词、文案、帮助和速查表。

默认前端以 `示例/frontend.ayoui` 保存，编译时嵌入浏览器。`示例/dawn.ayoui` 是另一套完整前端，使用不同的配色、`Deck` 布局和 `Rings` 装饰。

## 目录

```text
前端语言/
├── README.md
├── 文档/
│   └── 语法规则.md
├── 解释器/
│   └── frontend.rs
├── 浏览器/
│   ├── README.md
│   ├── ayo-browser
│   ├── 源码/
│   └── 图像/
└── 示例/
    ├── frontend.ayoui
    └── dawn.ayoui
```

- `解释器/frontend.rs` 是 Àwòrán 的词法分析、解析器、求值器和 `Ui` 模型。它编译进浏览器，不单独发行可执行文件。
- `浏览器/` 是原生桌面浏览器，含 Rust 源码、可执行文件和界面截图。
- `示例/` 是两份可直接加载的前端。
- `文档/语法规则.md` 是前端语言的完整规则。

## 使用

从仓库根目录执行：

```bash
make
make browser

./前端语言/浏览器/ayo-browser
./前端语言/浏览器/ayo-browser frontend 前端语言/示例/frontend.ayoui
./前端语言/浏览器/ayo-browser frontend 前端语言/示例/dawn.ayoui
./前端语言/浏览器/ayo-browser render --out dawn.ppm \
  --frontend 前端语言/示例/dawn.ayoui
```

- 不带参数运行浏览器会打开窗口。
- `frontend FILE` 只做解析、求值和校验，不打开窗口。
- `render --out FILE` 把窗口使用的同一套绘制结果导出为 PPM 帧。
- 加 `--frontend FILE` 可以换用 `dawn.ayoui` 或自己写的前端。
- 窗口中的「运行」按钮调用 [Ayo 解释器](../后端语言/解释器/ayo) 来执行编辑器中的 Ayo 代码；`AYO_INTERPRETER` 环境变量可以覆盖解释器路径。

浏览器支持 macOS 的 AppKit、CoreGraphics、CoreText 和 Objective-C 运行时，不支持其他平台。构建需要 `rustc`，但不需要 Cargo。浏览器的键盘命令、窗口区域、渲染方式和限制见 [浏览器说明](浏览器/README.md)。

## 语言规则

Àwòrán 的根块、类型、函数、`if` 表达式、内置颜色函数、界面字段和校验规则见 [语法规则](文档/语法规则.md)。

## 相关语言

执行语言 Ayo 的解释器、语法、教程和示例位于 [后端语言](../后端语言/README.md)。

## 许可证

MIT。见 [LICENSE](../LICENSE)。
