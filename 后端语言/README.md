# Ayo 后端语言

Ayo 是这门语言的执行语言。它的源码扩展名是 `.ayo`，关键字和常用内建名称来自 Yorùbá，例如 `bi`、`nigba`、`iṣẹ`、`pada`、`je`、`ayipada`、`tẹjade`。

Ayo 支持：

- `je` / `ayipada` 绑定、赋值和作用域；
- `bi ... bibẹẹkọ` 分支，`nigba` 循环，`fun ... ninu ...` 遍历；
- 命名函数、匿名函数、闭包、递归、按参数个数选择函数；
- 列表、UTF-8 字符串、文件读写和一组内建函数；
- 有限离散分布：`flip`、`die`、`choose`、`weighted`、`sample`、`expect`、`seed`。

## 目录

```text
后端语言/
├── README.md
├── 文档/
│   ├── 语言入门.md
│   ├── 语法规则.md
│   └── 测试记录.md
├── 解释器/
│   ├── README.md
│   ├── ayo
│   └── 源码/
└── 示例/
    ├── README.md
    ├── feature.ayo
    ├── recursion.ayo
    ├── io.ayo
    └── numbers.txt
```

## 运行

从仓库根目录执行：

```bash
make
./后端语言/解释器/ayo
./后端语言/解释器/ayo run 后端语言/示例/recursion.ayo
./后端语言/解释器/ayo eval 'tẹjade(expect(die(6) + die(6)))'
```

`解释器/ayo` 是 C11 原生可执行文件，自带的源码全部位于 `解释器/源码/`：

- `ayo.h`：公共类型、AST、值和运行时接口；
- `lexer.c`：UTF-8 词法分析；
- `parser.c`：递归下降语句解析和 Pratt 表达式解析；
- `runtime.c`：环境、求值、函数和分布运算；
- `builtins.c`：文件、字符串、列表、数学和概率内建；
- `main.c`：命令行入口与交互式 REPL。

解释器只发布 C11 这一种实现。构建和运行方式、命令行参数、退出码和 REPL 交互见 [解释器说明](解释器/README.md)。

## 学习路径

1. 从 [语言入门](文档/语言入门.md) 开始，按顺序运行里面的代码。
2. 遇到需要查证的具体规则时翻阅 [语法规则](文档/语法规则.md)；那里有完整的 EBNF、运算符优先级、作用域和内建函数表。
3. 运行 [示例](示例/README.md) 里的三个程序，再修改它们。
4. 如果要实现新功能，读 [项目架构](../文档/项目架构.md) 的解释器和构建部分。

## 相关语言

浏览器界面的描述语言是 [Àwòrán](../前端语言/README.md)。浏览器本身位于 `../前端语言/浏览器/`；它运行编辑器里的 Ayo 代码时调用 `./后端语言/解释器/ayo eval`。

## 许可证

MIT。见 [LICENSE](../LICENSE)。
