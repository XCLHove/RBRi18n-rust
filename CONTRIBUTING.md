# 贡献与提交规范

RBRi18n-rust 的提交信息与 GitHub Release 说明使用同一套规范：**Conventional Commits**，提交内容使用**中文**。Action 在推送 `v*` 标签时，会按提交信息生成中文分组、统一格式的 release notes（见下文“发布流程”）。

## 提交信息格式

```text
<type>(<scope>)!: <summary>

<可选正文>

<可选 BREAKING CHANGE: 说明>
```

- `type` 必填，使用下表的英文关键字；它决定该提交在 release notes 中的中文分组，不属于正文文案。
- `scope` 可选，用括号注明影响范围；推荐使用下文的英文范围标识，会以加粗前缀显示在 release notes 中。
- `summary` 使用中文祈使语气，说明本次变更，不超过 72 个字符，末尾不加句号。
- `!` 可选，标记破坏性变更；也可在正文写 `BREAKING CHANGE: 中文说明`。这类提交会单独列在 **破坏性变更**。
- 正文可选，使用中文说明“做了什么、为什么”；以 `- ` 或 `* ` 开头的行会作为对应条目的子项出现在 release notes 中。
- 提交摘要、正文子项与破坏性说明在 release notes 中按纯文本显示：`&`、`<`、`>` 会被 HTML 转义，`\`、`` ` ``、`*`、`_`、`[`、`]` 会被反斜杠转义，因此不会意外触发 Markdown/HTML 格式。
- 未遵循格式的提交不会被丢弃，而是归入 release notes 的 **其他变更**。

### 类型与 release notes 分组

| type | release notes 分组 | 用途 |
| --- | --- | --- |
| `feat` | 新功能 | 新功能 |
| `fix` | 问题修复 | 缺陷修复 |
| `perf` | 性能优化 | 性能优化 |
| `refactor` | 重构 | 不改变行为的重构 |
| `docs` | 文档 | 文档 |
| `build` | 构建 | 构建脚本、依赖、打包 |
| `ci` | CI/CD | GitHub Actions、发布流程 |
| `test` | 测试 | 测试（本仓库当前不保留自动化测试） |
| `style` | 样式 | 仅格式/风格调整 |
| `chore` | 维护 | 维护性工作 |
| `revert` | 回滚 | 回滚 |

常用 `scope`：`plugin`、`hooks`、`font`、`translations`、`updater`、`config`、`log`、`build`、`release`、`docs`、`deps`。

### 示例

```text
feat(translations): 新增按语言划分的 missing-translation.zh.json 待翻译清单

- 使用空字符串记录未翻译条目，缺失 key 不再写入日志
- 在启动和翻译热重载后清理已翻译的 key
```

```text
fix(updater): 下载内容不是合法 JSON 时保留旧文件

远程响应在原子替换前完成校验，因此网络认证页或错误页面不会再覆盖本地可用的翻译文件。

BREAKING CHANGE: 翻译下载现在要求 HTTP 200 且响应为合法 JSON。
```

### 提交提示模板

仓库根目录的 `.gitmessage` 是提交信息模板。可在本地启用：

```powershell
git config commit.template .gitmessage
```

直接运行 `git commit` 时会显示格式提示；使用 `git commit -m` 时请自行按上述格式填写。

## 版本号

发布前保持以下位置一致（当前版本：`1.1.0`）：

- `Cargo.toml` 的 `[package] version`（`Cargo.lock` 中 `rbri18n-rust` 的版本由 Cargo 自动更新）。
- `src/updater.rs` 的 `USER_AGENT`（`RBRi18n-rust/<version>`）。
- `scripts/package.ps1` 的 `-Version` 默认值。
- `README_zh.md` / `README.md` 的打包示例与输出文件名。
- `docs/ANALYSIS.md`、`docs/PARITY.md` 中涉及 Rust 当前版本的说明与产物名。

