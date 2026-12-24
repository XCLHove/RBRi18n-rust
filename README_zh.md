# RBRi18n-rust

**中文** | [English](README.md)

## 项目说明

RBRi18n-rust 是 **Richard Burns Rally（RBR）** 的 32 位国际化插件，使用 Rust 重写了原 C++ 插件 RBRi18n。它在游戏进程内加载翻译、替换游戏菜单与文本，并自绘支持中文、日文、俄文等字符的文本。

- 插件：`Plugins\RBRi18n-rust.dll`
- 翻译与日志目录：`<游戏根目录>\RBRi18n-rust\`
- 日志：`<游戏根目录>\RBRi18n-rust\RBRi18n-rust.log`
- 仅支持 32 位 RBR（`i686-pc-windows-msvc`）。

## 原项目仓库地址

- 上游 C++ 项目：[geekerlw/RBRi18n](https://github.com/geekerlw/RBRi18n)
- RBRi18n-rust 以原项目 1.3.2 版本的行为为参考进行重实现；上游仓库仅作为历史参考与归属说明，不再参与自动更新。自动更新从本项目仓库获取翻译文件，详见下文“配置”。

## 项目原理

- 插件导出 `RBR_CreatePlugin(IRBRGame*)` 返回 `IPlugin`；首次调用 `GetName()` 时读取配置、加载翻译、创建字体并安装钩子。
- 使用纯 Rust 内联 hook 引擎（`detour` + `iced-x86`）挂钩 `IRBRGame::WriteText`、`SetFont`、`SetMenuColor`、`SetColor`、菜单文本函数 `sub_4728F0` 与 `IDirect3DDevice9::EndScene`。
- `WriteText` 命中翻译时跳过游戏原文并将译文入队；菜单文本经宽字符格式化后查表翻译；`EndScene` 之前由 GDI 逐字形生成 D3D9 纹理并绘制，随后恢复游戏原有的 D3D 状态。
- 文本按 640×480 基准映射，带 DPI 补偿、宽屏居中，主菜单右对齐。
- 游戏启动 5 秒后，后台线程从本项目 GitHub 仓库 `XCLHove/RBRi18n-rust` 的 `RBRi18n-rust/` 目录（`main` 分支）获取当前语言的翻译文件；GitHub 主源失败时整批回退到 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录与分支）。一次源尝试先把全部匹配文件下载并校验到内存（单响应上限 16 MiB、单源暂存上限 64 MiB），全部成功后才逐个写入同目录临时文件、原子替换并热重载；下载或校验失败的尝试不会改动本地文件。GitHub 完整成功时不会访问 Gitee。可通过配置键或环境变量关闭自动更新（见下文“配置”）。
- 翻译从 `<游戏根目录>\RBRi18n-rust\` 下所有匹配 `*.<Language>.json` 的文件加载，按文件名升序合并；支持分类对象格式和旧版扁平格式，相同 key 由后加载的文件覆盖。保留清单名——任何以 `missing-translation.` 开头并以当前 `.<Language>.json` 结尾的文件名（Unicode 小写不敏感）——虽同样匹配后缀，但被明确排除在加载之外；`Translation.<Language>.json`、自定义 `User.<Language>.json` 等翻译文件按文件名顺序加载。
- 游戏运行期间，后台监听线程只监听当前语言的 `<游戏根目录>\RBRi18n-rust\Translation.<Language>.json`（`Language=zh` 即 `Translation.zh.json`，默认即此；不受 `AutoUpdate=false` 影响）。文件被原地修改、原子替换、创建或删除后会自动热重载：先等待约 200 ms 让一次保存落盘，然后**只**从磁盘重新读取被监听的 `Translation.<Language>.json` 并整体替换内存中的翻译表。因此修改或新增的译文立即生效；从该文件删除的 key 会直接从翻译表移除，不再回退到 `User.<Language>.json` 或其它翻译文件，而是直接显示游戏原文。热重载不读取 `User.<Language>.json` 等其它 `*.<Language>.json` 文件（启动时仍按原有规则加载所有匹配文件）；目标文件被删除时会清空热重载翻译表并显示原文。新加入的 key 会立即生效并从待翻译清单中清理；已不存在于热重载表中的 key 仍属于缺失项。无效或只写入了半截的 JSON 会保留上一次有效译文并记录解析错误，后续有效保存会自动恢复。成功日志为 `[i18n] Hot-reloaded translation file <路径> (N entries)`；目标文件被删除时为 `[i18n] Translation file <路径> is missing; cleared translations (0 entries)`；开始监听记为 `[i18n] Watching translation file <路径> for changes`。`Language` 无法组成安全纯文件名时不启动监听并记录禁用日志。其它文件（`User.<Language>.json`、保留清单、临时文件、其它语言）的变更不会单独触发重载，也不参与重载结果；自动更新写入 `Translation.<Language>.json` 时同样会被监听并重载，最终翻译表只包含该文件的内容。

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
- 自动更新源：主源为 GitHub 仓库 [XCLHove/RBRi18n-rust](https://github.com/XCLHove/RBRi18n-rust)，API 为 `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`；失败后整批回退到 Gitee 镜像 [xclhove/RBRi18n-rust](https://gitee.com/xclhove/RBRi18n-rust)，API 为 `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`。列表获取/解析失败、无匹配文件、任一文件下载失败、响应超限、JSON 校验失败、暂存总量超过 64 MiB，或提交阶段写临时文件/重命名失败，都会使当前源尝试失败并回退（GitHub 完整成功时不会触达 Gitee）。一次尝试会先把全部匹配文件下载并校验到内存，全部成功后才逐个写入同目录临时文件、原子替换并热重载；下载/校验阶段失败的尝试不改动本地文件。若提交阶段中途失败，已替换的前序文件会保留，该源记为失败并由下一源整批重试，失败的那一个临时文件会被清理且原文件保留。自动更新不会下载或覆盖生成的待翻译清单：任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的保留清单名（Unicode 小写不敏感）无论作为列表的 `name` 还是下载 URL 末段出现都会被跳过；URL 文件名若以点或空格结尾也会被拒绝（Windows 会剥离这些尾随字符，可能别名覆盖受保护的文件名）。只更新其它 `*.<Language>.json`。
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

- 未命中的非空 key **不再写入日志**：C++ 原版一次性输出的 `[WriteText] Missing translation: {key}` / `[MenuText] Missing translation: {key}` 记录在 Rust 版中有意不再输出。缺失 key 只记录到按语言划分的待翻译清单 `<游戏根目录>\RBRi18n-rust\missing-translation.<Language>.json`：`Language=zh` 对应 `missing-translation.zh.json`，`Language=zh-Hant` 对应 `missing-translation.zh-Hant.json`。每种语言的清单相互独立、互不混用，切换 `Language` 时无需处理或备份另一种语言的清单；生成的临时文件名为 `missing-translation.<Language>.json.<pid>.tmp`。清单被禁用（`Language` 无法组成安全的纯文件名）或无法读写时，缺失 key 既不写入磁盘也不写日志，只保留清单自身的读/解析/写诊断日志。

- 该清单是维护用的待翻译清单，**不是翻译源**：它不会被当作翻译文件加载，自动更新也不会下载或覆盖它——`load_dir` 跳过所有保留清单名（任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的文件名，Unicode 小写不敏感；因此 `Language=foo.zh` 生成的 `missing-translation.foo.zh.json` 在切回 `Language=zh` 后也会被忽略），更新器对列表的 `name` 与下载 URL 末段应用同一规则。直接对当前活动清单路径调用 `load_file` 也会被拒绝：不加载、不改翻译表、不记日志。文件顶层为按 key 排序写出的 JSON 对象，待翻译条目的值为空字符串 `""`；清单中已手工填写的非空值在重写时会保留，但**不会生效**，只有合并进会被加载的翻译文件后才成为译文。同一语言清单中的旧版 `null` 会在启动时迁移为 `""`（迁移或清理导致内容变化时写回文件）。例如：

```json
{
  "Cancel": "",
  "Some untranslated label": ""
}
```

- 维护时可直接在游戏运行期间编辑当前语言的 `Translation.<Language>.json` 并保存，热重载会让修改立即生效（见上文“项目原理”）；若还要编辑待翻译清单，建议先关闭游戏，把清单中的 `""` 替换为译文，再将这些条目**合并**进当前语言会被加载的翻译文件，例如 `Translation.<Language>.json`。启动时仍可按原有规则使用单独的自定义覆盖文件 `User.<Language>.json`（如 `User.zh.json`）覆盖同名 key，但它不参与 `Translation.<Language>.json` 的热重载：热重载后翻译表只包含 `Translation.<Language>.json` 的内容，`User.<Language>.json` 中的条目不会生效，也不会作为删除 key 的回退；需要在热重载后继续生效的译文应写入 `Translation.<Language>.json`（并注意自动更新会覆盖官方 `Translation.*.json`）。**不要**用 `missing-translation.` 前缀命名自定义翻译文件：任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的文件名都保留给自动生成的待翻译清单，并被明确排除在加载与更新之外。注意：翻译文件中的 `""` 按现有查找语义视为已提供译文，因此不要把仍含未翻译 `""` 占位的清单直接作为翻译文件加载——只合并/另存已经翻译的非空条目，或等全部翻译完成后再使用整份清单。若自定义文件已存在，必须合并而不是用新清单覆盖，否则先前添加的译文会丢失。当前语言翻译表中已存在的 key 会在启动时和翻译热重载后自动从该语言的清单中移除（含值为 `""` 的条目）；尚未翻译的条目跨多次运行保留。清单中手填的非空值虽然会保留、不会因重启或重写丢失，但清单从不参与查找，因此仍需合并进已加载的翻译文件后才会生效。

- 从旧版升级：旧的共享文件 `missing-translation.json` 不再读取或写入，也不会自动迁移；若其中仍有需要保留的待翻译项，请把内容改名/复制为对应语言的 `missing-translation.<Language>.json` 并删除旧文件——它会成为该语言的新清单，其中非空值会保留，但仍需合并进已加载的翻译文件后才会生效；也可以直接把已翻译条目合并进已加载的翻译文件。旧文档曾建议把 `missing-translation.<Language>.json` 当作手工自定义翻译文件；该名称——以及任何其他以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的文件名——现归生成的待翻译清单所有且被排除加载。若你已有这样的手工翻译文件，请改名为 `User.<Language>.json`（或把条目合并进该文件），译文才会继续被加载并覆盖 `Translation.*.json`。

- 每种语言的清单相互独立：`Language=zh` 与 `Language=zh-Hant` 不会读写或共用彼此的条目，切换语言前无需处理或备份当前清单。菜单中已格式化的文本可能含时间、车手名等动态内容，这些一次性条目可按需删除；删除某一语言的整个清单可重置该语言的待翻译项。清单若无法读取、JSON 无效或结构不受支持（条目值须为字符串，或分类对象；旧版 `null` 仅用于迁移），本次运行不会改写它，只在日志中记录一次，此时缺失 key 也既不写入清单也不写日志。`Language` 为空、`.`/`..`、含路径分隔符、冒号、控制字符或 Windows 文件名非法字符（`< > " | ? *`）时无法组成安全的纯文件名，清单功能会被禁用。

