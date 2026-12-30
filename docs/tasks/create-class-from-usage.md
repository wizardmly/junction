---
id: create-class-from-usage
title: Kotlin 里对找不到的类名按 Alt+Enter 生成类 / 接口 / 对象 / 枚举常量
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-class-from-usage
pr: 887
claimed: 2026-12-30
files: [src/index/create_class.rs, src/index/create_function.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

AS 里在找不到的类名上 Alt+Enter 有 “Create class 'Foo'” 等（`createFromUsage/createClass`），Junction 只有 Import class。补 class / interface / object / annotation 和枚举常量，可选放在当前文件或单独的新文件。

## 进度

- 2026-12-30：做完。`index::create_class::candidates` 返回 `NewType`（标题和可选位置），弹窗里先选标题再选位置（`Choice::CreateType` / `CreatePlace`）；新文件用 `FromUsage::new_file`，已存在时不提供 / 不覆盖；枚举常量用 `Declared::EnumConstant`。没做：就地模板、嵌套类、`a.b.Foo` 限定名。
