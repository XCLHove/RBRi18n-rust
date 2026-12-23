# RBRi18n（C++ 1.3.2）→ RBRi18n-rust 等价性矩阵（PARITY）

本文档逐项对照原 C++ 项目（`../RBRi18n`，1.3.2）与 Rust 重实现（`RBRi18n-rust`），并列出配置键/默认值、钩子、日志格式与**有意偏差**。工程分析、缺陷编号（R-xx）与修复理由见 [ANALYSIS.md](ANALYSIS.md)。

> **命名约定**：**上游/C++ 列**保留原项目名 `RBRi18n` 与其源码路径（`RBRi18n/...`、`[RBRi18n]`、`RBRi18n.dll`、`RBRi18n/` 等）；**Rust/当前运行时列**使用 `RBRi18n-rust`。Rust 版已彻底更名：运行时目录 `RBRi18n-rust\`、日志 `RBRi18n-rust\RBRi18n-rust.log`、INI 节 `[RBRi18n-rust]`、DLL `RBRi18n-rust.dll`、插件显示名 `RBRi18n-rust`、环境变量 `RBR_I18N_RUST_DISABLE_UPDATE`；旧 `[RBRi18n]`/旧目录/旧 DLL 名不读取、不兼容。上游仓库 `geekerlw/RBRi18n`、其 API `https://api.github.com/repos/geekerlw/RBRi18n/contents/RBRi18n?ref=main` 与版权署名**仅作为 C++ 历史分析保留原名**，不再是 Rust 自动更新的数据源。Rust 运行时从**本项目**更新：主源 GitHub `XCLHove/RBRi18n-rust`（API `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`，目录 `RBRi18n-rust`，分支 `main`），失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（API `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`，同一目录/分支）；INI 键 `AutoUpdate` 与环境变量 `RBR_I18N_RUST_DISABLE_UPDATE` 可关闭更新。缺失翻译清单按语言命名为 `missing-translation.<Language>.json`（不再是共享单文件），且缺失 key 不再写日志（D-39/D-41）。

- Rust 侧核对基线：`RBRi18n-rust/src` 最终源码（`lib.rs`、`plugin.rs`、`inline_hook.rs`、`hooks.rs`、`rbr.rs`、`state.rs`、`font.rs`、`config.rs`、`log.rs`、`translations.rs`、`updater.rs`）。其中配置、自动更新与缺失翻译处理已按 2026-12-23 已发布提交 `d1914f6` 的最终源码复核：`AutoUpdate`、GitHub 主源 + Gitee 镜像整批回退、两阶段暂存与新增日志；缺失 key 不再写日志（`TextSource`、`TextSource::log_label`、`logged_misses`、`MISSING_TRANSLATION_FILE` 已删除），只记入按语言的 `missing-translation.<Language>.json`，`enable_missing_report(i18n_dir, language)`、`translate_for(key)`、`missing_translation_file_name`、`is_missing_translation_report_name`，以及 `load_dir`/`parse_remote_entries` 跳过清单。
- v1.1.1 已发布核对（2026-12-24；版本提交 `ef3129b`，附注标签 `v1.1.1`）：`Cargo.toml` 版本 `1.1.1`，新增 `[build-dependencies] winresource = { version = "=0.1.34", default-features = false }`；`Cargo.lock` 的 `rbri18n-rust` 版本 `1.1.1`，新增 `winresource 0.1.34` 与 `version_check 0.9.5`；`build.rs` 强制 x86 + Windows + MSVC，从 `CARGO_PKG_VERSION` 派生四段版本，经 `winresource`（MSVC `rc.exe`）生成并链接 `VERSIONINFO`（`1.1.1.0`，详见 §8.1/P-181/R-35）；`scripts/build.ps1` 在 PE machine 检查后读取 `Cargo.toml` 版本并断言 DLL 的 `FileVersion`/`ProductVersion` 均为 `<version>.0` 并打印；`scripts/package.ps1` 默认 `-Version 1.1.1`；`src/updater.rs` 的 `USER_AGENT` 为 `RBRi18n-rust/1.1.1`；README 中英文已同步（当前版本、`rc.exe` 前置条件、预期启动器显示 `RBRi18n-rust (1.1.1.0)`、1.1.1 打包示例）；workflow 仅注释示例改为 `v1.1.1`，行为不变。修复提交 `0e7bfdb`（`fix(build): 为 DLL 嵌入 PE 版本资源`）。**v1.1.1 已发布并验证**：GitHub Actions run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，completed/success，无测试步骤）创建 GitHub Release [RBRi18n-rust v1.1.1](https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.1)（id 494871775，published 2026-12-23T16:18:30Z，上海时间 2026-12-24 00:18:30）；Release 资产为 CI clean 构建 `RBRi18n-rust-v1.1.1.zip` 778,200 B / 内含 CI DLL 834,560 B（与本地 777,391 B / 839,168 B 不同，以 Release 资产为准）；Gitee 镜像 `main`/tag `v1.1.1` 已同步到 `ef3129b`。详见 §8.1 与 §10。
- 核对日期：2026-12-23（v1.1.0 已发布提交的源码/产物；本机 Windows）；v1.1.1 本地构建/打包与 PE 版本资源复核：2026-12-24（构建/打包与静态产物核对见 §8；**本仓库不含自动化测试**，开发期测试与 E2E 宿主/脚本已按要求移除；v1.1.1 已发布并验证，CI/Release 已回填）。
- **状态列定义**：

| 状态 | 含义 |
| --- | --- |
| **等价** | 对相同输入产生与 C++ 相同的结果/副作用；含为兼容而**刻意保留**的怪癖（会在备注中注明）。 |
| **有意改进** | 与 C++ 行为不同，是经确认的修复/加固/新能力；逐条列在 §6。 |
| **未验证** | 已实现或按原样保留，但未在真实 RBR / 真实 D3D9 设备上验证；或存在已知但未消除的风险。 |
| **不适用** | C++ 的该项逻辑未被使用/无需移植，或 Rust 版没有对应物。 |

---

## 1. 总览

| 域 | 等价 | 有意改进 | 未验证 / 保留限制 | 不适用 |
| --- | --- | --- | --- | --- |
| 插件入口、vtable、生命周期 | `RBR_CreatePlugin`、9 槽 vtable、`GetName` 惰性初始化、日志/目录创建 | 初始化只一次；失败/panic 捕获；析构卸载与单例清理 | 真实 RBR 插件管理器调用顺序 | — |
| RBR 内存解析与坐标映射 | 地址/偏移、设备链、客户区、坐标公式、主菜单/宽屏偏移 | `ReadProcessMemory` 安全探测、宽字符根路径、目标可读性探测 | 真实 RBR 二进制布局（硬编码，沿用原 C++ 1.3.2 的假设；未在真机核验） | `g_pRBRGameMode`/`DrawTextProgress` |
| 钩子 | 6 个目标地址/槽位、签名、调用语义、`0x4728F0` 变参格式化与“不调原函数” | 纯 Rust `detour` 事务（`enable_all`/`disable_all`，`Threads::All` + 回退）、失败回滚、事务恢复原字节、错误日志、panic 防护 | 设备为空时仍半安装（与原版一致）；全屏退出状态块释放 | — |
| 配置 | C++ 既有键/默认值、SimpleIni 兼容解析、`NormalizeIniToken`、字号/颜色的宽松解析、`DisableCategories` | 新增 `AutoUpdate` 布尔开关（默认 `true`，宽松解析、无效值保持默认）；非 ASCII `FontFamily` 按 UTF-8 解码；非法 UTF-8 → U+FFFD | — | C++ 无 `AutoUpdate`（原版总是启动更新） |
| 日志 | 路径、时间戳格式、已有日志文案、C++ 的 missing 去重日志 | UTF-8/LF、无截断、线程安全、额外诊断行；**有意不再输出 `Missing translation` 日志**（D-41；缺失 key 改记入按语言清单） | — | — |
| 翻译 | 后缀匹配、分类/flat/混用、覆盖、空值三态、C++ 的 missing 去重日志 | 文件名升序；读取失败日志；按语言独立的缺失翻译清单 `missing-translation.<Language>.json`（跨运行累积、自动清理已翻译项，D-39）；缺失 key 不再写日志（D-41）；保留清单名（`missing-translation.` 前缀 + `.<Language>.json` 后缀，Unicode 小写不敏感）不加载、不被更新器覆盖 | 顶层 JSON 数组不再加载（行为差异，非改进，D-06） | — |
| 自动更新 | 5s 延迟、后缀筛选、原有日志文案、热重载合并 | GitHub 主源 + Gitee 镜像整批回退（GitHub 成功不触达 Gitee）、WinHTTP+UA+超时+代理/重定向、两阶段暂存（单响应 16 MiB、单源 64 MiB）、内存解析、JSON 校验、临时文件原子替换、文件名加固、跳过保留清单名并拒绝尾随点/空格文件名（不下载/覆盖）、`AutoUpdate` 与环境变量开关 | 线程 detached（同原版）；无签名/重试（仅整批回退到下一源） | C++ 的上游仓库/分支/API 路径、`_api_response.tmp` |
| 字体/渲染 | 字体键/高度、GDI 光照→A4R4G4B4、状态块、顶点格式、每字一贴图、颜色标签、度量、NUL/换行/空格 | 顶点分批越界修复、HFONT/GDI 清理、零尺寸字形、错误路径恢复、HashMap 缓存、初始化失败处理 | 真实 D3D9 渲染/Reset/多设备；`g_bD3DFontReleaseStateBlocks` 开关未移植 | 3D 字体、CENTERED/TWOSIDED/BORDER、CHAR* 重载、D3DX 数学辅助 |
| 队列与 EndScene | 入队/快照/清空顺序、映射、右对齐、空值行为 | 队列加锁、`mem::take`、整数回绕防护 | — | — |
| 构建/打包/发布/文档 | i686 产物、zip 布局、tag 发布流程、`/MT` 静态 CRT | 纯 Rust `detour`/`iced-x86` hook 引擎（移除 MinHook/`third_party`/`cc`）、`+crt-static`（免 VC++ 运行库）、PE 校验、zip 校验、当前产品/打包版本 1.1.1（初始发布为 1.0.0；v1.1.0 为上一发布）、**PE 版本资源自 v1.1.1 起嵌入**（`build.rs` 经 `winresource`/MSVC `rc.exe` 从 Cargo 版本派生 `1.1.1.0`；`build.ps1` 校验 FileVersion/ProductVersion）、Conventional Commits + 提交流程/`.gitmessage`、按提交生成 release notes、重写 README | 真实 RBR 启动器 UI 显示未实际打开验证（资源由 `GetFileVersionInfo`/PE 解析确认，预期 `RBRi18n-rust (1.1.1.0)`）；v1.1.1 已发布并验证（Release 资产 zip 778,200 B / CI DLL 834,560 B，见 §8.1）；v1.1.0 及更早未嵌入 PE 版本资源（历史） | C++ vcxproj/MSBuild 配置 |

---

## 2. 逐项对照表（源码/行为 → Rust）

### 2.1 插件入口与生命周期

| # | 源 C++（文件:行为） | Rust（模块::函数） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-01 | `dllmain.cpp:11-23` `DllMain` ATTACH → `MH_Initialize()` | `lib.rs::DllMain` 在 ATTACH 时无操作（`_ => {}`；纯 Rust `detour` 不需要全局初始化；原 MinHook 初始化函数与全局 init 状态已删除） | 等价（行为）/ 有意改进（实现） | 无 `MH_Initialize` 调用、无全局 init 状态；原 MinHook 初始化逻辑已随 MinHook 移除。 |
| P-02 | `DllMain` DETACH → `MH_Uninitialize()` | `lib.rs::DllMain` → `hooks::on_process_detach` → `catch_unwind(uninstall)`（`teardown_installed` 用 `disable_all` 事务恢复原字节、释放字体/队列） | 有意改进 | 额外作为安全网恢复钩子、释放字体、清空队列；panic 被捕获；纯 Rust detour 无全局反初始化（不再调用 `MH_Uninitialize`）。 |
| P-03 | `dllmain.cpp:27-38` `RBR_CreatePlugin`：建 `RBRi18n` 目录、`SetLogFile`、`new RBRi18n`、单例 | `lib.rs::RBR_CreatePlugin` → `plugin::create`（建 `RBRi18n-rust` 目录、`log::init(RBRi18n-rust.log)`） | 等价 | 目录/日志改为 `RBRi18n-rust\`、`RBRi18n-rust.log`（彻底改名）；Rust 用 `create_dir_all`（C++ `create_directory` 仅一层）；`catch_unwind` 失败返回 null。 |
| P-04 | `RBRi18n.cpp:12-21` `GetName`：首次 `g_pRBRGame` 为空时解析全局、加载翻译、装钩子；返回 `"RBRi18n"` | `plugin::plugin_get_name`（返回 `"RBRi18n-rust"`）、`plugin::initialize` | 等价 | 初始化顺序：`set_game` → `initialize_obj_references` → 读 INI → `translations::init/load_dir` → `translations::enable_missing_report(&i18n_dir, &settings.language)` → `updater::spawn_update` → `hooks::install`；清单按语言启用见 P-104/D-39，缺失日志移除见 D-41。 |
| P-05 | 以 `g_pRBRGame` 作为“已初始化”守卫；`m_pGame==nullptr` 时每次 `GetName` 重跑 | `plugin::Plugin::initialized`（`AtomicBool::swap`） | 有意改进 | 只初始化一次；空 game 时 `hooks::install` 失败并回滚/记录，插件为直通。 |
| P-06 | `RBRi18n.h` / `IPlugin.h`：9 个虚函数（析构、GetName、7 个回调；除 `GetName` 外为空实现） | `plugin::PluginVtable`（`#[repr(C)]` 9 个函数指针）、`VTABLE`、`plugin_*` 空实现 | 等价 | MSVC x86：槽 0 标量删除析构（`flags` 参数）；槽 1..8 顺序同 `IPlugin.h`；函数为 `extern "thiscall"`。 |
| P-07 | `RBRi18n.cpp:10` 析构 → `UnhookIRBRGameWriteText()`；对象由游戏 `delete` | `plugin::plugin_destroy(this, flags)` → `hooks::uninstall`；`flags & 1` 时 `Box::from_raw` 释放；清空单例 | 有意改进 | 同时恢复钩子、释放字体、清队列；支持 flags=0（仅析构）与 1（释放）两种调用。 |
| P-08 | 导出 `RBR_CreatePlugin`（`__declspec(dllexport)`，`extern "C"`） | `lib.rs` `#[no_mangle] pub extern "C" fn RBR_CreatePlugin` | 等价 | PE 导出表：`RBR_CreatePlugin` 与 `DllMain`（Rust `#[no_mangle]` 的副产物，对 RBR 无害）；C++ 仅显式导出前者。 |
| P-09 | 异常/panic 不越过插件边界？C++ 未防护 | `catch_unwind` 包裹 `RBR_CreatePlugin`、`GetName` 初始化、各钩子、`EndScene`、`on_process_detach`；失败写日志并回退/返回 null | 有意改进 | 新增 `[i18n] ... panicked` 日志；回调返回原行为/0。 |
| P-10 | 进程单例 `g_pRBRPlugin`（从不释放） | `plugin::INSTANCE`（`AtomicPtr` + CAS）、`plugin_destroy` 清理 | 等价 | 析构后再次 `RBR_CreatePlugin` 会新建；C++ 的 `g_pRBRPlugin` 永不置空（悬空），Rust 更安全。 |

### 2.2 RBR 内存解析与坐标

| # | 源 C++ | Rust | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-11 | `RBRAPI.cpp:25-30` `GetModuleHandleExA` 取主模块基址 | `rbr::module_base`（`GetModuleHandleW(None)`） | 等价 | 0 表示失败。 |
| P-12 | `RBRAPI.cpp:12-21` `GetModuleFileNameA` 取父目录（ANSI） | `rbr::root_path`（`std::env::current_exe` 宽字符） | 有意改进 | 非 ASCII 安装路径不再变 `?`（R-14）。 |
| P-13 | `RBRAPI.h:26` 基址相对寻址 `base + (VA - 0x400000)` | `rbr.rs` 常量 `GAME_CONFIG_OFFSET=0x3EAC48`、`MENU_SYSTEM_OFFSET=0x125FA48`、`DEVICE_CHAIN_OFFSET=0x3EA990`、`MENU_TEXT_DRAW_OFFSET=0x728F0` | 等价 | 同一组绝对地址：`0x7EAC48`、`0x165FA48`、`0x7EA990`、`0x4728F0`。 |
| P-14 | `g_pRBRGameConfig = *(0x7EAC48)`；`RBRGameConfig::resolutionX` 在 `+0x54` | `rbr::initialize_obj_references` 解析配置指针；`rbr::map_rbr_point_to_screen` / `rbr::menu_offset_x` 在调用时经 `read_i32` 读取 `+0x54` | 等价 | 读失败/指针空时分别回退 640 / 0（C++ 解引用崩溃）；不提供独立 `resolution_x` 函数。 |
| P-15 | `g_pRBRMenuSystem = *(0x165FA48)`；`+0x08 currentMenuObj`、`+0x78 menuObj[0]` | `rbr::initialize_obj_references`、`rbr::menu_is_main` | 等价 | 两者均非空且相等才为主菜单。 |
| P-16 | 设备链 `*(*(*(0x7EA990)+0x28)+0xF4)` | `rbr::initialize_obj_references`（逐级 `read_ptr` + 空值短路） | 等价 | 与 `RBRAPI.cpp:36-37` 相同的三跳。 |
| P-17 | `GetCreationParameters` → `GetClientRect(hFocusWindow)` | `rbr::initialize_obj_references`（`ManuallyDrop<IDirect3DDevice9>` 借用，不 `Release`） | 等价 | 设备空/调用失败时客户区保持零值。 |
| P-18 | `RBRAPI_MapRBRPointToScreenPoint`（`RBRAPI.cpp:48-60`） | `rbr::map_point_pure` / `map_rbr_point_to_screen` | 等价 | `offsetX=(client.right−resX)/2.0f`；`cx=offsetX+x*(resX/640)`；`cy=y*(client.bottom/480)`；float→int 向零截断；宽/高参数未使用（插件只传 0,0）。 |
| P-19 | 菜单宽屏偏移 `(client.right − resolutionX)/2`（整数除法） | `rbr::menu_offset_x` | 等价 | 配置缺失时返回 0。 |
| P-20 | `0x4728F0` 硬编码目标 | `rbr::menu_text_draw_target`（先探测首字节可读） | 等价 | 探测不可读时跳过菜单钩子并写日志（见 P-44）。 |
| P-21 | `g_pRBRGameMode = *(0x7EAC48)` 的疑似笔误 | 不移植；仅 `rbr.rs` 注释说明 | 不适用 | 只被非虚、未被调用的 `IRBRGame::DrawTextProgress` 使用；`gameMode` 不影响功能。 |
| P-22 | 直接解引用全局/设备（空则崩溃） | `read_memory`/`read_ptr`/`read_i32`/`read_u8` 全部经 `ReadProcessMemory` | 有意改进 | 真实 RBR 中地址可读，结果一致。 |

### 2.3 钩子

