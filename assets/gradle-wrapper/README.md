# Gradle wrapper

New Project 生成的项目带这四个文件（`src/infra/project_writer.rs` 用 `include_bytes!` 编进程序）。

- 来源：Google 官方示例仓库 [android/compose-samples](https://github.com/android/compose-samples) 的 Jetchat。
- 许可：Apache License 2.0（脚本文件头和 jar 里的 `META-INF/LICENSE`）。
- `gradle-wrapper.jar` 的 SHA-256：`55243ef57851f12b070ad14f7f5bb8302daceeebc5bce5ece5fa6edb23e1145c`。
- Gradle 版本在 `gradle-wrapper.properties`（9.6.0），和 `src/domain/new_project.rs` 里的 AGP / Kotlin 版本一起升级。
