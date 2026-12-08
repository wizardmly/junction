---
id: ux-completion-kind-icons
title: 体验：补全列表每项左边显示类 / 函数 / 属性图标
features: "代码补全"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-completion-kind-icons
pr: 435
claimed: 2026-12-08
files:
  - vendor/gpui-component/src/input/popovers/completion_menu.rs
  - src/ui/completion.rs
---

## 要做什么

Android Studio 的补全列表每一项左边都有种类图标（类、接口、枚举、函数、方法、字段、属性、变量、常量、包），扫一眼就知道是什么。Junction 的补全项只有名字和灰色的容器 / 包名，没有图标。

## 进度

- 2026-12-08：vendor 的补全菜单（`input/popovers/completion_menu.rs`）加了全局 `CompletionKindIcons`（`Rc<dyn Fn(CompletionItemKind) -> Option<Icon>>`），设了它时每项名字前画一个 16px 图标，没图标的项（关键字）留同样宽度的空白；没设时和以前一样。应用在 `ui::completion::init` 里注册 `kind_icon`：CompletionItemKind → `as_icons`（CLASS / STRUCT / CONSTRUCTOR → CLASS，INTERFACE，ENUM，FUNCTION，METHOD，FIELD / ENUM_MEMBER → FIELD，PROPERTY，VARIABLE，CONSTANT，MODULE → PACKAGE，TYPE_PARAMETER → TYPE_ALIAS），和结构视图的 `navigate::symbol_icon` 一致。Xvfb 实测 nowinandroid 里 `navigationState.`、`Nia`、`NiaTheme(` 里 Ctrl+Space，图标都对。
- 剩下：参数用 AS 的 p 图标（需要 CandidateKind::Parameter 单独映射到一个 LSP kind，as_icons 里还没有 parameter 图标）；Kotlin `object` 用 OBJECT_KOTLIN。