| # | 源 C++（`HackMenuText.cpp`） | Rust（`hooks.rs`） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-30 | 取 `IRBRGame` vtable，缓存 `vtable[2]/[10]/[11]/[12]`（`:404-418`） | `install_inner`：读 `*(game)` 得 vtable，按 4 字节读槽 2/10/11/12；不可读则报错回滚 | 等价 | 另校验 game/vtable 非空、各槽非零。 |
| P-31 | `WriteText` 钩：查表；命中非空 → 转 UTF-16、入 `PendingText{x,y,text,font,color}`、直接返回（不调原函数）；否则按需记 missing 并调原函数（`:155-187`） | `hook_write_text` + `translations::translate_for(key)` + `state::push_pending_text` | 等价（查找/回退） | 颜色/字体用 `state::current_color()/current_font()` 快照；`encode_utf16().take_while(!=0)` 对应 `MultiByteToWideChar(-1)` 到首个 NUL。缺失 key 只记入当前语言清单，不写日志（P-104/D-41）。 |
| P-32 | 空译文 `""`：`if (!translated.empty())` 为假 → 回退原 `WriteText`、不记 missing | `translate_for` 返回 `Some("")` → `if translated.is_empty() { return false; }` → 调原函数；缺失只在 `None` 时记入当前语言清单（不写日志） | 等价 | 按“精确复刻 A”实现；空值不算缺失（D-41 只移除日志并把缺失改记清单，不影响回退）。 |
| P-33 | 缺翻译：非空 key 首次记 `[WriteText] Missing translation: <key>`，之后原函数绘制 | `translate_for(key)` 未命中且 key 非空 → `missing.record(key)` 写入当前语言清单（P-104），返回 `None` → 原函数绘制；**不再写缺失日志** | **有意偏差（移除日志）** + 新增清单（改进） | C++ 的 `g_loggedMisses` 去重与两条 `Missing translation` 日志在 Rust 中均已移除（`TextSource`/`logged_misses` 删除，D-41）；回退不变；清单见 P-104/D-39。 |
| P-34 | `SetColor`：先记颜色 `ARGB((int)(a*255),(int)(r*255),(int)(g*255),(int)(b*255))`，再转发原函数（`:190-199`） | `hook_set_color` → `state::set_color_rgba` → `rgba_to_argb`，再 `call_original_set_color` | 等价 | 0..=1 输入逐位相同；0.999→254、0.5→127 截断。 |
| P-35 | `SetColor` 越界值：C++ `(int)` 截断/回绕（未定义语义） | `rgba_to_argb` 将各通道 clamp 到 0..=255 | 有意改进 | R-24。 |
| P-36 | `SetMenuColor`：先转发原函数，再按枚举 0..4 设置配置色；未知枚举保持原色（`:202-231`） | `hook_set_menu_color` → `call_original_set_menu_color` → `state::apply_menu_color` → `menu_color_for` | 等价 | 含 -1/5 → None（`menu_color_for` 返回 `None`）。 |
| P-37 | `SetFont`：仅 0..3 更新 `g_currentFont`，始终转发（`:234-245`） | `hook_set_font` → `state::set_current_font` → `call_original_set_font` | 等价 | 仅 0..=3 更新当前字体，其余仍转发。 |
| P-38 | `0x4728F0` 钩：`__cdecl` 变参；`a2/a3` 当整数坐标、`a4` 当宽格式串；`_vsnwprintf_s(wbuf[512])`；格式化后 UTF-8 查表；从不调原函数；返回 0（`:300-364`） | `hook_menu_text_draw`（`#[unsafe(naked)]` shim 捕获 `va_list`）→ `menu_text_hook_entry` → `menu_text_core`；`__stdio_common_vsnwprintf_s`（UCRT 实现；由 `+crt-static` 静态 CRT 提供，`build.rs` 不写 ucrt） | 等价 | shim 保存 EBX、16 字节对齐、`ret` 返回 0；panic 捕获并记 `[i18n] MenuText hook panicked...`。 |
| P-39 | 菜单格式化缓冲 512、UTF-8 键缓冲 1024（含 NUL）；超限/截断/空格式串 → 不绘制 | `MENU_FORMAT_BUFFER=512`、`MENU_KEY_BUFFER=1024`；`written<0 || >=512` 或 `key.len()+1 > 1024` → return | 等价 | 大小与阈值一致；R-09 的溢出风险仅指长文本被丢弃（未修复为更大缓冲，保留原行为）。 |
| P-40 | 菜单查表：命中取译文；空译文 → 压入空文本（原行被吞）；未命中 → 回退格式化原文；都不记 missing 对空值（`:336-352`） | `menu_text_core`：`Some(value)` → UTF-16（到 NUL）并仅在非空时入队；`None` → `formatted` 原文（缺失 key 记入当前语言清单，不写日志）；空值不记缺失 | 等价 | 空译文时 Rust 不入队空项、C++ 入队空项后绘制无字形：视觉等价；空值在两侧都不触发缺失日志/清单（D-41）。 |
| P-41 | `EndScene` 钩：先 `DrawPendingChineseMenuText()`，再原 `EndScene`（`:366-370`） | `hook_end_scene`：`state::draw_pending()`，再原 `EndScene` 并返回其结果；panic 时清空队列并继续转发 | 等价 | 原函数缺失时返回 0（仅异常情况）。 |
| P-42 | 安装顺序：设备可用→建 4 字体；vtable 4 钩；菜单字体；`0x4728F0`；`EndScene`（`:372-454`） | `install_inner`：读目标 → 设备可用则 `create_fonts`（否则 `FontSet::empty`）→ 4 个 vtable 钩 → `0x4728F0` → `EndScene`；全部先以禁用态 `add_detour`（`InlineHook::new`/`RawDetour`）准备，最后 `inline_hook::enable_all` 单事务启用 | 等价 | 顺序同源；设备为空时同样不建字体、不钩 EndScene；但文本/菜单钩仍安装并启用（见 P-45）。 |
| P-43 | 安装失败：`hookInstalled=true` 已置位，直接 `return`，不回滚、不重试、不记录 | `install`：`INSTALLED.swap(true)` → `catch_unwind(install_inner)`；`install_inner` 以单个 `enable_all` 事务启用全部 detour；返回 `Err`（事务已回滚、禁用态 detour 被丢弃）→ 记 `[i18n] Hook installation failed: {error}` → `teardown_installed()` → `INSTALLED=false`；成功记 `[i18n] Hooks installed`；panic → `[i18n] Hook installation panicked; rolling back` 并回滚 | 有意改进 | `add_detour` 失败时丢弃尚未启用的 detour；`enable_all` 失败时事务回滚并 `guard.clear()`；`teardown_installed` 释放字体/队列。不会留下半安装。R-05。 |
| P-44 | `0x4728F0` 不可读/创建失败：直接 `return`（此时之前的钩子已启用） | `menu_text_draw_target()` 返回 `None` → 记 `[i18n] sub_4728F0 target is unavailable; menu text hook skipped`，**继续**安装 EndScene；若目标存在但 `InlineHook::new`（`RawDetour`）失败 → 视为安装失败并整体回滚（此时尚未启用任何钩子） | 有意改进 | 非 RBR 进程（无该映像）可跳过；真实 RBR 中目标存在。 |
| P-45 | 设备在 `GetName` 时为空：不建字体、不钩 EndScene，但 `WriteText` 等与 `0x4728F0` 仍安装 → 译文入队不绘制、队列增长 | 同左：`create_fonts` 跳过，`FontSet::empty()`，仍安装 4 个 vtable 钩与（可读的）菜单钩，跳过 EndScene | 等价（保留原版限制） | R-06 未修复；设备/全局只在 `GetName` 解析一次，不重试。卸载时 `clear_pending()`。见 §7 未验证/限制。 |
| P-46 | 卸载：按缓存的 vtable 地址 `MH_DisableHook`；`0x4728F0` 再算一次；EndScene **重读**设备 `vtable[42]`；只 Disable 不 Remove；返回值不检查（`:456-486`） | `uninstall` → `teardown_installed`：取走 `DETOURS`（`Mutex<Vec<InlineHook>>`）→ `inline_hook::disable_all` 单事务恢复原始字节（`Threads::All`；失败回退 `Threads::None` 并记日志；仍失败记 `[i18n] Failed to restore hooks cleanly: {error}`）→ `reset_original_slots` → drop detours → `take_fonts`/`release_fonts` → `clear_pending` | 有意改进 | 不再有 MinHook 目标缓存表或 `MH_*` 调用：目标与补丁状态由 `InlineHook` 拥有、经事务恢复；先恢复所有钩子，再释放字体，最后清队列。R-19。 |
| P-47 | 卸载时按 `FONT_SMALL..FONT_HEADING` 与 `g_pMenuTextFont` 释放字体（`Invalidate`→`Delete`→`delete`） | `release_fonts`：逐个 `invalidate_device_objects` → `delete_device_objects`，再 drop `FontSet`（释放共享字形引用） | 等价 | 顺序与 C++ 一致；`Font::Drop` 幂等兜底。 |
| P-48 | 钩子卸载/安装无并发保护；`hookInstalled` 普通 bool | `INSTALLED` 原子 + `DETOURS`（`Mutex<Vec<InlineHook>>`）+ 5 个 `ORIG_*` trampoline `AtomicUsize`（Release/Acquire 发布）；无 `MINHOOK_INITIALIZED` | 有意改进 | 正常仅游戏线程调用；结构化状态避免数据竞争与悬空。 |
| P-49 | `WriteText` 收到空指针 → 直接走原函数 | `text.is_null() || ORIG_WRITE_TEXT==0` → 转发原函数 | 等价 | 原函数指针为空时 Rust 不调用（C++ 会空指针调用，理论异常）。 |
| P-50 | `WriteText` 的 key 是任意字节串（`std::string`），非 UTF-8 也按字节查表并在未命中时记 missing | `CStr::from_ptr(text).to_bytes()` 后 `std::str::from_utf8` 失败 → 不查表、不记入清单、不写日志，直接转发原函数 | 有意改进（边缘） | 随附 key 均为 UTF-8/ASCII；非 UTF-8 键在 C++ 中也不可能匹配 JSON 键，只是少一条缺失记录；不影响绘制。 |
| P-51 | `Hook_MenuTextDraw` 的 `%ls`/格式串处理依赖 CRT `_vsnwprintf_s` | 同一 UCRT 实现 `__stdio_common_vsnwprintf_s`（`_TRUNCATE`=SIZE_MAX） | 等价 | 该符号由 `.cargo/config.toml` 的 `+crt-static` 静态链接 CRT 提供（`build.rs` 不显式写 `ucrt`）。 |
| P-52 | 字体初始化失败仍存入数组，随后 `DrawText` 可能空指针崩溃（`InitDeviceObjects`/`RestoreDeviceObjects` 返回值不检查） | `create_fonts` 记录 `[i18n] Font i init status...`/`[i18n] Menu font init status...`；`Font::draw_text` 对缺失设备/VB/状态块/字体返回 `false`；`get_text_extent` 返回 `None` | 有意改进 | R-21；`state::draw_pending` 忽略单次 `draw_text` 失败并继续。 |
| P-53 | 无钩子安装/卸载成功日志 | 新增 `[i18n] Hooks installed`、失败/跳过/字体状态日志，以及线程挂起回退/恢复失败/安装 panic 日志（见 §5） | 有意改进 | 见 §5 日志表。 |
| P-54 | 无对应（原版用 C 库 MinHook：`ThirdParty/MinHook/`、`MH_*`） | 纯 Rust `inline_hook.rs`：`InlineHook`（`RawDetour`）、`enable_all`/`disable_all`（`Transaction` + `Threads::All`，失败回退 `Threads::None` 并记日志） | 有意改进（实现替换） | `detour = "=0.11.1"` + `iced-x86`（纯 Rust 解码/重定位/编码）；`InlineHook::new` 返回禁用态；`trampoline()`；不依赖 C/`cc`。 |
| P-55 | MinHook 全局生命周期 + vendor（`ThirdParty/MinHook/`、`libMinHook.x86.lib`） | 无全局 init/uninit；`third_party/` 已删除；`Cargo.toml` 无 `cc` build-dependency；`build.rs` 除校验 x86/Windows/MSVC 外还嵌入 PE VERSIONINFO（`winresource`、不编译 C 源码） | 有意改进 | 上游 C++ 原版仍按 MinHook 分析（ANALYSIS §3.1）；Rust 版不再 vendor/链接 MinHook。 |

### 2.4 配置

| # | 源 C++（`HackMenuText.cpp:608-655`、`SimpleIni.h`） | Rust（`config.rs`） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-60 | 读 `<root>/RichardBurnsRally.ini` 的 `[RBRi18n]`；文件缺失/读取失败 → 全部默认 | `Settings::load` 读 `<root>/RichardBurnsRally.ini` 的 `[RBRi18n-rust]` 节（旧 `[RBRi18n]` 不读取、无回退；读失败/目录 → `Settings::default()`） | 等价 | `Settings::load` 每次生成新 `Settings`；节名是彻底改名的一部分。 |
| P-61 | 全部默认值（见 §3） | `Settings::default`、`FontSizes::default`、`MenuColors::default` | 等价（C++ 既有键） | `DEFAULT_FONT_FAMILY="SimHei"`；`DEFAULT_LANGUAGE="zh"`；Rust 新增 `DEFAULT_AUTO_UPDATE=true`。 |
| P-62 | `CSimpleIniA::SetUnicode()`（UTF-8 存储）+ 默认选项：ASCII 大小写不敏感、后值覆盖、整行 `;`/`#` 注释、行内注释不剥离、BOM、NUL 终止、仅四种空白 | `config::Ini::parse`（自实现 SimpleIni 兼容子集） | 等价 | Rust 版读取 `[RBRi18n-rust]`（旧 `[RBRi18n]` 不读取、无回退）。只查询固定的 ASCII 节/键；非 ASCII 节/键名的 `_mbsicmp` locale 行为未复刻（不会被查询）。畸形节头（无 `]`）在 SimpleIni 中使后续条目落入“垃圾节名”且不恢复上一节；Rust 用“无活动节”丢弃后续条目直到下一个合法节头，对 `[RBRi18n-rust]` 查询等价。 |
| P-63 | INI 中非法 UTF-8 字节按原始字节保留 | `String::from_utf8_lossy` → 替换为 U+FFFD | 有意改进 | 不 panic；非 ASCII 字体名本身已是改进（P-65）。 |
| P-64 | `NormalizeIniToken`：trim `空格/\t/\r/\n`，剥一层双引号（`:99-131`） | `config::normalize_ini_token` | 等价 | 单引号/转义/括号内空白等边界均按 C++。 |
| P-65 | `FontFamily`：`std::wstring(s.begin(), s.end())` 逐字节扩宽（非 ASCII 乱码） | `Settings::font_family` 直接 UTF-8 `String`，`font.rs` 用 `encode_utf16` 给 `CreateFontW` | 有意改进 | R-12。C++ 的 `FontFamily=""` → 空串、`FontFamily=` → 默认，均复刻。 |
| P-66 | `Language`：默认 `zh`；`val[0]` 非空则 trim/去引号；`""` → 空串（加载 `..json` 无匹配） | 同逻辑 | 等价 | 空串时后缀为 `..json`，无文件匹配。 |
| P-67 | 字号：`GetLongValue(key, 默认)`——空/超 64 字节/尾随垃圾 → 默认；`0x` 十六进制；`strtol` 溢出钳制；不加引号 | `get_long_value` / `strtol_i32` | 等价 | 含 `0x 10`→16、`0x-2`→-2、`-0x10`→默认、63/64 字节边界等。无额外范围校验（与原版一致；负值/极大值进入 `scaled_font_height`，由 `max(8)` 与 GDI 处理）。 |
| P-68 | 颜色：`ParseHexColor`——空/None → 默认；不 trim/不去引号；`strtoul` 部分解析；原始长度 ≤6 补 `0xFF000000`；溢出饱和；负值回绕；非法非空值不回退默认（`:133-140`） | `parse_hex_color` / `strtoul_hex_u32` | 等价 | 例如 `"FF323232"`→0、`0x123456`→`0x00123456`、`GGGGGG`→`0xFF000000`、`-1`→`0xFFFFFFFF`、`zzz`→`0xFF000000`、`FFFFFFFF`→`0xFFFFFFFF`。README 因此提醒不要给颜色加引号。R-29。 |
| P-69 | `DisableCategories`：按 `,` 拆分，每段 `NormalizeIniToken`，非空入集合（大小写敏感） | 同逻辑，`BTreeSet<String>` | 等价 | 整个列表加引号不会剥引号（`,` 仍切分）；每个 token 可单独加引号；重复折叠为集合。 |
| P-70 | 未知键/畸形行忽略；`FontSize...` 等不 trim 引号——由 INI 解析器去首尾空白 | `Ini::parse` + 各键处理 | 等价 | — |
| P-71 | 配置仅在 `LoadTranslations()`（首次 `GetName`）读取一次 | `plugin::initialize` 调用一次 `Settings::load` → `state::set_settings`（`OnceLock` 首次生效） | 等价 | `state::settings()` 在未初始化时返回 `Settings::default()`。 |
| P-72 | 无 `AutoUpdate` 键；原版总是启动更新线程 | `Settings.auto_update: bool`；`AutoUpdate` 经 `parse_bool`：`true`/`1`/`yes`/`on` → `true`，`false`/`0`/`no`/`off` → `false`（ASCII 大小写不敏感，去首尾四种空白，剥一层成对双引号）；空值、无效值、带行内注释的值保持默认 `true`；`Settings::default().auto_update == true` | 新增能力（有意改进） | 仅决定 `spawn_update(language, i18n_dir, auto_update)` 是否启动线程；环境变量 `RBR_I18N_RUST_DISABLE_UPDATE`（`1`/`true`）在 `spawn_update` 内另行检查并可覆盖 `AutoUpdate=true`；禁用不影响本地翻译加载。见 §3 与 P-123。 |

### 2.5 日志

| # | 源 C++（`Utils/LogUtil.*`、`HackMenuText.cpp`） | Rust（`log.rs` 等） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-80 | 日志文件 `<root>/RBRi18n/RBRi18n.log`；`SetLogFile` 打开/截断（`wofstream`） | `plugin::create`：`plugin_dir = <root>/RBRi18n-rust`，`log::init(&plugin_dir.join("RBRi18n-rust.log"))`；`log::init` 以 `create+truncate` 打开，失败则禁用日志 | 等价（改名） | 每次 `RBR_CreatePlugin`（首次）重新截断；旧 `RBRi18n\RBRi18n.log` 不再写入/读取。 |
| P-81 | 行格式 `[YYYY-MM-DD HH:MM:SS.mmm] message`，本地时间，毫秒；每条刷新 | `log::timestamp`（`GetLocalTime`）+ `log::write`：`[{ts}] {message}\n`，`write_all`+`flush` | 等价（时间戳） | 时间格式相同；编码/换行见 P-82。 |
| P-82 | `std::wofstream` 文本模式（Windows 为 CRLF，编码受 locale 影响） | 原始 UTF-8 字节、`\n`（LF）结尾、无 BOM | 有意改进 | `log.rs` 模块文档列出。 |
| P-83 | `FormatLog` 256 字节缓冲（长消息 `resize` 产生内嵌 NUL/负值风险） | `log::write(format_args!(...))` 直接 `fmt::write` 到 `String`，无长度上限 | 有意改进 | R-08 修复。 |
| P-84 | `ToFile` 持 `g_logMutex`；`g_loggedMisses` 无锁（仅钩子线程） | `LOG_FILE: Mutex<Option<File>>`；每条记录整体加锁写+刷新 | 等价（更强） | 日志线程安全；Rust 已无 `logged_misses` 去重集合（缺失只记入按语言清单，见 P-96/P-104/D-41）。 |
| P-85 | 初始化前/打开失败后写日志为 no-op | `log::write`/`info` 在未初始化/打开失败时直接返回 | 等价 | — |
| P-86 | 重复 `SetLogFile` 关闭旧流并重新打开 | `log::init` 先打开新文件再替换旧句柄 | 等价 | 打开失败时旧日志也关闭（同 C++ `output.close()` 后再 open）。 |
| P-87 | 已有日志文案（7 处） | 其余 5 处保留（解析/列表/空列表/下载/汇总，见 §5 表）；两条 `Missing translation` 日志**有意移除**（D-41），缺失 key 改记入当前语言清单 | 部分保留（缺失日志有意移除） | 解析错误详情文本来自 `serde_json`，与 nlohmann 不同（模板相同）。 |

### 2.6 翻译加载与查找

