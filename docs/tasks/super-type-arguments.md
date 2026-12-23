---
id: super-type-arguments
title: 继承泛型父类型时，成员的类型代入实际类型
features: [代码补全, 类型推断]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/super-type-arguments
pr: 735
claimed: 2026-12-23
files: [src/index/super_types.rs, src/index/extensions.rs, src/index/kotlin_types.rs, src/index/nav.rs, src/infra/index_code_model.rs]
---

## 要做什么

- 索引里的父类型只有名字（`class TopicDao : BaseDao<Topic>` 只记 `BaseDao`），所以 `topicDao.load()` 推不出 `Topic`，后面的 `.` 补全和 Ctrl+B 都断掉；`channelFlow<Int> { }` 里 `send(element: E)` 也没代入成 `Int`。
- 从声明处读出父类型的类型实参，逐层代入，补全、类型推断、重载选择共用。

## 进度

### 2026-12-23

- 认领。
- 新文件 `src/index/super_types.rs`：`of` 读声明的头部（Kotlin 的 `:` 后面，Java 的 `extends` / `implements`），把子类的类型实参代入父类型；推不出的写 `?`。读过的头部按文件版本缓存。索引格式没变。
- `extensions::direct_supers` 用它，所以 `extensions::above` 给出的每一层父类型都带实参；`Infer::callee` 按成员所在的那一层取类型参数，隐式 `this` 的成员和父类型上的扩展函数同样。
- `nav::receiver_type`：Kotlin 调用先用真正的类型推断，再退到“集合元素”的猜法；以前 `dao.all().first().` 会得到类型参数 `T`。
- 补全里 `Map.Entry<K, V>` 的 `key` / `value` 也代入了；`ArrayDeque` 不再列两份 `add`。
- nowinandroid 上 10143 个调用和成员名：1 处变了（`getTopics().first().sortedBy` 从 11 个候选变成 1 个），总时间不变（约 11 秒）。
- 没做：Java 文件里的推断（`nav::receiver_type` 走声明那一行的文本，`T` 不代入）；在 Windows 上手动试。
