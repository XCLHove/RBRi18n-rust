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

发布前保持以下位置一致（当前版本：`1.1.1`）：

- `Cargo.toml` 的 `[package] version`（`Cargo.lock` 中 `rbri18n-rust` 的版本由 Cargo 自动更新）。
- `build.rs` 不硬编码版本，而是从 Cargo 注入的 `CARGO_PKG_VERSION` 派生四段 PE 版本（`1.1.1` → `1.1.1.0`）；修改 `Cargo.toml` 后重新构建即可同步 VERSIONINFO。`scripts/build.ps1` 会在构建后读取 `Cargo.toml` 版本，断言 DLL 的 `FileVersion`/`ProductVersion` 均等于 `<version>.0` 并打印两者。
- `src/updater.rs` 的 `USER_AGENT`（`RBRi18n-rust/<version>`）。
- `scripts/package.ps1` 的 `-Version` 默认值。
- `README_zh.md` / `README.md` 的当前版本、打包示例与输出文件名（含启动器预期显示 `RBRi18n-rust (1.1.1.0)`）。
- `docs/ANALYSIS.md`、`docs/PARITY.md` 中涉及 Rust 当前版本、PE 版本资源与产物名的说明。

上游 C++ 项目 `geekerlw/RBRi18n` 的 1.3.2 是历史参考版本，不要随本项目版本号修改；它不再参与自动更新。自动更新的主源为本项目 GitHub 仓库 `XCLHove/RBRi18n-rust`（目录 `RBRi18n-rust`，分支 `main`），失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录与分支）。

## 发布流程

> 发布状态（2026-12-24）：`v1.1.0` 与更早的 `v1.0.0` 均已实跑成功（历史记录，见下）；**`v1.1.1` 正在发布中**。`v1.1.1` 的 PE 版本资源修复提交为 `0e7bfdb`（`fix(build): 为 DLL 嵌入 PE 版本资源`）；本地 `cargo fmt --all -- --check`、`cargo check --target i686-pc-windows-msvc`、`scripts/build.ps1`、`scripts/package.ps1 -Version 1.1.1 -SkipBuild` 已通过（本地 DLL 839,168 B / zip 777,391 B，DLL 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`）。但 `v1.1.1` 的版本提交、标签、GitHub Actions run、GitHub Release 与 Gitee 同步**尚未产生**；远端 CI 与 Release 验证待推送后回填，[docs/ANALYSIS.md](docs/ANALYSIS.md) §10.4 与 [docs/PARITY.md](docs/PARITY.md) §8.1 目前只记录本地已验证事实，不预填 run/Release 信息。
>
> 以下为 `v1.1.0` 历史记录（2026-12-23）：版本提交为 `d1914f6`（`chore(release): 发布 RBRi18n-rust 1.1.0`），附注标签 `v1.1.0`；GitHub Actions run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（`Build & Release`，success，全部步骤 success、无测试步骤）创建了 GitHub Release [RBRi18n-rust v1.1.0](https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.0)（id 494825872，published 2026-12-23 15:45:19 UTC），上传 CI clean 构建的 `RBRi18n-rust-v1.1.0.zip`（777,668 B，SHA-256 `b972f0ca…`；内含 CI DLL 833,536 B，SHA-256 `61254b64…`），与本地构建（zip 776,964 B / DLL 838,144 B）不同，以 Release 资产为准；Gitee 镜像 `main` 与 tag `v1.1.0` 已同步到 `d1914f6`。详细记录见 [docs/ANALYSIS.md](docs/ANALYSIS.md) §10.4 与 [docs/PARITY.md](docs/PARITY.md) §8.1。

1. 同步版本号并构建、打包（需要 MSVC Build Tools 与 Windows SDK：`build.rs` 通过 `winresource` 调用 SDK 的 `rc.exe` 在构建期编译 VERSIONINFO；不编译任何 C 源码，`rc.exe` 仅构建时需要）：

   ```powershell
   cargo fmt --all -- --check
   cargo check --target i686-pc-windows-msvc
   pwsh -File scripts\build.ps1
   pwsh -File scripts\package.ps1 -Version 1.1.1 -SkipBuild
   ```

   `build.ps1` 会在 PE machine 检查后读取 `Cargo.toml` 版本，断言 DLL 的 `FileVersion`/`ProductVersion` 均为 `<version>.0`（当前 `1.1.1.0`）并打印；`package.ps1` 默认 `-Version` 为 `1.1.1`。

2. 按 Conventional Commits 提交变更。

3. 创建并推送版本标签（推荐附注标签）：

   ```powershell
   git tag -a v1.1.1 -m "RBRi18n-rust 1.1.1"
   git push origin main
   git push origin v1.1.1
   ```

4. `.github/workflows/build-release.yml` 对 `v*` 标签执行：
   - 检出完整历史与标签，提取标签版本号（如 `v1.1.1` → `1.1.1`）。
   - 构建 Release DLL，打包 `Release/RBRi18n-rust-v<version>.zip`。
   - 运行 `scripts/release-notes.ps1`，从**上一个 `v*` 标签到当前标签**之间的非合并提交生成中文 release notes；`v1.0.0` 为首次发布（使用当前标签的全部提交），`v1.1.0` 为 `v1.0.0` 之后的增量发布（历史），`v1.1.1` 为 `v1.1.0` 之后的增量发布（待验证，将使用 `v1.1.0...v1.1.1` 之间的提交）。
   - 创建 GitHub Release，发布标题为 `RBRi18n-rust v<version>`，正文为生成的 release notes，并上传 zip。

   `v1.0.0` 首次发布与 `v1.1.0` 增量发布均已实跑成功（历史）；`v1.1.0` 的 run 为 51372345100，正文按 `v1.0.0...v1.1.0` 的 3 个提交生成（`## 新功能` + `## 维护`），实际内容见下文。`v1.1.1` 尚未推送标签，Actions 尚未运行；其 run、Release 与 release notes 结果待推送后回填。