| # | 源 C++（`HackMenuText.cpp:488-530`、`:657-668`） | Rust（`translations.rs`、`plugin.rs`） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-90 | 本地目录 `<root>/RBRi18n`（不存在则创建）；后缀 `.<lang>.json`；普通文件、`filename.size()>suffix.size()` 且结尾匹配；不递归 | `plugin::initialize` `create_dir_all` 建 `<root>/RBRi18n-rust`；`translations::load_dir`：`read_dir`、`path.is_file()`、`name.len() > suffix.len() && ends_with(suffix)` | 等价 | `load_dir` 目录不存在返回 0；不递归。 |
| P-91 | `directory_iterator` 顺序未定义 → 跨文件覆盖不确定 | `candidates.sort_by(|a,b| a.0.cmp(&b.0))` 按文件名排序；后加载覆盖先加载。 | 有意改进 | R-16。 |
| P-92 | 分类对象格式：值为对象；`DisableCategories` 命中则整类跳过；仅字符串值、非空 key 写入；空字符串也写入 | `load_json_str` → `Value::Object` 分支 | 等价 | 空类别名可存在；类别对象内空 key 被忽略。 |
| P-93 | Legacy flat：顶层字符串值直接写入；空 key 忽略；不受 `DisableCategories` 影响 | `Value::String` 分支 | 等价 | 随附 `Translation.hu.json` 即 flat。 |
| P-94 | 两种格式可混用；顶层其它类型忽略 | 逐顶层值 match；`Value::Object`/`Value::String`/`_ => {}` | 等价 | 非对象顶层文档见 P-97。 |
| P-95 | 合并顺序：文件内 nlohmann `std::map` 按 key 字典序；后写覆盖；跨文件按目录顺序（未定义）；更新后合并进同一 map | serde_json 默认 `BTreeMap` 按 key 排序；文件按升序；`self.map.insert` 覆盖 | 等价（文件顺序改进） | 同一文件内同名 key 由字典序靠后的类别覆盖；同一对象内重复键保留最后一个。 |
| P-96 | 查找精确、区分大小写、整串；`g_translationsMutex` 加锁；缺键非空时 `g_loggedMisses.insert(key).second` 才记 missing | `TranslationStore::translate_for(key)`：命中（含空值）返回 `Some(clone)`；未命中且 key 非空 → `missing.record(key)` 记入当前语言清单，返回 `None`；**不写日志、无 `logged_misses` 去重集合**；全局 `Mutex<TranslationStore>` | 等价（查找/回退）；缺失日志移除 + 清单为新增（有意偏差） | 三态语义见 P-32/P-40；清单见 P-104/D-39；日志移除见 D-41。 |
| P-97 | JSON 语法错误 → `catch (json::exception)` 记 `[i18n] Failed to parse <path>: <what>`，不修改已加载表；顶层数组在 nlohmann `items()` 下以索引字符串 `"0","1",...` 为键（可能被当键值/类别加载） | `load_file`/`load_json_str`：`serde_json::from_str` 错误 → `[i18n] Failed to parse {origin}: {err}`，解析先于合并故旧表不变；`Value::Object` 之外（含数组）→ `Ok(0)` 不加载 | 等价（语法错误）；**行为差异**（顶层数组不加载，非改进） | 错误详情文本不同；数组差异见 §6 D-06 与 §7 第 11 条；随附文件均为对象，不受影响。 |
| P-98 | 文件缺失/打不开：静默返回 | `load_file`：读失败 → 写 `[i18n] Failed to read {path}: {os error}` | 有意改进 | 新增日志。 |
| P-99 | 非 UTF-8 文件：nlohmann parse_error 被捕获并记日志 | `std::str::from_utf8` 失败 → 视为 parse error 并记 `Failed to parse`；旧表不变 | 等价 | 文案模板相同，详情为 UTF-8 错误。 |
| P-100 | UTF-8 BOM：nlohmann 跳过 | `strip_prefix('\u{feff}')` | 等价 | — |
| P-101 | 重载不清空旧 map（`LoadTranslationFile` 只合并） | `load_dir`/`load_file` 只合并；`init(disabled)` 重置整表（仅 `plugin::initialize` 调用一次） | 等价 | 更新只 `load_file` 合并，不删除旧键。 |
| P-102 | `g_loggedMisses` 进程内不重置 | 该集合已删除（`logged_misses` 不存在；缺失只记入当前语言清单，由 `MissingReport.entries` 去重）；`init` 仍随 `TranslationStore::new` 重置 map/disabled/清单配置，正常运行只调用一次 | 有意偏差（D-41） | 缺失日志已移除；再次 `init` 会清空清单配置与内存条目（重复初始化）。 |
| P-103 | `Language` 决定后缀（`Translation.zh-Hant.json` 不与 `zh` 匹配） | `format!(".{lang}.json")` + `ends_with` | 等价 | 例如 `Language=zh` 只匹配 `.zh.json`。 |
| P-104 | 无对应：原版只写 missing 日志，不落盘清单 | `translations.rs`：`init` 后由 `enable_missing_report(&i18n_dir, &settings.language)` 启用；缺失时 `translate_for(key)` → `missing.record(key)`；清单为 `<root>/RBRi18n-rust/missing-translation.<Language>.json`（`zh` → `missing-translation.zh.json`、`zh-Hant` → `missing-translation.zh-Hant.json`；flat `key -> ""`，`BTreeMap` 排序，UTF-8 美化 + LF）；文件名由 `missing_translation_file_name(language)` 生成，空/`.`/`..`/路径分隔符/冒号/控制字符/Windows 非法字符 → `None` 并禁用清单；每种语言独立，不再有共享单文件；已有清单中的非空字符串值保留（但清单不是翻译源、不生效，需合并进翻译文件），同语言旧 `null` 读入为 `""` 并迁移写回；启动及 `load_file` 热重载后按当前 map 清理已翻译 key（含 `""` 值）；同目录 PID 临时文件 `missing-translation.<Language>.json.<pid>.tmp` + rename 原子写；读/解析失败（含非对象/不支持的条目类型）只记诊断日志并保持原文件不改（缺失 key 也不写盘/不写日志）；**保留清单名 = 任何以 `missing-translation.` 开头且以当前 `.<Language>.json` 结尾的文件名（Unicode 小写不敏感）**：`load_dir` 用 `is_missing_translation_report_name` 跳过（不再只比当前语言精确文件名；`missing-translation.foo.zh.json` 在 `Language=zh` 下也排除），`parse_remote_entries` 对 `name` 与 `download_url` 末段同样跳过，且 `is_safe_filename` 拒绝尾随 `.`/空格的 URL 文件名（防 Windows 剥离后别名覆盖清单）；`load_file(path)` 直接传当前活动清单路径时返回 `false`（不读取/不改表/不记日志）；清单不加载、不被更新器覆盖；旧共享 `missing-translation.json` 不再读取/写入、不自动迁移 | 新增能力（有意改进） | 见 D-39/D-41；维护流程见 README 配置节；`MISSING_TRANSLATION_PREFIX`/`missing_translation_file_name`/`is_missing_translation_report_name`；`MISSING_TRANSLATION_FILE` 已删除。 |

### 2.7 自动更新

