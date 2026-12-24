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

发布前保持以下位置一致（当前版本：`1.2.1`）：

- `Cargo.toml` 的 `[package] version`（`Cargo.lock` 中 `rbri18n-rust` 的版本由 Cargo 自动更新）。
- `build.rs` 不硬编码版本，而是从 Cargo 注入的 `CARGO_PKG_VERSION` 派生四段 PE 版本（`1.2.1` → `1.2.1.0`）；修改 `Cargo.toml` 后重新构建即可同步 VERSIONINFO。`scripts/build.ps1` 会在构建后读取 `Cargo.toml` 版本，断言 DLL 的 `FileVersion`/`ProductVersion` 均等于 `<version>.0` 并打印两者。
- `src/updater.rs` 的 `USER_AGENT`（`RBRi18n-rust/<version>`）。
- `scripts/package.ps1` 的 `-Version` 默认值。
- `README_zh.md` / `README.md` 的当前版本、打包示例与输出文件名（含启动器预期显示 `RBRi18n-rust (1.2.1.0)`）。
上游 C++ 项目 `geekerlw/RBRi18n` 的 1.3.2 是历史参考版本，不要随本项目版本号修改；它不再参与自动更新。自动更新的主源为本项目 GitHub 仓库 `XCLHove/RBRi18n-rust`（目录 `RBRi18n-rust`，分支 `main`），失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录与分支）。

## 发布流程

