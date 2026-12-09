---
id: ux-usages-every-occurrence
title: 体验：Find Usages 列出一行里的每一处用处
features: "Find Usages"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-every-occurrence
pr: 440
claimed: 2026-12-09
files:
  - src/index/nav.rs
---

## 要做什么

Find Usages 用 `git grep --column` 找候选，它每行只报第一处，所以 `foo(foo)`、`a.name = b.name` 这种一行两处的只算一条用处；第一处如果是注释、字符串或者别的同名符号，第二处真正的用处就丢了。IntelliJ 每处引用都算一条用处（同一行合成一行显示，计数按处算）。

## 进度

- 2026-12-09：`index::nav::usages` 解析 git grep 输出时，用 `word_columns(line, word, from)` 从报的列起找出这一行所有整词出现，每处一个候选；和桥接结果去重仍按（文件，行）；排序加上列。`usages_in_file` 判断声明：先把这个文件里名叫 `word` 的符号按行收成列表，某处的 UTF-16 列等于符号列就是声明，这一行没有哪处对上符号列时退回第一处（以前整行都算）。第一版每处都把同行所有命中再算一遍，`Composable`（255 条）要 2.4 秒，改成按行查表后 44.6 ms（master 46 ms），用 `JUNCTION_BENCH=…/nowinandroid JUNCTION_BENCH_AT=… cargo test --release bench_backend -- --ignored` 量的。Safe Delete 的“仍有用处”列表按“文件:行”去重。测试：`every_occurrence_on_a_line`。Xvfb 实测 nowinandroid 的 `navigationState` 属性。
