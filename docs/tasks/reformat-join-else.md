---
id: reformat-join-else
title: "Reformat：单行代码块后单独一行的 else / catch / finally 接到同一行"
features: 重构与格式化
status: claimed
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/reformat-join-else
pr:
claimed: 2027-01-02
files: [src/domain/reformat.rs]
---

## 要做什么

`if (a) {b();}` 下一行是 `else {` 时，Reformat Code 把它原样留着；IntelliJ 的 “'else' on new line” 默认关，会接成 `{b();} else {`。`try { }` / `catch` 后的 `catch`、`finally` 同理。只有 `}` 单独一行时现在才会接。

## 进度