> 发布状态（2026-12-24）：**`v1.2.1` 已发布并验证**；`v1.2.0`、`v1.1.1`、`v1.1.0` 与更早的 `v1.0.0` 为历史记录（见下）。本版本补全简体中文翻译：相对 `v1.2.0` 为 `Translation.zh.json` 新增 278 条译文（表项 4050 → 4328，原有条目无改动），覆盖 RBR Controls 的车辆控制、换挡器、力反馈、震动/自适应扳机、配置向导与原版驾驶提示；`Language=zh` 下运行时待翻译清单由 98 项缩减至 70 项，保留项为动态值、键码、署名、版本或纯数字/符号。功能提交为 `0bfd7b80cfb713425a18642bcdcc7da2d2de5c6e`（`feat(i18n): 补全简体中文缺失翻译`），版本提交为 `91620d28bf88d66199748b6699c970208b2215ad`（`chore(release): 发布 RBRi18n-rust 1.2.1`）；附注标签 `v1.2.1`（标签对象 `39ff0c1ef161045b3a7e84635f663dd43102966c`，tagger 时间 2026-12-24T20:37:10+08:00，消息 `RBRi18n-rust 1.2.1`）指向 `91620d2`；推送后远端 `origin/main` 与标签 `v1.2.1` 均指向 `91620d2`，核对时 Gitee 镜像 `main` 与标签 `v1.2.1` 已同步到 `91620d2`（标签对象同为 `39ff0c1…`）。本地 `cargo fmt --all -- --check`、`cargo check --target i686-pc-windows-msvc`、`scripts/build.ps1 -Configuration Release` 与 `scripts/package.ps1 -Version 1.2.1 -SkipBuild` 已通过：本地 DLL 890,880 B（SHA-256 `54e2b1375308f20571af49023fa02d064cde570271cc26e3cea712d999f15625`，FileVersion/ProductVersion 均为 `1.2.1.0`）、zip 807,182 B / 8 条目（SHA-256 `09a3c07ee9718dbadf6af7ac1f042b151f566401a653770c725ccacd124ae753`）。GitHub Actions run [51586509627](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51586509627)（run_number=5，`Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.2.1`，head_sha `91620d2…`；创建 2026-12-24T12:37:21Z、更新/完成 2026-12-24T12:38:53Z；job `build` id `159441137433`，12:37:32Z–12:38:52Z）completed/success，全部步骤 success、无测试步骤（步骤成功状态来自 jobs 摘要，未下载 CI 日志）。GitHub Release [RBRi18n-rust v1.2.1](https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.2.1)（id 496096946，名称 `RBRi18n-rust v1.2.1`，tag `v1.2.1`，非 draft、非 prerelease，created 2026-12-24T12:37:10Z，published 2026-12-24T12:38:47Z，即上海时间 2026-12-24 20:38:47，作者 `github-actions[bot]`）上传 CI clean 构建的 `RBRi18n-rust-v1.2.1.zip`（asset id 934440339；GitHub API 报告 **807,934 B / 789.0 KiB**，digest `sha256:1d96894d4cfff3929e449b3d4f79f032e8e7187465c3719aa8558b514c1319fa`，资产状态 `uploaded`；该线上资产未下载独立复核，包内文件与 CI DLL 的大小、哈希未实测，以 GitHub Release 资产为准）。Release 正文由 `scripts/release-notes.ps1` 按 `v1.2.0...v1.2.1` 的 3 个提交（`1d78471`、`0bfd7b8`、`91620d2`）生成，共 940 字符、3 个 `##` 分组（`## 新功能`、`## 文档`、`## 维护`）；本地脚本输出与 GitHub Release 实际正文完全一致（仅换行归一化），实际正文见下文。
>
> 以下为 `v1.2.0` 发布记录（2026-12-24）：**已发布并验证**；`v1.1.1`、`v1.1.0` 与更早的 `v1.0.0` 为历史记录（见下）。`v1.2.0` 新增本地翻译文件监听与热重载：按 `Language` 监听 `Translation.<Language>.json`，只从该文件重建翻译表，删除的 key 不再回退到 `User.<Language>.json` 而直接显示原文；无效 JSON 保留上次有效译文。功能提交为 `d753c03b9f15a7b2371268d0406b794d864cf806`（`feat(watcher): 监听翻译文件并热重载`），版本提交为 `2ddbd6492f9199b6797001f5b161019c2a423e28`（`chore(release): 发布 RBRi18n-rust 1.2.0`）；附注标签 `v1.2.0`（标签对象 `3576bb5fdea2339bd0adb56c12c7a762b7ba3e98`，tagger 时间 2026-12-24T19:38:03+08:00，消息 `RBRi18n-rust 1.2.0`）指向 `2ddbd64`；推送后远端 `origin/main` 与标签 `v1.2.0` 均指向 `2ddbd64`，核对时 Gitee 镜像 `main` 与 tag `v1.2.0` 已同步到 `2ddbd64`（标签对象同为 `3576bb5…`）。GitHub Actions run [51577070356](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51577070356)（run_number=4，`Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.2.0`，head_sha `2ddbd64…`；创建 2026-12-24T11:38:27Z、更新/完成 2026-12-24T11:39:55Z；job `build` id `159409604599`，11:38:30Z–11:39:55Z）completed/success，全部步骤 success、无测试步骤（步骤成功状态来自 jobs 摘要，未下载 CI 日志）。GitHub Release [RBRi18n-rust v1.2.0](https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.2.0)（id 496034299，名称 `RBRi18n-rust v1.2.0`，tag `v1.2.0`，非 draft、非 prerelease，created 2026-12-24T11:38:11Z，published 2026-12-24T11:39:51Z，即上海时间 2026-12-24 19:39:51，作者 `github-actions[bot]`）上传 CI clean 构建的 `RBRi18n-rust-v1.2.0.zip`（**800,354 B / 781.60 KiB ≈ 781.6 KiB，8 条目**，SHA-256 `daf495f3f03e3c9fe4411f30c7ac4fe49b456c59979fb49ff60714fea14a1a86`，GitHub digest 同值；内含 CI DLL `Plugins/RBRi18n-rust.dll` **885,248 B / 864.50 KiB**，SHA-256 `69b829c712acedb69ac7ab66da4dbfb9be0c74e8e4a691b255a74e9e70232ade`，`FileVersion`/`ProductVersion` 均为 `1.2.0.0`），与本地构建（DLL 890,880 B，SHA-256 `72bfe3d7…`；zip 799,652 B，SHA-256 `ffcde3b9…`；本地 DLL 的 `FileVersion`/`ProductVersion` 均为 `1.2.0.0`）不同，以 Release 资产为准。Release 正文由 `scripts/release-notes.ps1` 按 `v1.1.1...v1.2.0` 的 5 个非合并提交（`d753c03`、`79791fb`、`b40a471`、`c402205`、`2ddbd64`，含 v1.1.1 之后合入的三个文档提交）生成，共 1512 字符、3 个 `##` 分组（`## 新功能`、`## 文档`、`## 维护`）；本地脚本输出与 GitHub Release 实际正文完全一致（仅换行归一化），实际正文见下文。
>
> 以下为 `v1.1.1` 发布记录（2026-12-24）：**已发布并验证**；`v1.1.0` 与更早的 `v1.0.0` 为历史记录（见下）。`v1.1.1` 的 PE 版本资源修复提交为 `0e7bfdb0f04c20d5d610244cf0694a4130cbf799`（`fix(build): 为 DLL 嵌入 PE 版本资源`），版本提交为 `ef3129bd62cd438fbd201e568c5802ebc280d45a`（`chore(release): 发布 RBRi18n-rust 1.1.1`）；附注标签 `v1.1.1`（标签对象 `d2890c4b05c293b889e98da919f1816332b8870c`，tagger 时间 2026-12-24T00:16:36+08:00，消息 `RBRi18n-rust 1.1.1`）指向 `ef3129b`；发布时远端 `origin/main` 与标签 `v1.1.1` 均指向 `ef3129b`（Gitee 镜像当时也已同步到该提交）；发布后 `main` 追加了回填提交 `c402205` 及后续文档提交，标签 `v1.1.1` 保持指向 `ef3129b`（Gitee tag 对象同为 `d2890c4…`）。GitHub Actions run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，`Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.1`，head_sha `ef3129b…`；创建 2026-12-23T16:16:52Z、更新/完成 2026-12-23T16:18:34Z；job `build` 16:16:55Z–16:18:34Z）completed/success，全部步骤 success、无测试步骤（步骤成功状态来自 run 摘要，未下载 CI 日志）。GitHub Release [RBRi18n-rust v1.1.1](https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.1)（id 494871775，名称 `RBRi18n-rust v1.1.1`，tag `v1.1.1`，非 draft、非 prerelease，created 2026-12-23T16:16:36Z，published 2026-12-23T16:18:30Z，即上海时间 2026-12-24 00:18:30，作者 `github-actions[bot]`）上传 CI clean 构建的 `RBRi18n-rust-v1.1.1.zip`（**778,200 B / 759.96 KiB ≈ 760.0 KiB，8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`，GitHub digest 同值；内含 CI DLL `Plugins/RBRi18n-rust.dll` **834,560 B / 815.0 KiB**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`），与本地构建（DLL 839,168 B / zip 777,391 B）不同，以 Release 资产为准。Release 正文由 `scripts/release-notes.ps1` 按 `v1.1.0...v1.1.1` 的 4 个提交（`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`）生成，共 1327 字符、3 个 `##` 分组（`## 问题修复`、`## 文档`、`## 维护`）；本地脚本输出与 GitHub Release 实际正文完全一致（仅换行归一化），实际正文见下文。
>
> 以下为 `v1.1.0` 历史记录（2026-12-23）：版本提交为 `d1914f6`（`chore(release): 发布 RBRi18n-rust 1.1.0`），附注标签 `v1.1.0`；GitHub Actions run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（`Build & Release`，success，全部步骤 success、无测试步骤）创建了 GitHub Release [RBRi18n-rust v1.1.0](https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.0)（id 494825872，published 2026-12-23 15:45:19 UTC），上传 CI clean 构建的 `RBRi18n-rust-v1.1.0.zip`（777,668 B，SHA-256 `b972f0ca…`；内含 CI DLL 833,536 B，SHA-256 `61254b64…`），与本地构建（zip 776,964 B / DLL 838,144 B）不同，以 Release 资产为准；Gitee 镜像 `main` 与 tag `v1.1.0` 已同步到 `d1914f6`。

