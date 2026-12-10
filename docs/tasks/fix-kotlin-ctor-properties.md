---
id: fix-kotlin-ctor-properties
title: Kotlin 主构造函数里带修饰符的 val / var 参数没进 Structure 和索引
features: Structure、File Structure、Go to Symbol
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-kotlin-ctor-properties
pr: 477
claimed: 2026-12-10
files: src/index/symbols.rs（push 里 class_parameter 的判断一行和测试）, src/index/store.rs（CACHE_VERSION）
---

## 要做什么

`class Repo @Inject constructor(private val dao: Dao)` 这种主构造函数参数，AS 的 Structure、File Structure、Go to Symbol、Next / Previous Method 都把它当属性；Junction 只认第一个子节点就是 `val` / `var` 的参数，前面有 `private`、`override`、注解等修饰符的都漏掉了（nowinandroid 里的仓库类几乎全是这种写法）。改成看有没有 `val` / `var` 子节点，并把索引缓存版本加一让旧缓存重建。

## 进度
