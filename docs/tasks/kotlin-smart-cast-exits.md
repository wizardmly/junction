---
id: kotlin-smart-cast-exits
title: Kotlin smart cast：`&&` 右边和 `if (x !is T) return` 之后
features: [代码索引与跳转, 代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-smart-cast-exits
pr: 710
claimed: 2026-12-20
files: [src/index/nav.rs]
---

## 要做什么

接 kotlin-smart-cast（#709）剩下的：`x is T && x.ok` 的 `&&` 右边，和 `if (x !is T) return`（`throw` / `continue` / `break`）之后的代码，也按 `T` 解析 `x` 的成员。

## 进度

### 2026-12-20

- 认领。
- 做完。`nav::smart_cast` 加两种：光标所在行上 `name is T &&` 之后（中间没有 `||`、`;`、`{`、`}`，括号没有先闭合）；往外走每层 `{` 时，在这一层（不是更里面的块）里光标前找 `if (name !is T) return|throw|continue|break`（也认 `{ return …`）。文本里没有 ` is ` 也没有 `!is ` 时直接跳过。
- 测试加在 `a_smart_cast_types_its_branch`（`||` 不算、`(x is T) && x.` 不算、里层块的 return 不算、块里先做别的事再 return 不算）；Linux Xvfb 实测 nowinandroid（NewsFeed.kt 临时加 `if (feedState !is NewsFeedUiState.Success) return 0`，下一行 `feedState.` 补全第一项是 `feed`）。
- 剩下：`x as T` 语句之后、`if (x is T) … else` 的 else、`when` 的 `!is T -> return`。