| # | 源 C++（`HackMenuText.cpp:532-606`、`:663-667`） | Rust（`updater.rs`） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-110 | `LoadTranslations` 本地加载后 `CreateThread`，`CloseHandle` 立即关闭（detach）；线程先 `Sleep(5000)` | `plugin::initialize` 先同步 `translations::load_dir`，再调 `updater::spawn_update(settings.language.clone(), i18n_dir.clone(), settings.auto_update)`；`auto_update=false` 时写 `[i18n] Auto-update disabled by configuration` 并直接返回（不建线程）；否则检查环境变量；未禁用时 `std::thread::Builder::new().name("RBRi18n-rust-Update").spawn(...)`；`UpdateContext::production` 的 `delay=STARTUP_DELAY=5s`；`run_update` 先 `thread::sleep` | 等价（延迟/detached）+ 新增禁用开关 | 仍为 detached，无 join/取消；线程名 `RBRi18n-rust-Update`（`UPDATE_THREAD_NAME`）。禁用时本地翻译照常加载，仅不启动更新线程。 |
| P-111 | 仓库 `geekerlw/RBRi18n`、分支 `main`、目录 `RBRi18n`；API `https://api.github.com/repos/geekerlw/RBRi18n/contents/RBRi18n?ref=main` | `GITHUB_REPO="XCLHove/RBRi18n-rust"`、`GITEE_REPO="xclhove/RBRi18n-rust"`、`GITHUB_API_BASE="https://api.github.com"`、`GITEE_API_BASE="https://gitee.com/api/v5"`、`TRANSLATIONS_DIR="RBRi18n-rust"`、`UPDATE_REF="main"`；`UpdateSource { name, repo, api_base, raw_base }`（`github()`/`gitee()`/`api_url()`/`download_url()`）；`UpdateContext { sources, language, i18n_dir, delay }`，`production()` 为 `[GitHub, Gitee]`；API URL `{api_base}/repos/{repo}/contents/RBRi18n-rust?ref=main` | **数据源变更（有意偏差）**：Rust 不再从上游仓库更新 | 主源 GitHub `https://github.com/XCLHove/RBRi18n-rust`（API `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`）；失败后整批回退 Gitee 镜像 `https://gitee.com/xclhove/RBRi18n-rust`（API `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`，同一目录/分支）。列表获取/解析失败、无匹配文件、任一文件下载/JSON 校验失败、超限或提交失败都会进入下一源；GitHub 完整成功即返回，不触达 Gitee。`raw_base=Some(base)` 仅用于本地/自定义镜像，把下载 URL 改为 `{base}/{filename}`；生产为 `None`（使用 API 返回的 `download_url`）。`geekerlw/RBRi18n`、`contents/RBRi18n` 仅保留在 C++ 历史分析中；`REPO`、`DEFAULT_API_BASE` 已移除。 |
| P-112 | `URLDownloadToFileA` 获取 API 响应到 `_api_response.tmp`，读/解析后删除 | `update_from_source` 用 `http_get(api_url, USER_AGENT, "application/vnd.github+json")` 把每个源的 API 响应读入内存；不创建临时文件 | 有意改进 | 无 `_api_response.tmp` 残留；`_api_response.tmp` 不适用。GitHub 完整成功时只请求 GitHub 的 API 与 `download_url`，不请求 Gitee。 |
| P-113 | 响应为 JSON 数组；逐项 `name`/`download_url`；`name` 长度 > 后缀且结尾匹配；`download_url` 非空；文件名为 URL 最后一个 `/` 之后部分 | `parse_remote_entries`：仅数组/对象/字符串字段；同后缀规则；**新增跳过保留清单名**：`name` 或 URL 末段以 `missing-translation.` 开头且以 `suffix` 结尾（`is_missing_translation_report_name`，Unicode 小写不敏感，含 `missing-translation.foo.zh.json` 等带点语言/别名）；`download_url.rsplit('/').next()`；**新增** `is_safe_filename`（拒绝空、`.`、`..`、`/`、`\`、`:`、NUL、控制字符，以及**以 `.` 或空格结尾**的文件名——Windows 会剥离尾随点/空格，可能别名覆盖清单等受保护名称）；保持顺序 | 等价 + 有意加固（含跳过保留清单名与 Windows 别名） | 对每个源的列表使用同一解析规则；路径穿越/控制字符/尾随点或空格在 C++ 中无检查。`filename` 取自 URL 末段，不是 `name`；保留清单不会被下载/覆盖。 |
| P-114 | 列表为空/解析失败 → `No translation files found on remote` | `update_from_source`：解析结果为空（含非数组、非法 JSON、无匹配后缀、字段不合法）→ 同一日志；该源记为未给出列表并按回退顺序尝试下一源 | 等价（文案）+ 新增回退 | API 解析异常被吞掉，与 C++ `catch (...)` 一致；与旧 Rust 不同，空列表不再直接结束整个更新，而是回退 Gitee。 |
| P-115 | `URLDownloadToFileA` 无 User-Agent；GitHub API 实际返回 403 | WinHTTP `WinHttpOpen(USER_AGENT="RBRi18n-rust/1.1.1")`；每个源的 API 列表请求带 `Accept: application/vnd.github+json`、`X-GitHub-Api-Version: 2022-11-28`；下载带 `Accept: */*` | 有意改进 | R-17；GitHub 与 Gitee 共用同一 `http_get`；Gitee 忽略 `X-GitHub-Api-Version`。 |
| P-116 | 无显式超时/代理/重定向策略 | `WinHttpSetTimeouts(10s/10s/10s/20s)`；自动代理优先，失败回退默认代理；显式 `WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP` | 有意改进 | 每个源的 API 与文件请求均适用；防线程永久挂起；HTTPS→HTTP 降级不跟随。 |
| P-117 | 无 HTTP 状态检查（`URLDownloadToFileA` 成功与否） | 仅 HTTP 200 视为成功；其它状态 → `Err` → 列表请求记 `Failed to fetch file list...`、文件下载记 `Failed to download...`，该源失败并回退下一源 | 有意改进 | 错误页不会被当文件。 |
| P-118 | 下载直接覆盖本地目标，再 `LoadTranslationFile` 解析；坏内容破坏现有文件 | **两阶段暂存（`download_and_replace` 已移除）**：`parse_remote_entries` 先排除保留清单名（`missing-translation.` 前缀 + `.<Language>.json` 后缀，Unicode 小写不敏感）与尾随点/空格等不安全文件名；`update_from_source` 再把剩余全部匹配条目下载到内存并逐个 `serde_json::from_slice` 校验；单响应 ≤16 MiB、单源累计暂存 ≤64 MiB。全部通过后才进入提交：逐文件写同目录唯一临时文件 `.rbri18n_rust_download_{pid}_{seq}.tmp`（create + write_all + flush）→ `std::fs::rename` 原子替换 → `translations::load_file` 热重载。写/重命名失败时删临时文件、保留原目标，记 `Failed to download {url}`，该源失败；已提交的前序文件保留，下一源按自身列表整批重试。下载/校验/超限失败发生在提交前，不改动任何本地文件 | 有意改进 | 校验为任意合法 JSON（与加载器一致：非对象合法但不贡献条目）。下载/校验/超限失败不混入任何 GitHub 文件；提交阶段非事务性：前序已替换的 GitHub 文件会保留，由 Gitee 按自身列表整批重试（列表一致时覆盖；若列表不同或回退源也提交失败，可能留下部分或跨源状态）。`download_and_replace`、`FileUpdateError` 已移除。 |
| P-119 | 下载失败记 `[i18n] Failed to download <url>` | 同文案；网络错误、非 200、单响应 >16 MiB、累计暂存 >64 MiB、临时文件写/重命名失败均归此类；失败后该源尝试终止并回退下一源 | 等价（主文案）+ 新增触发场景 | 日志中的 URL 为实际请求地址（`raw_base` 覆盖时为覆盖后的地址）；写/重命名失败也会以该文案记录。 |
| P-120 | 下载成功即 `LoadTranslationFile(localPath)` 并 `updated++`；200 的坏 JSON 也会覆盖旧文件并被计数（随后解析失败） | JSON 校验失败（200 非 JSON）→ 记 `[i18n] Failed to parse {local path}: {err}`，不进入提交、旧文件保留、不计数，该源失败并回退；校验通过的文件先暂存。全部通过后按暂存顺序替换并 `load_file`（合并），`refreshed.insert(filename)`；仅全部完成才 `complete=true` | 有意改进 | 汇总 `[i18n] Remote update: N file(s) refreshed` 的 N 为实际成功替换的去重文件数（`BTreeSet`）；全部源失败时 N 可能为 0；见 P-122。 |
| P-121 | API 获取失败 → `[i18n] Failed to fetch file list from <apiUrl>` | `http_get` 任一失败（含 403/超时/非 200/API 响应 >16 MiB）→ 同文案 → 该源失败并回退下一源 | 等价（文案）+ 新增回退 | 非 200 与超限归为此类；Gitee 的列表请求也使用同一文案（`apiUrl` 为 Gitee API URL）。 |
| P-122 | 汇总日志 `[i18n] Remote update: %d file(s) refreshed`（包括 0） | `run_update_inner`：某源完整成功 → 记一次 `[i18n] Remote update: {refreshed.len()} file(s) refreshed` 并返回；全部源失败 → 若至少一个源返回过非空匹配列表（`listed_any`），先记同一总结（N 为跨源去重后的实际替换数：无成功为 0，提交阶段部分成功时可 >0），再记 `[i18n] Update failed from all sources`；若没有任何源给出非空列表，则只记各源诊断与回退日志、不输出总结 | 部分等价（成功路径与 N 语义调整） | 列表为空/API 失败等 `listed=false` 的源不计入 `listed_any`。旧表述“所有失败/0 都输出汇总”已不准确。 |
| P-123 | 无 INI 开关、无环境变量开关（总是启动更新） | 两个开关，均只在 `spawn_update` 检查：1) `AutoUpdate`（默认 `true`）经 `config::parse_bool` 解析：`true`/`1`/`yes`/`on` 启用，`false`/`0`/`no`/`off` 禁用（ASCII 大小写不敏感、允许首尾四种空白与成对双引号）；空值/无效值（含行内注释）保持默认 `true`。2) `RBR_I18N_RUST_DISABLE_UPDATE` 去除首尾空白后为 `1` 或大小写不敏感 `true` 时禁用，覆盖 `AutoUpdate=true`；其它值/未设置不影响。禁用时写日志并直接返回：`Auto-update disabled by configuration`（配置优先判定）或 `Auto-update disabled by RBR_I18N_RUST_DISABLE_UPDATE` | 新增能力（有意改进） | `spawn_update(language, i18n_dir, auto_update)`；禁用不启动线程、不访问网络/镜像，但本地翻译已在 `plugin::initialize` 中同步加载。`run_update` 不检查这两个开关（便于手动/离线调用）；环境变量仅在 `spawn_update` 读取一次。 |
| P-124 | 无目录创建失败/线程创建失败/线程 panic 的专门处理 | 新增：`[i18n] Failed to create directory {}`、`[i18n] Failed to spawn update thread: {}`、`[i18n] Update thread panicked: {}`；回退相关新增 `[i18n] Update from {source} failed; trying {next} mirror`、`[i18n] Update failed from all sources`、`[i18n] Auto-update disabled by configuration`、`[i18n] Auto-update disabled by RBR_I18N_RUST_DISABLE_UPDATE` | 有意改进 | 线程 panic 被 `catch_unwind` 捕获并记录；回退日志仅在两源之间输出（生产为 `Update from GitHub failed; trying Gitee mirror`）。 |
| P-125 | 无大小上限 | 单次响应（API 列表或单个文件）≤ `16 MiB`（`MAX_RESPONSE_BYTES`），超出 → 列表请求失败或 `Failed to download {url}`；一个源暂存全部已校验文件的总量 ≤ `64 MiB`（`MAX_STAGED_BYTES`），超出按 `Failed to download {url}` 处理并回退 | 有意改进 | 随附 7 个翻译文件合计约 1.7 MiB（单个约 0.22–0.29 MiB）。 |
| P-126 | 更新线程即使 DLL 被卸载也可能继续执行 | 仍为 detached；增加超时与 panic 捕获，但仍未 join/取消；`hooks::uninstall` 不等待更新线程；禁用开关只决定是否启动线程 | 未验证（残余风险） | 与原版相同的残余风险；正常退出为进程终止。见 §7。 |

### 2.8 字体与渲染

| # | 源 C++（`SharedFont.*`、`D3DFont.*`） | Rust（`font.rs`、`hooks.rs`、`state.rs`） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-130 | 字体键 `(fontName, height, flags)`；`CD3DFont` 持有 `shared_ptr`、引用计数、静态表复用 | `get_shared_font`：静态 `Mutex<Vec<Weak<SharedFont>>>` + `Arc`；键 `(font_name,height,flags)`；清理 dead weak | 等价 | `flags` 含渲染位也参与键（同 Compare）；项目恒 0。 |
| P-131 | `SharedFont::Initialize`：`CreateCompatibleDC`、`GetDeviceCaps(LOGPIXELSY)`、`nHeight=-MulDiv(height,dpi,72)`、BOLD/ITALIC 位、`FW_NORMAL/FW_BOLD`、`ANTIALIASED_QUALITY`、`VARIABLE_PITCH` | `font::create_gdi_font`、`mul_div`、`scaled_font_height` | 等价 | 自实现精确 `MulDiv`（i64 中间值、半数远离零、除 0→-1）；DPI 查询失败回退 96；`CreateFontW` 参数逐一对应。 |
| P-132 | 逐字 GDI 光栅化：白字黑底、`GetTextExtentPoint32W`、top-down 32bpp DIB（`cx×cy`）、`ExtTextOutW(ETO_OPAQUE)`、`CreateTexture(cx,cy,1,0,A4R4G4B4,MANAGED)`、`LockRect` 按 Pitch 写 `(alpha<<12)|0x0fff` 或 0 | `font::create_glyph`（`GdiSelectionGuard`） | 等价 | 与原版同格式/同像素换算（取蓝通道低字节 `>>4`）；DIB 实际为 `cx×cy`（原版先设 256×256 随后覆盖）。 |
| P-133 | 每个 `USHORT` 一张贴图、按需生成、缓存永久（到 SharedFont 销毁） | `GlyphCache { HashMap<u16, Glyph> }`；`ensure_glyph` 按需；`SharedFont::drop` 清空纹理；`HashMap` 取代 65535 项数组；`0xFFFF` 安全作为键 | 有意改进 | R-02b/R-02c：内存与越界；行为（按需、复用）等价。 |
| P-134 | `HFONT` 清理 `if (m_font == NULL) DeleteObject(m_font)`（反了，泄漏） | `SharedFont::drop`：先 `glyphs.clear()`（释放纹理），再 `DeleteObject(HFONT)` | 有意改进 | R-01；无设备路径安全且幂等。 |
| P-135 | GDI 位图在仍选中时 `DeleteObject`、旧字体/位图未恢复；失败路径不清理 | `GdiSelectionGuard::drop`：选回旧 bitmap → `DeleteObject(HBITMAP)` → 选回旧 HFONT → `DeleteDC`；`create_glyph` 每个错误路径都经 guard | 有意改进 | R-07 配套修复。 |
| P-136 | 零尺寸/负尺寸字形：走 `CreateDIBSection`/`CreateTexture(0,0)` 失败，`GetCharacterTexture` 返回空；绘制路径可能 `E_FAIL` | `create_glyph`：`cx==0||cy==0` → `Ok(Glyph{size, texture:None})`；不产生 quad、`get_text_extent` 仍累加 `cx`、`draw_text` 仍推进 `sx` 且不失败 | 有意改进 | R-07。 |
| P-137 | `CreateTexture`/`LockRect`/`CreateDIBSection` 失败时的清理不完整；零尺寸字形返回空 | `create_glyph`：每步检查错误/空指针，guard 自动清理；`LockRect` 成功但 `pBits` 空时先 `UnlockRect` 再失败；`UnlockRect` 失败视为失败 | 有意改进 | — |
| P-138 | `RestoreDeviceObjects`：`CreateVertexBuffer(300*28, WRITEONLY|DYNAMIC, 0, DEFAULT)`；录两个状态块（先 saved 后 draw；同一套状态） | `Font::restore_device_objects`：同一 VB 参数与同一状态列表（`record_text_states`）；顺序一致；重复调用先 invalidate；`Begin/EndStateBlock` 失败释放已建对象并返回 false | 等价（+错误处理改进） | 状态列表：ZENABLE(flags&4)、ALPHABLEND、SRC/DESTBLEND、ALPHATEST/REF/FUNC、FILLMODE、CULLMODE、STENCIL、CLIPPING、CLIPPLANE、VERTEXBLEND、INDEXEDVERTEXBLEND、FOG、COLORWRITEENABLE=0xF；Stage0 MODULATE/TEXTURE/DIFFUSE/…；Stage1 off；Sampler POINT/POINT/NONE。 |
| P-139 | 顶点：`FONT2DVERTEX{D3DXVECTOR4 p; DWORD color; FLOAT tu,tv}` 28 字节；FVF `0x144` | `#[repr(C)] Font2DVertex { p:[f32;4], color:u32, tu:f32, tv:f32 }`；编译期 `size_of==28`、FVF==0x144 | 等价 | 字段偏移一致。 |
| P-140 | `DrawText`：`saved.Capture()` → `draw.Apply()` → `SetFVF` → `SetPixelShader(NULL)` → `SetStreamSource` →（FILTERED）→ Lock；结尾 `saved.Apply()` | `Font::draw_text`：同顺序；`SavedStateGuard` 在所有出口 `Apply`；`VbLockGuard` 在所有出口 `Unlock`；失败返回 `false` | 等价（+错误路径修复） | R-10：Capture/Apply/Lock/Set* 的失败不再遗留锁定/状态；`CLEARTARGET` 预计算矩形并在首批前 Clear（flags=0 无影响）。 |
| P-141 | 顶点写入：每非空格字形 4 顶点（`sx-0.5, sy-0.5, 0.9, 1.0` 起；UV 0/1）；`w=charSize.cx`、`h=charSize.cy`；空格只推进；`\n` 回 `startX`、`sy+=space.cy`；`endX` 跟踪 | 同几何/UV/推进/换行；每字形一个 `DrawPrimitive(TRIANGLEFAN, i*4, 2)`；`textures` 持有 AddRef 克隆 | 等价 | — |
| P-142 | 批量刷新：`trianglesCount >= MAX_NUM_VERTICES-6`（294 三角形）时 Unlock→绘制→Lock(DISCARD)；实际第 147 字形后写 588 顶点 → **越界** | 写前判 `vertex_count+4 > 300` → Unlock → `draw_texture_batch` → `Lock(DISCARD)`；每批 ≤75 字形；最后剩余批；`textures` 按批清空/释放 | 有意改进 | R-02；视觉结果不变（每字形仍独立 fan）。 |
| P-143 | 颜色标签：`{` 后 1..8 个 ASCII 十六进制直到 `}`；非法则 `{` 按字面；合法标签始终跳过；`swscanf` 解析值与原 `dwColor` alpha 按位 OR；仅 `D3DFONT_COLORTABLE` 时改字形颜色；`{}` 为空标签不改 `customColor` | `parse_color_tag` / `token_at` / `resolve_color_tag` | 等价 | 1..8 位均合法；8 位值的 alpha 参与 OR；插件 flags=0 → 标签被跳过但颜色不变（同原版）。 |
| P-144 | `GetTextExtent`：space.cy 行高；逐字符（含空格）累加 cx；标签跳过；`\n` 重置行宽并加行高；返回 `(int)width,(int)height` | `get_text_extent` → `layout_metrics_with` | 等价 | 空串 `(0,rowHeight)`；标签不计宽度；失败返回 `None`（原 `E_FAIL`）。 |
| P-145 | `GetTextHeight`：缓存 `"X"` 高度−4，失败 16 | `Font::get_text_height`（同逻辑；未被插件调用） | 等价 | — |
| P-146 | NUL：`lstrlenW` 截止 | `truncate_at_nul` 用于 `draw_text`/`get_text_extent` | 等价 | — |
| P-147 | 非 BMP：`wchar_t` 逐 UTF-16 码元，各自尝试字形 | 逐 `u16` token；代理项各自成 Glyph | 等价 | 与源相同限制；不支持 emoji 等。 |
| P-148 | 设备 Reset/丢失：VB、状态块为 DEFAULT 池，无重建/无 Reset 钩子；`D3DPOOL_MANAGED` 纹理由 D3D 自动恢复 | `invalidate_device_objects`/`restore_device_objects` 可分别调用（幂等、重复 restore 先 invalidate），但**没有** `Reset`/设备丢失通知或自动重建调用点；共享缓存保留 MANAGED 纹理 | 未验证（保留限制） | R-03；真实 Reset 行为未测；需调用方 Invalidate→Reset→Restore（当前未接）。 |
| P-149 | `g_bD3DFontReleaseStateBlocks` 全局开关（默认 TRUE；全屏退出规避可置 FALSE） | 未移植开关；`invalidate_device_objects`/`Drop` 始终释放 VB/状态块 | 不适用（默认行为等价） | C++ 默认 TRUE 即释放；Rust 始终释放。若 RBR 在插件析构前已销毁 DX 对象，退出时释放可能有风险 → 见 §7 未验证。 |
| P-150 | `DrawText(..., const CHAR*)` 重载用 `mbstowcs_s`（ACP） | 不提供 CHAR* 接口；只接受 `&[u16]` | 不适用 | 插件只调用 `WCHAR*` 版本；`_ToWString` 未移植。 |
| P-151 | `D3DXVec3Lerp`/四元数/矩阵辅助（`d3dx9_compatibility.h`） | 不移植 | 不适用 | 2D 字体不使用。 |
| P-152 | `D3DFONT_CENTERED_X/Y`、`TWOSIDED`、`BORDER`、3D 文本路径 | 常量保留；无对应渲染实现 | 不适用 | 原 2D 实现同样未实现。 |
| P-153 | FILTERED/COLORTABLE/CLEARTARGET 为 `DrawText` 独立 `dwFlags` 参数（默认 0） | Rust 无 per-call flags；渲染位从 `Font::new` 的 `flags` 读取（插件恒传 0） | 不适用（项目内等价） | 项目路径均为 flags=0，COLORTABLE/FILTERED/CLEARTARGET 行为同原版“未启用”；相关能力保留在 `Font` API 中（由 `Font::new` 的 `flags` 控制）。 |
| P-154 | 原版空格字形失败：`GetCharacterTexture` 失败使 `GetTextExtent` 返回 `E_FAIL` / `DrawText` 早退 | `glyph_size` 失败即 `None`/`false`（同类）；零尺寸空格按空字形成功 | 等价（细节更强） | 空格正常有尺寸时一致。 |

### 2.9 状态、pending 队列与 EndScene 绘制

| # | 源 C++（`HackMenuText.cpp:74-91`、`:247-298`） | Rust（`state.rs`） | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-160 | `PendingText{x,y,wstring text,font,color}`；`PendingMenuText{x,y,wstring text,color}` | `PendingText{x:f32,y:f32,text:Vec<u16>,font:usize,color:u32}`；`PendingMenuText{x,y,text,color}` | 等价 | UTF-16 向量；`font` 为 0..3 索引。 |
| P-161 | `g_currentFont` 默认 `FONT_SMALL`；`g_dwCurrentColor` 默认白 `0xFFFFFFFF` | `CURRENT_FONT=0`、`CURRENT_COLOR=0xFFFF_FFFF` 原子 | 等价 | — |
| P-162 | `DrawPendingChineseMenuText`：设备为空 → 清空两队返回；否则先画 WriteText，再画菜单，最后清空 | `draw_pending`：设备空 → `clear_pending` 返回；`mem::take` 两队；无 `FontSet` → 直接返回（已取出即丢弃）；先 WriteText 再菜单 | 等价 | 取出后再绘制，绘制期间新入队项归下一帧（C++ 单线程下无差别，Rust 更安全）。 |
| P-163 | WriteText 项：字体下标非法/空跳过；`MapRBRPointToScreenPoint(x,y,...)` → `(int)cx,(int)cy`；`DrawText(drawX,drawY,color,text)` | 同：`item.font >= FONT_COUNT` 跳过；`map_rbr_point_to_screen`；`font.draw_text`；失败忽略继续 | 等价 | `state::draw_pending`。 |
| P-164 | 菜单项：`offsetX=(client.right−resX)/2`；`drawX=offsetX+(int)pm.x`；`drawY=(int)pm.y`；主菜单且 `GetTextExtent` 成功且 `extent.cx>0` → `drawX-=extent.cx` | 同：`menu_offset_x`、`item.x as i32`（wrapping_add）、`item.y as i32`；`on_main_menu`；`get_text_extent` 的 `cx>0` → `wrapping_sub` | 等价 | 主菜单判断发生在绘制时（同原版，R-11/P-166）。 |
| P-165 | 无条件清空两队（即使字体缺失/绘制失败/设备为空） | `mem::take` 已清空；`clear_pending` 清空；无 `FontSet` 时两队已取出丢弃 | 等价 | — |
| P-166 | 主菜单判断 `currentMenuObj == menuObj[0]`（绘制时） | `rbr::menu_is_main`（`state::draw_pending` 内调用） | 等价 | 同帧切换菜单的边缘行为保留。 |
| P-167 | 队列无锁（假定渲染线程）；`g_translations` 有锁 | 两队各自 `Mutex<Vec<...>>`；状态原子；`draw_pending` 在锁外绘制 | 有意改进 | R-23；不改变单线程行为。 |
| P-168 | `WriteText` 命中即不再调用原函数；译文用 `pt.font`/`pt.color` 快照 | 同 | 等价 | `SetDrawMode` 不影响译文（限制，同原版）。 |
| P-169 | 菜单空译文：原版压入空文本，绘制无字形；不记 missing | `menu_text_core` 不入队空文本；不算缺失（不写入清单、不写日志） | 等价（可观察） | 见 P-40。 |

### 2.10 构建、打包、发布、文档

| # | 源 C++ | Rust | 状态 | 备注 |
| --- | --- | --- | --- | --- |
| P-180 | `RBRi18n.vcxproj`：Win32 Release，v143，C++20，`/MT`（静态 CRT），链接 `libMinHook.x86.lib`；x64 配置不完整 | `Cargo.toml` + `build.rs` + `.cargo/config.toml` + `rust-toolchain.toml`：`i686-pc-windows-msvc`；`.cargo/config.toml` 设 `target-feature=+crt-static`（静态 CRT，对齐 `/MT`）；纯 Rust 依赖 `detour = "=0.11.1"`（`iced-x86`/`region`/`windows-sys` 等）；`build.rs` 强制 x86 + Windows + MSVC，并通过 `[build-dependencies] winresource = "=0.1.34"`（`default-features = false`）调用 MSVC `rc.exe` 嵌入 PE VERSIONINFO；无 `cc`、不编译 C 源码；UCRT printf 符号由静态 CRT 提供（无显式 `rustc-link-lib=ucrt`） | 等价（静态 CRT 对齐 `/MT`）+ 构建改进 | 产物：Cargo 原始 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` → 脚本暂存 `Release\RBRi18n-rust.dll`（本地构建 **839,168 B，819.5 KiB**；2026-12-24 v1.1.1 本地构建，修复 PE 版本元数据；`GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`；v1.1.1 已发布，Release 资产为 CI clean 构建 834,560 B / 815.0 KiB，见 §8.1；历史：v1.1.0 本地构建 838,144 B / CI clean 构建 833,536 B）；仅 i686；`dumpbin /dependents` 仅系统 DLL（无 `VCRUNTIME140.dll`/`api-ms-win-crt-*`），运行时不需 VC++ 可再发行组件；`rc.exe` 仅构建期需要；`third_party/` 不存在。 |
| P-181 | `version.h` 1.3.2 + `RBRi18n.rc` 嵌入 PE VersionInfo | `Cargo.toml` 版本 `1.1.1`；`build.rs` 经 `winresource = "=0.1.34"`（`default-features = false`，传递 `version_check 0.9.5`）调用 MSVC `rc.exe` 编译并链接 `VERSIONINFO`，版本从 `CARGO_PKG_VERSION` 派生为四段 `1.1.1.0`；语言 `0x0409`/块 `040904B0`、`FILETYPE VFT_DLL`(2)、`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`；`scripts/build.ps1` 在 PE machine 检查后读取 `Cargo.toml` 版本并断言 DLL 的 `FileVersion`/`ProductVersion` 均为 `<version>.0` | 等价（资源字段对齐）+ 已修复（v1.1.1） | R-35；v1.1.1 本地 DLL 实测 `GetFileVersionInfo` 返回 `FileVersion=ProductVersion=1.1.1.0`、语言 `en-US`、上述字段齐全；PE 资源目录 RVA `0x000CB000`/大小 848/`.rsrc`、`RT_VERSION` 根条目存在；CI Release DLL 同样 `GetFileVersionInfo` 返回 `FileVersion=ProductVersion=1.1.1.0`、语言 `en-US`、上述字段齐全，资源目录 RVA `0x000CA000`/大小 848/`.rsrc`、`RT_VERSION` 根条目存在（见 §8.1）；**启动器 UI 未实际打开验证**，预期显示 `RBRi18n-rust (1.1.1.0)`；历史：v1.1.0 及更早资源目录 RVA=0（无 PE 版本资源）。 |
| P-182 | `Package.cmd`：`Release\RBRi18n.dll` → `Release\Package\{Plugins,RBRi18n}` → `Release\RBRi18n-v<ver>.zip`；版本默认 1.0.0；复制 `RBRi18n\*`；`Compress-Archive` | `scripts/package.ps1`：`-Version`（当前默认 `1.1.1`；v1.1.0 时为 `1.1.0`、v1.0.0 首次发布时为 `1.0.0`，均历史）、`-SkipBuild`、`-OutputDir`（默认 `<root>\Release`）；从 `Release\RBRi18n-rust.dll` 与 `RBRi18n-rust\Translation.*.json` 重建 `Package\{Plugins,RBRi18n-rust}`；`ZipFile.CreateFromDirectory(..., false)` 生成 `RBRi18n-rust-v<ver>.zip`；重开 zip 校验条目集合与 DLL 大小 | 等价（布局）+ 有意改进 | 打包校验（2026-12-24 v1.1.1 本地构建）：zip **777,391 bytes（759.2 KiB）/ 8 条目**（`Plugins/RBRi18n-rust.dll` + 7 个 `RBRi18n-rust/Translation.*.json`），`testzip` OK，DLL（**839,168 B**）与构建产物逐字节一致（SHA-256 均为 `D0573CA4…`，全值见 §8.1），zip 文件自身 SHA-256 为 `3F5FDD04…`；旧 `Release\Package` 每次删除重建；仅 `Translation.*.json`。结构对齐原 `Package.cmd`（两个根文件夹），目录名改为 `RBRi18n-rust/`；当前默认版本 1.1.1。`Release` 目录中残留的旧本地 `RBRi18n-rust-v1.0.0.zip`（776,961 B，哈希 `1E52C130…`）仅是历史留存，不是当前产物。历史：v1.1.0 本地打包 zip 776,964 B / DLL 838,144 B，v1.1.0 Release 的 CI clean 构建资产为 zip 777,668 B / CI DLL 833,536 B（见 §8.1），均与当前 v1.1.1 本地不同。**v1.1.1 已发布；Release 资产为 CI clean 构建 `RBRi18n-rust-v1.1.1.zip` 778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目，内含 CI DLL 834,560 B（815.0 KiB），见 §8.1/§10；与本地 777,391 B / 839,168 B 不同，以 Release 资产为准。** |
| P-183 | `.github/workflows/build-release.yml`：tag `v*`、msbuild、`Package.cmd`、`softprops/action-gh-release@v2`、`contents: write` | `.github/workflows/build-release.yml`：tag `v*`、`actions/checkout@v4`（`fetch-depth: 0`、`fetch-tags: true`）、`dtolnay/rust-toolchain@stable`（targets i686）、`scripts\build.ps1 -Configuration Release`、版本提取、`scripts\package.ps1 -Version ... -SkipBuild`、`scripts\release-notes.ps1` 按提交生成中文标准 release notes、`softprops/action-gh-release@v2`（`name: RBRi18n-rust <tag>`、`body_path: release-notes.md`）上传 `Release/RBRi18n-rust-v<ver>.zip`；`contents: write` | 等价（意图）+ 有意改进 | 发布说明由 `scripts/release-notes.ps1` 从上一个 `v*` 标签以来的非合并提交生成（Conventional Commits 中文分组），首次发布使用全部提交；不再使用 `generate_release_notes: true` 的通用自动文案。仓库重建后重新推送 `v1.0.0` 标签实跑成功（历史记录，见仓库 Actions）。**`v1.1.1` 已实跑成功**：workflow 行为未改（仅注释示例改为 `v1.1.1`）；版本提交 `ef3129b` 的附注标签 `v1.1.1` 触发 run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，success，全部步骤 success、无测试步骤），Release id 494871775（`RBRi18n-rust v1.1.1`，published 2026-12-23T16:18:30Z，上海时间 2026-12-24 00:18:30），正文按 `v1.1.0...v1.1.1` 的 4 个提交生成（`## 问题修复` + `## 文档` + `## 维护`，1327 字符），上传 CI 资产 `RBRi18n-rust-v1.1.1.zip` 778,200 B（CI DLL 834,560 B）；Gitee 镜像 `main`/tag `v1.1.1` 已同步到 `ef3129b`。历史：`v1.1.0` 已实跑成功：版本提交 `d1914f6` 的附注标签 `v1.1.0` 触发 run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（run_number=2，success，全部步骤 success、无测试步骤），Release id 494825872（`RBRi18n-rust v1.1.0`，published 2026-12-23 15:45:19 UTC），正文按 `v1.0.0...v1.1.0` 的 3 个提交生成（`## 新功能` + `## 维护`，1136 字符），上传 CI 资产 `RBRi18n-rust-v1.1.0.zip` 777,668 B（CI DLL 833,536 B）；Gitee 镜像 `main`/tag `v1.1.0` 已同步到 `d1914f6`。详见 §8.1 与 §10。 |
| P-184 | `README.md`（英文，陈旧：Arial Unicode MS、zh/en、menu 类别）与 `README_zh.md` | 按用户要求精简 `README.md` / `README_zh.md`，各保持恰好 5 个 H2（项目说明、原项目仓库地址、项目原理、配置、构建流程）；构建流程末尾链接 `CONTRIBUTING.md` 说明提交规范/release notes；配置示例以代码默认 `SimHei` 为准并含 `AutoUpdate=true`；配置节说明 `AutoUpdate` 的默认值/可接受值/无效值行为、`RBR_I18N_RUST_DISABLE_UPDATE` 关系、禁用时本地翻译照常加载，以及新更新源（GitHub 主源 + Gitee 镜像整批回退）、两阶段暂存上限、更新器跳过保留清单名/拒绝尾随点空格与关键日志；“原项目仓库地址”明确 `geekerlw/RBRi18n` 仅为历史参考、不再作为更新源；配置节说明按语言的 `missing-translation.<Language>.json` 清单（`zh` → `missing-translation.zh.json`、`zh-Hant` → `missing-translation.zh-Hant.json`）：缺失 key 不再写日志、每语言独立无需备份、清单不是翻译源且任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的保留清单名不被加载/自动更新覆盖（`load_file` 对活动清单兜底；更新器拒绝尾随点/空格文件名）、非空手填值保留但不生效、翻译后自动清理、旧共享 `missing-translation.json` 不再使用且需手工迁移、旧手工自定义 `missing-translation.<Language>.json`（及同前缀+后缀的手工文件）需改名/迁移为 `User.<Language>.json`（该文件排在 `Translation.*` 之后可覆盖）、关闭游戏后合并、`""` 占位与旧 `null` 迁移、仅合并已翻译的非空条目、勿覆盖已有译文文件、动态文本、异常清单不覆盖；构建节说明仓库不保留自动化测试、当前版本 `1.1.1`（已发布）、MSVC Build Tools/Windows SDK 的 `rc.exe` 构建期前置条件（DLL 内嵌 PE 版本资源，预期启动器显示 `RBRi18n-rust (1.1.1.0)`）、打包示例与输出名为 1.1.1；完整自动更新/空值/颜色解析/限制见本文件与 ANALYSIS | 有意改进（文档） | R-31/R-32/R-33；新增 `CONTRIBUTING.md` 与 `.gitmessage`；旧英文 README 的 `Arial Unicode MS` 说明保留在 ANALYSIS/PARITY；README 仍恰好各 5 个 H2。 |
| P-185 | `LICENSE`（MIT，2026 Steven Lee and RBRi18n Contributors）；源码头 RBRAPI/SharedFont/DX9 归属 | `LICENSE` 保留 MIT；归属与依赖署名记录在 ANALYSIS §11、PARITY §9（精简后的 README 不再单列许可/致谢）：MIKA-N RBRAPI、DX9-Overlay-API LGPL v3（SharedFont 思路）、DX9 `CD3DFont`，以及纯 Rust `detour`（BSD-2-Clause）/`iced-x86`（MIT）/`region`（MIT）等；原 C++ 的 MinHook 仅作上游历史说明（Rust 版不 vendor、不链接） | 等价（归属保留）+ 补充 | 见 §9；`third_party/minhook/LICENSE.txt` 已不存在。 |
| P-186 | 上游 README 曾使用预览/下载介绍图片 | 本仓库不包含任何截图/图片资源（已按要求删除）；README 不再引用图片 | 有意偏差（已移除） | 当前仓库无图片文件。 |
| P-187 | `RBRi18n/Translation.*.json` 7 个文件 | 同名资源位于项目根下嵌套的 `RBRi18n-rust/`（与项目根同名），打包时复制 | 等价（改名） | `Translation.hu.json` 为 legacy flat；其余 6 个为分类对象；统计见 ANALYSIS §5.1。 |
| P-188 | unit tests：无（C++ 项目无测试） | 本仓库不包含单元测试（开发期测试已按要求移除；`src/` 中 `#[cfg(test)]`/`#[test]` 为 0） | 不适用（已移除） | `Cargo.toml` 无 dev-dependencies（`tempfile` 已移除）。 |
| P-189 | e2e：无 | E2E 宿主与测试脚本已按要求移除；仓库不含自动化测试 | 不适用（已移除） | `tools/` 不存在；scripts 仅 `build.ps1`、`package.ps1`、`release-notes.ps1`（发布说明生成，不是测试）。 |
| P-190 | 无 `Makefile`/脚本，构建靠 VS | `scripts/build.ps1`：检查 Windows/cargo/rustup、自动补 target、直接 Release 构建（无测试步骤）、`-Configuration Debug`、校验 cargo 产物并暂存 `Release\RBRi18n-rust.dll`（大小一致/非空/PE machine `0x014C`）、读取 `Cargo.toml` 版本并断言 DLL 的 `FileVersion`/`ProductVersion` 均为 `<version>.0`、打印 Cargo DLL / Product DLL 路径大小与两版本值、非零退出 | 有意改进（新增） | 构建核对（v1.1.1 本地构建，2026-12-24）：DLL **839,168 B**（819.5 KiB）、PE i386、`FileVersion=ProductVersion=1.1.1.0`、退出 0；需 MSVC Build Tools + Windows SDK 的 `rc.exe`（仅构建期）；`package.ps1` 支持自定义 `-OutputDir`/`v` 前缀，非法版本非零退出；`release-notes.ps1` 生成 UTF-8 无 BOM Markdown。v1.1.1 已发布，Release 使用 CI clean 构建 834,560 B（本地 839,168 B，二者不同，见 §8.1）。历史：v1.1.0 本地构建 838,144 B（2026-12-23）。 |
| P-191 | 无对应（上游仅 `generate_release_notes: true` 依赖 GitHub 通用自动文案） | `CONTRIBUTING.md` + `.gitmessage` 规范 Conventional Commits；`scripts/release-notes.ps1` 读取 `git log`（非合并提交），按 type 分组、保留 scope/短哈希/正文 `- `/`* ` 子项，支持 `!` 与 `BREAKING CHANGE:`，生成固定结构 Markdown；workflow 以 `body_path` 发布 | 新增能力（发布流程改进） | 提交格式见 CONTRIBUTING.md；输出示例与分组顺序见该文件；无第三方 release-notes action/依赖。 |

---

## 3. 配置键与默认值表

C++ 既有静态默认值（`HackMenuText.cpp:56-72`、`:613`）与 Rust `Settings::default()` 的对应字段完全一致；Rust 另增 `auto_update`，默认 `true`：

| 键（Rust 节 `[RBRi18n-rust]`；C++ 原版节 `[RBRi18n]`） | C++ 默认 | Rust 默认 | 解析方式 | 说明 |
| --- | --- | --- | --- | --- |
| `Language` | `zh` | `zh` | INI 值 → 非空则 `normalize_ini_token`；`""` → 空 | 后缀 `.<Language>.json`；`""` 边缘见 P-66 |
| `AutoUpdate` | —（C++ 无此键，总是启动更新） | `true` | `parse_bool`：`true`/`1`/`yes`/`on` → `true`，`false`/`0`/`no`/`off` → `false`；ASCII 大小写不敏感；先 `normalize_ini_token`（去首尾四种空白、剥一层成对双引号）再 trim 四种空白；空值/无效值（含行内注释）保持默认 `true` | 仅决定是否启动后台更新线程；见 P-72/P-123；`RBR_I18N_RUST_DISABLE_UPDATE=1` 或 `true` 另可禁用并覆盖 `AutoUpdate=true` |
| `FontFamily` | `SimHei` | `SimHei` | 同上；Rust 按 UTF-8 解码 | **旧英文 README 的 `Arial Unicode MS` 是陈旧的**；Rust 修复非 ASCII 字体名（P-65） |
| `FontSizeSmall` | `7` | `7` | `GetLongValue` 语义（`strtol` 严格整串、十进制或 0x 十六进制、64 字节缓冲、溢出钳制） | 见 P-67 |
| `FontSizeBig` | `8` | `8` | 同上 | 同上 |
| `FontSizeDebug` | `6` | `6` | 同上 | 同上 |
| `FontSizeHeading` | `8` | `8` | 同上 | 同上 |
| `FontSizeMenu` | `8` | `8` | 同上 | 同上 |
| `ColorBackground` | `FF323232` | `0xFF323232` | `ParseHexColor`（`strtoul` 部分解析；原始长度 ≤6 补 `FF`；不 trim/不去引号） | 见 P-68 |
| `ColorSelection` | `FFFF0000` | `0xFFFF0000` | 同上 | 同上 |
| `ColorIcon` | `FFC8C8C8` | `0xFFC8C8C8` | 同上 | 同上 |
| `ColorText` | `FFFFFFFF` | `0xFFFFFFFF` | 同上 | 同上 |
| `ColorHeading` | `FFFFFFFF` | `0xFFFFFFFF` | 同上 | 同上 |
| `DisableCategories` | 空集合 | 空 `BTreeSet` | 按 `,` 拆分 → 每段 `normalize_ini_token` → 非空插入；区分大小写 | 仅作用于分类对象；见 P-69 |

补充：

- 节名：C++ 原版 `[RBRi18n]`；Rust 版 `[RBRi18n-rust]`（旧节不读取、无兼容回退）。键名 ASCII 大小写不敏感；未知节/键忽略；重复键后值覆盖；重复节合并。
- `AutoUpdate` 是 Rust 新增键（C++ 无）：默认 `true`；`false`/`0`/`no`/`off` 关闭更新线程，`true`/`1`/`yes`/`on` 开启；大小写不敏感，允许首尾空格/制表符/换行及成对双引号；空值、无法识别的值或带行内注释的值保持默认 `true`。关闭只影响网络更新，不影响本地翻译加载。环境变量 `RBR_I18N_RUST_DISABLE_UPDATE` 的值为 `1` 或 `true`（ASCII 大小写不敏感、去首尾空白）时同样禁用，并覆盖 `AutoUpdate=true`；两者同时禁用时记录 `Auto-update disabled by configuration`。
- INI 按 UTF-8 读取（可带 BOM）；`;`/`#` 仅整行注释；行内注释保留在值中；值首尾四种空白被去掉；引号仅对 `Language`/`AutoUpdate`/`FontFamily`/`DisableCategories` 每段剥离一层（颜色、字号不剥）。
- 字号无范围校验：`-3`、`2147483647` 会被接受（与源一致），随后 `scaled_font_height` 的 `max(8)` 与 GDI 处理极端值。
- 随附类别（9 个）：`cars, dailystages, misc, options, rally, stages, tuning, tutorial, weather`；旧 README 的 `menu` 不存在于随附数据（`DisableCategories=menu` 无害但无效果）。

---

## 4. 钩子表

| 目标 | 地址/槽位 | 签名 | C++ 钩子 | Rust detour | 状态 | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| `IRBRGame::WriteText` | vtable[2]（`this` in ECX） | `void __thiscall(IRBRGame*, float x, float y, const char* utf8)` | `Hook_WriteText` | `hooks::hook_write_text`；`ORIG_WRITE_TEXT` | 等价（查找/回退） | 命中原函数被抑制；空值/缺失/非法 UTF-8 回退原函数；缺失 key 只记入当前语言清单，不写日志（D-41） |
| `IRBRGame::SetFont` | vtable[10] | `void __thiscall(IRBRGame*, EFonts)` | `Hook_SetFont` | `hooks::hook_set_font` | 等价 | 0..3 记录当前字体，始终转发 |
| `IRBRGame::SetMenuColor` | vtable[11] | `void __thiscall(IRBRGame*, EMenuColors)` | `Hook_SetMenuColor` | `hooks::hook_set_menu_color` | 等价 | 先转发，再映射 0..4 → 配置色；未知枚举不变 |
| `IRBRGame::SetColor` | vtable[12] | `void __thiscall(IRBRGame*, float r, float g, float b, float a)` | `Hook_SetColor` | `hooks::hook_set_color` | 等价（0..1）/ 改进（越界 clamp） | 先记录 ARGB 再转发 |
| `sub_4728F0` | 基址 + `0x728F0`（默认基址 `0x4728F0`） | `int __cdecl(int* a1, int a2, int a3, wchar_t* fmt, ...)` | `Hook_MenuTextDraw` | `hooks::hook_menu_text_draw`（naked）→ `menu_text_hook_entry` → `menu_text_core` | 等价 | 512 wchar 格式化、1024 UTF-8 键缓冲、从不调用原函数、返回 0；目标不可读时跳过并记日志 |
| `IDirect3DDevice9::EndScene` | vtable[42] | `HRESULT __stdcall(IDirect3DDevice9*)` | `Hook_EndScene` | `hooks::hook_end_scene` | 等价 | 先 `state::draw_pending()` 再转发；返回原 HRESULT；panic 清队列后仍转发 |

安装/卸载摘要：

- **安装**（`hooks::install`，`GetName` 首次调用）：`INSTALLED.swap(true)` → `catch_unwind(install_inner)`；`install_inner`：`reset_original_slots` → game/vtable 校验 → 读槽 2/10/11/12 → 设备可用则 `create_fonts`（4 + 1 字体；失败仅记日志）否则 `FontSet::empty()` → 逐个 `add_detour`（`InlineHook::new` 禁用态；需要原函数的钩子把非零 `trampoline()` 以 Release 存入 `ORIG_*`）→ `0x4728F0`（可读则 `add_detour`，无 trampoline 槽；不可读记日志跳过）→ `EndScene`（设备可用时）→ 存入 `DETOURS` → `inline_hook::enable_all` 单事务启用（`Threads::All` 挂起线程/迁移 PC；失败时记日志回退 `Threads::None`）。成功记 `[i18n] Hooks installed`；任一步 `Err` 记 `[i18n] Hook installation failed: {error}` → `teardown_installed()` → `INSTALLED=false`，插件直通；panic 记 `[i18n] Hook installation panicked; rolling back` 并回滚。
- **设备为空**：仍安装 4 个 vtable 钩子 + 可读的菜单钩子；不钩 `EndScene`、不建字体（`FontSet::empty()`）。与源一致，见 §7。
- **卸载**（`plugin_destroy` → `hooks::uninstall`；`DllMain(DETACH)` → `hooks::on_process_detach` 兜底）：`INSTALLED=false` → `teardown_installed`：取走 `DETOURS` → `inline_hook::disable_all` 单事务恢复原始字节（`Threads::All`；失败回退 `Threads::None` 并记日志；仍失败记 `[i18n] Failed to restore hooks cleanly: {error}`）→ `reset_original_slots` → drop detours → `state::take_fonts()` → `release_fonts` → `state::clear_pending()`。纯 Rust detour 无全局反初始化。
- **hook 引擎（纯 Rust）**：`detour = "=0.11.1"`（内部 `iced-x86` 解码/重定位/编码）提供 `RawDetour`/`Transaction`/`Threads`；`enable_all`/`disable_all` 用 `Threads::All` 挂起其它线程并迁移 PC，正常路径不需要 `MH_Initialize`/`MH_Uninitialize`。`third_party/minhook` 已删除、`build.rs` 不编译 C。
- **MinHook（仅上游 C++ 原版）**：原版 `DllMain(ATTACH)` → `MH_Initialize`、`DETACH` → `MH_Uninitialize`；`MH_CreateHook`/`MH_EnableHook`/`MH_DisableHook`。Rust 版已整体替换为上面的纯 Rust 引擎，不保留 MinHook。

---

## 5. 日志格式与日志点

**格式**（Rust，`log.rs`）：每条 `[YYYY-MM-DD HH:MM:SS.mmm] <message>\n`；本地时间、3 位毫秒、UTF-8 无 BOM、LF、逐条 flush、整条加锁；未初始化/打开失败为 no-op；写入错误忽略。文件：`<游戏根>\RBRi18n-rust\RBRi18n-rust.log`（`RBR_CreatePlugin` 首次调用时以截断方式打开；旧 `RBRi18n\RBRi18n.log` 不再使用）。
C++ 同为 `[timestamp] message`，但 `std::wofstream`（文本模式 CRLF、编码受 locale 影响）且 `FormatLog` 有 256 字节缓冲问题；Rust 为有意改进（D-01）。

| 日志文案（`{}` 为格式化占位） | C++ 位置 | Rust 发出点 | 状态 |
| --- | --- | --- | --- |
| `[WriteText] Missing translation: {key}` | `HackMenuText.cpp:181` | —（**已移除**；`translate_for(key)` 不再写该日志） | **有意不再输出**（D-41；缺失 key 改记入当前语言清单，P-104） |
| `[MenuText] Missing translation: {key}` | `:347` | —（**已移除**；`menu_text_core` 经 `translate_for(key)` 不再写该日志） | **有意不再输出**（D-41；缺失 key 改记入当前语言清单，P-104） |
| `[i18n] Failed to parse {path}: {err}` | `:513` | `translations::load_file` / `load_json_str`（`load_file` 会上报）；`updater::update_from_source`（坏 JSON 的 200 响应，暂存阶段即校验，路径为本地目标） | 等价（模板）/ 新触发场景为改进（不覆盖旧文件、该源回退） |
| `[i18n] Failed to fetch file list from {apiUrl}` | `:556` | `updater::update_from_source`（GitHub 或 Gitee 的 API 请求失败） | 等价（文案）/ 每个源分别记录 |
| `[i18n] No translation files found on remote` | `:584` | `updater::update_from_source`（该源解析结果为空/无匹配） | 等价（文案）/ 该源记失败并回退 |
| `[i18n] Failed to download {url}` | `:600` | `updater::update_from_source`（网络错误、非 200、单响应 >16 MiB、累计暂存 >64 MiB、写临时文件或 rename 失败） | 等价（主文案）/ 新增触发场景 |
| `[i18n] Remote update: {n} file(s) refreshed` | `:604` | `updater::run_update_inner` | 等价（模板）/ N 与输出条件调整，见 P-122 |
| `[i18n] Update from {source} failed; trying {next} mirror` | — | `updater::run_update_inner` | 新增（回退；生产为 `Update from GitHub failed; trying Gitee mirror`） |
| `[i18n] Update failed from all sources` | — | `updater::run_update_inner`（所有源均未完整成功） | 新增 |
| `[i18n] Auto-update disabled by configuration` | — | `updater::spawn_update`（`AutoUpdate=false`/`0`/`no`/`off`） | 新增 |
| `[i18n] Auto-update disabled by RBR_I18N_RUST_DISABLE_UPDATE` | — | `updater::spawn_update`（环境变量为 `1`/`true`，且 `AutoUpdate` 未先禁用） | 新增 |
| `[i18n] Loaded {n} local translation file(s) for language '{lang}'` | — | `plugin::initialize` | 新增 |
| `[i18n] Hooks installed` | — | `hooks::install` | 新增 |
| `[i18n] Hook installation failed: {err}` | — | `hooks::install` | 新增 |
| `[i18n] sub_4728F0 target is unavailable; menu text hook skipped` | — | `hooks::install_inner` | 新增 |
| `[i18n] Font {i} init status: init={b}, restore={b} (height={h})` | — | `hooks::create_fonts` | 新增 |
| `[i18n] Menu font init status: init={b}, restore={b} (height={h})` | — | `hooks::create_fonts` | 新增 |
| `[i18n] Enabling hooks with thread suspension failed ({err}); retrying without suspension` | — | `inline_hook::enable_all` | 新增（线程挂起失败回退） |
| `[i18n] Disabling hooks with thread suspension failed ({err}); retrying without suspension` | — | `inline_hook::disable_all` | 新增（线程挂起失败回退） |
| `[i18n] Hook installation panicked; rolling back` | — | `hooks::install` | 新增 |
| `[i18n] Failed to restore hooks cleanly: {error}` | — | `hooks::teardown_installed` | 新增（卸载/回滚时事务失败） |
| `[i18n] WriteText hook panicked; forwarding to original` | — | `hooks::hook_write_text` | 新增 |
| `[i18n] MenuText hook panicked; skipping this draw` | — | `hooks::menu_text_hook_entry` | 新增 |
| `[i18n] EndScene flush panicked; clearing pending text` | — | `hooks::hook_end_scene` | 新增 |
| `[i18n] Plugin initialization panicked; hooks may be unavailable` | — | `plugin::plugin_get_name` | 新增 |
| `[i18n] RBR_CreatePlugin panicked; returning null plugin` | — | `lib.rs::RBR_CreatePlugin` | 新增 |
| `[i18n] Failed to read {path}: {os error}` | —（C++ 静默） | `translations::load_file` | 新增 |
| `[i18n] Failed to create directory {dir}` | — | `updater::run_update_inner` | 新增 |
| `[i18n] Failed to spawn update thread: {err}` | — | `updater::spawn_update` | 新增 |
| `[i18n] Update thread panicked: {msg}` | — | `updater::spawn_update` 的线程闭包 | 新增 |
| `[i18n] Failed to read missing translation file {path}: {os error}` | — | `translations::MissingReport::configure`（`{path}` 为当前语言的 `missing-translation.<Language>.json`） | 新增（按语言清单无法读取；本次运行不改写该文件，缺失 key 也不写盘/不写日志） |
| `[i18n] Failed to parse missing translation file {path}: {err}` | — | `translations::MissingReport::configure` | 新增（按语言清单非 UTF-8、非法 JSON 或结构不受支持；本次运行不改写该文件，缺失 key 也不写盘/不写日志） |
| `[i18n] Failed to write missing translation file {path}: {err}` | — | `translations::MissingReport::persist` | 新增（序列化/临时文件/重命名失败；下次新缺失或清理时重试；缺失 key 本身不写日志） |

> 上表“新增”行均不改变其余已有日志的文案；C++ 的两条 `Missing translation` 日志与 `g_loggedMisses` 去重已在 Rust 中有意移除（`TextSource`、`TextSource::log_label`、`logged_misses` 删除，D-41），缺失 key 只记入当前语言清单，不再有跨 `WriteText`/`MenuText` 的共享去重日志。缺失清单的读/解析/写入失败日志仅为诊断，不改变原文回退；清单未启用/语言非法/不可读写时，缺失 key 既不落盘也不写日志；清单读写失败不会影响渲染。自动更新的汇总 `Remote update` 在某源完整成功时输出一次；全部源失败时仅当至少一个源返回过非空匹配列表才输出（N 为实际成功替换的去重文件数，可能为 0），随后总是输出 `Update failed from all sources`。回退日志只在还有下一源时输出。

---

## 6. 有意偏差清单（与 C++ 行为不同）

编号 D-xx 为设计层面的有意差异；缺陷编号 R-xx 见 ANALYSIS §9。README 已按用户要求精简为项目说明、上游仓库地址、原理、配置与构建流程，不再包含差异/限制摘要；本表与 §7 为差异/限制的完整记录。

| 编号 | 主题 | C++ 行为 | Rust 行为 | 类型 | 依据 |
| --- | --- | --- | --- | --- | --- |
| D-01 | 日志编码/换行/长度 | `std::wofstream` 文本模式（CRLF，locale 相关编码）；`FormatLog` 256 字节缓冲产生内嵌 NUL/截断风险 | UTF-8、LF、无 BOM、无长度限制、逐条 flush、线程安全 | 改进 | `log.rs`；R-08 |
| D-02 | 额外诊断日志 | 无启动/钩子/字体/读取失败/panic 日志 | 见 §5 “新增”行 | 改进 | — |
| D-03 | `FontFamily` 编码 | 逐字节扩宽（非 ASCII 乱码） | UTF-8 → UTF-16，`微软雅黑` 可用 | 改进 | R-12 |
| D-04 | INI 非法 UTF-8 | 保留原始字节 | 替换为 U+FFFD，不 panic | 改进 | — |
| D-05 | 翻译文件加载顺序 | `directory_iterator` 未定义顺序 | 按文件名升序 | 改进 | R-16 |
| D-06 | 顶层非对象 JSON | nlohmann `items()` 对数组产生的键是索引字符串 `"0","1",...`，因此顶层数组（字符串元素→键值；对象元素→类别）可能被加载 | 仅接受顶层对象；数组/标量贡献 0 条，不报错 | **行为差异（非改进）** | 随附翻译均为对象；见 P-97 |
| D-07 | 读取失败 | 静默 | `[i18n] Failed to read ...` | 改进 | P-98 |
| D-08 | 更新网络栈 | `URLDownloadToFileA`，无 UA（GitHub API 403）、无超时/代理/重定向控制 | WinHTTP（GitHub 与 Gitee 共用）；UA `RBRi18n-rust/1.1.1`；每个源的 API 列表带 Accept/API 版本，文件下载带 `Accept: */*`；10/10/10/20 s 超时；自动/默认代理；不跟随 HTTPS→HTTP | 改进 | P-110..P-124 |
| D-09 | 下载写入策略 | 直接覆盖目标；坏内容也会替换本地文件；成功即计数 | 两阶段暂存：先把全部匹配文件下载并 JSON 校验到内存（单响应 ≤16 MiB、单源累计 ≤64 MiB），全部成功才逐文件写唯一临时文件 → 原子 rename → `load_file`；下载/校验失败不改动本地文件并回退下一源；提交阶段写/rename 失败清理临时文件、保留旧目标、已提交前序文件保留，下一源整批重试；仅实际替换的去重文件计数 | 改进 | R-17；P-118/P-120 |
| D-10 | 200 非 JSON / HTTP 非 200 | `URLDownloadToFileA` 可能把错误页写入文件；仅按 HRESULT 计数；随后解析报错 | 非 200 视为列表/下载失败并回退下一源；200 非 JSON 在暂存阶段记 `Failed to parse {local path}`，不覆盖、不计数、该源回退 | 改进 | 同上 |
| D-11 | API 临时文件 | 写 `_api_response.tmp` 后删除；崩溃可能残留 | 响应读入内存，不创建 | 改进 | — |
| D-12 | 下载文件名 | 直接取 URL 最后一段，无合法性检查 | 额外要求安全纯文件名（拒绝 `..`、分隔符、`:`、NUL、控制字符，以及以 `.` 或空格结尾的 Windows 别名；并跳过 `missing-translation.` 前缀 + `.<Language>.json` 后缀的保留清单名） | 加固 | P-113 |
| D-13 | 响应/暂存大小 | 无上限 | 单次 API/文件响应 ≤16 MiB；单源暂存已校验文件总量 ≤64 MiB（超出按下载失败处理并回退） | 加固 | `MAX_RESPONSE_BYTES`/`MAX_STAGED_BYTES`；P-125 |
| D-14 | 更新开关 | 无 | `AutoUpdate`（INI，默认 `true`；`false`/`0`/`no`/`off` 禁用，`true`/`1`/`yes`/`on` 启用；大小写不敏感、允许首尾空白与成对引号；无效值保持默认 `true`）与 `RBR_I18N_RUST_DISABLE_UPDATE=1`/`true`（去首尾空白/忽略大小写）都在 `spawn_update` 检查；禁用只跳过更新线程并记日志，本地翻译照常加载；环境变量覆盖 `AutoUpdate=true` | 新增（配置开关 + 调试/离线） | P-123；`config.rs::parse_bool`、`updater.rs::updates_disabled` |
| D-15 | 更新线程 | `CreateThread` detached；无 panic 防护 | `std::thread` 具名 `RBRi18n-rust-Update`、detached；`spawn_update(language, i18n_dir, auto_update)`；panic 捕获并记日志；仍不 join/取消 | 改进（残余风险保留） | `UPDATE_THREAD_NAME` 常量；§7 第 5 条 |
| D-16 | 钩子安装失败 | 置位后直接 return，半安装、无回滚/日志 | 单事务 `enable_all` 全有或全无；失败回滚事务并丢弃禁用态 detour、释放字体/队列、记录失败、`INSTALLED=false`；panic 同样回滚并记日志 | 改进 | R-05；P-54 |
| D-17 | 菜单钩子目标不可读 | `MH_CreateHook` 失败后 return（留下已装 vtable 钩子） | 跳过菜单钩子并记日志，继续装 EndScene；`InlineHook::new`（`RawDetour`）失败才整体回滚 | 改进 | `menu_text_draw_target`；P-44 |
| D-18 | 卸载方式 | `MH_DisableHook`；EndScene 重读设备 vtable；不 Remove；不检查 | `disable_all` 单事务恢复原始字节（`InlineHook` 拥有目标/补丁状态，不重读设备 vtable）；失败回退并记日志；先恢复钩子再释放资源 | 改进 | R-19；P-46 |
| D-19 | 进程 DETACH | 只 `MH_Uninitialize`（依赖游戏先析构插件） | `on_process_detach` 额外 uninstall + 释放字体/队列；无全局反初始化（detour 无全局 init） | 改进 | — |
| D-20 | 设备/全局访问 | 直接解引用，空指针崩溃 | `ReadProcessMemory` 探测；缺失时回退（640/0/false/跳过钩子/空字体集） | 改进 | `rbr.rs`；R-21/R-26 |
| D-21 | 音频/游戏根路径 | ANSI `GetModuleFileNameA` | 宽字符 `current_exe()` | 改进 | R-14 |
| D-22 | 初始化守卫 | 以 `g_pRBRGame` 判断；空 game 重复初始化 | 独立 `initialized` 原子，仅一次 | 改进 | R-15 |
| D-23 | FFI panic | 未防护 | 各入口 `catch_unwind`，记录日志并安全回退/返回 null | 加固 | — |
| D-24 | 字体缓存与 GDI 资源 | 65535 项定长数组；HFONT 泄漏；选中位图被删；失败路径不清理 | `HashMap<u16, Glyph>`；Drop 释放 HFONT；GDI guard 选回旧对象再删；失败路径清理 | 改进 | R-01/R-02b/R-02c/R-07 |
| D-25 | 长文本顶点批处理 | 阈值按三角形数比较，>146 非空字形越界写 VB | 写前按顶点数判断，每批 ≤75 字形，VB 仍 300 顶点 | 改进 | R-02 |
| D-26 | 零尺寸字形 | 尝试 0×0 纹理/失败 | 缓存空字形（无纹理），不产生 quad，仍推进笔位，不失败 | 改进 | R-07 |
| D-27 | `DrawText` 错误路径 | 中途失败直接 return，VB 保持锁定、状态块未恢复 | RAII guard：任何出口 Unlock + 恢复 saved state；返回 `false` | 改进 | R-10；font 结构保证 |
| D-28 | 字体初始化失败 | 忽略返回值，后续可能空指针崩溃 | 记日志；绘制/度量安全返回 false/None；仍尝试继续 | 改进 | R-21 |
| D-29 | `SetColor` 越界 | `(int)(v*255)` 截断/回绕（未定义） | 0..=1 逐位一致；越界 clamp 0..=255 | 改进 | R-24 |
| D-30 | pending 队列并发 | 无锁 | 各自 `Mutex`；`draw_pending` 先 `mem::take` 再绘制 | 改进 | `state.rs`；R-23 |
| D-31 | 字符集 | 逐 UTF-16 码元（同） | 同（保留限制）；但 `WriteText` 键必须为合法 UTF-8，否则不查表、不记入清单、不写日志直接转发 | 边缘改进 | P-50；仅影响非法 UTF-8 键 |
| D-32 | PE 版本资源 | `.rc` 嵌入 1.3.2.0 VersionInfo | **v1.1.1 起已嵌入**：`build.rs` 经 `winresource 0.1.34`（`default-features = false`）/MSVC `rc.exe` 生成并链接 `VERSIONINFO`，版本由 `Cargo.toml` 的 `1.1.1` 派生为 `1.1.1.0`（`FileVersion`/`ProductVersion`）；`ProductName`/`FileDescription`/`OriginalFilename`/`InternalName`/`LegalCopyright` 等字段及语言 `0x0409`/块 `040904B0`、`VFT_DLL`(2) 见 P-181；`build.ps1` 断言两版本等于 `<version>.0`。历史：v1.1.0 及更早未嵌入、资源目录为空 | 已对齐（v1.1.1 修复，原为偏差） | PE 静态核对（资源目录 RVA `0x000CB000`/大小 848/`.rsrc`、`RT_VERSION` 根条目）与 `GetFileVersionInfo`（`1.1.1.0`）；R-35；启动器 UI 未实际打开验证，预期显示 `RBRi18n-rust (1.1.1.0)` |
| D-33 | 导出表 | 显式导出 `RBR_CreatePlugin` | PE 导出表额外含 `DllMain` | 偏差（无害） | PE 静态核对；P-08 |
| D-34 | 构建工具链 | MSBuild/vcxproj、`libMinHook.x86.lib`（C 库） | Cargo + 纯 Rust `detour`/`iced-x86` hook 引擎；**无 `cc`、不编译 C 源码**；`[build-dependencies]` 仅 `winresource = "=0.1.34"`（`default-features = false`，传递 `version_check 0.9.5`），供 `build.rs` 经 MSVC `rc.exe` 在构建期生成 PE VERSIONINFO；`build.rs` 强制 x86 + Windows + MSVC；UCRT 变参格式化符号由静态 CRT 提供（无显式 `rustc-link-lib=ucrt`） | 改进（构建） | `Cargo.toml`/`Cargo.lock`；`build.rs`；`build.ps1` |
| D-37 | 运行库依赖 | Release 用 `/MT` 静态 CRT（无 VC++ 运行库依赖） | `.cargo/config.toml` 对 `i686-pc-windows-msvc` 设 `rustflags=["-C","target-feature=+crt-static"]`，Rust 与所有依赖（含 `detour`/`iced-x86`）全部静态链接 CRT；`dumpbin /dependents` 仅系统 DLL，无 `VCRUNTIME140.dll`/`api-ms-win-crt-*` | 等价（对齐 `/MT`）+ 改进 | `.cargo/config.toml`；`dumpbin /dependents` 静态核对 |
| D-38 | hook 引擎 | 原版 vendor C 库 MinHook（`ThirdParty/MinHook/`、`libMinHook.x86.lib`），`MH_*` 生命周期 | `src/inline_hook.rs` 封装纯 Rust `detour = "=0.11.1"`（`RawDetour` + `Transaction` + `Threads`；`iced-x86` 解码/重定位/编码）；`enable_all`/`disable_all` 用 `Threads::All`（挂起线程/迁移 PC），失败记日志回退 `Threads::None`；`third_party/` 删除、无 `cc`/C 编译；DLL 因 `iced-x86` 增大（2026-12-24 v1.1.1 本地构建 839,168 B / 819.5 KiB；历史：2026-12-23 v1.1.0 本地构建 838,144 B / 818.5 KiB） | 改进（实现替换） | R-05/R-19；`third_party` 不存在 |
| D-35 | 默认打包版本 | `Package.cmd` 默认 1.0.0（与 `version.h` 1.3.2 不一致，属上游陈旧） | `package.ps1` 当前默认 1.1.1，与当前产品版本 `Cargo.toml` 1.1.1 一致（v1.1.0 时默认 1.1.0；`v1.0.0` 首次发布时默认 1.0.0，均历史） | 调整/对齐 | 初始产品版本按用户要求定为 1.0.0（当前 1.1.1；v1.0.0/v1.1.0 为历史）；本地构建/打包脚本；R-33 |
| D-36 | 文档 | 英文 README 陈旧（Arial Unicode MS、`zh/en`、`menu` 类别） | 中英文 README 重写为真实行为，并注明旧英文 README 陈旧 | 改进 | — |
| D-39 | 缺失翻译清单（按语言） | 无；缺 key 只写 `Missing translation` 日志 | 额外维护 `<root>/RBRi18n-rust/missing-translation.<Language>.json`（`zh` → `missing-translation.zh.json`、`zh-Hant` → `missing-translation.zh-Hant.json`；`missing_translation_file_name` 拒绝空/`.`/`..`/路径分隔符/冒号/控制字符/Windows 非法字符，非法时禁用清单）：每种语言独立，不再有共享单文件；flat `key: ""` 按 key 排序，兼容分类格式；未翻译占位为 `""`，已填非空值保留（但清单不是翻译源、不生效，需合并进翻译文件）；同语言旧 `null` 迁移为 `""`；跨运行累积未翻译项；启动与热重载时自动清理已翻译项（含值为 `""` 的已存在 key，沿用查找语义）；不可读/非法 JSON/结构不受支持时不覆盖并记诊断日志（缺失 key 亦不写盘/不写日志）；**保留清单名 = 任何以 `missing-translation.` 开头且以当前 `.<Language>.json` 结尾的文件名（Unicode 小写不敏感）**：`load_dir` 与 `parse_remote_entries`（`name` 与 URL 末段）均跳过，`is_safe_filename` 拒绝尾随点/空格文件名，`load_file` 直接传当前活动清单返回 `false`（不加载/不改表/不记日志），清单不会被加载/自动更新覆盖；旧共享 `missing-translation.json` 不再读写、不自动迁移；`MISSING_TRANSLATION_FILE` 已删除 | 新增能力（改进） | P-104；D-41；README 配置节（关闭游戏后合并翻译、优先使用 `User.<Language>.json` 而非 `missing-translation.<Language>.json`、仅合并已翻译的非空条目、勿覆盖已有译文文件、每语言独立无需备份、旧清单/旧手工文件迁移、`null` 迁移） |
| D-40 | 自动更新数据源与回退 | 单一上游仓库 `geekerlw/RBRi18n`（`main`、`RBRi18n/`）；失败即结束，无备源 | 主源 GitHub `XCLHove/RBRi18n-rust`（`main`、`RBRi18n-rust/`，API `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`）；该源任一列表获取/解析失败、无匹配、下载/校验/超限失败或提交失败后，整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录/分支，API `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`）；GitHub 完整成功时不触达 Gitee；回退记 `Update from GitHub failed; trying Gitee mirror`，全失败记 `Update failed from all sources`；`parse_remote_entries` 跳过任何 `missing-translation.` 前缀 + `.<Language>.json` 后缀的保留清单名（`name` 或 URL 末段，Unicode 小写不敏感）并拒绝尾随点/空格文件名，不下载/覆盖清单 | 改进（数据源变更 + 可用性增强） | P-111/P-113/P-118/P-122/P-124；`updater.rs` 常量与 `UpdateSource`/`UpdateContext` |
| D-41 | 缺失翻译日志移除 | 非空 key 首次缺失时写 `[WriteText] Missing translation: {key}` 或 `[MenuText] Missing translation: {key}`；`g_loggedMisses` 跨两路径共用去重，前缀取决于先遇到哪条路径 | **有意不再输出两条缺失日志**：`translate_for(key)` 不再接收 source；`TextSource`、`TextSource::log_label`、`TranslationStore.logged_misses` 已删除；缺失 key 只记入当前语言清单（`missing.record`），清单未启用/语言非法/不可读写时既不写盘也不写日志；仅保留清单读/解析/写失败诊断日志 | 有意偏差（行为改变；清单替代日志） | P-33/P-96/P-102/P-104；ANALYSIS §5.5/§5.6；`hooks.rs`/`plugin.rs` 调用点已改 |

**保留（未改变）的 C++ 行为**（容易误以为会“顺手修掉”的点）：

- `0x4728F0` 原函数永不调用；返回值恒 0；`a2/a3` 整数坐标、`a4` 宽格式串的解释。
- `{RRGGBB}` 标签默认不改变颜色（`flags=0`、无 `D3DFONT_COLORTABLE`）；非法标签按字面绘制；`{}` 不改变颜色。
- 空译文在 `WriteText` 回退英文、在菜单路径吞掉原文；均不算缺失（不写入清单、不写缺失日志）。
- 主菜单右对齐使用绘制时的当前菜单；颜色/字体为入队时快照。
- `WriteText` 命中原函数不再被调用（`SetDrawMode` 的阴影/居中/对齐不作用于译文）。
- 菜单文本 512 wchar / UTF-8 键 1024 字节的上限（超限整行不绘制）。
- 非 BMP 字符按 UTF-16 码元处理。
- 设备在 `GetName` 时为空 → 文本/菜单钩子仍安装、EndScene 不钩、队列不消费（R-06）。
- 硬编码 RBR 原版地址与 32 位布局（沿用原 C++ 1.3.2 的假设；未在真实 RBR 上核验）。
- 更新线程 detached；卸载不等待。
- 字体逐字贴图 + 逐字 `DrawPrimitive`（无图集/合批）。
- 自动更新只处理当前语言；不清除已删除键；无签名/哈希校验；同一源内无重试/退避（仅失败后整批回退到下一源一次，生产为 GitHub → Gitee）；GitHub 完整成功时不触达 Gitee。
- `RBR_CreatePlugin` 单例、`GetName` 返回 `"RBRi18n-rust"`、7 个回调为空。

**不再保留**：C++ 的 `[WriteText]`/`[MenuText] Missing translation` 日志与 `g_loggedMisses` 去重（D-41）；缺失 key 改记入按语言清单（D-39）。

---

## 7. 未验证项与已知限制

1. **真实 RBR 实机**：本仓库不含自动化测试（开发期测试/E2E 已按要求移除），且未在真实 `RichardBurnsRally.exe` + 真实 D3D9 设备上回归。需实机确认：字体观感/大小/DPI、`0x4728F0` 排版与右对齐、`EndScene` 绘制时序、主菜单/子菜单切换、全屏/分辨率切换、退出。v1.1.1 的 PE 版本资源虽已由 `GetFileVersionInfo` 与 PE 解析确认（本地与 CI Release DLL 均确认），但**未实际打开 RBR 启动器 UI 验证显示**；预期显示 `RBRi18n-rust (1.1.1.0)`，需实机确认。
2. **设备 Reset / 设备丢失**（R-03，P-148）：未实现 Reset 钩子或自动重建；`D3DPOOL_DEFAULT` 的 VB/状态块在 Reset 后失效；共享 MANAGED 纹理保留。按原版限制记录。
3. **`g_bD3DFontReleaseStateBlocks` 开关未移植**（P-149）：Rust 始终在 Invalidate/Drop 释放 VB/状态块（= C++ 默认 TRUE）。原版注释提到全屏退出时若 Pacenote 插件未安装可置 FALSE 规避；Rust 无此开关，也不探测 Pacenote。若真实 RBR 全屏退出在 DX 已销毁后调用析构，存在释放顺序风险，需实机确认。
4. **多 D3D9 设备**（与 C++ 相同的限制）：共享字形缓存键仅 `(name,height,flags)`，与 C++ 相同；若设备被完全重建而非 Reset，旧设备的纹理可能被新设备上的 Font 复用。当前未把设备身份纳入键。
5. **更新线程 detached**（R-04/P-126）：`std::thread::spawn` 后不 join/不取消；虽然有 5s 延迟、超时、panic 捕获，DLL 提前卸载时仍可能执行已卸载代码。正常退出进程终止不受影响。`AutoUpdate=false` 或 `RBR_I18N_RUST_DISABLE_UPDATE=1|true` 时不启动线程，因而该次运行不存在此风险。
6. **设备为空时的半安装**（R-06/P-45）：与原版一致；`GetName` 时设备不可用 → 文本被吞/队列增长、EndScene 缺失；不重试解析。真实 RBR 中 `GetName` 通常在设备就绪后调用；若遇到该情况，目前只能重启或等待环境稳定（与 C++ 同）。
7. **`0x4728F0` 反汇编假设**：`a2/a3` 为整数坐标、`a4` 为宽格式串、返回值可忽略；沿用原 C++ 1.3.2 的假设，未在真实 RBR 上单独验证；其它版本/补丁可能不同。
8. **GitHub 主源 / Gitee 镜像自动更新**：未在 CI 中真实联网；当前仓库不含自动化测试。本次（2026-12-23）在仓库外用临时 HTTP mock、临时 harness 与真实 WinHTTP 验证了配置解析/禁用、GitHub 各阶段失败后的回退、下载/校验/暂存失败不修改本地文件、暂存上限与提交阶段失败边界。真实网络下验证了 GitHub 主源下载（`zh` 成功时不触达 Gitee），以及把主源仓库名改为不存在路径触发 GitHub 404 后，由 Gitee API + 302 重定向完成下载。仍有限制/未覆盖：GitHub/Gitee 限流与未来字段变化、真实服务中断（仅以 404 触发回退）、镜像滞后或内容不一致、两源同时不可用的真实网络、代理/PAC/认证环境（直连 TLS 已验证）、真实 RBR 进程内端到端；Actions 工作流不运行自动更新网络验证。
9. **CI workflow**：`v1.0.0`（首次发布，历史）、`v1.1.0`（增量发布，run 51372345100，历史）与 `v1.1.1`（增量发布，run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)，run_number=3，2026-12-24）均已实跑成功，全部步骤 success（无测试步骤）；`v1.1.1` 的 run 创建 2026-12-23T16:16:52Z、完成 2026-12-23T16:18:34Z，job `build` 步骤 [1]–[9] 与 [18] Post Checkout、[19] Complete job 均 success（步骤成功状态来自 run 摘要，未下载 CI 日志）。`v1.1.0` 的 `v1.0.0...v1.1.0` 增量 release notes 已在真实 CI 验证（3 个提交，`## 新功能` + `## 维护`，正文 1136 字符，与 Release 正文一致）；`v1.1.1` 的 `v1.1.0...v1.1.1` 增量 release notes 也已在真实 CI 验证（4 个提交：`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`，`## 问题修复` + `## 文档` + `## 维护`，正文 1327 字符，与 Release 正文一致；本地脚本输出与实际正文一致，仅换行归一化）。`release-notes.ps1` 的无标签/多提交、破坏性变更、其他变更、Markdown 转义等边缘分支仍仅本地验证；Actions 工作流不包含真实 RBR 运行、启动器显示、自动更新网络回退或缺失清单的专项验证（这些仅由仓库外临时验证覆盖）。
10. **PE 版本资源**：v1.1.1 起已嵌入（本地 DLL 资源目录 RVA `0x000CB000`/大小 848/`.rsrc`；CI Release DLL 资源目录 RVA `0x000CA000`/大小 848/`.rsrc`；两者 `RT_VERSION` 根条目存在，`GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`、语言 `en-US`、字段齐全），R-35 已修复；**真实 RBR 启动器 UI 未实际打开验证**，预期显示 `RBRi18n-rust (1.1.1.0)`；v1.1.0 及更早未嵌入（历史）。导出表多一个 `DllMain`（无害）。
11. **顶层 JSON 数组**不再加载（D-06）；与 C++ 的差异仅影响非对象文档，随附数据不受影响。
12. **`WriteText` 非 UTF-8 键**不记入清单、不写日志（D-31）；纯边缘。
13. **纯 Rust hook 引擎在真实 RBR 中的行为未验证**：`detour` 的 `Threads::All` 挂起/PC 迁移与 `Threads::None` 回退、目标函数序言可重定位性、卸载恢复均未在真实游戏线程/UI 函数/异常保护线程上验证；当前仓库不含自动化测试覆盖这些路径（开发期验证已按要求移除），回退仅由代码日志路径体现。
14. **缺失翻译清单未在真实 RBR 中实跑**：写入/清理/排除加载逻辑仅由仓库外临时校验覆盖（本次验证已移除，不在仓库内）。清单按当前 `Language` 独立维护（`missing-translation.<Language>.json`，互不混用，切换语言无需处理/备份）；缺失 key 不再写 `Missing translation` 日志，只记入当前语言清单；清单不是翻译源：**保留清单名 = 任何以 `missing-translation.` 开头且以当前 `.<Language>.json` 结尾的文件名（Unicode 小写不敏感）**——`load_dir` 与更新器（`name` 与 URL 末段）均跳过（如 `missing-translation.foo.zh.json` 在 `Language=zh` 下也不加载/不更新），`load_file` 直接传当前活动清单返回 `false`（不加载/不改表/不记日志），更新器还拒绝尾随点/空格文件名（防 Windows 别名覆盖）；非空手填值保留但不生效，需合并进翻译文件；完全格式化后的菜单文本（可能含时间、车手名等动态内容）会按原样记录，可能出现一次性条目；自动更新只合并、不删旧 map，若本地翻译文件被覆盖后 key 再次缺失，需下次启动并再次命中才会重新进入清单；旧共享 `missing-translation.json` 不再读取/写入、不自动迁移，旧手工自定义 `missing-translation.<Language>.json`（及同前缀+后缀的手工文件）需改名/迁移为 `User.<Language>.json`；清单无法读取、JSON 无效或结构不受支持时本次运行只记诊断日志、不覆盖原文件（且缺失 key 既不写盘也不写日志）；写入失败会记日志并在后续新缺失或清理时重试；非法 `Language` 禁用清单。
15. **自动更新开关、回退与暂存边界未在仓库内自动覆盖**：`AutoUpdate`/环境变量解析、禁用日志、GitHub→Gitee 回退与全失败日志、两阶段暂存（单响应 16 MiB、单源 64 MiB）、提交阶段失败后前序文件保留、成功时不触达 Gitee 等路径，已由本次仓库外临时验证（本地 mock、临时 harness 与真实 WinHTTP，均未提交）及源码核对确认；当前仓库不含这些测试。真实 GitHub 主源下载、GitHub 404→Gitee 302 下载已验证；真实服务中断/限流、镜像滞后、代理/PAC 与真实 RBR 端到端仍未覆盖。