- 需要关闭自动更新时，在 `[RBRi18n-rust]` 中设置 `AutoUpdate=false`，或设置环境变量 `RBR_I18N_RUST_DISABLE_UPDATE=1`（也可为 `true`）；任一生效即可禁用，环境变量优先于 `AutoUpdate=true`。禁用时本地翻译仍正常加载。

## 构建流程

### 前置条件

- Windows 10/11。
- Rust stable（1.88+）及 `i686-pc-windows-msvc` target。
- MSVC Build Tools（含 x86 链接器与 Windows SDK，构建脚本使用 SDK 的 `rc.exe` 嵌入 DLL 版本资源）。仅构建时需要；运行时不需要 VC++ 运行库，也不需要 DirectX SDK，无 C 源码需要编译。

项目已通过 `.cargo/config.toml` 默认指定 `i686-pc-windows-msvc` 并启用静态 CRT（`+crt-static`）。

当前版本为 `1.2.0`；DLL 内嵌 PE 版本资源（文件版本与产品版本均为 `1.2.0.0`），启动器会显示为 `RBRi18n-rust (1.2.0.0)`。仓库不保留自动化测试，构建与打包脚本不执行测试步骤。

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
pwsh -File scripts\package.ps1 -Version 1.2.0
```

输出 `Release\RBRi18n-rust-v1.2.0.zip`，包内布局：

```
Plugins\RBRi18n-rust.dll
RBRi18n-rust\Translation.*.json
```

如 DLL 已构建，可加 `-SkipBuild` 只执行打包。推送 `v*` 标签时，`.github/workflows/build-release.yml` 会执行构建、打包并创建 GitHub Release。

提交信息与 release notes：提交内容使用中文，类型关键字遵循 [CONTRIBUTING.md](CONTRIBUTING.md) 中的 Conventional Commits 规范（可使用 `.gitmessage` 模板）；发布 Action 会调用 `scripts\release-notes.ps1`，按上一个 `v*` 标签以来的提交信息生成中文分组的 release notes。
