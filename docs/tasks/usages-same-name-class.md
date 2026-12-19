---
id: usages-same-name-class
title: Find Usages / Rename 不把别的包里同名类的成员当成同一个符号
features: "Find Usages（Alt+F7）；Rename（Shift+F6）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-same-name-class
pr: 675
claimed: 2026-12-19
files:
  - src/index/nav.rs
---

## 要做什么

#674 实测时看到：在 `a.Repo` 的 `fun load()` 上 Alt+F7，Declarations 组里还列出 `demo.data.Repo`（另一个包里同名的类）的 `fun load()`。`nav::SameSymbol::related` 只按类的简单名比较，两个包里都叫 `Repo` 就被当成同一个类（或上下级），它的成员、通过它解析到的用法都算成“我们的”，Rename 也会一起改。IntelliJ 按 PSI 解析，不同包的同名类是不同的类。

## 进度

### 2026-12-19

- 认领。
- `SameSymbol` 记下声明所在类的完整 container，`related(path, container)` 遇到简单名相同的类时用 `same_type` 比：完整 container 要一样，不同文件时还要包名一样（`package_of` 读文件头，按路径缓存在 `packages`）。上下级（父类 / 子类）仍按简单名的 `chain` 判断，没改。
- `definitions`：接收者类型的成员分到同一档之后，如果这些成员属于几个同名的类（`a.Repo`、`b.Repo`），按 `jvm_type_scopes`（单个 import → 本包 → `import p.*`）挑出文件能看到的那个类的成员；扩展函数（文件里没有声明这个类型）不受影响。这样 `other` 包里 `r.load()` 的 Go to Declaration、Find Usages、Rename 都只认 `other.Repo`。
- 测试 `a_same_named_class_of_another_package_is_another_type`（声明、同包用法、`import demo.Repo` 之后的用法、overrides）。
- Linux Xvfb 对照：Ref.kt（`demo.data.Repo`）的 `load` 上 Alt+F7，master 列 3 条（加上 other/Repo.kt 的声明和 other/Use2.kt 的用法），修好后只列声明 1 条。
- 剩下：包名和目录不一致的 Kotlin 文件仍按目录判断（同 `in_jvm_package`）；父类 / 子类链里的同名类型没区分包。