---

## 8. 构建与静态产物核对

> 本仓库**不包含自动化测试**：单元测试与 E2E 宿主/测试脚本已按要求移除；开发期验证结果不再随仓库保留。以下为构建、打包、PE/zip 静态核对与仓库外临时验证（未提交）。

### 8.1 构建与打包

| 项目 | 命令 | 结果 |
| --- | --- | --- |
| 构建脚本 | `pwsh -NoProfile -File scripts\build.ps1` | 2026-12-24 v1.1.1 本地构建（修复 PE 版本元数据；`build.rs` 经 `winresource` 调用 MSVC `rc.exe` 生成 VERSIONINFO）：无测试步骤；`cargo build --target i686-pc-windows-msvc --release` → cargo 原始产物 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` → 暂存 `Release\RBRi18n-rust.dll`；**839,168 bytes**（819.5 KiB）；PE machine `0x014C`；脚本读取 `Cargo.toml` 版本并断言 `FileVersion`=`ProductVersion`=`1.1.1.0` 通过并打印；退出 0。**v1.1.1 已发布，正式 Release 资产为 CI clean 构建 834,560 B（见 §10）** |
| 打包脚本 | `pwsh -NoProfile -File scripts\package.ps1 -Version 1.1.1 -SkipBuild` | 2026-12-24 v1.1.1 本地构建：重建 `Release\Package\{Plugins\RBRi18n-rust.dll, RBRi18n-rust\Translation.*.json}`；生成 `Release\RBRi18n-rust-v1.1.1.zip` **777,391 bytes（759.2 KiB）/ 8 条目**；重开 zip 校验通过；退出 0。**v1.1.1 Release 资产为 CI clean 构建 `RBRi18n-rust-v1.1.1.zip` 778,200 B / 8 条目（见 §10）** |
| zip 静态核对 | Python `zipfile` / 打包脚本校验 | 8 条目：`Plugins/RBRi18n-rust.dll`（**839,168 B**，与 `Release\RBRi18n-rust.dll` 逐字节一致，SHA-256 均为 `D0573CA4…`，全值见下方哈希说明）+ 7 个 `RBRi18n-rust/Translation.*.json`（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes，未随本次更新变化）；zip 文件自身 SHA-256 为 `3F5FDD04…`（全值见下）；`testzip()` 无损坏 |
| PE 静态核对 | `GetFileVersionInfo` + Python 解析 | machine `0x014C`；opt magic `0x10B`；导出：`RBR_CreatePlugin`、`DllMain`；`FileVersion`=`ProductVersion`=`1.1.1.0`、语言 `en-US`、`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`；资源目录 RVA `0x000CB000`、大小 848、段 `.rsrc`、根条目 `RT_VERSION`（id 16）存在；二进制含 `RBRi18n-rust/1.1.1` UA、不含旧 `RBRi18n-rust/1.1.0`；导入仅系统 DLL（`kernel32`/`gdi32`/`winhttp`/`user32`/`oleaut32`/`api-ms-win-core-synch-l1-2-0`/`bcryptprimitives`/`ntdll`，`kernel32` 出现两次）——无 `VCRUNTIME140.dll`/`api-ms-win-crt-*`（静态 CRT） |
| 静态检查 | `cargo fmt --all -- --check`；`cargo check --target i686-pc-windows-msvc` | 2026-12-24 v1.1.1 均通过（`cargo check` 含 build script 运行）；**启动器 UI 未实际打开验证**，预期显示 `RBRi18n-rust (1.1.1.0)` |
| 自动更新临时验证（仓库外，未提交；v1.1.0 时期 2026-12-23，v1.1.1 未重跑） | 本地 HTTP mock + 临时 harness + 真实 WinHTTP | `AutoUpdate` 各值/重复键/旧节；禁用路径不创建线程/不联网并记录原因（本地翻译加载位于调用之前）；GitHub 列表/下载/非 JSON/响应或暂存超限失败后回退 Gitee；下载/校验阶段两源失败保留旧文件、临时文件清理；成功不触达 Gitee；提交阶段失败的边界；真实 GitHub `zh` 主源下载成功；主源仓库名错误触发 GitHub 404 后 Gitee API + 302 真实下载成功 |
| 缺失翻译清单临时验证（仓库外，未提交；v1.1.0 时期 2026-12-23，v1.1.1 未重跑） | 临时校验与源码核对 | 无缺失日志（`[WriteText]`/`[MenuText] Missing translation` 不再输出）；`Language=zh` → `missing-translation.zh.json`、`zh-Hant` → `missing-translation.zh-Hant.json`；清单不加载（`load_dir` 跳过）；**保留清单名按前缀+后缀匹配**（`missing-translation.foo.zh.json` 在 `Language=zh` 下也不加载/不更新）；**直接 `load_file` 当前活动清单返回 `false`**、不加载/不改表/不记日志；更新器按 `name` 与 URL 末段跳过保留清单名，**拒绝以 `.` 或空格结尾的 URL 文件名**（如 `missing-translation.zh.json.`、`missing-translation.zh.json `、`BadName.zh.json.`）；热重载后已翻译 key 从清单清理；空/`.`/`..`/含路径分隔符等非法 `Language` 禁用清单；同语言旧 `null` 迁移为 `""` 且非空手填值保留；旧共享 `missing-translation.json` 不读取/不写入。临时测试已移除，仓库不保留测试 |
| GitHub Actions | **`v1.0.0`/`v1.1.0`（历史）与 `v1.1.1` 实跑成功** | **`v1.1.1`（2026-12-24）**：run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.1`，head_sha `ef3129b…`；创建 2026-12-23T16:16:52Z、更新/完成 2026-12-23T16:18:34Z）completed/success；job `build` 16:16:55Z–16:18:34Z；全部步骤 success，无测试步骤（步骤成功状态来自 run 摘要，未下载 CI 日志）；Release id 494871775（`RBRi18n-rust v1.1.1`，tag `v1.1.1`，非 draft/非 prerelease，created 2026-12-23T16:16:36Z，published 2026-12-23T16:18:30Z，上海时间 2026-12-24 00:18:30），<https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.1>；CI 资产 `RBRi18n-rust-v1.1.1.zip` **778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a…`，内含 CI DLL **834,560 B（815.0 KiB）** / SHA-256 `1a2c277d…`，PE machine `0x014C`、资源目录 RVA `0x000CA000`/大小 848/`.rsrc`、`RT_VERSION` 根条目、`GetFileVersionInfo` 为 `1.1.1.0`、UA `RBRi18n-rust/1.1.1`；已下载验证；Gitee 镜像 `main`/tag `v1.1.1` 已同步到 `ef3129b`。历史：`v1.1.0`：run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（run_number=2，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.0`，head_sha `d1914f6…`；创建 2026-12-23 15:43:52 UTC、更新 15:45:24 UTC）completed/success；Checkout、Rust toolchain、Show versions、Build、Extract version、Package、Generate release notes、Upload zip、Post Checkout 全部 success，无测试步骤；Release id 494825872（`RBRi18n-rust v1.1.0`，tag `v1.1.0`，非 draft/非 prerelease，published 2026-12-23 15:45:19 UTC），<https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.0>；CI 资产 `RBRi18n-rust-v1.1.0.zip` **777,668 B（759.4 KiB，约 759 KB）/ 8 条目**，SHA-256 `b972f0ca…`，内含 CI DLL **833,536 B（814.0 KiB）** / SHA-256 `61254b64…`，PE machine `0x014C`，含 `RBRi18n-rust/1.1.0` UA、不含旧 `RBRi18n-rust/1.0.0`；已下载验证。`v1.0.0`：tag `v1.0.0` 实跑（仓库重建后重新运行，历史）**success**，Release 为 `RBRi18n-rust v1.0.0`，上传资产 `RBRi18n-rust-v1.0.0.zip`（CI clean 构建，769,802 B）；无测试步骤 |