1. 同步版本号并构建、打包（需要 MSVC Build Tools 与 Windows SDK：`build.rs` 通过 `winresource` 调用 SDK 的 `rc.exe` 在构建期编译 VERSIONINFO；不编译任何 C 源码，`rc.exe` 仅构建时需要）：

   ```powershell
   cargo fmt --all -- --check
   cargo check --target i686-pc-windows-msvc
   pwsh -File scripts\build.ps1
   pwsh -File scripts\package.ps1 -Version 1.2.1 -SkipBuild
   ```

   `build.ps1` 会在 PE machine 检查后读取 `Cargo.toml` 版本，断言 DLL 的 `FileVersion`/`ProductVersion` 均为 `<version>.0`（当前 `1.2.1.0`）并打印；`package.ps1` 默认 `-Version` 为 `1.2.1`。

2. 按 Conventional Commits 提交变更。

3. 创建并推送版本标签（推荐附注标签）：

   ```powershell
   git tag -a v1.2.1 -m "RBRi18n-rust 1.2.1"
   git push origin main
   git push origin v1.2.1
   ```

4. `.github/workflows/build-release.yml` 对 `v*` 标签执行：
   - 检出完整历史与标签，提取标签版本号（如 `v1.2.1` → `1.2.1`）。
   - 构建 Release DLL，打包 `Release/RBRi18n-rust-v<version>.zip`。
   - 运行 `scripts/release-notes.ps1`，从**上一个 `v*` 标签到当前标签**之间的非合并提交生成中文 release notes；`v1.0.0` 为首次发布（使用当前标签的全部提交），`v1.1.0` 为 `v1.0.0` 之后的增量发布（历史），`v1.1.1` 为 `v1.1.0` 之后的增量发布（已验证，使用 `v1.1.0...v1.1.1` 之间的 4 个提交，含 v1.1.0 之后合入的两个文档提交 `00065e5`、`66e5220`）。
   - `v1.2.1` 的上一标签为 `v1.2.0`，已验证其 release notes 按 `v1.2.0...v1.2.1` 之间的 3 个非合并提交生成。
   - `v1.2.0` 的上一标签为 `v1.1.1`，已验证其 release notes 按 `v1.1.1...v1.2.0` 之间的 5 个非合并提交生成。
   - 创建 GitHub Release，发布标题为 `RBRi18n-rust v<version>`，正文为生成的 release notes，并上传 zip。

   `v1.0.0` 首次发布与 `v1.1.0` 增量发布均已实跑成功（历史）；`v1.1.0` 的 run 为 51372345100，正文按 `v1.0.0...v1.1.0` 的 3 个提交生成（`## 新功能` + `## 维护`），实际内容见下文。`v1.1.1` 也已实跑成功：run 51379414134，正文按 `v1.1.0...v1.1.1` 的 4 个提交生成（`## 问题修复` + `## 文档` + `## 维护`，1327 字符），实际内容见下文。`v1.2.0` 也已实跑成功：run 51577070356，正文按 `v1.1.1...v1.2.0` 的 5 个提交生成（`## 新功能` + `## 文档` + `## 维护`，1512 字符），实际内容见下文。`v1.2.1` 也已实跑成功：run 51586509627，正文按 `v1.2.0...v1.2.1` 的 3 个提交生成（`## 新功能` + `## 文档` + `## 维护`，940 字符），实际内容见下文。

