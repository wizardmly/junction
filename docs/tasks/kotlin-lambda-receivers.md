---
id: kotlin-lambda-receivers
title: Kotlin lambda 里的 it / this 和集合元素按类型跳转
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-lambda-receivers
pr: 658
claimed: 2026-12-18
files: [src/index/nav.rs]
---

## 要做什么

Ctrl+B（以及靠它判断的 Quick Definition、Parameter Info、Find Usages 过滤）按接收者类型挑同名成员，
但下面这些常见的 Kotlin 写法认不出接收者，别的类的同名成员会混进来：

- lambda 的 `it` 和显式参数：`r?.let { it.load() }`、`rs.map { it.load() }`、`rs.forEach { r -> r.load() }`；
- 作用域函数的隐式 `this`：`with(r) { load() }`、`r.apply { load() }`、`r.run { this.load() }`；
- 集合取元素：`rs.first().load()`、`rs.firstOrNull()?.load()`；
- Kotlin 里名叫 `self` 的方法（以前当成 Python / Rust 的 `self`）。

## 进度

### 2026-12-18

- 先用单元测试试了 17 种常见写法，8 种认不出接收者：lambda 的 `it` / 显式参数、`with` / `apply` / `run` 的隐式 this、
  `rs.first()`、Kotlin 里名叫 `self()` 的方法（被当成 Python / Rust 的 `self`）。
- `index/nav.rs`：
  - `unmatched_before`（往回找没配对的括号，跳过字符串、字符和 `//` 注释，逐行扫）、`code_chars`；
    `qualifier` 改用它，并能跳过末尾的 lambda（`rs.filter { … }.first()` 取 `filter`）。
  - `brace_kind` 判断一个 `{` 是 lambda（传给哪个调用）、声明体（`fun` / `class` / `init` / `get` / `set` / `:` 后面，
    lambda 参数到这里为止）还是控制流块；`lambda_params` 读 `{ a, b: T -> }`。
  - `lambda_param_type`：`IT_SCOPE`（let / also / takeIf / takeUnless）取接收者类型，`EACH`（map / forEach / filter …，
    `…Indexed` 的第二个参数）取元素类型。`scope_receiver`：`THIS_SCOPE`（apply / run / with）的隐式 this，
    `definitions` 里不带限定和 `this.` 的成员先按它挑，再按所在类。
  - `element_type` / `generic_type`：`name: List<T>`、`fun name(): List<T>`、`name = listOf(T(…))`、Java `List<T> name`，
    外层是 `CONTAINERS` 里的类型时取 `T`；`ELEMENT`（first / lastOrNull / get …）返回元素，`SAME_ELEMENTS`
    （filter / sortedBy / take …）返回同样元素的集合。
  - `with_supers` 收拢了三处“类型 + 父类型链”的写法。
- 测试：`kotlin_lambdas_scopes_and_elements_type_their_receivers`（14 种写法 + 外层 `it` 和函数自己的参数不算 lambda 参数）、
  `reads_lambda_parameters`。`cargo test` 1120 个全过，release 构建 11 个警告（没新增）。
- 耗时：Big.kt（7270 行）里 2152 处成员访问逐个 `definitions`，5.57 s → 6.06 s（平均每处 2.6 → 2.8 ms），
  目标总数 524 → 501（少的是混进来的别的类的同名成员）。顺带看到每次 2.6 ms 主要花在 `declared_type`
  每次编译正则、扫整个文件上，可以另开任务优化（Find Usages 对每处用法都调一次）。
- Linux Xvfb：Usages.kt 加 `import demo.data.Repo`、`fun y(rs: List<Repo>) = rs.map { it.load() }`、
  `fun z(r: Repo) = with(r) { load() }`，两处 Ctrl+B 都直接跳到 Ref.kt 第 8 行（以前弹出含 Big.kt 的选择列表）。
- 没做：`rs[0].load()` 下标、`Map` 的 `forEach { (k, v) -> }` 解构、泛型参数是带包名的类型（`List<a.b.Repo>`）、
  `it` 的类型本身是集合时再取元素、Java lambda。