| CI Release 资产核对（v1.1.1，已下载验证） | GitHub Release 资产 + PE 解析 | 资产 `RBRi18n-rust-v1.1.1.zip` **778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`（与 GitHub digest 同值）；内含 `Plugins/RBRi18n-rust.dll` **834,560 B（815.0 KiB）**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`；CI DLL：PE machine `0x014C`、opt magic `0x10B`；资源目录 RVA `0x000CA000`、大小 848、段 `.rsrc`、根条目 `RT_VERSION`（id 16）存在；`GetFileVersionInfo`：`FileVersion`=`ProductVersion`=`1.1.1.0`、语言 `en-US`，`ProductName`/`FileDescription`/`OriginalFilename`/`InternalName`/`LegalCopyright` 均正确；二进制含 `RBRi18n-rust/1.1.1` UA、不含旧 `RBRi18n-rust/1.1.0`；7 个 `Translation.*.json` 大小未变。CI clean 构建与本地不同，正式 Release 以本行为准。启动器 UI 未实际打开验证；按资源值预期显示 `RBRi18n-rust (1.1.1.0)`。 |

> 哈希与精确大小：**不固定记录**。DLL 的 SHA-256 随 clean 重建（Rust/MSVC 链接）变化；zip 大小/哈希随构建与打包时间变化。**当前本地 v1.1.1 构建（2026-12-24，未上传）**：DLL **839,168 B**（819.5 KiB），SHA-256 `D0573CA495AFA907D7F8C34836D51AB9630019CF87076B55DB2F85EB8FCAD8A8`；zip **777,391 B（759.2 KiB）/ 8 条目**，SHA-256 `3F5FDD04D79F846C7BF4AF9407AA9057C624ACED7D3E36ADDEADE535402E65E4`；zip 内 DLL 与磁盘 DLL 的 SHA-256 均为 `D0573CA4…`（全值同上）。**已发布 v1.1.1 的 CI clean 构建（已下载验证，与本地不同，以 Release 资产为准）**：zip **778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`（GitHub digest 同值）；zip 内 CI DLL **834,560 B（815.0 KiB）**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`；已下载验证。**历史记录（不是当前产物）**：本地 v1.1.0 构建（2026-12-23，未上传）：DLL **838,144 B**（818.5 KiB），SHA-256 `CB5EFFF2…`；zip **776,964 B（758.8 KiB，约 759 KB）/ 8 条目**，SHA-256 `4DC7F1ED…`；zip 内 DLL 与磁盘 DLL 的 SHA-256 均为 `CB5EFFF2…`（仅记前缀）。已发布 v1.1.0 的 CI clean 构建（与本地不同，以 Release 资产为准）：zip **777,668 B**，SHA-256 `b972f0caa2bcb1622f6406244c17e00bfb4f73acbf8e8dddf48af781cc27da06`（GitHub digest 同值）；zip 内 DLL **833,536 B**，SHA-256 `61254b64117c7bd95b3b283aab65321a809e38b562d907071214888a7759b8cf`；已下载验证。`v1.0.0` Release 的 CI 资产为 769,802 B；版本号仍为 1.0.0 时的后期本地重建为 DLL 838,144 B / zip 776,961 B / SHA-256 `1E52C130…`（另有 827,904 B / 771,676 B 的中间重建），均未上传、未更新 `v1.0.0` Release，不是当前产物。