### Release notes 格式

`scripts/release-notes.ps1` 输出的正文结构固定。以下为 `v1.1.0`（历史）实际生成的 release notes 正文（对应 run 51372345100 与 Release `RBRi18n-rust v1.1.0`，2026-12-23；共 1136 字符，2 个 `##` 分组；此处为脚本输出的 Markdown 源文，HTML 实体与反斜杠转义按原样保留，GitHub Release 渲染后显示为对应字符）：

```markdown
# RBRi18n-rust v1.1.0

发布日期：2026-12-23

## 新功能

- **translations:** 缺失翻译按语言写入清单且不再写日志 ([8fcb14f](https://github.com/XCLHove/RBRi18n-rust/commit/8fcb14fc88fa32a2e15bff304294fd896e620484))
  - 移除 WriteText 与 MenuText 的缺失翻译日志及跨路径去重集合
  - 按 Language 写入 missing-translation.&lt;Language&gt;.json，各语言清单相互独立
  - 加载与自动更新跳过保留清单名，防止占位条目被当成翻译；自定义覆盖文件改用 User.&lt;Language&gt;.json
  - 补充活动清单直接加载兜底与更新器文件名别名加固，同步 .gitignore 与全部文档
- **updater:** 支持关闭自动更新并增加 Gitee 镜像回退 ([885057a](https://github.com/XCLHove/RBRi18n-rust/commit/885057a7c4feb4a892828b778c66a0873016c149))
  - 新增 AutoUpdate 配置项（默认 true），禁用后只跳过更新线程，本地翻译照常加载
  - 将主更新源切换为 XCLHove/RBRi18n-rust，失败后整批回退 Gitee 镜像
  - 单源先下载并校验全部文件，再逐文件原子替换，避免下载或校验失败污染本地
  - 补充回退、全失败与禁用日志，同步中英文 README、CONTRIBUTING、ANALYSIS 与 PARITY

## 维护

- **release:** 发布 RBRi18n-rust 1.1.0 ([d1914f6](https://github.com/XCLHove/RBRi18n-rust/commit/d1914f6174510b9cf7dccba9b6b9558f0779222d))
  - 版本号升级为 1.1.0，同步 USER\_AGENT、打包脚本与发布工作流示例
  - 收录可关闭自动更新与 Gitee 镜像回退、按语言缺失翻译清单且不再写日志
  - 更新 README、CONTRIBUTING、ANALYSIS 与 PARITY 的 1.1.0 版本、本地产物与待发布记录

**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.0.0...v1.1.0
```

- 分组顺序：破坏性变更、新功能、问题修复、性能优化、重构、文档、构建、CI/CD、测试、样式、维护、回滚、其他变更；没有条目的分组会被省略。
- 每条包含 scope（如有）、中文摘要以及指向提交的短哈希链接；正文中的 `- ` / `* ` 行作为子项保留。
- `v1.0.0` 为首次发布（没有 previous tag），`完整变更记录` 指向当前标签的提交列表；`v1.1.0` 的 previous tag 为 `v1.0.0`（历史），真实 CI 已按 `v1.0.0...v1.1.0` 区间生成上述 3 个提交（`885057a`、`8fcb14f`、`d1914f6`）的 release notes，`完整变更记录` 指向 `compare/v1.0.0...v1.1.0`；`v1.1.1` 的 previous tag 将为 `v1.1.0`，其 release notes 尚未生成/验证（待推送并回填）。
- 可在本地预览（未打标签时会回退到 `HEAD`）：

  ```powershell
  pwsh -File scripts\release-notes.ps1 -Version 1.1.1 -Tag v1.1.1 -OutputPath release-notes.md
  ```

  `v1.1.1` 标签尚未创建，本地预览会回退到 `HEAD` 并给出提示；推送标签后与 CI 一样使用 `v1.1.0...v1.1.1` 区间。`v1.1.0` 已打标签（历史），其本地预览与历史 CI 一样使用 `v1.0.0...v1.1.0` 区间。`release-notes.md` 已列入 `.gitignore`，不随仓库提交。