### Release notes 格式

`scripts/release-notes.ps1` 输出的正文结构固定。以下先列最近一次已验证的 `v1.2.1` 实际生成的 release notes 正文（对应 run 51586509627 与 Release `RBRi18n-rust v1.2.1`，2026-12-24；共 940 字符，3 个 `##` 分组；覆盖 `v1.2.0...v1.2.1` 区间的 3 个非合并提交：`1d78471`、`0bfd7b8`、`91620d2`，其中 `1d78471` 是 v1.2.0 之后合入的发布记录回填提交；本地脚本输出与 Release 实际正文完全一致，仅换行归一化；此处为脚本输出的 Markdown 源文，HTML 实体与反斜杠转义按原样保留，GitHub Release 渲染后显示为对应字符）：

```markdown
# RBRi18n-rust v1.2.1

发布日期：2026-12-24

## 新功能

- **i18n:** 补全简体中文缺失翻译 ([0bfd7b8](https://github.com/XCLHove/RBRi18n-rust/commit/0bfd7b80cfb713425a18642bcdcc7da2d2de5c6e))

## 文档

- **release:** 回填 v1.2.0 发布验证记录 ([1d78471](https://github.com/XCLHove/RBRi18n-rust/commit/1d7847126ef1dcf7a779095c5db455b7b78abca2))
  - 记录 v1.2.0 功能提交 d753c03、版本提交 2ddbd64、附注标签 v1.2.0 与 Actions run 51577070356
  - 核对 Release 496034299、CI zip 800,354 B、DLL 885,248 B、SHA-256 及 DLL 的 1.2.0.0 版本资源
  - 回填 v1.1.1...v1.2.0 的 5 提交 release notes、Gitee 同步与本地/CI 产物对比

## 维护

- **release:** 发布 RBRi18n-rust 1.2.1 ([91620d2](https://github.com/XCLHove/RBRi18n-rust/commit/91620d28bf88d66199748b6699c970208b2215ad))
  - 版本号升级为 1.2.1，同步 USER\_AGENT、打包脚本、工作流示例与 README
  - 收录简体中文翻译补全：新增 278 条 RBR Controls 与状态提示译文（Translation.zh.json 表项 4050 → 4328）
  - 更新 CONTRIBUTING 的 1.2.1 版本基线、发布步骤与本地构建校验记录

**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.2.0...v1.2.1
```

