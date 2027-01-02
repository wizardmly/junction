---
id: safe-delete-line-above
title: Safe Delete 不能连上一行一起删（上一行的行尾注释被当成本声明的注释）
features: Safe Delete、Introduce Constant / Property、Create Property
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/safe-delete-line-above
pr: 943
claimed: 2027-01-02
files: src/index/symbols.rs, src/index/safe_delete.rs, src/index/introduce.rs, src/index/introduce_property.rs, src/index/create_variable.rs
---

## 要做什么

`private int a; // two` 下一行的字段做 Safe Delete 时，上一行整行一起被删（丢代码）。原因：把前一个兄弟注释节点当成本声明上方的注释，没检查它是否独占一行。Introduce Constant / Property、Create Property 有同样的写法。

## 进度

- 2027-01-02：
  - `index::symbols::comments_above_start`：只认独占行、紧挨着的注释（连续多行都算）。`safe_delete.rs`、`introduce.rs`、`introduce_property.rs`、`create_variable.rs` 四处改用它（后三处以前会把新声明插错位置，Introduce Property 报 “Cannot refactor in this place”）。
  - `safe_delete.rs` 的 `removed`：声明所在行还有别的代码时只删声明本身（`int x; int y;`、`class P { val a = 1 }` 以前整行删掉）。
  - 走查 Move（Kotlin 类移包）正常，`move_declarations.rs` 本来就检查了独占行。
  - 单测 1671 通过，Linux Xvfb 实测删字段两种情况。
  - 剩下（未做）：Safe Delete 查用处偏保守，同名的无关调用（Java 字段 `x` 对上 Kotlin 的 `x()`）也算用处。