### 8.2 构建/打包命令

```powershell
# 在 RBRi18n-rust 项目根
# 需要 MSVC Build Tools 与 Windows SDK（build.rs 经 winresource 调用 rc.exe 编译 VERSIONINFO，仅构建期需要）
cargo fmt --all -- --check
cargo check --target i686-pc-windows-msvc
rustup target add i686-pc-windows-msvc
pwsh -File scripts\build.ps1                              # 构建、PE 校验、VERSIONINFO 版本断言、暂存 Release\RBRi18n-rust.dll（无测试步骤）
pwsh -File scripts\package.ps1 -Version 1.1.1 -SkipBuild  # 打包 Release\RBRi18n-rust-v1.1.1.zip
```

---

## 9. 归属与许可核对

- 源项目 `RBRi18n/LICENSE`：MIT（Copyright (c) 2026 Steven Lee and RBRi18n Contributors）；Rust 项目 `LICENSE` 相同。
- `RBR/RBRAPI.h` 文件头：Copyright 2020 MIKA-N，MIT 风格许可（保留声明 + 衍生作品开源并公开修改）。Rust `src/rbr.rs` 注释、README、ANALYSIS 已保留归属。
- `DirectX/D3D9Font/SharedFont.*` 文件头：源自 `agrippa1994/DX9-Overlay-API`，注释声明该项目以 LGPL v3 分发。Rust `font.rs` 为按思路/行为重写的实现；README/ANALYSIS 保留署名并提示 LGPL v3 评估义务。**发布前建议由项目维护者确认字体模块的许可兼容性表述。**
- `ThirdParty/MinHook/LICENSE.txt`（**仅上游原版**）：BSD 2-Clause（Copyright (C) 2009-2017 Tsuda Kageyu）；原 C++ 工程链接 `libMinHook.x86.lib`。**RBRi18n-rust 不 vendor、不链接 MinHook**：`third_party/` 已删除，改用纯 Rust `detour 0.11.1`（BSD-2-Clause，Copyright (C) 2017 Elliott Linder）、`iced-x86 1.22.0`（MIT）、`region 4.0.2`（MIT）、`windows-sys`（MIT/Apache-2.0）及传递依赖（`libc`、`mach2`、`lazy_static`、`cfg-if`、`bitflags` 等）；`Cargo.lock` 记录解析版本。
- 原 C++ `nlohmann/json`（MIT）与 `SimpleIni`（MIT）在 Rust 版中由 `serde_json`、自研 INI 解析替代，不再包含；致谢与许可记录在本节与 ANALYSIS §11。
- 原 `D3DFont` 源自 DX9 SDK `CD3DFont`（2D 改写）；Rust `font.rs` 为 2D 子集重写，不依赖 D3DX；归属记录在本节与 ANALYSIS §11。
- Rust 依赖许可：`windows`（MIT/Apache-2.0）、`serde`/`serde_json`（MIT/Apache-2.0）、`detour`（BSD-2-Clause）、`iced-x86`（MIT）、`region`（MIT）、`windows-sys`（MIT/Apache-2.0）及传递依赖。**构建依赖（仅构建期，不随 DLL 分发）**：`winresource 0.1.34`（MIT，[BenjaminRi/winresource](https://github.com/BenjaminRi/winresource)）、其传递依赖 `version_check 0.9.5`（MIT/Apache-2.0）；`Cargo.toml` 对 `winresource` 设置 `default-features = false`。**没有 dev-dependencies**（`tempfile` 已移除）；`cc` 已移除，不编译 C 源码。

---

## 10. 复核记录与最终状态

- **v1.1.1 已发布核对（提交 `ef3129b`，附注标签 `v1.1.1`，2026-12-24）**：`Cargo.toml` 版本 `1.1.1`；新增 `[build-dependencies] winresource = { version = "=0.1.34", default-features = false }`；`Cargo.lock` 的 `rbri18n-rust` 版本 `1.1.1` 并新增 `winresource 0.1.34`、`version_check 0.9.5`；`build.rs`（3,768 B）强制 x86 + Windows + MSVC，从 `CARGO_PKG_VERSION` 派生四段版本，经 `winresource`（MSVC `rc.exe`）生成并链接 VERSIONINFO（language `0x0409`/`040904B0`、`VFT_DLL`(2)、`FileVersion`/`ProductVersion`=`1.1.1.0`、`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`），仍不编译 C 源码，`rc.exe` 仅构建期使用；输出 `rerun-if-changed=build.rs`、`rerun-if-changed=Cargo.toml` 与 `rerun-if-env-changed=CARGO_PKG_VERSION`；`scripts/build.ps1` 在 PE machine 检查后读取 `Cargo.toml` 版本并断言 `FileVersion`/`ProductVersion` 均等于 `<version>.0` 并打印；`scripts/package.ps1` 默认 `-Version 1.1.1`；`src/updater.rs` 的 `USER_AGENT="RBRi18n-rust/1.1.1"`；`README.md`/`README_zh.md` 已同步当前版本 `1.1.1`、`rc.exe` 前置条件、预期启动器显示 `RBRi18n-rust (1.1.1.0)` 与 1.1.1 打包示例；workflow 仅注释示例改为 `v1.1.1`（行为不变）。修复提交 `0e7bfdb0f04c20d5d610244cf0694a4130cbf799`（`fix(build): 为 DLL 嵌入 PE 版本资源`），版本提交 `ef3129bd62cd438fbd201e568c5802ebc280d45a`（`chore(release): 发布 RBRi18n-rust 1.1.1`）。**v1.1.1 已发布并验证（CI run 51379414134、Release id 494871775、Gitee 同步、标签对象 `d2890c4…`）；详见下条发布记录。**
- **历史基线：已核对（v1.1.0 已发布提交 `d1914f6` 的源码/产物，2026-12-23，纯 Rust hook 引擎版，含自动更新配置与回退、按语言缺失清单与缺失日志移除、保留清单名与加载/更新器加固）**：全部 `src/*.rs`（含 `src/inline_hook.rs`、改写后的 `hooks.rs`、`DllMain` 无 attach 初始化；`#[cfg(test)]`/`#[test]` 为 0）、`build.rs`（仅 x86 检查/rerun，无 C 编译、无显式 `ucrt` 链接）、`Cargo.toml`（当时版本 1.1.0；`detour = "=0.11.1"`；无 dev/build-dependencies；历史基线）、`Cargo.lock`（`detour 0.11.1`、`iced-x86 1.22.0`、`region 4.0.2`、`windows-sys 0.61.2` 等；无 `tempfile`）、`.cargo/config.toml`（`+crt-static`）、`rust-toolchain.toml`、`scripts/build.ps1`、`scripts/package.ps1`、`.github/workflows/build-release.yml`、`README.md`/`README_zh.md`、`CONTRIBUTING.md`、项目根嵌套资源目录 `RBRi18n-rust/Translation.*.json` 统计、构建产物 PE 导出/导入/资源/zip 静态核对。`config.rs`：`DEFAULT_AUTO_UPDATE=true`、`Settings.auto_update`、`parse_bool`；`translations.rs`：`MISSING_TRANSLATION_PREFIX`、`missing_translation_file_name`、`is_missing_translation_report_name`（`name` 以 `missing-translation.` 开头且以 `suffix` 结尾，Unicode 小写不敏感；不再只比当前语言精确文件名）、`enable_missing_report(i18n_dir, language)`、`translate_for(key)`、`MissingReport` 按语言读写/清理、`is_active_report_path` + `load_file` 兜底（直接传当前活动清单返回 `false`，不加载/不改表/不记日志）；`TextSource`、`TextSource::log_label`、`TranslationStore.logged_misses`、`MISSING_TRANSLATION_FILE` 已删除（`hooks.rs` 调用 `translate_for(key)`；`plugin.rs` 调用 `enable_missing_report(&i18n_dir, &settings.language)`）；`updater.rs`：`GITHUB_REPO`/`GITEE_REPO`/`GITHUB_API_BASE`/`GITEE_API_BASE`/`TRANSLATIONS_DIR`/`UPDATE_REF`/`USER_AGENT="RBRi18n-rust/1.1.0"`、`UpdateSource`/`UpdateContext`、`spawn_update(language, i18n_dir, auto_update)`、`update_from_source` 两阶段暂存与回退、`run_update_inner` 汇总、`parse_remote_entries` 跳过任何 `missing-translation.` 前缀 + `.<Language>.json` 后缀的保留清单名（`name` 与 URL 末段，Unicode 小写不敏感）并拒绝尾随点/空格文件名（`is_safe_filename`）；旧 `REPO`/`DEFAULT_API_BASE`/`download_and_replace`/`FileUpdateError` 已移除。**`third_party/`、`tools/` 与图片资源不存在**；仓库不含 `tests/`、自动化测试与测试脚本。
- **已核对通过（v1.1.1 本地构建/打包/静态检查，2026-12-24，本地构建非 Release 资产；v1.1.1 已发布，Release 资产另见下条）**：
  1. `cargo fmt --all -- --check` 通过；`cargo check --target i686-pc-windows-msvc` 通过（含 build script 运行）。
  2. `scripts/build.ps1`：无测试步骤；Release 构建成功；`target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` 暂存为 `Release\RBRi18n-rust.dll`；**839,168 bytes**（819.5 KiB）；PE i386；读取 `Cargo.toml` 版本并断言 `FileVersion`=`ProductVersion`=`1.1.1.0` 通过、打印两值；退出 0。DLL SHA-256 随 clean 重建可能变化，不固定记录（本次本地前缀 `D0573CA4…`，全值见 §8.1）。
  3. `scripts/package.ps1 -Version 1.1.1 -SkipBuild`：`Release\RBRi18n-rust-v1.1.1.zip`，8 条目；777,391 bytes（759.2 KiB）；zip 内 `Plugins/RBRi18n-rust.dll` 为 839,168 B，与磁盘产物逐字节一致（SHA-256 均为 `D0573CA4…`，全值见 §8.1）；zip 文件自身 SHA-256 为 `3F5FDD04…`；zip 完整性校验无损坏；退出 0。本地构建未上传；**v1.1.1 已发布，Release 资产为 CI clean 构建 zip 778,200 B / DLL 834,560 B（见下条发布记录）**。
  4. PE：仅系统 DLL（静态 CRT，无 VCRUNTIME/MSVCP/UCRT 动态依赖）；导出 `RBR_CreatePlugin`、`DllMain`；`GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`、语言 `en-US`、字段齐全；资源目录 RVA `0x000CB000`/大小 848/`.rsrc`、根条目 `RT_VERSION`（id 16）存在；二进制含 `RBRi18n-rust/1.1.1` UA、不含旧 `RBRi18n-rust/1.1.0`。**启动器 UI 未实际打开验证**，预期显示 `RBRi18n-rust (1.1.1.0)`。
  5. 仓库清理：`src/` 无 `#[cfg(test)]`/`#[test]`；`tools/`、测试脚本与图片资源均已删除；`scripts/` 仅 `build.ps1`、`package.ps1`、`release-notes.ps1`（发布说明生成，不是测试）；`Cargo.toml` 无 dev-dependencies，仅有构建依赖 `winresource 0.1.34`（`default-features = false`，传递 `version_check 0.9.5`）；`Cargo.lock` 无 `tempfile`、无 `cc`。
- **v1.1.1 已发布与 CI 验证记录（2026-12-24）**：修复提交 `0e7bfdb0f04c20d5d610244cf0694a4130cbf799`（`fix(build): 为 DLL 嵌入 PE 版本资源`），版本提交 `ef3129bd62cd438fbd201e568c5802ebc280d45a`（`chore(release): 发布 RBRi18n-rust 1.1.1`）；发布时本地/远端 `origin/main` 与附注标签 `v1.1.1` 均指向 `ef3129b`（标签对象 `d2890c4b05c293b889e98da919f1816332b8870c`，tagger 时间 2026-12-24T00:16:36+08:00，标签消息 `RBRi18n-rust 1.1.1`）；发布后 `main` 追加了回填提交 `c402205` 及后续文档提交，标签 `v1.1.1` 保持指向 `ef3129b`；Gitee 镜像 `main` 已同步发布提交与回填提交（tag 对象 `d2890c4…`）。GitHub Actions run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.1`，head_sha `ef3129bd62cd438fbd201e568c5802ebc280d45a`；创建 2026-12-23T16:16:52Z、更新/完成 2026-12-23T16:18:34Z）completed/success；job `build` 2026-12-23T16:16:55Z–16:18:34Z；步骤 [1] Set up job、[2] Checkout、[3] Install Rust toolchain（stable + i686 target）、[4] Show toolchain versions、[5] Build release DLL、[6] Extract version from tag、[7] Package release zip、[8] Generate release notes from commits、[9] Upload zip to GitHub Release、[18] Post Checkout、[19] Complete job 全部 success，无测试步骤（步骤成功状态来自 run 摘要，未下载 CI 日志）。GitHub Release id 494871775，名称 `RBRi18n-rust v1.1.1`，tag `v1.1.1`，非 draft、非 prerelease，created 2026-12-23T16:16:36Z，published 2026-12-23T16:18:30Z（上海时间 2026-12-24 00:18:30），作者 `github-actions[bot]`，<https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.1>。Release 正文由 `scripts/release-notes.ps1` 按 `v1.1.0...v1.1.1` 的 4 个提交（`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`；含 v1.1.0 之后合入的两个文档提交 `00065e5`/`66e5220`）生成，中文、发布日期 2026-12-24，`## 问题修复`（build 0e7bfdb）、`## 文档`（readme 00065e5、release 66e5220）、`## 维护`（release ef3129b 及子项），正文 1327 字符、3 个 `##` 分组，末尾 `**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.1.0...v1.1.1`；本地脚本输出与 GitHub Release 实际正文完全一致（仅换行归一化；实际正文见 CONTRIBUTING.md）。Release 资产（**CI clean 构建，已下载验证，与本地不同**）：`RBRi18n-rust-v1.1.1.zip` **778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`（GitHub digest 同值）；内含 `Plugins/RBRi18n-rust.dll` **834,560 B（815.0 KiB）**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`；CI DLL：PE machine `0x014C`、opt magic `0x10B`，资源目录 RVA `0x000CA000`/大小 848/`.rsrc`、`RT_VERSION` 根条目存在；`GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`、语言 `en-US`，`ProductName`、`FileDescription`、`OriginalFilename`、`InternalName`、`LegalCopyright` 均正确；二进制含 `RBRi18n-rust/1.1.1` UA、不含旧 `RBRi18n-rust/1.1.0`；其余 7 个 `Translation.*.json` 大小未变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes）。**CI 与本地构建不同**：本地 DLL 839,168 B / zip 777,391 B（SHA-256 `D0573CA4…` / `3F5FDD04…`，未上传），正式 Release 以 CI 834,560 B / 778,200 B 为准。**启动器 UI 未实际打开验证**；资源经 `GetFileVersionInfo` 与 PE 解析确认，预期显示 `RBRi18n-rust (1.1.1.0)`。
- **历史验证记录（v1.1.0，2026-12-23）**：
  1. `scripts/build.ps1`（v1.1.0 本地构建，非 Release 资产）：无测试步骤；Release 构建成功；cargo 原始产物 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` 暂存为 `Release\RBRi18n-rust.dll`；**838,144 bytes**（818.5 KiB）；PE i386；退出 0。DLL SHA-256 前缀 `CB5EFFF2…`。正式 Release 的 CI clean 构建为 833,536 B / SHA-256 `61254b64…`，见下方发布记录。
  2. `scripts/package.ps1 -Version 1.1.0 -SkipBuild`（v1.1.0 本地构建）：`Release\RBRi18n-rust-v1.1.0.zip`，8 条目；776,964 bytes（758.8 KiB，约 759 KB）；zip 内 DLL 为 838,144 B，与磁盘产物逐字节一致（SHA-256 均为 `CB5EFFF2…`）；zip 文件自身 SHA-256 为 `4DC7F1ED…`；zip 完整性校验无损坏；退出 0。本地构建未上传，正式 Release 资产为 CI clean 构建 777,668 B / DLL 833,536 B（见 §8.1 与下方发布记录）。v1.0.0 时期的本地重建（776,961 B / `1E52C130…`）为历史记录，不是当前产物，也未上传。
  3. PE（v1.1.0 历史）：仅系统 DLL（静态 CRT）；导出 `RBR_CreatePlugin`、`DllMain`；资源目录为空（无 PE 版本资源）。
- **历史：v1.1.0 已发布与 CI 验证记录（2026-12-23；不是当前版本）**：版本提交 `d1914f6174510b9cf7dccba9b6b9558f0779222d`（`chore(release): 发布 RBRi18n-rust 1.1.0`）；本地/远端 `main` 与附注标签 `v1.1.0` 均指向它（标签对象 `32e88337511c5d24f17d3efb2d8c896dc2383ef5`，标签消息 `RBRi18n-rust 1.1.0`）；Gitee 镜像 `main` 与 tag `v1.1.0` 已同步到该提交。GitHub Actions run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（run_number=2，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.0`，head_sha `d1914f6174510b9cf7dccba9b6b9558f0779222d`；创建 2026-12-23 15:43:52 UTC、更新 15:45:24 UTC）completed/success，全部步骤 success、无测试步骤。GitHub Release id 494825872，名称 `RBRi18n-rust v1.1.0`，tag `v1.1.0`，非 draft、非 prerelease，published 2026-12-23 15:45:19 UTC（上海时间 23:45:19），<https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.0>。Release 正文由 `scripts/release-notes.ps1` 按 `v1.0.0...v1.1.0` 的 3 个提交（`885057a`、`8fcb14f`、`d1914f6`）生成，中文、发布日期 2026-12-23，`## 新功能`（translations 8fcb14f、updater 885057a，各含正文子项）与 `## 维护`（release d1914f6 及子项），正文 1136 字符、2 个 `##` 分组，末尾 `**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.0.0...v1.1.0`（实际正文见 CONTRIBUTING.md）。Release 资产（**CI clean 构建，已下载验证**）：`RBRi18n-rust-v1.1.0.zip` **777,668 B（759.4 KiB，约 759 KB）/ 8 条目**，SHA-256 `b972f0caa2bcb1622f6406244c17e00bfb4f73acbf8e8dddf48af781cc27da06`（GitHub digest 同值）；内含 `Plugins/RBRi18n-rust.dll` **833,536 B（814.0 KiB）**，SHA-256 `61254b64117c7bd95b3b283aab65321a809e38b562d907071214888a7759b8cf`，PE machine `0x014C`，含 `RBRi18n-rust/1.1.0` UA、不含旧 `RBRi18n-rust/1.0.0`；其余 7 个 `Translation.*.json` 大小不变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes）。**CI 与本地构建不同**：本地 DLL 838,144 B / zip 776,964 B（SHA-256 `CB5EFFF2…` / `4DC7F1ED…`，未上传），正式 Release 以 CI 833,536 B / 777,668 B 为准。
- **已修正的文档事项**：产品/运行时标识更名为 `RBRi18n-rust`；`third_party/minhook` 删除、MinHook 改为纯 Rust `detour`/`iced-x86`（仅保留上游历史说明）；测试/E2E 宿主/脚本与图片相关内容全部移除；`build.rs` 不编译 C；`cc`/`tempfile` 移除；README 中英文同步；**自动更新改为本项目 GitHub 主源 + Gitee 镜像回退（`geekerlw/RBRi18n` 仅作历史参考），补充 `AutoUpdate` 开关、禁用/回退/全失败日志、两阶段暂存与 16/64 MiB 上限，清除“仍从上游更新/仅 GitHub/无回退”的旧说法**；**缺失翻译处理改为按语言 `missing-translation.<Language>.json`（`zh`/`zh-Hant` 各自独立）、缺失 key 不再写 `[WriteText]`/`[MenuText] Missing translation` 日志（`TextSource`/`logged_misses`/`MISSING_TRANSLATION_FILE` 删除），清单明确不加载且更新器跳过（保留清单名按 `missing-translation.` 前缀 + `.<Language>.json` 后缀匹配、Unicode 小写不敏感；`load_file` 对活动清单兜底；更新器拒绝尾随点/空格文件名），自定义覆盖文件改为 `User.<Language>.json`，清除“单文件/不按 Language 区分/共享清单/切换前备份/把 missing-translation.<Language>.json 当翻译文件”的旧说法；C++ 的 missing 日志仅在历史/已移除语境保留**；`MinHook` 只在上游/已替换语境、`third_party` 只在“已删除/上游原版”语境出现；**v1.1.0 发布回填**：当前版本/当前 USER_AGENT/package 默认/当前本地构建与哈希更新为 1.1.0（本地 DLL 838,144 B；zip 776,964 B；前缀 `CB5EFFF2…` / `4DC7F1ED…`），并记录已发布 CI clean 构建（DLL 833,536 B；zip 777,668 B；SHA-256 `61254b64…` / `b972f0ca…`，全值见 §8.1）；`v1.0.0` 的 Release（CI 资产 769,802 B）与历史本地重建（827,904 B；838,144 B/776,961 B/`1E52C130…`）以及 C++ 上游事实（`Package.cmd` 默认 1.0.0、`version.h` 1.3.2）保留为历史语境；`v1.1.0` 的 Actions run 51372345100、Release、Gitee 同步与增量 release notes 已验证并回填。**v1.1.1 文档更新**：当前版本/`USER_AGENT`/package 默认/当前本地构建与打包产物更新为 `1.1.1`（DLL 839,168 B、zip 777,391 B、SHA-256 全值见 §8.1）；`build.rs`/`Cargo.toml`/脚本描述改为强制 x86 + Windows + MSVC、经 `winresource`/`rc.exe` 嵌入 VERSIONINFO；R-35/P-181/D-32 由“未嵌入偏差”改为“v1.1.1 已修复”；补充 `rc.exe` 构建期前置条件、启动器预期显示 `RBRi18n-rust (1.1.1.0)` 与“UI 未实际打开验证”；v1.1.0/v1.0.0 的版本、产物、CI 与 PE 无资源记录保留为历史；**v1.1.1 发布已回填**：当前版本/`USER_AGENT`/package 默认/本地构建与 CI Release 资产区分记录（本地 DLL 839,168 B、zip 777,391 B；Release 资产 zip 778,200 B、CI DLL 834,560 B，SHA-256 全值见 §8.1）；记录版本提交 `ef3129b`、附注标签 `v1.1.1`（`d2890c4…`）、run 51379414134、Release id 494871775、Gitee 同步、CI 资源目录 RVA `0x000CA000` 与 `GetFileVersionInfo` 结果、release notes（`v1.1.0...v1.1.1`，4 个提交，1327 字符，3 个分组）。**本仓库不包含自动化测试**。
- **剩余未验证（不是文档遗漏）**：
  1. 真实 RBR 游戏内运行：真实 D3D9 设备渲染（Resize/Reset/全屏切换）、真实字体观感/多 DPI、`0x4728F0` 排版与退出顺序、硬编码地址/结构在真实 RBR 版本上的可用性。此外，v1.1.1 的 PE 版本资源虽已由 `GetFileVersionInfo` 与 PE 解析确认（本地与 CI Release DLL 均确认），但**未实际打开 RBR 启动器 UI** 查看是否显示 `RBRi18n-rust (1.1.1.0)`；资源值正确不等于启动器界面显示已经实测。
  2. 纯 Rust hook 引擎在真实 RBR 多线程环境下的表现：`detour` 的 `Threads::All` 挂起/PC 迁移与 `Threads::None` 回退、目标函数序言可重定位性、卸载恢复；当前仓库不含自动化测试，未在真实游戏线程/UI 函数/异常保护线程上验证。
  3. GitHub Actions 增量 release notes 与 `v1.1.1` 发布：`v1.1.1` 已发布并验证——版本提交 `ef3129b` 与附注标签 `v1.1.1` 触发 run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，success，全部步骤 success、无测试步骤），Release id 494871775（`RBRi18n-rust v1.1.1`，published 2026-12-23T16:18:30Z，上海时间 2026-12-24 00:18:30）；`v1.1.0...v1.1.1` 增量区间（4 个提交：`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`）已在真实 CI 验证，生成 `## 问题修复`（build 0e7bfdb）、`## 文档`（readme 00065e5、release 66e5220）与 `## 维护`（release ef3129b）三组、发布日期 2026-12-24，正文 1327 字符，与 Release 正文一致（本地脚本输出与实际正文一致，仅换行归一化）；Release 资产 778,200 B、CI DLL 834,560 B 已下载验证；Gitee 镜像 `main`/tag `v1.1.1` 已同步到 `ef3129b`。历史：`v1.0.0` 首次发布与 `v1.1.0` 增量发布均已实跑成功；`v1.1.0` 的 previous-tag 增量区间（`v1.0.0...v1.1.0`，3 个提交）已在真实 CI run 51372345100 中验证，生成 `## 新功能`（translations 8fcb14f、updater 885057a）与 `## 维护`（release d1914f6）两组、发布日期 2026-12-23，正文与 Release 一致；Release 资产 777,668 B、CI DLL 833,536 B 已下载验证；Gitee 镜像 `main`/tag `v1.1.0` 已同步到 `d1914f6`。`release-notes.ps1` 的无标签/多提交、破坏性变更、其他变更、Markdown 转义等边缘分支仍仅本地验证。
  4. GitHub/Gitee API 未来字段/限流变化、真实服务中断、Gitee 镜像滞后/内容一致性、代理/PAC/认证等网络边缘；真实 GitHub 主源、GitHub 404→Gitee 302 下载与仓库外 mock 回退/暂存验证已完成，但当前仓库不含这些测试；v1.1.0（历史）与 v1.1.1（已运行，workflow 行为不变、仅注释示例更新）的 Actions 工作流只做构建/打包/发布，不运行这些网络回退与专项验证，真实 RBR 端到端未跑。
  5. 按语言缺失清单、缺失日志移除及保留清单名/加载/更新器加固的真实 RBR 端到端：仓库外临时验证已覆盖无缺失日志、zh/zh-Hant 分文件、清单不加载、保留清单名按前缀+后缀匹配（带点语言 `missing-translation.foo.zh.json` 在 `Language=zh` 下也不加载/不更新）、`load_file` 直接传活动清单返回 `false`、更新器拒绝尾随点/空格文件名、热重载清理、更新器跳过、非法语言与旧 `null` 迁移，但未在真实 RBR 进程内跑；临时测试已移除，仓库不含相关测试；v1.1.1 未重跑这些临时验证。
- 文档与源码若有差异，以源码为准并更新本文件与 ANALYSIS。
