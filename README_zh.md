# RBRi18n-rust

**中文** | [English](README.md)

## 项目说明

RBRi18n-rust 是 **Richard Burns Rally（RBR）** 的 32 位国际化插件，使用 Rust 重写了原 C++ 插件 RBRi18n。它在游戏进程内加载翻译、替换游戏菜单与文本，并自绘支持中文、日文、俄文等字符的文本。

- 插件：`Plugins\RBRi18n-rust.dll`
- 翻译与日志目录：`<游戏根目录>\RBRi18n-rust\`
- 日志：`<游戏根目录>\RBRi18n-rust\RBRi18n-rust.log`
- 仅支持 32 位 RBR（`i686-pc-windows-msvc`）。
- 运行时标识为 `RBRi18n-rust`：配置节为 `[RBRi18n-rust]`，旧的 `[RBRi18n]`、`RBRi18n\` 和 `RBRi18n.dll` 不再使用。
- 当前版本：`1.0.0`。

## 原项目仓库地址

- 上游 C++ 项目：[geekerlw/RBRi18n](https://github.com/geekerlw/RBRi18n)
- RBRi18n-rust 以原项目 1.3.2 版本的行为为参考进行重实现；上游仓库仅作为历史参考与归属说明，不再参与自动更新。自动更新从本项目仓库获取翻译文件，详见下文“配置”。

## 项目原理

- 插件导出 `RBR_CreatePlugin(IRBRGame*)` 返回 `IPlugin`；首次调用 `GetName()` 时读取配置、加载翻译、创建字体并安装钩子。
- 使用纯 Rust 内联 hook 引擎（`detour` + `iced-x86`）挂钩 `IRBRGame::WriteText`、`SetFont`、`SetMenuColor`、`SetColor`、菜单文本函数 `sub_4728F0` 与 `IDirect3DDevice9::EndScene`。
- `WriteText` 命中翻译时跳过游戏原文并将译文入队；菜单文本经宽字符格式化后查表翻译；`EndScene` 之前由 GDI 逐字形生成 D3D9 纹理并绘制，随后恢复游戏原有的 D3D 状态。
- 文本按 640×480 基准映射，带 DPI 补偿、宽屏居中，主菜单右对齐。
- 游戏启动 5 秒后，后台线程从本项目 GitHub 仓库 `XCLHove/RBRi18n-rust` 的 `RBRi18n-rust/` 目录（`main` 分支）获取当前语言的翻译文件；GitHub 主源失败时整批回退到 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录与分支）。一次源尝试先把全部匹配文件下载并校验到内存（单响应上限 16 MiB、单源暂存上限 64 MiB），全部成功后才逐个写入同目录临时文件、原子替换并热重载；下载或校验失败的尝试不会改动本地文件。GitHub 完整成功时不会访问 Gitee。可通过配置键或环境变量关闭自动更新（见下文“配置”）。
- 翻译从 `<游戏根目录>\RBRi18n-rust\` 下所有匹配 `*.<Language>.json` 的文件加载，按文件名升序合并；支持分类对象格式和旧版扁平格式，相同 key 由后加载的文件覆盖。

## 配置

配置位于游戏根目录 `RichardBurnsRally.ini` 的 `[RBRi18n-rust]` 节，所有键均可省略，默认值如下：

```ini
[RBRi18n-rust]
Language=zh
AutoUpdate=true
FontFamily=SimHei
FontSizeSmall=7
FontSizeBig=8
FontSizeDebug=6
FontSizeHeading=8
FontSizeMenu=8
ColorBackground=FF323232
ColorSelection=FFFF0000
ColorIcon=FFC8C8C8
ColorText=FFFFFFFF
ColorHeading=FFFFFFFF
;DisableCategories=tutorial,dailystages
```

- `Language`：加载文件名后缀为 `.<Language>.json` 的翻译文件，默认 `zh`；设为 `en` 且没有对应翻译时保留游戏英文原文。
- `AutoUpdate`：是否在启动后运行后台翻译更新线程，默认 `true`。可接受值（ASCII 大小写不敏感，允许首尾空格/制表符/换行与首尾成对双引号）：`true`、`1`、`yes`、`on` 启用；`false`、`0`、`no`、`off` 禁用。空值、拼写错误等无效值保持默认值 `true`；INI 不支持行内注释，`AutoUpdate=false ; 注释` 会被判为无效值而保持启用。设为 `false` 时仍照常读取并加载本地翻译，只是不启动更新线程：不访问网络/镜像，仅写一条禁用日志。
- `RBR_I18N_RUST_DISABLE_UPDATE`：环境变量，值（去除首尾空白后）为 `1` 或 ASCII 大小写不敏感的 `true` 时禁用自动更新，只要设为该值就覆盖 `AutoUpdate=true`；其它值或不设置则不影响。`AutoUpdate=false` 与之一同生效时以配置禁用为准。两种禁用都不会影响本地翻译加载。
- 自动更新源：主源为 GitHub 仓库 [XCLHove/RBRi18n-rust](https://github.com/XCLHove/RBRi18n-rust)，API 为 `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`；失败后整批回退到 Gitee 镜像 [xclhove/RBRi18n-rust](https://gitee.com/xclhove/RBRi18n-rust)，API 为 `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`。列表获取/解析失败、无匹配文件、任一文件下载失败、响应超限、JSON 校验失败、暂存总量超过 64 MiB，或提交阶段写临时文件/重命名失败，都会使当前源尝试失败并回退（GitHub 完整成功时不会触达 Gitee）。一次尝试会先把全部匹配文件下载并校验到内存，全部成功后才逐个写入同目录临时文件、原子替换并热重载；下载/校验阶段失败的尝试不改动本地文件。若提交阶段中途失败，已替换的前序文件会保留，该源记为失败并由下一源整批重试，失败的那一个临时文件会被清理且原文件保留。
- 自动更新日志：禁用时为 `[i18n] Auto-update disabled by configuration`（`AutoUpdate=false`）或 `[i18n] Auto-update disabled by RBR_I18N_RUST_DISABLE_UPDATE`（环境变量）；回退时记 `[i18n] Update from GitHub failed; trying Gitee mirror`，全部源失败后再记 `[i18n] Update failed from all sources`。`[i18n] Remote update: N file(s) refreshed` 中的 `N` 是实际成功替换的去重文件数；成功时总结一次，全部源失败时仅当至少一个源返回过非空匹配列表才输出该总结（无文件成功替换时为 `0 file(s)`），否则只保留各源的失败诊断日志。
- `FontFamily`：Windows 字体名（UTF-8），默认 `SimHei`。
- `FontSizeSmall` / `FontSizeBig` / `FontSizeDebug` / `FontSizeHeading` / `FontSizeMenu`：五套基准字号（480p 基准，随分辨率与 DPI 缩放，最小 8）。
- `ColorBackground` / `ColorSelection` / `ColorIcon` / `ColorText` / `ColorHeading`：菜单颜色，十六进制 `AARRGGBB` 或 `RRGGBB`，不要加引号。
- `DisableCategories`：逗号分隔的类别名，仅对分类格式生效；可用类别：`cars`、`dailystages`、`misc`、`options`、`rally`、`stages`、`tuning`、`tutorial`、`weather`。
- 翻译文件放在 `<游戏根目录>\RBRi18n-rust\`，UTF-8 编码；key 为游戏英文原文，value 为译文。例如：

```json
{
  "Options": "选项",
  "Quick Rally": "快速拉力赛"
}
```

- 未命中的非空 key 会记录到独立的 `<游戏根目录>\RBRi18n-rust\missing-translation.json`。它是待翻译清单，不作为翻译文件加载：顶层为按 key 排序写出的 JSON 对象，待翻译条目的值为空字符串 `""`，清单中已手工填写的非空译文会保留；旧版清单中的 `null` 会在启动时自动改写为 `""`。例如：

```json
{
  "Cancel": "",
  "Some untranslated label": ""
}
```

- 维护时请先关闭游戏，把 `""` 替换为译文，再将这些条目**合并**进一个当前语言的 `*.<Language>.json` 翻译文件。建议使用单独的自定义文件 `missing-translation.<Language>.json`（如 `missing-translation.zh.json`），因为自动更新会覆盖同名的 `Translation.*.json`。注意：翻译文件中的 `""` 按现有查找语义视为已提供译文，因此不要把仍含未翻译 `""` 占位的清单直接作为翻译文件加载——只合并/另存已经翻译的非空条目，或等全部翻译完成后再使用整份清单。若自定义文件已存在，必须合并而不是用新清单覆盖，否则先前添加的译文会丢失。当前语言翻译表中已存在的 key 会在启动时和翻译热重载后自动从清单移除（含值为 `""` 的条目）；尚未翻译的条目跨多次运行保留。

- 清单是单个文件，不按 `Language` 区分；切换语言前请先处理或备份当前清单。菜单中已格式化的文本可能含时间、车手名等动态内容，这些一次性条目可按需删除；删除整个清单可重置待翻译项。清单若无法读取、JSON 无效或结构不受支持（条目值须为字符串，或分类对象；旧版 `null` 仅用于迁移），本次运行不会改写它，只在日志中记录一次。

- 需要关闭自动更新时，在 `[RBRi18n-rust]` 中设置 `AutoUpdate=false`，或设置环境变量 `RBR_I18N_RUST_DISABLE_UPDATE=1`（也可为 `true`）；任一生效即可禁用，环境变量优先于 `AutoUpdate=true`。禁用时本地翻译仍正常加载。

## 构建流程

### 前置条件

- Windows 10/11。
- Rust stable（1.88+）及 `i686-pc-windows-msvc` target。
- MSVC Build Tools（含 x86 链接器与 Windows SDK）。仅构建时需要；运行时不需要 VC++ 运行库，也不需要 DirectX SDK，无 C 源码需要编译。

项目已通过 `.cargo/config.toml` 默认指定 `i686-pc-windows-msvc` 并启用静态 CRT（`+crt-static`）。

当前版本为 `1.0.0`；仓库不保留自动化测试，构建与打包脚本不执行测试步骤。

### 构建

在项目根目录执行：

```powershell
rustup target add i686-pc-windows-msvc
cargo build --release
```

Cargo 产物为 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll`；该名称由 Cargo lib target 决定。

推荐使用构建脚本，它会构建并暂存最终产物：

```powershell
# Release（默认）
pwsh -File scripts\build.ps1

# Debug（同样暂存到 Release\RBRi18n-rust.dll）
pwsh -File scripts\build.ps1 -Configuration Debug
```

构建脚本输出：`Release\RBRi18n-rust.dll`（32 位 PE）。

### 打包

```powershell
pwsh -File scripts\package.ps1 -Version 1.0.0
```

输出 `Release\RBRi18n-rust-v1.0.0.zip`，包内布局：

```
Plugins\RBRi18n-rust.dll
RBRi18n-rust\Translation.*.json
```

如 DLL 已构建，可加 `-SkipBuild` 只执行打包。推送 `v*` 标签时，`.github/workflows/build-release.yml` 会执行构建、打包并创建 GitHub Release。

提交信息与 release notes：提交内容使用中文，类型关键字遵循 [CONTRIBUTING.md](CONTRIBUTING.md) 中的 Conventional Commits 规范（可使用 `.gitmessage` 模板）；发布 Action 会调用 `scripts\release-notes.ps1`，按上一个 `v*` 标签以来的提交信息生成中文分组的 release notes。