以下为 `v1.2.0` 实际生成的 release notes 正文（对应 run 51577070356 与 Release `RBRi18n-rust v1.2.0`，2026-12-24；共 1512 字符，3 个 `##` 分组；覆盖 `v1.1.1...v1.2.0` 区间的 5 个非合并提交：`d753c03`、`79791fb`、`b40a471`、`c402205`、`2ddbd64`，其中 `79791fb`/`b40a471`/`c402205` 是 v1.1.1 之后合入的三个文档提交；本地脚本输出与 Release 实际正文完全一致，仅换行归一化；此处为脚本输出的 Markdown 源文，HTML 实体与反斜杠转义按原样保留，GitHub Release 渲染后显示为对应字符）：

```markdown
# RBRi18n-rust v1.2.0

发布日期：2026-12-24

## 新功能

- **watcher:** 监听翻译文件并热重载 ([d753c03](https://github.com/XCLHove/RBRi18n-rust/commit/d753c03b9f15a7b2371268d0406b794d864cf806))
  - 按 Language 监听 Translation.&lt;Language&gt;.json，防抖后仅从该文件重建翻译表
  - 删除的 key 不再回退到 User 等文件，直接显示游戏原文；无效 JSON 保留上次有效译文
  - 插件销毁时取消监听并等待线程退出，同步更新中英文 README

## 文档

- 移除 ANALYSIS 与 PARITY 文档 ([79791fb](https://github.com/XCLHove/RBRi18n-rust/commit/79791fb22518f80c8793e9ab22cbe73af9e9bcc9))
  - 删除 docs/ANALYSIS.md 与 docs/PARITY.md
  - 清理 CONTRIBUTING 与 src/lib.rs 中指向已删除文档的引用
- **release:** 校正 v1.1.1 发布后的分支指向说明 ([b40a471](https://github.com/XCLHove/RBRi18n-rust/commit/b40a47138923ee19787c7128549e12b29e0a9b98))
  - 区分发布时 main 与标签均指向 ef3129b，以及发布后 main 追加回填提交
  - 记录 Gitee 镜像 main 已同步发布提交与回填提交，标签保持指向 ef3129b
- **release:** 回填 v1.1.1 发布验证记录 ([c402205](https://github.com/XCLHove/RBRi18n-rust/commit/c402205abe3b112d4e496c527e6cc85d0b69f67d))
  - 记录 v1.1.1 版本提交、附注标签、Actions run 51379414134 与 Release 494871775
  - 核对 CI 资产 zip 778,200 B、DLL 834,560 B、SHA-256 及 DLL 的 1.1.1.0 版本资源
  - 回填 v1.1.0...v1.1.1 的 4 提交 release notes、Gitee 同步与本地/CI 产物对比

## 维护

- **release:** 发布 RBRi18n-rust 1.2.0 ([2ddbd64](https://github.com/XCLHove/RBRi18n-rust/commit/2ddbd6492f9199b6797001f5b161019c2a423e28))
  - 版本号升级为 1.2.0，同步 USER\_AGENT、打包脚本、工作流示例与 README
  - 收录 Translation.&lt;Language&gt;.json 热重载：仅从被监听文件重建翻译表，删除的 key 直接显示原文
  - 更新 CONTRIBUTING 的 1.2.0 版本基线、发布步骤与本地构建校验记录

**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.1.1...v1.2.0
```

