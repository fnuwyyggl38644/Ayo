# Ayo 解释器

`ayo` 是 Ayo 语言的命令行解释器，使用 C11 写成，只依赖标准 C 库和 `libm`。它既可以直接执行 `.ayo` 文件，也可以作为交互式 REPL 使用。仓库中的命令行解释器实现只有这一个：`源码/`。

- 可执行文件：`后端语言/解释器/ayo`
- C 源码：`后端语言/解释器/源码/`
- 语言规则：[语法规则](../文档/语法规则.md)
- 学习教程：[语言入门](../文档/语言入门.md)

## 构建

在仓库根目录执行：

```bash
make                 # 构建 后端语言/解释器/ayo
make check           # 重新构建并运行三个示例
```

也可以直接调用编译器：

```bash
cc -std=c11 -O2 -Wall -Wextra -Wpedantic 后端语言/解释器/源码/*.c -o 后端语言/解释器/ayo -lm
```

不需要 Cargo、CMake、Python 或其他第三方库。

## 运行

```text
后端语言/解释器/ayo                              启动交互式 REPL
后端语言/解释器/ayo run FILE                     执行 .ayo 文件
后端语言/解释器/ayo eval 'SOURCE'                执行源码文本
后端语言/解释器/ayo check FILE                   只检查词法和语法，不执行
后端语言/解释器/ayo repl                         显式启动 REPL
后端语言/解释器/ayo --help | --version           帮助或版本
```

以下命令假定当前目录是仓库根目录：

```bash
./后端语言/解释器/ayo
./后端语言/解释器/ayo run 后端语言/示例/feature.ayo
./后端语言/解释器/ayo eval 'tẹjade(expect(die(6) + die(6)))'
./后端语言/解释器/ayo check 后端语言/示例/recursion.ayo
```

相对文件路径按进程当前工作目录解析。要让 `后端语言/示例/io.ayo` 找到 `numbers.txt`，请从仓库根目录运行它。

## 交互式 REPL

没有命令行参数并且标准输入是终端时，程序进入 REPL：

```text
Ayo C 1.0.0 — interactive interpreter
Type Ayo expressions, or :help for commands. Ctrl-D exits.
ayo> je dice = die(6)
ayo> expect(dice)
3.5
ayo> iṣẹ square(n) {
...> pada n * n
...> }
ayo> square(9)
81
```

- 变量、函数和随机数状态在输入之间保留。
- 顶层表达式回显结果；`kosi` 不显示。
- 未闭合的块、括号或在运算符后换行时，提示符变成 `...> `，继续读取。
- 语法或运行期错误只丢弃当前输入；已经产生的绑定和输出保留。
- `:help` 显示帮助，`:load FILE` 在当前会话执行文件，`:reset` 清空会话，`:quit` / `:q` 退出。
- Ctrl-C 取消正在输入或运行的内容，Ctrl-D 退出。

没有 TTY 时（例如管道），程序仍按 REPL 方式逐行执行并回显顶层表达式，但不打印横幅和提示符。管道会话出错后会继续读取后面的输入；如果整个会话出现过输入错误，读到 EOF 或 `:quit` 后退出码为 1，否则为 0。`run` 和 `eval` 遇到第一个错误就退出 1；命令行用法错误退出 2。

## 源码结构

| 文件 | 内容 |
|---|---|
| `源码/ayo.h` | 公共类型、AST、值、环境和运行时接口 |
| `源码/lexer.c` | UTF-8 词法分析，数字、字符串、Unicode 标识符 |
| `源码/parser.c` | 递归下降语句解析与 Pratt 表达式解析 |
| `源码/runtime.c` | 环境、求值、函数调用、列表与分布运算 |
| `源码/builtins.c` | 字符串、列表、数学、文件和概率内建函数 |
| `源码/main.c` | 命令行入口、文件读取、交互式 REPL 与错误处理 |

解释器的值模型是动态类型：`kosi`、布尔、数字、64 位整数、字符串、列表、函数和有限分布。列表按引用传递，函数是带闭包的第一类值。完整的定义域和边界见 [语法规则](../文档/语法规则.md)。
