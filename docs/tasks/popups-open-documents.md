---
id: popups-open-documents
title: Quick Definition、参数信息等弹窗读没保存的文件
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/popups-open-documents
pr: 657
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs, src/ui/file_editor/quick_definition.rs, src/ui/file_editor/parameter_info.rs, src/ui/file_editor/fixes.rs, src/ui/search_everywhere.rs]
---

## 要做什么

接着 #655 / #656：索引已经跟着没保存的文本走，跳转目标的行号是编辑器里的行号，但下面几处拿到目标后还读磁盘上的文件，
目标文件改过没保存时显示的内容和行对不上：

- Quick Definition（Ctrl+Shift+I）的定义片段；
- Parameter Info（Ctrl+P）和参数名提示（inlay）读声明的参数；
- Search Everywhere 的预览。

IntelliJ 读的都是 document。

## 进度

### 2026-12-18

- `index::service::FileReader`（`CodeIndex::reader()`）：可以 clone、送进后台任务，`read(path)` 先查打开文件的
  documents（#655 的 `CodeIndex.documents`），再读磁盘。Parameter Info（`parameter_info.rs`）和参数名提示
  （`fixes.rs` 的 `request_argument_names`）在后台用它读声明，当前文件直接用编辑器文本（documents 有 400ms 的去抖）。
- Quick Definition、Search Everywhere 预览改用 `CodeIndex::file_text`。
- Xvfb 上顺带发现：`demo.data.Repo(1).load()` 的 Ctrl+B / Quick Definition / Ctrl+P 混进了 Big.kt 里
  `RecentOrdersDataRepository.load(context)`，还排在前面。原因是 `nav::qualifier` 只会去掉空括号 `foo()`，
  带参数时取到的是 `1`，接收者类型没认出来。现在从 `)` 往回找配对的 `(`（跳过字符串里的括号），取调用名；
  `(x as Repo)` 这种括号表达式取括号里最后一个词。测试 `a_call_with_arguments_types_its_member`、
  `the_reader_prefers_an_open_files_unsaved_text`。
- 验证：`cargo test` 1118 个全过，release 构建 11 个警告（没新增）。Linux Xvfb：Ref.kt 加 `/** Loads it. */`、
  `load()` 改成 `load(times: Int)` 不保存，在 Usages.kt 的 `demo.data.Repo(1).load(` 里 Ctrl+P 只显示
  `times: Int` 和 “Loads it.”，Ctrl+Shift+I 只显示 Ref.kt 里新的声明。
- 没做：Copy Reference 读包名（`workspace/navigation.rs`）、意图里的 `fixes.rs:573` 等其他读磁盘的地方，
  它们只读包名或在保存后才用，影响小。