以下为 `v1.1.1` 实际生成的 release notes 正文（对应 run 51379414134 与 Release `RBRi18n-rust v1.1.1`，2026-12-24；共 1327 字符，3 个 `##` 分组；覆盖 `v1.1.0...v1.1.1` 区间的 4 个提交：`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`，其中 `00065e5`/`66e5220` 是 v1.1.0 之后合入的两个文档提交；本地脚本输出与 Release 实际正文完全一致，仅换行归一化；此处为脚本输出的 Markdown 源文，HTML 实体与反斜杠转义按原样保留，GitHub Release 渲染后显示为对应字符）：

```markdown
# RBRi18n-rust v1.1.1

发布日期：2026-12-24

## 问题修复

- **build:** 为 DLL 嵌入 PE 版本资源 ([0e7bfdb](https://github.com/XCLHove/RBRi18n-rust/commit/0e7bfdb0f04c20d5d610244cf0694a4130cbf799))
  - 新增构建期依赖 winresource，通过 MSVC rc.exe 编译 VERSIONINFO 并由 Cargo 链接进 DLL
  - 从 Cargo.toml 版本派生四段版本号，写入 FileVersion、ProductVersion 及产品信息等字段
  - 使用 en-US 资源语言块，FILETYPE 设为 VFT\_DLL；原 C++ 版由 RBRi18n.rc 提供同类资源
  - build.ps1 校验 DLL 的文件版本/产品版本与 Cargo 版本一致并打印，防止再次发布空版本

## 文档

- **readme:** 精简项目说明末尾条目 ([00065e5](https://github.com/XCLHove/RBRi18n-rust/commit/00065e50f0164f1fe68e5ee28098d80f5a10653b))
  - 移除中文 README 项目说明的运行时标识与当前版本两点
  - 同步移除英文 README 对应两点，保留插件路径、目录、日志与 32 位要求
- **release:** 回填 v1.1.0 发布验证记录 ([66e5220](https://github.com/XCLHove/RBRi18n-rust/commit/66e52204642423d519216758a582860828294e38))
  - 记录 GitHub Actions run 51372345100 与 Release v1.1.0 实际结果
  - 回填 CI 资产与 DLL 大小、SHA-256，区分本地与 Release 产物
  - 清理待发布占位并保留 v1.0.0 历史记录

## 维护

- **release:** 发布 RBRi18n-rust 1.1.1 ([ef3129b](https://github.com/XCLHove/RBRi18n-rust/commit/ef3129bd62cd438fbd201e568c5802ebc280d45a))
  - 版本号升级为 1.1.1，同步 USER\_AGENT、打包脚本、README 与发布示例
  - 收录 PE 版本资源修复，启动器可按 FileVersion/ProductVersion 显示 RBRi18n-rust (1.1.1.0)
  - 更新 CONTRIBUTING、ANALYSIS 与 PARITY 的 1.1.1 状态、构建核对与发布前记录

**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.1.0...v1.1.1
```

