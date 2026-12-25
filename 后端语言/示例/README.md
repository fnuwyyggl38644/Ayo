# Ayo 示例

三个示例都从仓库根目录运行，相对路径按当前工作目录解析。

| 文件 | 内容 | 运行 |
|---|---|---|
| [`feature.ayo`](feature.ayo) | 有限分布、提升和可复现抽样 | `./后端语言/解释器/ayo run 后端语言/示例/feature.ayo` |
| [`recursion.ayo`](recursion.ayo) | 递归函数、循环、条件、返回 | `./后端语言/解释器/ayo run 后端语言/示例/recursion.ayo` |
| [`io.ayo`](io.ayo) | 读取 UTF-8 文件、切分、转换与求和 | `./后端语言/解释器/ayo run 后端语言/示例/io.ayo` |

`feature.ayo` 的输出：

```text
3.5
7
2
83
```

`recursion.ayo` 计算 `fib(10)` 和 0..4 的和，并演示分支：

```text
55
10
ok
```

`io.ayo` 读取 [`numbers.txt`](numbers.txt) 中的 3、8、13、21，输出：

```text
45
```

## 逐行读 `feature.ayo`

```ayo
je dice = die(6)
tẹjade(expect(dice))
tẹjade(expect(dice + dice))
tẹjade(expect(weighted([1, 2, 3], [1, 2, 1])))
seed(7)
tẹjade(sample(die(100)))
```

- `die(6)` 是 1..6 的均匀分布，期望是 3.5。
- `dice + dice` 是两个独立骰子之和的分布，期望是 7。
- `weighted([1, 2, 3], [1, 2, 1])` 的权重归一化为 1/4、2/4、1/4，期望是 2。
- `seed(7)` 后的 `sample(die(100))` 固定得到 83；再设同一个种子会得到同一结果。

## 继续练习

- 把 `feature.ayo` 的 `die(6)` 改成 `die(8)`，观察期望和抽样结果如何变化。
- 在 `recursion.ayo` 中给 `fib` 加一个 `ayipada` 计数器，统计调用次数。
- 给 `io.ayo` 写一个带分组换行的输入文件，修改切分逻辑后比较结果。
- 在 REPL 中用 `:load 后端语言/示例/recursion.ayo` 执行文件，再直接调用其中定义的函数。