上游 C++ 项目 `geekerlw/RBRi18n` 的 1.3.2 是历史参考版本，不要随本项目版本号修改；它不再参与自动更新。自动更新的主源为本项目 GitHub 仓库 `XCLHove/RBRi18n-rust`（目录 `RBRi18n-rust`，分支 `main`），失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录与分支）。

## 发布流程

> 发布状态（2026-12-23）：`v1.0.0` 已完成首次发布并实跑过该 workflow；`v1.1.0` 目前只完成版本号与发布文档准备（工作区改动，尚未提交、打标签或推送）。`v1.1.0` 的 Actions 运行、Release、CI 资产大小/SHA-256、发布日期与 release notes 正文均待发布成功后验证并回填（`V1.1.0-CI`）。

1. 同步版本号并构建、打包：

   ```powershell
   cargo fmt --all -- --check
   cargo check --target i686-pc-windows-msvc
   pwsh -File scripts\build.ps1
   pwsh -File scripts\package.ps1 -Version 1.1.0 -SkipBuild
   ```

2. 按 Conventional Commits 提交变更。

3. 创建并推送版本标签（推荐附注标签）：

   ```powershell
   git tag -a v1.1.0 -m "RBRi18n-rust 1.1.0"
   git push origin main
   git push origin v1.1.0
   ```

4. `.github/workflows/build-release.yml` 对 `v*` 标签执行：
   - 检出完整历史与标签，提取标签版本号（如 `v1.1.0` → `1.1.0`）。
   - 构建 Release DLL，打包 `Release/RBRi18n-rust-v<version>.zip`。
   - 运行 `scripts/release-notes.ps1`，从**上一个 `v*` 标签到当前标签**之间的非合并提交生成中文 release notes；`v1.0.0` 为首次发布（使用当前标签的全部提交），`v1.1.0` 为 `v1.0.0` 之后的增量发布（使用 `v1.0.0...v1.1.0` 之间的提交）。
   - 创建 GitHub Release，发布标题为 `RBRi18n-rust v<version>`，正文为生成的 release notes，并上传 zip。

   `v1.0.0` 首次发布已实跑成功；`v1.1.0` 的这次运行尚未触发，属于待发布/待验证项，不要提前写入 run id、资产大小/哈希或正文。

### Release notes 格式

`scripts/release-notes.ps1` 输出的正文结构固定。以下仅为格式示例（日期与短哈希为占位，示例只摘录一条新功能；`v1.1.0` 的真实 release notes 正文、实际发布日期与完整条目以打标签后脚本生成的结果为准，待发布后回填 `V1.1.0-CI`）：

```markdown
# RBRi18n-rust v1.1.0

发布日期：<YYYY-MM-DD>

## 新功能

- **translations:** 新增按语言划分的 missing-translation.zh.json 待翻译清单（[a1b2c3d](https://github.com/XCLHove/RBRi18n-rust/commit/...)）
  - 使用空字符串记录未翻译条目，缺失 key 不再写入日志
  - 在启动和翻译热重载后清理已翻译的 key

## 问题修复

...

**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.0.0...v1.1.0
```

- 分组顺序：破坏性变更、新功能、问题修复、性能优化、重构、文档、构建、CI/CD、测试、样式、维护、回滚、其他变更；没有条目的分组会被省略。
- 每条包含 scope（如有）、中文摘要以及指向提交的短哈希链接；正文中的 `- ` / `* ` 行作为子项保留。
- `v1.0.0` 为首次发布（没有 previous tag），`完整变更记录` 指向当前标签的提交列表；`v1.1.0` 的 previous tag 为 `v1.0.0`，因此指向 `compare/v1.0.0...v1.1.0`。
- 可在本地预览（未打标签时会回退到 `HEAD`）：

  ```powershell
  pwsh -File scripts\release-notes.ps1 -Version 1.1.0 -Tag v1.1.0 -OutputPath release-notes.md
  ```

  `v1.1.0` 尚未打标签时，脚本会回退到 `HEAD` 并给出提示；`release-notes.md` 已列入 `.gitignore`，不随仓库提交。