> `v1.1.1` 正文由提交信息生成，其中“启动器可按 FileVersion/ProductVersion 显示 RBRi18n-rust (1.1.1.0)”是发布说明的表述；版本资源已由 `GetFileVersionInfo` 与 PE 解析确认，但**启动器 UI 仍未实际打开验证**。

以下为 `v1.1.0`（历史）实际生成的 release notes 正文（对应 run 51372345100 与 Release `RBRi18n-rust v1.1.0`，2026-12-23；共 1136 字符，2 个 `##` 分组；此处为脚本输出的 Markdown 源文，HTML 实体与反斜杠转义按原样保留，GitHub Release 渲染后显示为对应字符）：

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
- `v1.0.0` 为首次发布（没有 previous tag），`完整变更记录` 指向当前标签的提交列表；`v1.1.0` 的 previous tag 为 `v1.0.0`（历史），真实 CI 已按 `v1.0.0...v1.1.0` 区间生成上述 3 个提交（`885057a`、`8fcb14f`、`d1914f6`）的 release notes，`完整变更记录` 指向 `compare/v1.0.0...v1.1.0`；`v1.1.1` 的 previous tag 为 `v1.1.0`，真实 CI 已按 `v1.1.0...v1.1.1` 区间生成上述 4 个提交（`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`，含 v1.1.0 之后合入的两个文档提交）的 release notes（`## 问题修复` + `## 文档` + `## 维护`，1327 字符），`完整变更记录` 指向 `compare/v1.1.0...v1.1.1`；`v1.2.0` 的 previous tag 为 `v1.1.1`，真实 CI 已按 `v1.1.1...v1.2.0` 区间生成上述 5 个提交（`d753c03`、`79791fb`、`b40a471`、`c402205`、`2ddbd64`，含 v1.1.1 之后合入的三个文档提交）的 release notes（`## 新功能` + `## 文档` + `## 维护`，1512 字符），`完整变更记录` 指向 `compare/v1.1.1...v1.2.0`；`v1.2.1` 的 previous tag 为 `v1.2.0`，真实 CI 已按 `v1.2.0...v1.2.1` 区间生成上述 3 个提交（`1d78471`、`0bfd7b8`、`91620d2`，含 v1.2.0 之后合入的发布记录回填提交）的 release notes（`## 新功能` + `## 文档` + `## 维护`，940 字符），`完整变更记录` 指向 `compare/v1.2.0...v1.2.1`。
- 可在本地预览（未打标签时会回退到 `HEAD`）：

  ```powershell
  pwsh -File scripts\release-notes.ps1 -Version 1.2.1 -Tag v1.2.1 -OutputPath release-notes.md
  ```

  `v1.2.1` 已打标签，本地预览与 CI 一样使用 `v1.2.0...v1.2.1` 区间（本地脚本输出已与 Release 实际正文核对一致，仅换行归一化）；`v1.2.0`、`v1.1.1` 与 `v1.1.0` 已打标签（历史），其本地预览与历史 CI 一样分别使用 `v1.1.1...v1.2.0`、`v1.1.0...v1.1.1`、`v1.0.0...v1.1.0` 区间；未打标签的新版本会回退到 `HEAD` 并给出提示。`release-notes.md` 已列入 `.gitignore`，不随仓库提交。
