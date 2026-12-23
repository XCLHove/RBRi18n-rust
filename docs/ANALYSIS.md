# RBRi18n 源项目工程分析（C++ 1.3.2）与 RBRi18n-rust 重实现对照

本文档是对 `RBRi18n/`（C++ 原版，版本 1.3.2，MIT）的工程级分析，并说明 `RBRi18n-rust/` 的 Rust 重实现如何对应、保留或有意修正这些行为。逐项等价性矩阵、配置键/默认值表、钩子表与日志格式见 [PARITY.md](PARITY.md)。

- 分析对象：`RBRi18n/` 下全部自研 C++ 源码（`RBRi18n.cpp`、`dllmain.cpp`、`RBR/*`、`DirectX/D3D9Font/*`、`Utils/LogUtil.*`、`Utils/SimpleIni.h`、`Utils/json.hpp` 仅作为库使用）、`RBRi18n.vcxproj`、`RBRi18n.rc`、`version.h`、`Package.cmd`、`.github/workflows/build-release.yml`、`README*.md`、`LICENSE`，以及 7 个随附的 `RBRi18n/Translation.*.json`。
- 代码引用形如 `HackMenuText.cpp:302-364`，均为 `RBRi18n/` 下的相对行号。
- Rust 侧描述以 `RBRi18n-rust/src` 的最终源码为准，并已逐文件对照最终源码复核（`config.rs`、`log.rs`、`translations.rs`、`updater.rs`、`font.rs`、`hooks.rs`、`inline_hook.rs`、`state.rs`、`rbr.rs`、`plugin.rs`、`lib.rs`；复核日期 2026-12-23；其中配置与自动更新按含 `AutoUpdate`、GitHub 主源 + Gitee 镜像整批回退、两阶段暂存的最终源码复核）；构建/打包以 `Cargo.toml`、`build.rs`、`scripts/build.ps1`、`scripts/package.ps1` 为准（v1.1.1 已于 2026-12-24 发布，PE 版本资源与构建脚本按发布提交 `ef3129b` 核对；本地构建与 CI Release 资产均已核对，见 §8.2/§10.3/§10.4）。逐项矩阵见 [PARITY.md](PARITY.md)。若文档与源码出现分歧，以源码为准并请更新本文件。**本仓库不包含自动化测试**（开发期测试与 E2E 宿主/脚本已按要求移除）。

> **命名说明**：本文第 1–8 节分析的是上游 C++ 项目 **RBRi18n**（源码目录 `RBRi18n/`），文中 `RBRi18n`、`[RBRi18n]`、`RBRi18n/`、`RBRi18n.dll`、`RBRi18n.log` 等均指**原版**标识与路径。本项目 **RBRi18n-rust** 是它的 Rust 重实现，已**彻底更名**：运行时目录 `RBRi18n-rust\`、日志 `RBRi18n-rust\RBRi18n-rust.log`、INI 节 `[RBRi18n-rust]`、DLL `RBRi18n-rust.dll`、插件显示名 `RBRi18n-rust`；不读取旧 `[RBRi18n]` 节或旧目录，不保留兼容层（迁移见 README）。上游仓库 `geekerlw/RBRi18n`、其 API 路径 `.../contents/RBRi18n?ref=main`、源文件路径 `RBRi18n/...` 与版权署名**仅作为上游 C++ 的历史分析与归属保留原名**。Rust 运行时**不再从上游仓库更新**：主源为本项目 GitHub `XCLHove/RBRi18n-rust`（目录 `RBRi18n-rust`、分支 `main`、API `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`），失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（同一目录/分支、API `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`）；配置键 `AutoUpdate` 与环境变量 `RBR_I18N_RUST_DISABLE_UPDATE` 可关闭更新线程（见 §7.3）。

---

## 1. 项目定位与总体架构

### 1.1 一个什么样的插件

RBRi18n（C++ 原版；本项目 RBRi18n-rust 是它的 Rust 重实现）是 **Richard Burns Rally（RBR）** 的进程内本地化插件，不是独立程序，也不是通用 i18n 框架。它只做四件事：

1. 在游戏启动时读取 `RichardBurnsRally.ini` 的 `[RBRi18n]` 配置和 `RBRi18n/Translation.<lang>.json` 翻译表；
2. 用 MinHook 拦截游戏的菜单文本输出（`IRBRGame::WriteText` 等 4 个 vtable 方法、硬编码函数 `0x4728F0`）以及 `IDirect3DDevice9::EndScene`；
3. 把命中的英文原文替换为翻译文本，用自带的 GDI→D3D9 纹理字体（`CD3DFont`/`SharedFont`）在 `EndScene` 前绘制，从而绕开 RBR 原字体不能显示 CJK 的问题；
4. 游戏启动 5 秒后在后台线程从 GitHub 拉取同语言的最新翻译并热重载（这是 C++ 原版流程；Rust 版的数据源、回退与开关见 §7.3）。

因此它**不是**把游戏资源文件解包重打包，也不改动 RBR 可执行文件；它是运行期文本替换 + 自绘字体。

回退规则要按路径区分（详见 §5.4）：

- `WriteText` 路径：键不存在，或键存在但译文为空字符串 `""` 时，都**回退调用原 `WriteText`** 绘制英文原文（后者不算缺失，不写入清单，也不写日志）；
- `0x4728F0` 菜单路径：键不存在时回退绘制**格式化后的原文**；键存在但译文为空字符串时**不回退**——原文被吞掉、显示为空白（同样不算缺失，不写入清单，也不写日志）；
- 译文非空时两条路径都不再调用原绘制函数，改为在 `EndScene` 前用插件字体自绘。

### 1.2 插件对象与导出

- `RBRi18n` 实现游戏侧接口 `IPlugin`（`RBR/IPlugin.h`），持有 `IRBRGame* m_pGame`（`RBRi18n.h:6-21`）。
- 唯一的导出符号是 C 链接的 `RBR_CreatePlugin(IRBRGame*)`（`dllmain.cpp:25-39`）。它：
  - 首次调用时创建 `<游戏根>/RBRi18n` 目录，并把日志文件设为 `<游戏根>/RBRi18n/RBRi18n.log`（`LogUtil::SetLogFile`）；
  - `new RBRi18n(pGame)` 并保存在全局 `g_pRBRPlugin`；之后重复调用直接返回同一对象（进程级单例）。插件代码自身不 `delete` 该对象；正常应由游戏在卸载时 `delete` 返回的 `IPlugin*`（触发 `~RBRi18n` 里的 `UnhookIRBRGameWriteText`），而 `g_pRBRPlugin` 从不置空（见 R-15/P-10 相关说明）。
- `IPlugin` 的 9 个虚函数（`IPlugin.h:25-72`）在 MSVC x86 下对应 9 个 vtable 槽：`[0]` 标量删除析构函数、`[1] GetName`、`[2] DrawFrontEndPage`、`[3] DrawResultsUI`、`[4] HandleFrontEndEvents`、`[5] TickFrontEndPage`、`[6] StageStarted`、`[7] HandleResults`、`[8] CheckPoint`。除 `GetName` 外全部是空实现（`RBRi18n.cpp:23-29`），插件不提供自己的前端页面。
- `RBRi18n::GetName()` 返回 `"RBRi18n"`，并且**把真正的初始化延迟到第一次 `GetName` 调用**（`RBRi18n.cpp:12-21`）：

```cpp
if (!g_pRBRGame) {
    g_pRBRGame = m_pGame;
    RBRAPI_InitializeObjReferences();
    LoadTranslations();
    HookIRBRGameWriteText();
}
return PLUGIN_NAME;
```

  （Rust 版 `RBRi18n-rust` 的 `GetName` 返回 `"RBRi18n-rust"`，其余流程/顺序相同，见 §10。）

  这样做的原因：`RBR_CreatePlugin` 可能发生在 D3D9 设备与游戏对象尚未就绪的更早阶段；等到插件管理器调用 `GetName` 时，设备指针、菜单系统和游戏全局通常已经可用。注意判断条件是 `g_pRBRGame` 而不是独立的 `initialized` 标志：若 `m_pGame == nullptr`，每次 `GetName` 都会重复执行整套初始化（见缺陷 R-15）。正常游戏流程中 `GetName` 只调用一次。

### 1.3 启动时序（C++ 原版；Rust 版流程相同，运行时标识改为 RBRi18n-rust，见 §10）

```
游戏主模块加载
  └─ LoadLibrary(RBRi18n.dll)
       └─ DllMain(DLL_PROCESS_ATTACH)  → MH_Initialize()
  └─ 插件管理器调用 RBR_CreatePlugin(pGame)
       ├─ 创建 <root>/RBRi18n 目录
       ├─ LogUtil::SetLogFile(<root>/RBRi18n/RBRi18n.log)
       └─ new RBRi18n(pGame)  （此时不做任何初始化）
  └─ 插件管理器调用 plugin->GetName()   ← 延迟初始化点
       ├─ g_pRBRGame = m_pGame
       ├─ RBRAPI_InitializeObjReferences()  解析游戏全局、D3D9 设备、客户区
       ├─ LoadTranslations()
       │    ├─ 读 RichardBurnsRally.ini [RBRi18n]
       │    ├─ 同步加载 RBRi18n/*.<lang>.json
       │    └─ CreateThread → Sleep(5000) → GitHub 拉取 → 热重载
       └─ HookIRBRGameWriteText()
            ├─ 若设备可用：创建 4 个 EFonts 字体
            ├─ 钩 IRBRGame vtable[2]/[10]/[11]/[12]
            ├─ 创建菜单专用字体
            ├─ 钩 0x4728F0（菜单文本格式化函数）
            └─ 钩 IDirect3DDevice9 vtable[42] EndScene
  └─ 游戏运行期：
       WriteText / SetFont / SetColor / SetMenuColor / 0x4728F0 被拦截
            → 翻译命中：进入 pending 队列；未命中：走原函数
       EndScene 被拦截 → DrawPendingChineseMenuText() 绘制并清空队列 → 原 EndScene
  └─ 进程退出 / FreeLibrary → RBRi18n::~RBRi18n → UnhookIRBRGameWriteText()
  └─ DllMain(DLL_PROCESS_DETACH) → MH_Uninitialize()
```

### 1.4 源文件职责

| 文件 | 职责 |
| --- | --- |
| `dllmain.cpp` | `DllMain`（`MH_Initialize`/`MH_Uninitialize`）、`RBR_CreatePlugin`、目录与日志初始化 |
| `RBRi18n.cpp/.h` | `IPlugin` 实现；`GetName` 延迟初始化；析构时卸载钩子 |
| `RBR/RBRAPI.h/.cpp` | 基址、全局对象指针、设备链、客户区、坐标映射；`GetRBRRootPath` |
| `RBR/IRBRGame.h/.cpp` | 从 RBR 头文件复刻的 `IRBRGame` 抽象接口（vtable 布局依据）；`DrawTextProgress`（非虚、未被插件使用） |
| `RBR/IPlugin.h` | RBR 插件接口定义（9 个虚函数） |
| `RBR/HackMenuText.cpp/.h` | 全部核心逻辑：INI/翻译加载、自动更新、5 个钩子、字体管理、pending 队列与绘制 |
| `DirectX/D3D9Font/SharedFont.*` | 按 (字体名, 高度, flags) 缓存字形贴图（GDI 位图 → `D3DFMT_A4R4G4B4` 纹理） |
| `DirectX/D3D9Font/D3DFont.*` | 基于 `SharedFont` 的 2D 纹理字体：状态块、顶点缓冲、逐字符四边形、颜色标签、文本度量 |
| `DirectX/d3dx9_compatibility.h` | 补回旧 D3DX 结构/常量（`D3DFONT_*` 等）及四元数/矩阵辅助函数 |
| `Utils/LogUtil.*` | 日志文件（`std::wofstream` + 互斥锁 + 毫秒时间戳）与 `FormatLog` 宏 |
| `Utils/SimpleIni.h`、`Utils/json.hpp` | 第三方 INI / JSON 库（仅使用，未修改） |
| `ThirdParty/MinHook/` | 上游原版的 MinHook 头文件与 `libMinHook.x86.lib`（x86 预编译库；x64 库存在但未在 x64 配置中链接）。Rust 版已删除 `third_party/` 并改用纯 Rust `detour`，见 §8.2 |
| `RBRi18n.rc`、`version.h` | PE 版本资源（1.3.2.0） |
| `Package.cmd`、`.github/workflows/build-release.yml` | 原始打包与 tag 触发发布 |
| `RBRi18n/Translation.*.json` | 随附翻译（7 个语言，9 个类别） |

### 1.5 数据流

```
RichardBurnsRally.ini ──[RBRi18n]──► 语言/字体/字号/菜单色/禁用类别
RBRi18n/Translation.<lang>.json ──► g_translations: unordered_map<string,string>
GitHub contents API ──► 下载 ──► 同一目录文件 ──► 重新 LoadTranslationFile（合并进 g_translations）

IRBRGame::WriteText(x,y,utf8) ─► 查表 ─命中且非空─► PendingText{x,y,wstring,font,color}
IRBRGame::SetFont / SetColor / SetMenuColor ─► 跟踪 g_currentFont / g_dwCurrentColor
sub_4728F0(fmt,...) ─► vswprintf 成宽字符串 ─► UTF-8 查表 ─► PendingMenuText{x,y,wstring,color}
                                                  └─ 命中：译文字符串；空值：空行；未命中：格式化后的原文
EndScene ─► DrawPendingChineseMenuText()
             ├─ WriteText 队列：RBR 坐标映射 → g_pChineseFonts[font]->DrawText
             ├─ 菜单队列：宽屏居中偏移(+主菜单右对齐) → g_pMenuTextFont->DrawText
             └─ 清空两个队列 → 调用原 EndScene
```

---

## 2. RBR 运行时内存解析（`RBR/RBRAPI.*`）

### 2.1 基址与基址相对寻址

`RBRAPI.h:26`：

```cpp
#define C_RBR_ADDR_TO_POINTER(absoluteAddr) (g_dwRBRBaseAddress + ((DWORD)(absoluteAddr) - 0x400000))
```

- RBR 是 32 位可执行文件，链接基址 `0x00400000`。所有写死的地址都是“按基址 0x400000 时的虚拟地址”，运行时换算为 `模块基址 + (VA - 0x400000)`。
- 基址在 `RBRAPI_InitializeObjReferences()` 里用 `GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, nullptr, &hMod)` 取得**当前进程主模块**基址（`RBRAPI.cpp:25-30`），只解析一次。若失败返回 `FALSE`，但调用方 `GetName` 忽略返回值继续执行。
- 因此该转换对 RBR 主程序重新定基是稳健的，但**依赖游戏二进制中这些全局/函数的相对布局**（1.3.2 版 RBR 的固定偏移），不是通用 ABI。Rust 版保留同样的偏移（见 `src/rbr.rs` 常量）。
- 源项目其余地址常量：`0x007EAC48`、`0x0165FA48`、`0x007EA990`、`0x4728F0`。

### 2.2 全局对象解析（`RBRAPI.cpp:23-46`）

| 全局 | 计算方式 | 说明 |
| --- | --- | --- |
| `g_pRBRGameConfig` | `*(DWORD*)base_rel(0x007EAC48)` | 游戏配置对象指针；只读取 `+0x54` 的 `resolutionX`（`RBRGameConfig`，`#pragma pack(1)`，`pad1[0x54]`） |
| `g_pRBRGameMode` | 同 `g_pRBRGameConfig` 的赋值 `*(DWORD*)base_rel(0x007EAC48)` | `RBRGameMode` 结构体把 `gameMode` 放在 `+0x728`。**这里与配置指针赋了同一个地址**，见 §2.4 |
| `g_pRBRMenuSystem` | `*(DWORD*)base_rel(0x0165FA48)` | `RBRMenuSystem`：`+0x08 currentMenuObj`、`+0x78 menuObj[0x70]` |
| `g_pRBRIDirect3DDevice9` | `*(DWORD*)( *(DWORD*)( *(DWORD*)base_rel(0x007EA990) + 0x28 ) + 0xF4 )` | 三级指针链：全局 → +0x28 → +0xF4，取 `IDirect3DDevice9*` |
| `g_rectRBRWndClient` | `device->GetCreationParameters(&params)` → `GetClientRect(params.hFocusWindow, &rect)` | 客户区 `RECT`，仅在设备非空时读取 |

补充：

- 所有指针均为进程内绝对指针，不涉及跨进程读取。只要任一环节为空/未就绪，C++ 版会直接解引用空指针（`g_pRBRGameConfig->resolutionX` 等在绘制路径无空检查）；Rust 版改用 `ReadProcessMemory` 逐级探测并把缺失对象保留为空（`rbr.rs::initialize_obj_references`、`read_ptr`）。
- 这些解析只做一次（`InitializeObjReferences` 内的 `if (!g_p...)` 缓存），之后设备重建或对象移动不会重新解析。
- `g_pRBRGame` 是 `GetName` 里单独赋值的 `m_pGame`，`RBRAPI_InitializeObjReferences` 本身不使用它。
- `RBRAPI_InitializeObjReferences` 即使设备为空、配置为空也返回 `TRUE`；调用方不检查。

### 2.3 `RBRMenuSystem` 与主菜单判断

`RBRAPI.h:44-58`：

```cpp
struct RBRMenuSystem {
    BYTE pad1[0x08];
    RBRMenuObj* currentMenuObj;      // +0x08
    BYTE pad2[0x78 - 0x08 - sizeof(void*)];
    RBRMenuObj* menuObj[0x70];       // +0x78；RBRMENUIDX_MAIN = 0
};
```

`DrawPendingChineseMenuText`（`HackMenuText.cpp:278-279`）在**每个 `EndScene` 时**用 `g_pRBRMenuSystem->currentMenuObj == g_pRBRMenuSystem->menuObj[0]` 判断当前是否主菜单，用于决定菜单队列右对齐。它只比较指针，不读取菜单对象内部。注意该判断发生在绘制时而非入队时（见缺陷 R-11）。

### 2.4 `g_pRBRGameMode` 的疑似笔误

`RBRAPI.cpp:33` 把 `g_pRBRGameMode` 也赋成 `*(DWORD*)base_rel(0x007EAC48)`，与 `g_pRBRGameConfig` 相同。按照 `RBRAPI.h:36-42` 的注释，`gameMode` 位于 `0x007EAC48 + 0x728`；如果 `gameMode` 是同一配置对象内联字段，那么只要结构体布局为 `pad1[0x728]; int gameMode;`，用同一基址再读 `+0x728` 恰好能读到；如果那里实际存放的是另一个指针，则应先解引用 `*(0x7EAC48 + 0x728)`。从提供的源码无法判断哪种才是 RBR 真实布局。

- `g_pRBRGameMode` 唯一的使用点是 `IRBRGame::DrawTextProgress`（`IRBRGame.cpp:80-110`），而这是非虚成员函数，**插件自身从未调用它**，游戏也不会通过 `IRBRGame` 的 vtable 调到它（不在 vtable 中）。所以该疑点对 i18n 的功能没有可观察影响，属于“死代码里的历史遗留”。
- Rust 版**不移植 `gameMode`/`DrawTextProgress`**，只按 `0x7EAC48 + 0x54` 读取 `resolutionX`；`docs/PARITY.md` 将其标为“不适用（未使用逻辑）”。`src/rbr.rs` 中有对应注释。

### 2.5 坐标映射（`RBRAPI.cpp:48-60`）

```cpp
void RBRAPI_MapRBRPointToScreenPoint(float x, float y, LONG width, LONG height,
                                     float* cx, float* cy, LONG* cwidth, LONG* cheight)
{
    if (cx) {
        float offsetX = (g_rectRBRWndClient.right - g_pRBRGameConfig->resolutionX) / 2.0f;
        *cx = offsetX + x * (g_pRBRGameConfig->resolutionX / 640.0f);
    }
    if (cy)
        *cy = y * (g_rectRBRWndClient.bottom / 480.0f);
    if (cwidth)
        *cwidth = (LONG)(width * (g_rectRBRWndClient.bottom / 480.0f));
    if (cheight)
        *cheight = (LONG)(height * (g_rectRBRWndClient.bottom / 480.0f));
}
```

- 设计基准是 RBR 原生 640×480：`WriteText` 坐标是 640×480 逻辑坐标系。
- 水平方向：先加**宽屏/超宽屏居中偏移** `(client.right − resolutionX)/2`，再按 `resolutionX/640` 缩放。`resolutionX` 是游戏内部渲染宽度（如 4:3 内部渲染在宽屏窗口居中）。
- 垂直方向：按 `client.bottom/480` 缩放。`width/height`（外接矩形）按垂直比例缩放为像素。
- 使用 `client.right`/`bottom` 而不是宽高，隐含 `left==top==0`；没有做 `round`，最后在调用点 `static_cast<int>` 截断（向零）。
- 只有 `WriteText` 路径的 pending 文本走这个映射；菜单路径的 `sub_4728F0` 坐标已由游戏内部缩放，只额外加宽屏偏移（§6.7）。
- `GetFontScale` 是另一套 DPI 补偿，仅用于字号（§6.1），与坐标映射无关。

### 2.6 Rust 对应

`src/rbr.rs`（已按最终源码核对）：

- 地址常量与偏移：`GAME_CONFIG_VA 0x007E_AC48`、`MENU_SYSTEM_VA 0x0165_FA48`、`DEVICE_CHAIN_VA 0x007E_A990`、`MENU_TEXT_DRAW_VA 0x0047_28F0`；相对偏移 `0x3EAC48`、`0x125FA48`、`0x3EA990`、`0x728F0`，均按“VA − 0x400000”计算。
- `module_base()` 用 `GetModuleHandleW(None)`；`root_path()` 用 `std::env::current_exe()` 的父目录（宽字符路径，修复非 ASCII 安装目录问题）。
- `initialize_obj_references()` 用 `ReadProcessMemory` 逐级探测：配置、菜单、设备链任一环为 0/不可读都降级为空，不崩溃；设备存在时才 `GetCreationParameters` + `GetClientRect`（`IDirect3DDevice9::from_raw` 后包 `ManuallyDrop`，不误释放游戏持有的引用）。不解析 `gameMode`。
- 纯函数 `map_point_pure(x, y, resolution_x, client)` 复刻映射公式；`map_rbr_point_to_screen` 在每次调用时从 `game_config + 0x54` 读取 `resolutionX`（缺失/不可读回退 640），返回截断后的 `(i32, i32)`；`menu_offset_x()` 同样读取 `resolutionX`，配置缺失时回退 0；`menu_is_main()` 缺少菜单系统时返回 false。
- `menu_text_draw_target()` 在返回基址相对的 `0x4728F0` 前先探测首字节可读，避免对未映射地址准备 detour（`InlineHook::new`/`RawDetour`）。

---

## 3. 钩子层

### 3.1 MinHook 生命周期（C++ 原版；Rust 版已改用纯 Rust `detour`，见 §3.6）

- `DllMain(DLL_PROCESS_ATTACH)` 调 `MH_Initialize()`；`DLL_PROCESS_DETACH` 调 `MH_Uninitialize()`（`dllmain.cpp:11-23`）。返回值均未检查。在 `DllMain` 里初始化 MinHook 属于 loader lock 内的操作，MinHook 本身通常允许，但卸载时的并发问题见 §7/§9。
- 所有 `MH_CreateHook` / `MH_EnableHook` 在 `HookIRBRGameWriteText()`（`GetName` 首次调用）里执行；`UnhookIRBRGameWriteText()` 在 `RBRi18n` 析构里执行。
- 卸载只调用 `MH_DisableHook`，不调用 `MH_RemoveHook`；`MH_Uninitialize` 会清理剩余 hook（在 DllMain PROCESS_DETACH）。

### 3.2 IRBRGame vtable 钩子

`IRBRGame`（`RBR/IRBRGame.h:25-151`）的虚函数顺序决定槽位：

| 槽 | 方法 | 用途 |
| --- | --- | --- |
| 0 | `StartGame` | — |
| 1 | `WriteGameMessage` | — |
| **2** | `WriteText(float x, float y, const char* ptxtText)` | 文本翻译入口，**钩子** |
| 3 | `DrawBox` | — |
| 4 | `DrawFlatBox` | — |
| 5 | `DrawBlackOut` | — |
| 6 | `DrawSelection` | — |
| 7 | `DrawCarIcon` | — |
| 8 | `SetDrawMode` | — |
| 9 | `ReSetDrawMode` | — |
| **10** | `SetFont(EFonts)` | 跟踪 `g_currentFont`，**钩子** |
| **11** | `SetMenuColor(EMenuColors)` | 映射菜单色到 `g_dwCurrentColor`，**钩子** |
| **12** | `SetColor(float r, float g, float b, float a)` | 跟踪 `g_dwCurrentColor`，**钩子** |
| 13 | `GetLanguage()` | — |

`IRBRGame.cpp` 里的 `DrawTextProgress` 不是虚函数，不在 vtable 内。`HookIRBRGameWriteText` 从 `*(void***)g_pRBRGame` 取 vtable，直接缓存 `vtable[2]/[10]/[11]/[12]` 四个地址（`HackMenuText.cpp:404-418`）。

钩子函数签名（`__fastcall` 对应 x86 `__thiscall` 的 ECX=this）：

| 钩子 | 原函数 | 行为摘要 |
| --- | --- | --- |
| `Hook_WriteText`（`:155-187`） | `void __thiscall WriteText(IRBRGame*, float, float, const char*)` | 查翻译；命中且非空 → 入队 `PendingText` 并 `return`（不调原函数）；否则按需记 missing 并调用原 `WriteText` |
| `Hook_SetFont`（`:234-245`） | `SetFont(EFonts)` | 仅当 `FONT_SMALL(0)..=FONT_HEADING(3)` 时更新 `g_currentFont`；无论合法与否都转发原函数 |
| `Hook_SetMenuColor`（`:202-231`） | `SetMenuColor(EMenuColors)` | 先转发原函数；再按枚举 0..4 把 `g_dwCurrentColor` 设为配置的 `ColorBackground/Selection/Icon/Text/Heading`；未知枚举保持原值 |
| `Hook_SetColor`（`:190-199`） | `SetColor(r,g,b,a)` | `g_dwCurrentColor = D3DCOLOR_ARGB((int)(a*255),(int)(r*255),(int)(g*255),(int)(b*255))`，再转发原函数 |

要点：

- **`WriteText` 的“命中即截断原调用”**：只要查询到非空译文，原 `WriteText` 就不执行，改写到自己 `EndScene` 前的 `DrawText`。这也意味着 `SetDrawMode` 的居中/阴影/对齐等游戏状态对译文不生效（插件没有钩 `SetDrawMode`，绘制模式只有自己的 2D 字体）；译文位置直接由 `(x, y)` 经映射得到。这是源码的既有行为/限制。
- **字体/颜色状态是“影子状态”**：插件只跟踪最近一次 `SetFont`/`SetColor`/`SetMenuColor`，`WriteText` 命中时快照进 `PendingText`。`SetMenuColor` 会先让原函数更新游戏自身状态，再设置插件颜色；`SetColor` 则先设置插件颜色再转发。
- **`SetColor` 浮点→字节**：`(int)(v * 255)` 是向零截断（0.5→127，0.999→254），不是四舍五入；没有 clamp。C++ 中负值/大于 1 的浮点转 int 后送入 `D3DCOLOR_ARGB` 的结果取决于实现（x86 上通常截断为 INT_MIN/越界位模式）。Rust 的 `rgba_to_argb` 对 0..=1 逐位一致，对越界值 clamp 到 0..=255（有意改进，见 PARITY）。
- 菜单默认色（`HackMenuText.cpp:68-72`）：背景 `FF323232`、选中 `FFFF0000`、图标 `FFC8C8C8`、文本 `FFFFFFFF`、标题 `FFFFFFFF`。`Hook_SetColor` 的初始 `g_dwCurrentColor` 为白 `0xFFFFFFFF`。
- 未命中时的原调用：`g_OriginalWriteText(pThis, x, y, ptxtText)`；`Hook_WriteText` 只在 `ptxtText && g_OriginalWriteText` 时进入翻译分支，若原函数指针为空则落到同一个空指针调用（只可能在 `MH_CreateHook` 成功但未取到 trampoline 的异常情况下；`MH_CreateHook` 失败时钩子不会生效）。

### 3.3 硬编码函数 `0x4728F0`（菜单文本格式化）

- 目标地址：`C_RBR_ADDR_TO_POINTER(0x4728F0)`（`HackMenuText.cpp:441-445`）。
- 反推签名（`:32-33`、`:300-302`）：

  ```cpp
  typedef int (__cdecl* MenuTextDraw_t)(int* a1, int a2, int a3, char* a4, ...);
  ```

  源码注释说明：`a1` 未使用；`a2`/`a3` 是整数坐标（不是 float 位模式）；`a4` 实际是 `wchar_t*` 宽格式串。因此钩子把 `a2/a3` 转成 `float fx/fy`，把 `a4` 当 `const wchar_t*` 格式串。
- `Hook_MenuTextDraw` 是 `cdecl` 变参函数。它用 `va_start`/`_vsnwprintf_s` 以 512 个 `wchar_t` 的栈缓冲格式化（`:317-326`），再 `WideCharToMultiByte(CP_UTF8, ...)` 转成 1024 字节的 UTF-8 用于查表（`:328-334`）。
- **从不调用原函数**：C/C++ 无法把 `...` 原样转发给 `g_OriginalMenuTextDraw`；只用 `(a1,a2,a3,a4)` 调原函数会破坏栈/状态（源码注释 `:311-312`）。因此该函数的所有输出都由插件接管：查表命中用译文，未命中回退到“格式化后的原文” `wbuf`，再入 `PendingMenuText` 队列，返回 0。原函数的任何其它副作用（文本排版、日志、状态变更）都会丢失。
- 空格式串或格式化失败（`n < 0 || n >= 512`）直接 `return 0`，该行不显示（`:313-326`）。
- UTF-8 转换失败（`utf8Len <= 0`）也直接 `return 0`（`:330-333`）。512 个宽字符在 CJK 情况下最多约 1536 字节 UTF-8，超过 1024 字节缓冲会触发 `ERROR_INSUFFICIENT_BUFFER` 导致整行被丢弃（缺陷 R-09）。
- 查找使用 `g_translations`（与 `WriteText` 同一个 map、同一把 `g_translationsMutex`）。未命中时日志 `[MenuText] Missing translation: <key>`，与 `[WriteText]` 共用 `g_loggedMisses` 去重集合（同一个键只会在首次出现的那条路径记录一次，前缀取决于先遇到谁）。（以上为 C++ 原版行为；Rust 版有意不再输出两条 `Missing translation` 日志，见 §5.5/§5.6。）
- 格式化发生在翻译之前：带动态参数的文本（如 `"Start stage %d:"` → `"Start stage 1:"`）以**格式化后的完整字符串**为键；翻译文件里也是这些完整字符串（例如 `"Start stage 1:"`、`"Pass Time: 100s"`）。`WriteText` 路径则直接以原字符串为键，不做格式化。
- 返回值永远是 0。若原调用方依赖返回值，行为改变（实践中该函数用于绘制，返回值通常被忽略）。

### 3.4 `EndScene` 钩子

- 设备非空时：`void** d3dVtable = *(void***)g_pRBRIDirect3DDevice9; void* endSceneAddr = d3dVtable[42];`（`HackMenuText.cpp:447-453`）。`IDirect3DDevice9::EndScene` 在 vtable 的索引 42。
- `Hook_EndScene`（`:366-370`）：先 `DrawPendingChineseMenuText()`，再 `g_OriginalEndScene(pDevice)`。也就是说译文在**原 `EndScene` 之前**、当帧场景内绘制；`DrawPending...` 里绘制顺序是先 `WriteText` 队列，再菜单队列（后者盖在上面）。
- `DrawPendingChineseMenuText`（`:247-298`）：
  - 设备为空：清空两个队列并返回（**译文直接丢弃**）；
  - `WriteText` 队列：字体下标非法或字体为空则跳过；`RBRAPI_MapRBRPointToScreenPoint(pt.x, pt.y, 0, 0, &cx, &cy, &cw, &ch)` → 取整 → `pFont->DrawText(drawX, drawY, pt.color, pt.text.c_str())`；遍历完清空队列；
  - 菜单队列（仅当 `g_pMenuTextFont != nullptr`）：`offsetX = (client.right − resolutionX)/2`（整数除法）；`drawX = offsetX + (int)pm.x`；`drawY = (int)pm.y`；若当前是主菜单且 `GetTextExtent` 成功且 `extent.cx > 0` 则 `drawX -= extent.cx`（右对齐）；`g_pMenuTextFont->DrawText(...)`；遍历完清空队列。
  - 每个 `DrawText` 的返回值都被忽略；字体/设备绘制失败不会阻止清空队列。若 `EndScene` 钩子没装上，队列永远不会被消费（见 R-04）。
- `UnhookIRBRGameWriteText`（`:456-486`）在析构里：按缓存的 `g_WriteTextAddr/g_SetFontAddr/g_SetMenuColorAddr/g_SetColorAddr` 逐个 `MH_DisableHook`；若 `g_OriginalMenuTextDraw` 非空则对 `0x4728F0` 再算一次地址并 `DisableHook`；若 `g_OriginalEndScene` 非空则**重新读取设备 vtable[42]** 并 `DisableHook`（不是用安装时缓存的地址）；然后销毁菜单字体与 4 个 EFonts 字体（`InvalidateDeviceObjects` → `DeleteDeviceObjects` → `delete`）。`MH_DisableHook` 的返回值不检查。
- 没有处理 `IDirect3DDevice9::Reset`/设备丢失：在默认池创建的顶点缓冲、状态块，以及共享字体的 `D3DPOOL_MANAGED` 纹理缓存，都不会随设备 Reset 重建/清理（见 R-03）。

### 3.5 安装/卸载流程与失败模式

安装顺序（`:372-454`）：

1. `hookInstalled` 静态布尔防重入；`if (!g_pRBRGame) return;`；`hookInstalled = true`；
2. 设备非空时创建 4 个 `EFonts` 字体（每字体 `new CD3DFont` → `InitDeviceObjects` → `RestoreDeviceObjects`，返回值和是否失败都不检查）；
3. 取 vtable[2]/[10]/[11]/[12]，依次 `MH_CreateHook` + `MH_EnableHook`，任一非 `MH_OK` 就 `return`；
4. 设备非空且 `g_pMenuTextFont` 为空时创建菜单字体；
5. 钩 `0x4728F0`；
6. 设备非空时钩 `EndScene`。

失败模式：

- **部分安装**：`hookInstalled = true` 在任何 hook 之前设置；中途返回不会回滚已启用的钩子，也不会重试/记录日志。如果 `WriteText` 钩子成功而 `EndScene` 钩子失败，译文会被吞掉却永远不绘制（队列还持续增长）；如果 `0x4728F0` 钩子成功而菜单字体/`EndScene` 未就绪，则所有菜单文本被吞掉不显示（R-05）。
- **设备未就绪**：`RBRAPI_InitializeObjReferences` 只在 `GetName` 调用一次。如果此时设备链为空，`g_pRBRIDirect3DDevice9` 保持空，字体不创建、`EndScene` 不钩、`WriteText` 命中后只入队永不绘制；但 `WriteText`、`SetFont`、`SetColor`、`SetMenuColor`、`0x4728F0` 仍会安装（前四个与设备无关，后一个在字体创建之后无条件执行）→ 菜单文本被吞且不显示、队列无限增长（R-06）。代码没有在后续帧重新解析设备或延迟安装钩子。
- **字体创建失败**（`InitDeviceObjects`/`RestoreDeviceObjects` 返回失败）：`g_pChineseFonts[i]`/`g_pMenuTextFont` 仍非空但内部 `m_pVB`/`m_pStateBlockSaved` 等为 `NULL`，`CD3DFont::DrawText` 会直接 `m_pStateBlockSaved->Capture()` 空指针崩溃（R-21）。`RestoreDeviceObjects` 只在 `CreateVertexBuffer` 失败时提前返回，状态块创建失败不检查。
- `hookInstalled` 与 `g_pRBRGame` 没有跨线程保护；`GetName` 正常只调用一次，且在同一线程。

### 3.6 Rust 对应

钩子引擎已由 C++ 版的 MinHook 换为纯 Rust 实现（`src/inline_hook.rs` + `detour = "=0.11.1"`，内部用纯 Rust `iced-x86` 解码/重定位/编码；`third_party/minhook` 与 `cc` 构建已删除）；上层 `src/hooks.rs` 负责 6 个游戏钩子与安装/回滚/卸载（已按最终源码核对）：

- **inline_hook.rs**：`InlineHook { raw: RawDetour }`；`InlineHook::new(name, target, detour)` 检查空指针后调 `RawDetour::new`，返回的钩子处于**禁用**状态；`trampoline()` 返回原函数跳板地址。`enable_all(&[InlineHook])`：空列表直接 Ok；`Transaction::new()` 对每个 hook `enable`，`commit(Threads::All)`（挂起其它线程并迁移其 PC 到补丁区外）；若失败记 `[i18n] Enabling hooks with thread suspension failed ({first_error}); retrying without suspension`，用新的 `Transaction` + `commit(Threads::None)` 重试，错误转为 `"enabling hooks failed: {err}"`。`disable_all` 对称：`disable` 每个 hook → `commit(Threads::All)`；失败记 `[i18n] Disabling hooks with thread suspension failed ({first_error}); retrying without suspension` 并以 `Threads::None` 重试（`"disabling hooks failed: {err}"`）。`detour` 负责 x86 指令解码/重定位成 trampoline，并在目标写跳转补丁（5 字节 `jmp rel32`，必要时用短跳转中继）。
- **hooks.rs 数据**：不再有 MinHook FFI、`MH_*` 调用、目标地址缓存表或全局初始化状态。`static DETOURS: Mutex<Vec<InlineHook>>` 持有当前 detour；`ORIG_WRITE_TEXT`/`ORIG_SET_FONT`/`ORIG_SET_MENU_COLOR`/`ORIG_SET_COLOR`/`ORIG_END_SCENE` 五个 `AtomicUsize` 保存 trampoline（菜单钩子不调用原函数，无 trampoline 槽）；`reset_original_slots` 在安装前与禁用后清零；`lock_detours` 处理中毒锁。
- **IRBRGame 钩子**：`hook_write_text`、`hook_set_font`、`hook_set_menu_color`、`hook_set_color`（`extern "thiscall"` detour）；目标从 `*(game)` 的 vtable 槽 2/10/11/12 读取（`install_inner`）。`hook_write_text` 语义同前（`translate_for(key)`：非空译文入队并抑制原函数；`Some("")`/`None`/非法 UTF-8 调原函数；缺失 key 由 `translate_for` 记入当前语言清单，**不再写 `Missing translation` 日志**）。
- **`0x4728F0` 菜单钩子**：`#[unsafe(naked)] hook_menu_text_draw`（C ABI 入口）保存 EBX、16 字节对齐栈帧、把 `a1,a2,a3,fmt` 与 `arglist`（`&fmt + 4`）传给 `menu_text_hook_entry`，`ret` 前 `xor eax,eax`（恒返回 0）；`menu_text_core` 用 `__local_stdio_printf_options` + `__stdio_common_vsnwprintf_s`（UCRT，由静态链接的 CRT 提供；`_TRUNCATE = usize::MAX`）格式化。512 wchar / 1024 字节 UTF-8 键上限与空值语义同前；从不调用原函数，故该 detour 不发布 trampoline。
- **EndScene**：`hook_end_scene` 先 `state::draw_pending()`（panic 时清空队列并记日志），再以 `ORIG_END_SCENE` 调用原函数并返回其结果（缺失时返回 0）。
- **安装**：`install`（`INSTALLED.swap(true)`）→ `catch_unwind(install_inner)`；`install_inner`：`reset_original_slots` → 校验 game/vtable 并读槽 2/10/11/12 → 设备非空则 `create_fonts`（失败只记 `[i18n] Font i init status...`，随后靠 `Font::draw_text` 安全返回 false）否则 `FontSet::empty()` → 逐个 `add_detour`（`InlineHook::new` 禁用态；对需要原函数的钩子先取非零 `trampoline()` 并 `Release` 存入 `ORIG_*`）→ 菜单目标可读则 `add_detour`（不可读记 `[i18n] sub_4728F0 target is unavailable; menu text hook skipped`；无 trampoline 槽）→ 设备非空则读 vtable[42] 并 `add_detour` EndScene → 把 hooks 存入 `DETOURS` → `inline_hook::enable_all(&guard)`。成功记 `[i18n] Hooks installed`；`Err` 记 `[i18n] Hook installation failed: {error}` 并 `teardown_installed()`、`INSTALLED=false`；panic 记 `[i18n] Hook installation panicked; rolling back` 并回滚。`enable_all` 失败时事务已回滚，`guard.clear()` 丢弃禁用态 detour，不会留下半安装。
- **卸载**：`teardown_installed`：取走 `DETOURS` → `inline_hook::disable_all`（`Threads::All` 事务恢复原始字节；失败回退 `Threads::None` 并记日志；若仍失败记 `[i18n] Failed to restore hooks cleanly: {error}`）→ `reset_original_slots` → drop detours（释放 trampoline/补丁元数据）→ `take_fonts`/`release_fonts` → `clear_pending`。`uninstall` 清 `INSTALLED` 并调 `teardown_installed`；`plugin_destroy` 与 `DllMain(DETACH)` 的 `on_process_detach`（仅 `catch_unwind(uninstall)`）都会调用。纯 Rust detour 无全局初始化/反初始化：`DllMain` 的 ATTACH 分支为空操作。
- **设备为空时**：与原版一致，仍创建/启用 4 个 vtable 钩子与可读的菜单钩子，但不建字体、不含 EndScene detour；不重试解析（R-06 保留）。若 `IRBRGame` 为空，`install_inner` 报错回滚，插件直通。
- **并发/顺序**：`DETOURS` 由 `Mutex` 保护；`INSTALLED` 为 `AtomicBool`；trampoline 用 `AtomicUsize`（Release/Acquire）发布；`enable_all` 在发布 trampoline 之后执行。细节对照见 PARITY P-30..P-55 与钩子表。

---

## 4. 配置、路径与日志

### 4.1 路径根与日志文件

- `GetRBRRootPath()`（`RBRAPI.cpp:12-21`）：`GetModuleFileNameA(NULL, buf, 520)` → `fs::path(buf).parent_path().string()`，结果缓存在静态 `std::string`。即**游戏主模块（`RichardBurnsRally.exe`）所在目录**，不是 DLL 所在目录。
  - 使用 ANSI 版 API：若安装路径包含当前 ACP 无法表示的字符，路径会被替换为 `?`，导致找不到 INI/翻译/日志写入错误位置（R-14）。Rust 用宽字符 `current_exe()` 修复。
- `RBR_CreatePlugin`（`dllmain.cpp:31-34`）：`fs::create_directory(root/"RBRi18n")`（仅建这一层，失败不报错），日志文件 `<root>/RBRi18n/RBRi18n.log`；`LogUtil::SetLogFile` 打开 `std::wofstream`（追加？否：默认 `ios::out|trunc`，每次加载截断重写）。
- `LoadTranslations` 再次确保 `RBRi18n` 目录存在（`create_directories`）。

### 4.2 INI 读取

- 文件：`<root>/RichardBurnsRally.ini`，节 `[RBRi18n]`（`HackMenuText.cpp:612-655`）。
- 使用 `CSimpleIniA` + `ini.SetUnicode()`：**按 UTF-8 读取 INI**（带 BOM 也可）；section/key 大小写不敏感；**只有整行**（首个非空白字符为 `;` 或 `#`）是注释，行内 `;`/`#` 属于值；文件不存在或 `LoadFile != SI_OK` 时全部使用代码内默认值。
- 畸形细节：无 `]` 的节头（如 `[Broken`）会让 SimpleIni 把后续条目归入一个“垃圾节名”，**不会**回到上一个有效节；`[` 后的空白（含换行）会被跳过直到 `]`；首个节头之前的条目不属于任何可查询节；重复键后值覆盖；无 `=` 行/空 key 行/未知节忽略。Rust 用“无活动节”建模垃圾节（丢弃直到下一个合法节头），对 `[RBRi18n]` 的查询结果等价。
- 读取方式：
  - `Language`：`GetValue("RBRi18n","Language","zh")`；仅当返回非空字符串（`val[0]`）时 `NormalizeIniToken` 后覆盖 `lang`；`Language=`（空值）保持默认 `zh`；`Language=""` 会归一化成空串 → 后缀 `"..json"` → 不加载任何翻译（边缘行为）。
  - `FontFamily`：`GetValue(..., nullptr)`；仅当非空时 `NormalizeIniToken`，然后 `g_fontFamily = std::wstring(s.begin(), s.end())`——**逐字节扩宽**，不是 UTF-8 解码（R-12）。
  - 字号：`GetLongValue(section, key, 当前值)`，**不做 `NormalizeIniToken`**。SimpleIni 的 `GetLongValue`：空值/缺失 → 默认值；支持十进制与 `0x` 十六进制；带引号（如 `"7"`）或带尾随字符会被判为非法 → 返回默认值；负数/超大值不做范围校验（R-13）。
  - 颜色：`GetValue(..., nullptr)` 后直接 `ParseHexColor(str, 当前值)`，**不做 trim/去引号**（见 §4.5）。
  - `DisableCategories`：`GetValue(..., nullptr)`；非空时按 `,` 拆分，每段 `NormalizeIniToken`，非空段插入 `g_disabledCategories`（`std::unordered_set<std::string>`）；**不**做大小写归一（类别名必须与 JSON 顶层键完全一致）；只影响“分类对象”形式的类别，不影响 legacy flat 格式（§5.3）。
- 默认值在静态变量初始化处（`HackMenuText.cpp:56-72`）：

| 键 | 默认值 | 代码位置 | 备注 |
| --- | --- | --- | --- |
| `Language` | `zh` | `:613` | 决定文件后缀 `.<lang>.json`；`en` 无随附文件，等价于全部原文 |
| `FontFamily` | `SimHei`（黑体） | `:56` | **README.md 写的 `Arial Unicode MS` 是陈旧文档**；`README_zh.md` 与代码一致 |
| `FontSizeSmall` | `7` | `:57` | `FONT_SMALL(0)` |
| `FontSizeBig` | `8` | `:58` | `FONT_BIG(1)` |
| `FontSizeDebug` | `6` | `:59` | `FONT_DEBUG(2)` |
| `FontSizeHeading` | `8` | `:60` | `FONT_HEADING(3)` |
| `FontSizeMenu` | `8` | `:61` | `sub_4728F0` 菜单专用字体 |
| `ColorBackground` | `FF323232` | `:68` | `MENU_BKGROUND(0)` |
| `ColorSelection` | `FFFF0000` | `:69` | `MENU_SELECTION(1)` |
| `ColorIcon` | `FFC8C8C8` | `:70` | `MENU_ICON(2)` |
| `ColorText` | `FFFFFFFF` | `:71` | `MENU_TEXT(3)` |
| `ColorHeading` | `FFFFFFFF` | `:72` | `MENU_HEADING(4)` |
| `DisableCategories` | 空 | `:642` | 逗号分隔；大小写敏感、整体匹配类别名 |

### 4.3 `NormalizeIniToken`（`HackMenuText.cpp:99-131`）

1. 去掉首尾的 `空格`、`\t`、`\r`、`\n`；
2. 若剩余串长度 ≥ 2 且首尾都是 `"`，剥掉一层双引号；
3. 返回剩余内容。

- 只处理双引号，不处理单引号、转义引号（`\"`）、`;`/`#` 行内注释；引号只剥一层（`""x""` → `"x"`）。
- 用于：`Language`、`FontFamily`、`DisableCategories` 的每个逗号段。**不用于**字号、颜色。
- `Language`/`FontFamily` 在归一化后为空时仍直接赋值（见 §4.2 边缘）。
- Rust 的 `config.rs` 对 INI 的解析范围/引号/大小写处理按最终实现为准（见 §10）。

### 4.4 颜色解析 `ParseHexColor`（`HackMenuText.cpp:133-140`）

```cpp
static DWORD ParseHexColor(const char* str, DWORD defaultVal)
{
    if (!str || !str[0]) return defaultVal;
    unsigned long val = strtoul(str, nullptr, 16);
    if (strlen(str) <= 6) val |= 0xFF000000;  // no alpha = fully opaque
    return static_cast<DWORD>(val);
}
```

实际行为（含边界）：

- 空串/ `nullptr` → 默认值。`ColorX=`（空值）→ `GetValue` 返回空串 → 默认值。
- `strtoul` base 16：跳过前导空白，接受可选 `+`/`-`、可选 `0x`/`0X` 前缀；遇到非十六进制字符停止（**部分解析**，不校验整串）；溢出按 `ULONG_MAX` 饱和；负数会回绕。
- 原始字符串长度 ≤ 6 → `|= 0xFF000000`（补完全不透明 alpha）；长度 ≥ 7 → 不补 alpha，直接用解析值（7 位时高 4 位为 0 → alpha 0 透明；8 位按 AARRGGBB 解释，9 位及以上高位被截断为 32 位）。
- 因此 `ColorText=FFFFFF` → `FFFFFFFF`（正确）；`ColorText=FFFFFFFF` → `FFFFFFFF`；但 `ColorText="FFFFFF"`（带引号）长度 8、`strtoul` 在 `"` 处停止得 0 → `0x00000000`（全透明）；`ColorText=zzzzzz` → 0 → `0xFF000000`（黑）；`ColorText=FFFFFFFFF` → 截断为 `FFFFFFFF`；`ColorText=0xFFFFFF` 长度 8 → 不补 alpha → `0x00FFFFFF`（透明）。**颜色值不要加引号**。
- Rust 版 `config.rs` 的颜色解析最终行为（是否 trim、是否接受带引号、非法值回退等）见 §10/`PARITY.md`；不应想当然地认为与上述边界逐一相同。

### 4.5 `DisableCategories`

- 只到类别名集合 `g_disabledCategories`；解析 JSON 时**仅当顶层值是对象**（分类格式）才检查 `g_disabledCategories.count(category)` 并整类跳过（`HackMenuText.cpp:498-506`）。
- 顶层值是字符串（legacy flat）时不受 `DisableCategories` 影响（`:507-510`）。
- 随附数据中的 9 个类别：`cars`、`dailystages`、`misc`、`options`、`rally`、`stages`、`tuning`、`tutorial`、`weather`。旧 README 列出的 `menu` 并不存在于随附文件；`DisableCategories` 的值必须与 JSON 顶层键精确匹配（当前数据全小写）。
- 加载前设置；更新线程的 `LoadTranslationFile` 同样遵守该集合（只读）。

### 4.6 日志格式

- 文件：`<root>/RBRi18n/RBRi18n.log`，`SetLogFile` 在 `RBR_CreatePlugin` 时以写模式打开（截断）；`std::wofstream output`（wide 文本流）；每次 `ToFile` 加锁、写一行、`std::endl` 刷新。
- 行格式（`LogUtil.cpp:28-53`）：`[YYYY-MM-DD HH:MM:SS.mmm] <message>` + 换行；时间戳为**本地时间**，毫秒 3 位零填充；`ToWide` 把 UTF-8 消息转 UTF-16。
- 日志由 `FormatLog(msg, ...)` 宏生成（`LogUtil.h:14-20`）：先 `std::string logbuf(256, '\0')`，`snprintf` 写入，再 `logbuf.resize(len)` 截到返回长度。**隐患**：`snprintf` 返回“本应写入的长度”；若 >255，`resize(len)` 会把字符串扩展到超过原缓冲并以 `\0` 填充，之后 `ToWide`（按 `size()` 转换）会得到含内嵌 NUL 的宽串写出，日志出现 NUL 字节/断行；若返回负值则 `resize` 一个巨大的值（`SIZE_MAX` 级）→ `length_error`/崩溃。见 R-08。长路径 + 长缺翻译键可能触发。
- 源项目的日志点：
  - `[i18n] Failed to parse <path>: <json error>`（翻译 JSON 解析失败，`HackMenuText.cpp:513`）
  - `[i18n] Failed to fetch file list from <apiUrl>`（`:556`）
  - `[i18n] No translation files found on remote`（`:584`）
  - `[i18n] Failed to download <url>`（`:600`）
  - `[i18n] Remote update: <n> file(s) refreshed`（`:604`）
  - `[WriteText] Missing translation: <key>`（`:181`）
  - `[MenuText] Missing translation: <key>`（`:347`）
  - 没有启动 banner、版本号、配置回显、钩子成功/失败日志。
- 以上为 C++ 原版的日志点。**Rust 版有意不再输出两条 `Missing translation` 记录**（`[WriteText]`/`[MenuText]` 文案仅作为 C++ 历史保留）；缺失 key 改记入按语言划分的清单，见 §5.5/§5.6 与 PARITY D-41。
- 编码：`std::wofstream` 的落盘编码取决于 MSVC 流 locale（非 ASCII 字符的写法和是否带 BOM 不受代码明确控制）；Rust 改为明确的 UTF-8 文本（无 BOM）并保持同一行格式与其余日志文案；有意移除的两条缺失日志见上（有意偏差，见 PARITY）。
- `FormatLog` 在 C++ 里格式化失败返回 `len<0` 的风险只出现在编码错误等极端情况；常规是截断/填充问题。

### 4.7 Rust 对应

Rust 版运行时名称为 RBRi18n-rust：INI 节 `[RBRi18n-rust]`、日志 `<root>\RBRi18n-rust\RBRi18n-rust.log`、翻译目录 `<root>\RBRi18n-rust\`；旧 `[RBRi18n]`/旧目录不读取（彻底改名，不保留旧兼容；README 的配置示例使用新节名）。

`src/config.rs`（已按最终源码核对）：

- C++ 既有默认值与源一致：`DEFAULT_LANGUAGE="zh"`、`DEFAULT_FONT_FAMILY="SimHei"`、`FontSizes{small:7,big:8,debug:6,heading:8,menu:8}`、`MenuColors{background:0xFF323232, selection:0xFFFF0000, icon:0xFFC8C8C8, text:0xFFFFFFFF, heading:0xFFFFFFFF}`、空 `disabled_categories: BTreeSet<String>`。Rust 另加 `DEFAULT_AUTO_UPDATE=true`，`Settings.auto_update` 默认 `true`。
- `Settings::load(ini_path)`：读整个文件 → `String::from_utf8_lossy` → `Settings::from_ini_str`；读失败/目录 → 默认值（与 C++ 文件不存在/`LoadFile != SI_OK` 等价）。`from_ini_str` 去 BOM、截断到首个 NUL，再用自实现的 `Ini::parse`（SimpleIni 默认选项的字节级移植：只把 `空格/\t/\r/\n` 当空白；整行 `;`/`#` 注释；行内 `;`/`#` 属值；section/key ASCII 大小写不敏感；后值覆盖；`[section]` 后到行尾忽略；无 `=` 或空 key 的行跳过）。
- 各键：`Language`/`FontFamily` 仅当 INI 原值非空时 `normalize_ini_token`；`""` 归一化为空串并赋值（保留 C++ 边缘行为）；字号走 `get_long_value`（`raw.len() >= 64` → 默认；`0x` 前缀特判；`strtol` 十进制/十六进制、溢出钳制到 i32 MIN/MAX、尾随垃圾 → 默认；空 → 默认），**不加引号、无范围校验**；颜色走 `parse_hex_color`（`strtoul_hex_u32`：前导 C 空白、可选正负号、可选 `0x`、部分解析、32 位饱和/负值回绕；仅当原始字节长度 ≤6 时 OR `0xFF000000`；空/`None` 才回退默认）；`DisableCategories` 按 `,` 拆分后逐段 `normalize_ini_token`，非空插入 `BTreeSet`，区分大小写。
- `AutoUpdate`（Rust 新增，C++ 无此键、原版总是启动更新）：`from_ini_str` 取 `AutoUpdate` 后调用 `parse_bool(raw, settings.auto_update)`；`parse_bool` 先 `normalize_ini_token`（去首尾 `空格/\t/\r/\n`，剥一层成对双引号）再 trim 同样的四种空白，`true`/`yes`/`on`/`1`（ASCII 大小写不敏感）→ `true`，`false`/`no`/`off`/`0` → `false`，其它（含空值、拼写错误、带行内注释的值）返回传入的默认值 `true`。该键只决定 `spawn_update` 是否启动更新线程（见 §7.3），不影响本地翻译加载；`RBR_I18N_RUST_DISABLE_UPDATE` 由 `spawn_update` 另行检查并覆盖 `AutoUpdate=true`。
- `FontFamily` 以 UTF-8 字符串保存，`font.rs` 用 `encode_utf16()` 生成 `CreateFontW` 的宽字符串（修复 R-12）；INI 非法 UTF-8 → U+FFFD（不 panic）。

`src/log.rs`（已核对）：

- `init(path)`：`OpenOptions::write(true).create(true).truncate(true).open` → 替换全局 `Mutex<Option<File>>`；打开失败则禁用日志（旧文件也已关闭，同 C++ `output.close()` 再 open）。`write(args)`：先 `fmt::write` 到 `String`（锁外格式化，避免重入死锁），再整条加锁写 `[{timestamp}] {message}\n` 并 `flush`；写入/刷新错误忽略；panic 中毒的锁用 `into_inner` 恢复。`info(&str)` 是 `write(format_args!("{}", ...))` 的便捷包装。
- `timestamp()`：`GetLocalTime` → `YYYY-MM-DD HH:MM:SS.mmm`（3 位毫秒，零填充，本地时间）。**写入的是 UTF-8 字节、LF 结尾，无 BOM**（C++ 为 `std::wofstream` 文本模式 CRLF/编码受 locale 影响）——有意改进。
- 日志点与文案完整清单见 PARITY §5。

`translations.rs` 与 `updater.rs` 的细节分别见 §5.5/§7.3 与 PARITY §2.6/§2.7。

---

## 5. 翻译加载与查找

### 5.1 随附数据事实

随附翻译（源项目 `RBRi18n/`；Rust 项目为嵌套资源目录 `RBRi18n-rust/`，内容相同）共 7 个文件（`fi`、`hu`、`jp`、`pt`、`ru`、`zh-Hant`、`zh`）：

| 文件 | 格式 | 顶层键数 | 说明 |
| --- | --- | --- | --- |
| `Translation.zh.json` | 分类对象 | 9 类 / 4050 条 | 默认语言 |
| `Translation.zh-Hant.json` | 分类对象 | 9 类 / 4043 条 | |
| `Translation.fi.json` | 分类对象 | 9 类 / 4043 条 | 有 2 个空值 |
| `Translation.jp.json` | 分类对象 | 9 类 / 4043 条 | 有 9 个空值 |
| `Translation.pt.json` | 分类对象 | 9 类 / 4043 条 | 有 50 个空值 |
| `Translation.ru.json` | 分类对象 | 9 类 / 4043 条 | 有 9 个空值 |
| `Translation.hu.json` | **legacy flat（顶层 key→字符串）** | 4043 条 | 有 8 个空值；验证了 legacy 格式仍被真实数据使用 |

- 分类对象格式：`{ "<category>": { "<source>": "<translation>", ... }, ... }`；当前类别为 `cars, dailystages, misc, options, rally, stages, tuning, tutorial, weather`（按字母序排列）。
- legacy flat 格式：`{ "<source>": "<translation>", ... }`，没有类别层。
- 源文件顶层键在 nlohmann::json 的默认 `std::map` 中按字典序迭代；翻译文件里的空值确实存在（如 `zh` 3 个），会触发 §5.4 的空值语义，属于被支持的数据形态而非错误。
- 没有 schema/必填键校验；键就是游戏文本的精确字节（UTF-8）。

### 5.2 文件匹配与加载

- 目录：`<root>/RBRi18n`（不存在则 `create_directories`）。
- 后缀：`suffix = "." + lang + ".json"`；`LoadTranslationDir` 遍历 `directory_iterator(dir)`，对**普通文件**，只要 `filename.size() > suffix.size()` 且以 suffix 结尾就加载（`HackMenuText.cpp:517-530`）。
  - `Translation.zh.json` 匹配 `Language=zh`；`Translation.zh-Hant.json` 匹配 `Language=zh-Hant`（不会匹配 `zh`，因为 `"Translation.zh-Hant.json"` 不以 `".zh.json"` 结尾）。
  - 并不要求前缀是 `Translation`：任何 `*.zh.json` 都会被加载（如 `Extra.zh.json`）。
  - 目录迭代顺序在 C++ 标准库中未定义（NTFS 上通常近似字母序但无保证）；同名键跨文件覆盖时结果不确定（R-16）。Rust 版按**文件名升序**加载，结果确定。
  - 不递归子目录。
- 加载时机：`LoadTranslations()` 中同步完成本地加载后才创建更新线程；更新线程下载完成后再次 `LoadTranslationFile(localPath)`。
- 再次调用 `LoadTranslations`（正常情况下不会）不会清空 `g_translations`，只是继续覆盖/累加（`long` 生命周期）。

### 5.3 JSON 解析与合并（`LoadTranslationFile`，`:488-515`）

```cpp
json j = json::parse(ifs);
for (auto& [category, content] : j.items()) {
    if (content.is_object()) {
        if (g_disabledCategories.count(category)) continue;
        for (auto& [key, val] : content.items())
            if (val.is_string() && !key.empty())
                g_translations[key] = val.get<std::string>();
    } else if (content.is_string() && !category.empty()) {
        g_translations[category] = content.get<std::string>();
    }
}
```

- 顶层必须是 JSON 对象；数组/标量顶层不会报错，只是没有任何 item 命中（`j.items()` 对非对象迭代为空或异常？nlohmann 的 `items()` 对非对象会抛 `type_error`，被 `catch (const json::exception&)` 捕获并记录 `Failed to parse`）。顶层对象内：
  - 值为**对象** → 分类格式；若类别在 `g_disabledCategories` 中，整类跳过；只取值为字符串且 key 非空的条目（数字/`null`/数组/嵌套对象值被忽略；空 key 被忽略）。
  - 值为**字符串** → legacy flat；key 非空即可（空 key 忽略）。
  - 其它类型的顶层值（数字、数组、`null`、`bool`）被静默忽略。
  - 分类格式与 flat 格式可**混在同一个文件**（逐顶层项判断）。
- 空字符串值会被存入 map（`""`），不是“删除”。
- 覆盖顺序：同一 map `g_translations[key] = value` 后写覆盖先写。C++ 的目录迭代顺序未定义 → 跨文件不确定；文件内 nlohmann 按 key 字典序迭代（分类格式外层类别、内层 key 都是字典序）→ 同一文件内同名 key 由字典序靠后的类别覆盖（若存在重复）。更新线程按 API 返回顺序逐个文件下载并 `LoadTranslationFile` 合并（同样后者覆盖前者）；下载/加载不会移除本地已有的键。
- 解析异常只捕获 `json::exception`（含 `parse_error`、`type_error` 等）；错误日志 `[i18n] Failed to parse <path>: <what>`；非 JSON 异常（`bad_alloc`、文件系统异常）未捕获。文件打不开直接返回（不记日志）。空文件/损坏文件 → 记录 parse 错误并跳过。加载过程持有 `g_translationsMutex`。
- 更新线程下载的是远程文件并**直接写入本地路径**，然后 `LoadTranslationFile`；即使内容损坏，本地的好文件也已被覆盖（见 §7）。

### 5.4 查找与空值/缺失语义

查找都是对 `std::unordered_map<std::string,std::string>` 的精确、区分大小写、整串匹配，加锁读取 `g_translationsMutex`。

| 情形 | `WriteText` 路径 | `0x4728F0` 菜单路径 |
| --- | --- | --- |
| key 不在表中（或 key 为空） | 非空 key 时记一次 `[WriteText] Missing translation`，调用原 `WriteText` 画原文 | 记一次 `[MenuText] Missing translation`（空 key 不记），回退 `wbuf`（格式化原文）入队 |
| key 存在，值为非空译文 | UTF-8→UTF-16，入 `PendingText`，**不调用原 `WriteText`** | UTF-8→UTF-16，入 `PendingMenuText`，不调用原函数 |
| key 存在，值为 `""` | **回退调用原 `WriteText` 画原文**（因为 `if (!translated.empty())` 为假）；**不记 missing**（因为已找到 key） | `MultiByteToWideChar("",-1)` 得到仅含 NUL 的宽串，`textToDraw.size()==1` 非空 → 不回退 `wbuf` → 压入空文本（绘制无字形，原行被吞掉，视觉为空白）；**不记 missing** |
| 译文 UTF-8 解码失败（WriteText） | `size<=0` → 落到原 `WriteText` 调用（没有 missing 日志） | `wsize<=0` → textToDraw 为空 → 回退 `wbuf`（这算“找到”，不记 missing） |
| 字体/设备在绘制阶段不可用 | 保留入队；`EndScene` 时无字体则跳过并清空（文字消失） | 同上，或 `EndScene` 未钩则永久滞留（见 R-06） |

- **缺翻译日志去重**：`static std::unordered_set<std::string> g_loggedMisses`，两个路径共用；`insert(key).second` 为真才记一次。进程生命周期内同一 key 只记一次，且前缀取决于第一次来自哪条路径。更新热重载后不会清空该集合。
- 以上为 C++ 原版语义；Rust 版保留回退/空值语义，但**有意不再输出 `[WriteText]`/`[MenuText] Missing translation` 日志**，`g_loggedMisses` 对应的 `logged_misses` 已删除：缺失 key 只记入当前语言的清单（见 §5.5/§5.6、PARITY D-41）。
- 备注：上表中 MenuText 空值语义按**精确复刻 A** 实现（Rust `translate_for` 对空值返回 `Some("")`，hooks 分路径处理）。
- 未命中时 `WriteText` 的原调用参数是原始 `ptxtText`（`std::string` 只用于查表；`text` 为空串时 `if (!text.empty())` 不成立，不记 missing，但仍查表，空 key 实际不会命中）。

### 5.5 Rust 对应

`src/translations.rs`（已按最终源码核对）：

- 公开项：`MISSING_TRANSLATION_PREFIX = "missing-translation."`、`missing_translation_file_name(language) -> Option<String>`、`is_missing_translation_report_name(name, suffix) -> bool`；`TranslationStore { map: HashMap<String,String>, disabled: BTreeSet<String>, missing: MissingReport }`；全局 `STORE: OnceLock<Mutex<TranslationStore>>`。公开函数：`init(disabled)`、`enable_missing_report(i18n_dir, language)`、`load_dir(dir, lang) -> usize`、`load_file(path) -> bool`、`translate_for(key) -> Option<String>`、`TranslationStore::{new, load_file, load_json_str, translate_for(key)}`。C++ `g_loggedMisses`/`TextSource` 的对应物已删除：`TextSource`、`TextSource::log_label`、`TranslationStore.logged_misses`、`MISSING_TRANSLATION_FILE` 均不存在，`translate_for` 不再接收 source。
- `init` 重置整表（map + disabled + `missing` 配置）；运行时只在 `plugin::initialize` 调一次，随后由 `enable_missing_report(&i18n_dir, &settings.language)` 启用按语言清单（§5.6）。`load_dir`/`load_file` 只合并、不清旧条目；`load_dir` 匹配普通文件（`is_file()`）且 `name.len() > suffix.len()`、`ends_with(suffix)`，并用 `is_missing_translation_report_name(&name, &suffix)` 排除**所有保留清单名**——任何以 `missing-translation.` 开头且以 `suffix`（如 `.zh.json`）结尾的名字（Unicode 小写不敏感），不再只比较当前语言的精确文件名；因此 `Language=foo.zh` 生成的 `missing-translation.foo.zh.json` 在切回 `Language=zh` 后也不会被加载。随后按 OS 文件名字节序**升序**排序后逐个 `load_file_global`。公开的 `load_file(path)` 另有兜底：若传入路径的文件名与当前活动清单文件名相同（Unicode 小写不敏感），直接返回 `false`，不读取、不改翻译表、不记日志；`load_dir` 与更新器已提前过滤保留清单名。
- 解析：`serde_json::from_str` 到 `Value`；去一个 UTF-8 BOM；**只接受顶层 `Value::Object`**，其它顶层类型返回 `Ok(0)`（行为差异 D-06）；对象值 → 分类（`disabled.contains(category)` 整类跳过；仅字符串子值且子 key 非空插入）；字符串值 → legacy flat（key 非空即插入，不受 disabled 影响）；其它顶层值忽略。`serde_json::Map` 默认 `BTreeMap`：类别/键按字典序访问（与 nlohmann `std::map` 一致）；同一对象内重复 key 后者胜；后写覆盖先写。
- 查找：命中（包括 `""`）→ `Some(clone)`，不算缺失；未命中 → key 非空时调用 `missing.record(key)` 记入当前语言清单（§5.6），返回 `None`；空 key 不入清单。**不写 `Missing translation` 日志**；清单未启用、语言非法或清单不可读写时，缺失 key 既不写盘也不写日志。`translate_for` 在持有 store 锁期间完成查找与清单记录/写入；只有清单读/解析/写失败时才在锁内调用 `log::write`（锁序 store→missing→log，log 不回调 store）。空值由 hooks 按“精确复刻 A”消费（见 §5.4）。
- 错误：`load_file` 读失败 → `[i18n] Failed to read {path}: {os error}`（新增）；非 UTF-8 或 JSON 语法错误 → `[i18n] Failed to parse {origin}: {err}`（`{err}` 是 serde/Utf8 文案，模板同源）；错误消息不含换行；解析失败在合并前返回，旧表不变；全局 `load_file` 先释放锁再写错误日志。`load_file_global` 在成功合并后调用 `prune_missing_report`。`load_dir` 返回各成功文件“接受条目数”之和（插入+覆盖都计，含空串；不含 disabled/非字符串/空 key）；目录不存在/不可读 → 0。
- 其余行为（含空值三态、BOM、覆盖顺序）与 C++ 等价；缺失处理为有意偏差——不再写缺失日志，改记入按语言清单（见 §5.6、PARITY P-90..P-104 与 §6 D-05..D-07、D-39、D-41）。

Rust 版运行时翻译目录为 `<root>/RBRi18n-rust`（旧 `<root>/RBRi18n` 不读取）。

`src/hooks.rs` 对翻译的消费见 §3.6 与 §10.2。

### 5.6 缺失翻译清单（Rust 新增，D-39；按语言分文件）

C++ 原版在命中失败时以 `g_loggedMisses` 去重写 `[WriteText]`/`[MenuText] Missing translation` 日志，不落盘清单。Rust 版**有意不再输出这两条缺失日志**（`TextSource`、`TextSource::log_label`、`TranslationStore.logged_misses`、`MISSING_TRANSLATION_FILE` 均已删除；`translate_for` 不再接收 source），改为把缺失 key 记录到按当前 `Language` 命名的独立清单 `<root>/RBRi18n-rust/missing-translation.<Language>.json`；原文回退与空值语义不变。

- **文件名与语言**：`MISSING_TRANSLATION_PREFIX = "missing-translation."`；`missing_translation_file_name(language) -> Option<String>` 生成 `missing-translation.{language}.json`（`zh` → `missing-translation.zh.json`、`zh-Hant` → `missing-translation.zh-Hant.json`）。空串、`.`/`..`、路径分隔符（`/`、`\`）、冒号、控制字符及 Windows 文件名非法字符（`< > " | ? *`）返回 `None`，此时清单被禁用（`configure_missing_report(None)`）：既不读/写文件，也不写缺失日志。`is_missing_translation_report_name(name, suffix)` 判断 `name` 是否以 `missing-translation.` 开头且以 `suffix`（如 `.zh.json`）结尾（Unicode 小写不敏感），不再只比较当前语言的精确文件名；因此 `Language=foo.zh` 生成的 `missing-translation.foo.zh.json` 在切回 `Language=zh` 后也视为保留清单名，不会被加载或下载。每种语言一个独立清单，互不混用；不再有共享单文件，切换语言也无需处理/备份其它语言的清单。
- **文件格式与维护流程**：UTF-8（可带 BOM，写回无 BOM）、2 空格美化、LF 结尾的顶层 JSON 对象，按 key 字典序排序（`BTreeMap`）；未翻译条目值为空字符串 `""`，已手工填写的非空译文保持为字符串、重写时保留；同一语言清单里的旧版 `null` 读入为 `""` 并在写回时迁移。也接受分类格式的清单（`{"category":{"key":""|"text"}}`，旧 `null` 同样迁移），读入后扁平化；空 key、非对象根、字符串/旧 `null`/分类对象以外类型均视为解析失败（不覆盖原文件）。它是“待翻译清单”，**不是翻译源**：`load_dir` 显式跳过所有保留清单名，更新器也跳过（见下）；清单中的非空手填值保存但**不生效**，只有合并进会被加载的翻译文件后才成为译文。维护时先关闭游戏，把 `""` 换成译文，将这些条目**合并**进当前语言的翻译文件；建议使用单独的自定义覆盖文件 `User.<Language>.json`（如 `User.zh.json`；该文件名排在 `Translation.<Language>.json` 之后，可覆盖同名 key），因为自动更新会覆盖同名 `Translation.*.json`；**不要**用 `missing-translation.` 前缀命名自定义翻译文件（任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的名称都保留给生成的清单且被明确排除加载）。翻译文件中的 `""` 按现有查找语义视为已提供译文，因此不要把仍含未翻译 `""` 占位的清单直接作为翻译文件加载：只合并/另存已翻译的非空条目，或等全部翻译完成后再使用整份清单。若副本已存在必须合并而非用新清单覆盖，否则旧的自定义译文丢失。旧版共享 `missing-translation.json` 不再读取或写入、不自动迁移；需手工改名/复制到对应语言的 `missing-translation.<Language>.json`（或把已翻译条目合并进翻译文件）。旧文档曾把 `missing-translation.<Language>.json` 当作手工自定义翻译文件；若已有此类文件（或任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的手工文件），升级时需改名为 `User.<Language>.json`（或合并其条目），否则该文件现在会被当作保留清单跳过加载。
- **状态**：`MissingReport { path: Option<PathBuf>, entries: BTreeMap<String, String>, writable: bool }`，由 `TranslationStore.missing` 持有；`path == None` 表示未启用/语言非法。`writable` 在启用时初始为 `path.is_some()`，读/解析失败后置 `false`。`""` 表示未翻译占位，非空字符串表示维护者已填的译文（或历史数据），重写时保留；不做翻译合并、不刷新占位为英文原文，也不作为查找来源。
- **启用**：`plugin::initialize` 在 `translations::load_dir` 之后、`updater::spawn_update`/`hooks::install` 之前调用 `translations::enable_missing_report(&i18n_dir, &settings.language)` → `missing_translation_file_name(language)` → `store.configure_missing_report(path.as_deref())` → `MissingReport::configure`。读取该语言已有清单（不存在视为空）→ 按当前 `map` 清理已翻译 key（含空串译文）→ 有清理或检测到旧 `null` 时写回；配置时先清空旧条目，不沿用上一次配置。语言非法时 `path=None`，清空并禁用。因此已翻译 key 在启动时立即消失；若清单此前为空/不存在且本次无缺失，不会主动创建空文件。
- **记录**：`translate_for` 未命中且 key 非空时调用 `missing.record(key)`（不再有 `logged_misses` 去重集合，也不写 `Missing translation` 日志）；key 为空、清单未启用、语言非法或 `writable == false` 时直接跳过，**既不写文件也不写缺失日志**；已在清单中的 key 不重写（保留其值）。新增 key 以空串插入并立即持久化；清单跨多次运行保留尚未翻译的 key，因此旧会话的待翻译项不会因本次未遇到而丢失。
- **不作为翻译加载 / 更新器跳过**：清单文件名虽匹配 `*.<Language>.json`，但任何以 `missing-translation.` 开头且以 `.<Language>.json` 结尾的保留清单名都视为生成清单：`load_dir` 收集候选时以 `is_missing_translation_report_name(&name, &suffix)` 排除；`updater::parse_remote_entries` 在 `name` 与 `download_url` 末段两处都做同一排除（Unicode 小写不敏感），且 `is_safe_filename` 拒绝以 `.` 或空格结尾的 URL 文件名（Windows 会剥离尾随点/空格，可能别名覆盖 `missing-translation.zh.json.` 这类受保护名称）；`load_file(path)` 另有兜底：传入当前活动清单路径（按文件名 Unicode 小写不敏感比较）时直接返回 `false`，不读取、不改翻译表、不记日志。因此自动更新不会下载、替换或覆盖任何保留清单，只加载/更新其它 `*.<Language>.json`。`MissingReport` 中的非空手填值不会被查找命中，直到维护者把它合并进翻译文件。
- **热重载清理**：`load_file_global` 每次 `store.load_file` 成功（启动加载时清单尚未启用，通常无操作；自动更新替换文件或手动 `load_file` 时生效）后调用 `prune_missing_report`，按当前 `map` 移除新解析的 key；若有移除则写回（全部解决时写 `{}`，不删除文件）。这保证自动更新补上的翻译不会继续留在清单里；由于清单不是翻译源，对清单自身的编辑不会触发清理，需合并进翻译文件后经启动/热重载才清理对应 key。
- **持久化**：`MissingReport::persist` 序列化 `BTreeMap<String, String>`（未翻译为 `""`、已填为字符串）→ 写同目录 PID 限定临时文件 `missing-translation.<Language>.json.<pid>.tmp` → `std::fs::rename` 原子替换。写/序列化/重命名失败 → 删除临时文件并记 `[i18n] Failed to write missing translation file {path}: {err}`；内存条目保留，后续新缺失写入或清理时重试（若之后没有任何新缺失/清理/重启，失败那次的新 key 仅留在内存；不会改写成缺失日志）。清单文件名随语言而定；清单由 store 锁串行化写入。工作区 `.gitignore` 已新增 `/RBRi18n-rust/missing-translation.*.json` 与 `/RBRi18n-rust/missing-translation.*.json.*.tmp`（旧的单文件忽略项仍保留，无害）。
- **读取/解析失败**：`configure` 对非 `NotFound` 读错误记 `[i18n] Failed to read missing translation file {path}: {os error}`；非 UTF-8、JSON 语法错误或结构不受支持（非对象根、空 key、条目值不是字符串/旧 `null`/分类对象、分类内值不是字符串/旧 `null`）记 `[i18n] Failed to parse missing translation file {path}: {err}`（解析前剥一个 UTF-8 BOM）。两类错误均把 `writable=false`，**本次运行不覆盖/不重写原文件**（保留手工编辑内容），`None` 回退照常，但缺失 key 既不写入也不记日志；修复文件后重启即可恢复写入。旧 `null` 读入为 `""`；启动时检测到旧 `null` 或清理了已翻译项就写回新格式。key 是否已翻译仍由当前 `map` 决定（`map` 中存在该 key，包括空串值，即从清单移除）。
- **并发/锁**：清单读写均在 `STORE` 互斥锁内（`translate_for`、`enable_missing_report`、`load_file_global` 的清理），不存在独立清单锁；在 store 锁内仅在清单读/写失败时调用 `log::write`（锁序 store→log）。写盘在游戏线程首次命中新缺失时同步发生（每次新 key 一次原子重写），期间阻塞其他查找与更新线程；通常规模很小，但大量新缺失时可能带来 I/O 抖动，当前未做后台队列/合并/退避（保持实现简单、进程存活期间不丢内存状态）。
- **维护注意/已知取舍**：运行期间不重读外部编辑的清单；README 要求先关闭游戏再编辑，否则下一次新缺失触发的重写会用启动时的内存快照覆盖手改内容。菜单 key 是格式化后的文本，可能含时间、车手名等动态内容并作为一次性条目进入清单；可按需删除，删除整份清单会重置该语言的待翻译项；当前不做动态 key 识别/过滤。清单按语言独立、互不混用，切换语言无需备份/处理。翻译文件中的 `""` 按现有查找语义视为已提供译文，因此把仍含 `""` 占位的清单直接作为翻译文件加载时，未翻译项会被当成“已提供”（`WriteText` 回退英文、菜单路径可能空白）并从清单清理；只合并已翻译非空条目或等全部完成。副本文件若被新清单整体覆盖，旧自定义译文丢失，必须合并；自定义覆盖文件应使用 `User.<Language>.json`。
- **文档**：中英文 README 配置节说明按语言的清单路径 `<root>/RBRi18n-rust/missing-translation.<Language>.json`、缺失日志已移除、清单不是翻译源且任何以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的保留清单名不会被加载/自动更新覆盖、`load_file` 对活动清单兜底、更新器拒绝尾随点/空格文件名、维护流程（关闭游戏、改 `""`、合并进 `User.<Language>.json` 等翻译文件、`null` 迁移、仅合并已翻译非空条目、合并而非覆盖、每语言独立无需备份、旧共享文件不自动迁移、旧手工同名文件改名、动态文本、异常清单不覆盖、非空值保留但不生效、翻译后自动清理）；PARITY P-104、D-39/D-41、§5 日志表与 §7 第 14 条记录。

---

## 6. 渲染子系统

### 6.1 字体创建、字号与 DPI

`HookIRBRGameWriteText`（`HackMenuText.cpp:382-402`、`:432-439`）：

```cpp
const int baseFontHeights[FONT_HEADING+1] = { g_fontSizeSmall, g_fontSizeBig, g_fontSizeDebug, g_fontSizeHeading };
float fontScale = GetFontScale();
for i in 0..3:
    int scaledHeight = max(8, (int)(baseFontHeights[i] * fontScale + 0.5f));
    g_pChineseFonts[i] = new CD3DFont(g_fontFamily.c_str(), scaledHeight, 0L);
    g_pChineseFonts[i]->InitDeviceObjects(g_pRBRIDirect3DDevice9);
    g_pChineseFonts[i]->RestoreDeviceObjects();
// 菜单字体同理：
int scaledMenuHeight = max(8, (int)(g_fontSizeMenu * fontScale + 0.5f));
g_pMenuTextFont = new CD3DFont(g_fontFamily.c_str(), scaledMenuHeight, 0L);
```

```cpp
static float GetFontScale() {
    float scale = (float)g_rectRBRWndClient.bottom / 480.0f;
    HDC hdc = GetDC(nullptr);
    if (hdc) {
        scale /= (GetDeviceCaps(hdc, LOGPIXELSY) / 96.0f);
        ReleaseDC(nullptr, hdc);
    }
    return scale;
}
```

- 基准字号是配置的“点值级”整数（7/8/6/8/8），先乘 `fontScale`、四舍五入（`+0.5` 截断）、下限 8，得到传入 `CD3DFont`/`SharedFont` 的 `m_height`。
- `SharedFont::Initialize` 再把它当“点”转成 GDI 像素高：`nHeight = -MulDiv(m_height, LOGPIXELSY, 72)`，并用 `CreateFontW(..., FW_NORMAL/FW_BOLD, ... ANTIALIASED_QUALITY, VARIABLE_PITCH, fontName)`。`flags` 的 bit0/bit1 是粗体/斜体；插件固定传 `0`（不粗不斜）。`D3DFONT_ZENABLE` 等不参与 `CreateFontW`。
- `GetFontScale` 同时除以 `GetDeviceCaps(GetDC(NULL), LOGPIXELSY)/96`。设计意图是抵消 Windows DPI 缩放；但 `GetClientRect` 在高 DPI 下是物理像素还是虚拟化像素取决于 RBR 进程的 DPI 感知模式与兼容性设置，`GetDeviceCaps` 取的是屏幕 DC 的 DPI，因此实际效果依赖运行环境（未在真机多 DPI 下验证，列为“未验证”）。
- 设备为空时完全不创建字体；创建失败不检查（R-21）。
- 字体生命期：随插件初始化创建，随 `UnhookIRBRGameWriteText`/析构销毁；没有设备 Reset 后的重建逻辑。
- 字体对象是 4 个 `EFonts` + 1 个菜单字体 = 5 个 `CD3DFont`；`SharedFont` 按 `(fontName, height, flags)` 去重，所以同高度的字体（默认 big/heading/menu 都是 8→同一高度）共享字形贴图缓存，但各自拥有 VB/状态块。

### 6.2 `SharedFont`：GDI 字形 → `A4R4G4B4` 贴图

`DirectX/D3D9Font/SharedFont.h/.cpp`（文件头注明取自 `DX9-Overlay-API`，LGPL v3）：

- 构造时 `Initialize()`：`CreateCompatibleDC(NULL)` → `CreateFontW`（见上）；分配并清零 `m_textures[USHRT_MAX]`（65535 个 `LPDIRECT3DTEXTURE9`）与 `m_textureSize[USHRT_MAX]`；引用计数 `m_referenceCount = 0`。
- 静态 `CD3DFont::sharedFonts` 是 `vector<shared_ptr<SharedFont>>`；`GetFont` 线性查找 `Compare(fontName,height,flags)`，命中复用并 `AddReference()`，否则新建（构造后再 `AddReference`）；`ReleaseFont` 找到后 `RemoveReference()`，返回 true 时从 vector 删除，`shared_ptr` 析构触发 `Cleanup()`。
- `GetCharacterTexture(device, index)`（`SharedFont.cpp:85-177`）惰性生成某个 UTF-16 码元的贴图：
  1. `CreateCompatibleDC` + `SelectObject(m_font)`；文字色白、背景黑、`TA_TOP`；
  2. `GetTextExtentPoint32W(hDC, str, 1, &size)` 取单字尺寸，存 `m_textureSize[index]`；
  3. 建 32bpp top-down DIBSection（尺寸 = `size.cx × size.cy`），`SelectObject` 选中位图；
  4. `ExtTextOutW(hDC, 0, 0, ETO_OPAQUE, NULL, str, 1, NULL)` 把字画上去（白字黑底，GDI 抗锯齿灰度在低字节）；
  5. `device->CreateTexture(size.cx, size.cy, 1, 0, D3DFMT_A4R4G4B4, D3DPOOL_MANAGED, &m_textures[index], NULL)`；
  6. `LockRect` 逐像素取 GDI 位图低字节 `>>4` 作为 4bit alpha；有 alpha 写 `(a << 12) | 0x0fff`（RGB 全 1，alpha 在最高 4 位），无 alpha 写 `0x0000`；`UnlockRect`；
  7. 释放临时位图/DC。
- 若 `CreateTexture` 失败：清理位图/DC 并返回 `nullptr`，`m_textures[index]` 保持空，下次重试。
- 一个字形一张纹理，按需缓存、永不回收（直到 `SharedFont` 销毁时统一 `Release`）。`GetCharacterSize` 会先 `GetCharacterTexture`（触发创建）再返回缓存尺寸。
- 缺陷：`Cleanup()` 写反了 `if (m_font == NULL) { DeleteObject(m_font); }` → **HFONT 永远不释放**（R-01）；`m_textures`/`m_textureSize` 用 `USHRT_MAX` 大小数组（每个字体约 1 MB 常驻），且 `index` 上限 `0xFFFF` 时越界 1 项（R-02）；零尺寸字形（如控制字符/不可见字符，`size.cx` 或 `cy` 为 0）仍尝试 `CreateDIBSection`/`CreateTexture`，失败路径与 `SelectObject(hDC, NULL)` 行为未处理（R-07）；GDI 的 `ExtTextOutW` 对组合字符/代理对逐 UTF-16 码元处理，非 BMP 字符不支持（R-18）。
- 全部纹理是 `D3DPOOL_MANAGED`，设备 Reset 后 D3D9 会自动恢复其内容，但字形创建依赖的 `m_pd3dDevice` 与 VB/状态块不在其管理范围；`CD3DFont` 未处理 Reset（R-03）。

### 6.3 `CD3DFont`：状态块、顶点缓冲与逐字绘制

`DirectX/D3D9Font/D3DFont.h/.cpp`（注释称基于 DX9 SDK 的 `CD3DFont`，改为仅 2D）：

- 顶点格式（`D3DFONT_FONT2DVERTEX = D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1`）：

  ```cpp
  struct FONT2DVERTEX { D3DXVECTOR4 p; DWORD color; FLOAT tu, tv; };  // 28 字节
  ```

  `p` 是屏幕空间 `(x, y, z, w)`，绘制用 `(sx-0.5, sy-0.5, 0.9, 1.0)`；`color` 为 ARGB；`tu/tv` 为 0/1 四个角。
- 常量 `MAX_NUM_VERTICES = 50*6 = 300`（`D3DFont.cpp:47`）；`RestoreDeviceObjects` 创建 `CreateVertexBuffer(300 * sizeof(FONT2DVERTEX), D3DUSAGE_WRITEONLY|D3DUSAGE_DYNAMIC, 0, D3DPOOL_DEFAULT)`，并用 `BeginStateBlock`/`EndStateBlock` 录两个状态块：
  - `m_pStateBlockSaved`（录制时设备当前状态，之后 `DrawText` 里 `Capture()` 把调用前的状态存入它，最后 `Apply()` 恢复）；
  - `m_pStateBlockDrawText`（录制的“文本绘制状态”）：`ZENABLE=FALSE`（flags 无 `D3DFONT_ZENABLE`）、`ALPHABLENDENABLE=TRUE`、`SRCBLEND=SRCALPHA`、`DESTBLEND=INVSRCALPHA`、`ALPHATESTENABLE=TRUE`、`ALPHAREF=0x08`、`ALPHAFUNC=GREATEREQUAL`、`FILLMODE=SOLID`、`CULLMODE=CCW`、`STENCILENABLE=FALSE`、`CLIPPING=TRUE`、`CLIPPLANEENABLE=FALSE`、`VERTEXBLEND=DISABLE`、`INDEXEDVERTEXBLENDENABLE=FALSE`、`FOGENABLE=FALSE`、`COLORWRITEENABLE=RGBA`；Stage0 `COLOROP=MODULATE`、`COLORARG1=TEXTURE`、`COLORARG2=DIFFUSE`、`ALPHAOP=MODULATE`、`ALPHAARG1=TEXTURE`、`ALPHAARG2=DIFFUSE`、`TEXCOORDINDEX=0`、`TEXTURETRANSFORMFLAGS=DISABLE`；Stage1 关闭；采样器 `MIN/MAG=POINT`、`MIP=NONE`。
  - `InvalidateDeviceObjects` 释放 VB 与两个状态块（可由全局 `g_bD3DFontReleaseStateBlocks` 关闭释放——这是为 Pacenote 插件共存留下的开关；本插件里始终为默认 `TRUE`）；`DeleteDeviceObjects` 释放 `m_font` 引用、清设备指针；析构调用两者。
- `DrawText(int _sx, int _sy, DWORD dwColor, const WCHAR* strText, DWORD dwFlags=0)`（`:392-568`）：
  1. 参数检查（设备/字符串/字体为空 → `E_FAIL`）；
  2. `m_pStateBlockSaved->Capture()`；`m_pStateBlockDrawText->Apply()`；`SetFVF`、`SetPixelShader(NULL)`、`SetStreamSource(0, m_pVB, 0, sizeof(vertex))`；若 `D3DFONT_FILTERED` 则采样器改 LINEAR；
  3. `m_pVB->Lock(0, 0, &vertices, D3DLOCK_DISCARD)`；`startX=sx`、`endX=sx`、`customColor=dwColor`；
  4. 逐 `wchar_t` 扫描：
     - `{...}` 颜色标签解析：从 `{` 后读 1..8 个十六进制字符直到 `}`；合法则 `swscanf_s(L"%X", &customColor)` 并用**入口颜色 `dwColor` 的 alpha**（`customColor |= (dwColor >> 24) << 24`）覆盖低 24 位，`i=endIndex` 跳过标签；不合法按普通字符继续（`{` 会被当作字形绘制）；**标签检测/跳过与 `dwFlags` 无关**，但颜色是否生效取决于 `D3DFONT_COLORTABLE`（见下）。
     - `\n`：`sx = startX; sy += spaceSize.cy;`；
     - `c < 0 || c > USHRT_MAX` 跳过（MSVC `wchar_t` 为无符号 16 位，这两个条件恒假；`0xFFFF` 实际会越界，见 R-02）；
     - 取字形纹理（失败 → 直接 `return E_FAIL`，此时 VB 仍处于 Lock、保存状态未恢复，R-10）；取字形尺寸 `w,h`；
     - 非空格：若 `dwFlags & D3DFONT_COLORTABLE` 则 `dwColor = customColor`；写入 4 个顶点（两个三角形构成四边形，`DrawPrimitive(D3DPT_TRIANGLEFAN, i*4, 2)` 按每 4 顶点一个 fan 画）；`textures.push_back(characterTexture)`；`trianglesCount += 2`；
     - 批量刷新条件：`if (trianglesCount >= MAX_NUM_VERTICES - 6)`（即 `>= 294`）→ `Unlock`；对 `textures` 中每个字形 `SetTexture` → `DrawPrimitive(TRIANGLEFAN, i*4, 2)` → `SetTexture(NULL)`；`vertices=NULL; Lock(DISCARD)`；`textures.clear(); trianglesCount=0`；
     - `sx += w`；`if (sx > endX) endX = sx`；
  5. 循环后 `Unlock`；若 `trianglesCount > 0`：可选 `D3DFONT_CLEARTARGET`（`Clear` 一块 `[sx,sy,endX,sy+space.cy]` 的黑色区域），然后逐字形 `SetTexture`→`DrawPrimitive`→`SetTexture(NULL)`；
  6. `m_pStateBlockSaved->Apply()` 恢复；返回 `S_OK`。
- **批量刷新缺陷（R-02）**：`trianglesCount` 单位是三角形（每字 +2），每次写入 4 个顶点，但条件拿它和 294（顶点数）比较。实际第 147 个非空字形写入后（588 个顶点）才触发刷新，早已越过 300 顶点容量 → 覆盖 `m_pVB` 之外的内存（每字 28 字节 × 约 288 个顶点 ≈ 8 KB 溢出）。长字符串（>146 个非空字符）才会触发。正确条件应按顶点/四边形数：300 顶点 / 4 = 75 个四边形/批（或按原意 50 个四边形/批）。
- **颜色标签的实际效果**：插件调用 `DrawText(drawX, drawY, color, text)` 都是默认 `dwFlags=0`，没有 `D3DFONT_COLORTABLE`，因此 `{RRGGBB}` 标记会被**剥掉且不改变颜色**（保持 `pt.color`）。要启用颜色标签需传 `D3DFONT_COLORTABLE`；源插件未传。`GetTextExtent` 同样跳过合法标签，所以宽度计算与“标签被剥掉”的绘制一致。Rust 版保留同一行为：`Font::new` 传入的 `flags`（插件恒为 0）同时承载渲染位；`flags=0` 时标签被解析/跳过但不改颜色（见 §6.4）。
- 空格：不写顶点/不推纹理，只推进 `sx += w`；`\n` 重置到 `startX`。`GetTextExtent` 对空格累加 `spaceSize.cx`，与绘制一致。
- `GetTextExtent(strText, pSize)`（`:288-371`）：`rowHeight = spaceSize.cy`；`height = rowHeight`；`width=0`；逐字符：合法 `{...}` 跳过；`\n` → `rowWidth=0; height += rowHeight; continue`；否则 `rowWidth += characterSize.cx; width=max(width,rowWidth)`；最后 `cx=(int)width, cy=(int)height`。空串 → `(0, rowHeight)`。`GetTextHeight()` 未被插件使用（缓存 `"X"` 高度 −4）。
- `DrawText(..., const CHAR* ...)` 重载用 `_ToWString`（`mbstowcs_s`，依赖 C locale/ACP）转换；插件只用 `WCHAR*` 版本，此重载不参与。
- 可重入/线程：CD3DFont 假定只在渲染线程（`EndScene`）使用；`pending` 队列也只在游戏线程入队/出队。

### 6.4 Rust 对应

`src/font.rs`（已按最终源码核对）与 `src/state.rs`、`src/hooks.rs` 的调用配合：

- **数据与缓存**：`Font2DVertex { p:[f32;4], color:u32, tu:f32, tv:f32 }`（`#[repr(C)]`，28 字节；编译期检查 size 与 FVF `0x144`）；`SharedFont { font_name:String, height:u32, flags:u32, font:Option<HFONT>, glyphs:RefCell<HashMap<u16, Glyph>> }`；`Glyph { size:(i32,i32), texture:Option<IDirect3DTexture9> }`；`SHARED_FONTS: OnceLock<Mutex<Vec<Weak<SharedFont>>>>`，键 `(font_name,height,flags)`，每次查表先清理 dead weak；命中 `Arc::clone`，否则新建并 push `Weak`。最后一个 `Font` 释放后 `SharedFont::drop`：先清纹理（释放 `IDirect3DTexture9`）再 `DeleteObject(HFONT)`。
- **GDI 字体**：`create_gdi_font` 用临时 `CreateCompatibleDC` 查 `LOGPIXELSY`（失败回退 96），`-MulDiv(height,dpi,72)`（自实现 `mul_div`：i64 中间值、四舍五入、0.5 远离零、除 0 → -1），`FW_BOLD`/`FW_NORMAL`（`flags&1`）、italic（`flags&2`）、`ANTIALIASED_QUALITY`、`VARIABLE_PITCH`；`CreateFontW` 的 face name 为 UTF-16 + NUL；查完即 `DeleteDC`。
- **字形生成**：`create_glyph`：`CreateCompatibleDC` → `GdiSelectionGuard` 选入 HFONT → `MM_TEXT`、白字 `0x00FFFFFF`、黑底、`TA_TOP` → `GetTextExtentPoint32W` → `cx<=0||cy<=0` 时返回空 `Glyph{size,texture:None}`（不建 0×0 纹理）→ 否则 `cx×cy` top-down 32bpp `CreateDIBSection` → `SelectObject` → `ExtTextOutW(hdc,0,0,ETO_OPAQUE,None,ch,1,None)` → `CreateTexture(cx,cy,1,0,D3DFMT_A4R4G4B4,D3DPOOL_MANAGED)` → `LockRect(0,&lr,None,0)` 按 `Pitch` 逐行写 u16：`alpha=((pixel&0xff)>>4)`，`alpha>0` → `(alpha<<12)|0x0fff`，否则 `0` → `UnlockRect(0)`。guard 析构时选回旧位图 → `DeleteObject(HBITMAP)` → 选回旧字体 → `DeleteDC`；任何失败路径都清理并返回 `Err(())`。
- **状态块/VB**：`restore_device_objects` 创建 `CreateVertexBuffer(300*28, WRITEONLY|DYNAMIC, 0, DEFAULT)`，随后按原顺序各录一块（先 saved 后 draw_text），状态列表与 C++ 完全相同（`record_text_states`）；`BeginStateBlock/EndStateBlock` 失败时释放已建对象并返回 false；重复调用先 invalidate。`invalidate_device_objects` 返回 `()`，释放 VB/两个状态块（幂等）。
- **绘制**：`draw_text(&mut self, x, y, color, &[u16]) -> bool`：`device`/`shared_font`/VB/状态块缺失 → false；先取空格字形 `cy` 作行高；`flags` 含 `D3DFONT_CLEARTARGET` 时先按纯逻辑布局预计算 `D3DRECT{x,y,x+width,y+height}`；`saved.Capture()`（失败 false）→ `SavedStateGuard` → `draw_state.Apply()` → `SetFVF(0x144)` → `SetPixelShader(None)` → `SetStreamSource(0,vb,0,28)` → （FILTERED 时）LINEAR → Lock → `VbLockGuard`；编码与 C++ 同（标签、换行、空格、NUL 截断；`draw_color` 仅在 `flags & D3DFONT_COLORTABLE` 时取 `custom_color`；`custom_color = value | ((color>>24)<<24)`；`{}` 不改色）；每个非空正尺寸字形写 4 顶点（`left=sx-0.5, top=sy-0.5, right=left+w, bottom=top+cy`，z=0.9、w=1.0，UV (0,0)/(1,0)/(1,1)/(0,1)）；写前若 `vertex_count+4 > 300` → Unlock → `draw_texture_batch`（逐纹理 `SetTexture`→`DrawPrimitive(TRIANGLEFAN,i*4,2)`→`SetTexture(None)`）→ 清 `textures` → `Lock(DISCARD)`；循环后 Unlock + 剩余批；随后 `SavedStateGuard` 恢复状态；返回 `ok`。每个被绘制字形持有 `Arc`/COM 纹理的 AddRef 克隆，批清空时释放。
- **度量**：`get_text_extent(&mut self, &[u16]) -> Option<(i32,i32)>`：先取空格 `cy` 为 `row_height`，`layout_metrics_with`（标签跳过；`\n` 重置行宽并加行高；其余含空格累加 `cx`；浮点累加后 `as i32` 截断）；NUL 截断；无设备/字体/字形失败返回 `None`。`get_text_height`（缓存 `"X"` 高度−4，失败 16）保留但插件未用；`is_font_identical`/`device` 同为 parity API。
- **颜色标签纯函数**：`parse_color_tag`（ASCII hex 0-9/A-F/a-f、最多 8 位、必须 `}` 结尾；否则 `{` 按字面；`{}` 合法无值）、`token_at`、`resolve_color_tag`。
- **与 C++ 的差异**：见 PARITY P-130..P-154、D-24..D-28；未实现设备 Reset/丢失重建（`invalidate`/`restore` 仅供显式调用；插件无 Reset 钩子）；`g_bD3DFontReleaseStateBlocks` 开关未移植（始终释放，= C++ 默认）；非 BMP 仍逐 UTF-16 码元；`flags` 与 `new` 共用（无 per-call flags；项目恒 0）；`DrawText(CHAR*)` 重载不移植；`MulDiv` 自实现（未启用 Win32_System_WindowsProgramming）。

---

## 7. 自动更新

### 7.1 流程（`HackMenuText.cpp:532-606`、`:663-667`）

1. `LoadTranslations` 在本地文件加载完、钩子安装前，分配 `FetchCtx{ "geekerlw/RBRi18n", lang, i18nDir }` 并 `CreateThread(FetchTranslationsThread, ctx, 0, ...)`；`CloseHandle` 立即关闭句柄（**detach**，无 join）；创建失败则 `delete ctx`。
2. 线程先 `Sleep(5000)` 等游戏启动稳定。
3. 构造 `apiUrl = "https://api.github.com/repos/geekerlw/RBRi18n/contents/RBRi18n?ref=main"`。
4. `URLDownloadToFileA(nullptr, apiUrl, <i18nDir>/_api_response.tmp, 0, nullptr)`；失败 → 记 `[i18n] Failed to fetch file list from <apiUrl>` 并返回 1。
5. 读临时文件，`json::parse`；要求顶层为数组；对每项取 `name`、`download_url`；只保留 `name` 以 `"." + lang + ".json"` 结尾且 `name.size() > suffix.size()` 的项；`download_url` 非空才收集。解析异常被 `catch (...)` 静默吞掉。之后删除 `_api_response.tmp`。
6. 若列表为空 → 记 `[i18n] No translation files found on remote` 并返回 0（注意：此时**不会**下载任何东西；如果语言没有对应远程文件，静默保留本地缓存）。
7. 对每个 URL：`filename = url.substr(url.rfind('/') + 1)`（无 `/` 时 `npos+1==0` → 整个 URL 当文件名，极端）；`localPath = i18nDir/filename`；`URLDownloadToFileA(nullptr, url, localPath, 0, nullptr)` 成功 → `LoadTranslationFile(localPath)` 并 `updated++`；失败 → 记 `[i18n] Failed to download <url>`。
8. 记 `[i18n] Update: <updated> file(s) refreshed`——实际文案为 `[i18n] Remote update: %d file(s) refreshed`。
9. 线程返回 0；退出。仓库名/分支硬编码，不读配置。

### 7.2 关键问题

- **GitHub API 需要 User-Agent**：`URLDownloadToFileA` 不设置 GitHub 要求的 `User-Agent`，`api.github.com` 通常返回 403；Rust 改用 WinHTTP 并设置 `User-Agent: RBRi18n-rust/1.1.1`，使自动更新在 GitHub 上实际可用（有意改进，R-17）。
- **下载直接覆盖本地文件，先写后验**：远程文件先被 `URLDownloadToFileA` 覆盖到最终路径，再解析；若远程是错误页/截断/非法 JSON，本地缓存被破坏，下次启动解析失败 → 翻译丢失。Rust 改为两阶段暂存：先把全部匹配文件下载并 JSON 校验到内存（单响应 16 MiB、单源累计 64 MiB），全部成功后才逐文件写同目录临时文件并原子 rename，下载/校验失败保留旧文件；失败源整批回退 Gitee（§7.3）。
- **无超时/取消/重试**：WinInet 默认超时可能很长；线程 detach。DLL 卸载时线程可能仍在 `Sleep(5000)` 或网络调用中，`DllMain(PROCESS_DETACH)` 已 `MH_Uninitialize`，随后代码页被卸载 → 访问冲突/崩溃（R-04）。Rust 增加了 WinHTTP 超时、panic 捕获与日志，并可用 `AutoUpdate=false` 或 `RBR_I18N_RUST_DISABLE_UPDATE=1|true` 不启动线程；但未禁用时线程**仍是 detached**（无 join/取消），残余风险未根除（§7.3、PARITY §7.5）。
- **无节流**：每次启动一次 API 请求（未认证限 60 次/小时/IP）；失败不重试；无 ETag/条件请求。Rust 版主源失败时会再请求一次 Gitee 列表，同样无 ETag/条件请求、无同一源内重试。
- **临时文件**：`_api_response.tmp` 固定名，多实例/异常退出可能残留；不作为翻译加载（后缀不匹配）。
- **重载只合并不移除**：上游删除的键仍留在内存；旧表不清理；但更新成功后 `LoadTranslationFile` 会覆盖同名键并应用 `DisableCategories`。
- **无下载完整性校验**（无哈希/签名）；C++ 内容来自 GitHub HTTPS，Rust 版来自 GitHub 主源/Gitee 镜像的 HTTPS，同样无哈希/签名校验。
- **线程与日志/翻译表**：`FormatLog` 线程安全；`LoadTranslationFile` 持 `g_translationsMutex`；`g_loggedMisses` 不被更新线程访问；无数据竞争在 map 上，但线程生命周期是主要风险。

### 7.3 Rust 对应

`src/updater.rs`（已按含 GitHub 主源 → Gitee 镜像回退的最终源码核对），相关配置见 `src/config.rs`，调用点见 `src/plugin.rs`：

- **数据源与常量**：`GITHUB_REPO="XCLHove/RBRi18n-rust"`、`GITEE_REPO="xclhove/RBRi18n-rust"`、`GITHUB_API_BASE="https://api.github.com"`、`GITEE_API_BASE="https://gitee.com/api/v5"`、`TRANSLATIONS_DIR="RBRi18n-rust"`、`UPDATE_REF="main"`、`STARTUP_DELAY=5s`、`USER_AGENT="RBRi18n-rust/1.1.1"`、`UPDATE_THREAD_NAME="RBRi18n-rust-Update"`、`DISABLE_UPDATE_ENV="RBR_I18N_RUST_DISABLE_UPDATE"`；`MAX_RESPONSE_BYTES=16 MiB`、`MAX_STAGED_BYTES=64 MiB`（私有）。`UpdateSource { name, repo, api_base, raw_base: Option<String> }`（`github()`/`gitee()`/`api_url()`/`download_url()`）；`UpdateContext { sources, language, i18n_dir, delay }`，`production(language, i18n_dir)` 为 `[github(), gitee()]` + `STARTUP_DELAY` + `raw_base=None`。`api_url()` 为 `{api_base}/repos/{repo}/contents/{TRANSLATIONS_DIR}?ref={UPDATE_REF}`：GitHub `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`；Gitee 镜像 `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`。`raw_base=Some(base)` 仅用于本地/自定义镜像，把下载 URL 改为 `{base}/{filename}`；生产为 `None`，使用 API 返回的 `download_url`。旧 `REPO`、`DEFAULT_API_BASE`、`download_and_replace`、`FileUpdateError` 已移除。上游 `geekerlw/RBRi18n` 仅保留在 C++ 历史分析中，不是 Rust 的更新源。
- **启动/线程**：`plugin::initialize` 在本地 `translations::load_dir` 之后调用 `spawn_update(settings.language.clone(), i18n_dir.clone(), settings.auto_update)`。`spawn_update(language, i18n_dir, auto_update)` 先检查 `!auto_update` → 写 `[i18n] Auto-update disabled by configuration` 并直接返回；再检查 `updates_disabled()`（`RBR_I18N_RUST_DISABLE_UPDATE` 值为 `1` 或 ASCII 大小写不敏感 `true`，去首尾空白）→ 写 `[i18n] Auto-update disabled by RBR_I18N_RUST_DISABLE_UPDATE` 并直接返回。两种禁用都不建线程、不访问网络/镜像；本地翻译在此之前已同步加载，仍然生效。未禁用时 `thread::Builder::new().name("RBRi18n-rust-Update").spawn`，detached（不 join、无取消，同原版）。线程闭包 `catch_unwind(run_update(&ctx))`，panic → `[i18n] Update thread panicked: {msg}`；spawn 失败 → `[i18n] Failed to spawn update thread: {err}`。`run_update` 开头 `sleep(ctx.delay)`（production 5 s），**不**检查 `AutoUpdate`/环境变量（开关只属于 `spawn_update`，便于手动/离线调用）。
- **开关解析**：`Settings::default().auto_update=true`（`DEFAULT_AUTO_UPDATE`）；`AutoUpdate` 经 `config::parse_bool`（见 §4.7）：`true`/`1`/`yes`/`on` 启用，`false`/`0`/`no`/`off` 禁用（ASCII 大小写不敏感、允许首尾四种空白与成对双引号）；空值/无效值/带行内注释保持默认 `true`。`RBR_I18N_RUST_DISABLE_UPDATE` 只认 `1`/`true`（忽略大小写、去首尾空白），覆盖 `AutoUpdate=true`，其它值（如 `yes`）或未设置不禁用。两者同时禁用时先记录配置禁用日志。环境变量仅在 `spawn_update` 调用时读取一次。
- **网络**：`http_get(url, user_agent, accept)`：`WinHttpOpen(UA, AUTOMATIC_PROXY)`（失败回退 `DEFAULT_PROXY`）→ `WinHttpSetTimeouts(10s/10s/10s/20s)` → `WinHttpConnect` → `WinHttpOpenRequest(GET, ...)`（https 加 `WINHTTP_FLAG_SECURE`）→ 显式 `WINHTTP_OPTION_REDIRECT_POLICY = DISALLOW_HTTPS_TO_HTTP`（跟随 HTTP(S)→HTTP(S)，拒绝 HTTPS→HTTP 降级）→ `WinHttpSendRequest` 带 `Accept: {accept}\r\nX-GitHub-Api-Version: 2022-11-28\r\n` → `WinHttpReceiveResponse` → 仅 HTTP 200 成功 → 循环 `WinHttpQueryDataAvailable`/`WinHttpReadData`，单次响应总长 ≤ 16 MiB；句柄由 `Handle` RAII 关闭。GitHub 与 Gitee 的列表请求均为 `Accept: application/vnd.github+json`（Gitee 忽略 `X-GitHub-Api-Version`），文件下载为 `Accept: */*`。同一源内无重试/退避，无 GitHub token（匿名限流 403 → 失败日志并回退）、无 gzip 请求、无代理认证。URL 解析支持 http/https、host:port、IPv6 字面量、userinfo（忽略）、路径/查询、去 fragment；拒绝空白/控制字符/非法端口。
- **单源尝试（两阶段暂存）**：`run_update` = sleep → `create_dir_all(i18n_dir)`（失败 → `[i18n] Failed to create directory {dir}` 并 return）→ `run_update_inner` 按 `ctx.sources` 顺序（生产 GitHub → Gitee）逐个调用 `update_from_source(ctx, source, suffix, &mut refreshed)`：
  1. `GET {api_base}/repos/{repo}/contents/RBRi18n-rust?ref=main` 读入内存；失败（非 200、超时、>16 MiB 等）→ `[i18n] Failed to fetch file list from {apiUrl}`，该源 `listed=false`、失败。
  2. `parse_remote_entries(&api_text, suffix)`：空/非法 JSON/非数组/无匹配 → `[i18n] No translation files found on remote`，`listed=false`、失败。
  3. 列表非空（`listed=true`）后逐个 `(filename, download_url)`：`http_get(download_url, UA, "*/*")` 下载到内存（失败或单响应 >16 MiB → `[i18n] Failed to download {url}`）；`serde_json::from_slice::<Value>` 校验（失败 → `[i18n] Failed to parse {local_path}: {err}`）；累计暂存 `staged_bytes + len > 64 MiB` → `[i18n] Failed to download {url}`。任一文件失败即在**提交前**放弃该源，不改动任何本地文件。
  4. 全部文件下载并校验通过后，才按暂存顺序逐个提交：`write_and_replace` 写 `i18n_dir/.rbri18n_rust_download_{pid}_{seq}.tmp`（create + write_all + flush）→ `std::fs::rename` 原子替换（Windows 可替换已存在文件）；写/rename 失败 → 删临时文件、保留旧目标、记 `[i18n] Failed to download {url}`、该源失败（此前已提交的前序文件保留，下一源整批重试）；成功后 `translations::load_file(&local_path)`（合并进全局 store，忽略返回值；其自身错误照常记录）并 `refreshed.insert(filename)`（按文件名去重）。全部提交完毕才 `complete=true`。
- **回退与汇总**：某源 `complete` → 记一次 `[i18n] Remote update: {refreshed.len()} file(s) refreshed` 并返回，不触达后续源（GitHub 完整成功时不请求 Gitee）。源失败且还有下一源 → 记 `[i18n] Update from {source.name} failed; trying {next.name} mirror`（生产为 `Update from GitHub failed; trying Gitee mirror`）；列表获取/解析失败、无匹配、任一文件下载/JSON 校验失败、超限或提交失败都会触发回退。全部源失败后：若至少一个源曾给出非空匹配列表（`listed_any`），先记 `[i18n] Remote update: {refreshed.len()} file(s) refreshed`（没有文件成功替换时为 `0 file(s)`），再记 `[i18n] Update failed from all sources`；若所有源都未给出非空列表，则不输出汇总，只保留各源 `Failed to fetch...`/`No translation files found...` 与回退日志。`refreshed` 是跨源累计的 `BTreeSet<String>`，`N` 为实际成功替换的去重文件数；提交阶段中途失败时 N 可能包含已替换的前序文件（此时全失败总结的 N 也可能大于 0）。
- **条目解析** `parse_remote_entries(json, suffix)`：顶层须数组、元素须对象；`name` 为字符串、`name.len() > suffix.len()` 且 `ends_with(suffix)`；**跳过保留清单名**：`name` 或 `download_url` 末段以 `missing-translation.` 开头且以 `suffix` 结尾（`is_missing_translation_report_name`，Unicode 小写不敏感）的条目直接忽略，因此任何语言的清单都不会被下载/覆盖；`download_url` 非空字符串；`filename` = `download_url.rsplit('/').next()`（无 `/` 则整串，同 C++ `rfind` 语义）；**新增加固**：filename 为空、`.`、`..`、以 `.` 或空格结尾、含 `/`、`\`、`:`、NUL 或任何控制字符 → 拒绝（Windows 会剥离尾随点/空格，拒绝这些别名可防止 `missing-translation.zh.json.` 之类的名字覆盖清单；正常 GitHub/Gitee URL 不受影响）；不剥离 `?query`/`#fragment`、不 percent-decode（同原版字面）；保持 API 顺序；非对象/字段类型不符/非数组/非法 JSON → 跳过或空。返回 `(filename, download_url)`（filename 取自 URL，不是 `name`）；两个源使用同一解析规则。
- **保留的限制**：detached 线程（同上）；同一源内无重试/退避（失败后仅整批回退到下一源一次，不循环重试）；无签名/哈希校验；两个源都只合并不删除本地旧键；API 限流/离线只记日志；`AutoUpdate` 默认 `true`，`RBR_I18N_RUST_DISABLE_UPDATE` 仍可用于自动化/离线覆盖且优先于 `AutoUpdate=true`；禁用只跳过更新线程，本地翻译照常加载。提交阶段写/rename 失败时前序已替换文件保留（非事务性提交），由下一源整批重试覆盖。

---

## 8. 构建、打包与发布

### 8.1 原始 C++ 构建

- `RBRi18n.vcxproj`：`ConfigurationType=DynamicLibrary`，`PlatformToolset=v143`，`LanguageStandard=stdcpp20`，`CharacterSet=MultiByte`，`WindowsTargetPlatformVersion=10.0`，Release Win32 使用 `/MT`（静态 CRT）、LTCG、`ImageHasSafeExceptionHandlers=false`；链接 `libMinHook.x86.lib`（`AdditionalLibraryDirectories=.\ThirdParty\MinHook\lib`）；输出名 `RBRi18n`。
- 工程里 `Debug|x64`、`Release|x64` 配置存在，但 x64 配置没有链接 MinHook 库，且源码地址/指针/内联汇编依赖均按 32 位；没有实际意义，**只支持 Win32（x86）**。
- 版本：`version.h` 定义 `1.3.2.0`；`RBRi18n.rc` 生成 PE 版本资源（FileDescription/ProductName 等）。
- 原始 CI（`.github/workflows/build-release.yml`）：tag `v*` 触发 → `microsoft/setup-msbuild@v2` → `msbuild RBRi18n.vcxproj /p:Configuration=Release /p:Platform=Win32` → bash 从 `GITHUB_REF_NAME` 去 `v` → `Package.cmd <version>` → `softprops/action-gh-release@v2` 上传 `Release/RBRi18n-v<version>.zip`（`generate_release_notes: true`），`permissions: contents: write`。
- `Package.cmd`：版本参数默认 `1.0.0`（C++ 上游陈旧默认，与 `version.h` 的 1.3.2 不一致；不是当前 Rust 产品版本，当前 Rust 为 1.1.1，见 §8.2）；要求 `Release\RBRi18n.dll` 已存在；删除 `Release\Package`；建 `Plugins` 与 `RBRi18n`；复制 DLL 到 `Plugins\`，`copy RBRi18n\*`（该目录下全部文件）到 `RBRi18n\`；在 `Release\Package` 下 `Compress-Archive -Path 'Plugins','RBRi18n'` 到 `Release\RBRi18n-v<ver>.zip`。zip 根为 `Plugins/` 与 `RBRi18n/` 两个文件夹；不含 README（`RBRi18n\*` 目前只有 JSON）。
- README 的安装说明：复制 DLL 到 `Plugins`、解压 zip 的 `Plugins` 与 `RBRi18n` 到游戏根并合并/覆盖。

### 8.2 Rust 重实现的构建与打包

- `Cargo.toml`：包名 `rbri18n-rust`，`[lib] name="RBRi18n_rust"`，`crate-type=["cdylib","rlib"]`，版本 `1.1.1`，edition 2021，`rust-version=1.88`，`publish=false`；release profile：`opt-level=3`、`lto=true`、`codegen-units=1`、`strip="debuginfo"`；依赖 `detour = "=0.11.1"`（纯 Rust inline hook 引擎；传递依赖 `iced-x86 1.22.0`、`region 4.0.2`、`windows-sys 0.61.2`、`lazy_static`、`cfg-if`、`bitflags`、`libc`、`mach2` 等）、`serde`/`serde_json`/`windows =0.62.2`（仅启用所需特性：Foundation、Direct3D9、Gdi、WinHttp、Debug、LibraryLoader、Memory、SystemInformation、Threading、WindowsAndMessaging）；`[build-dependencies]` 仅有 `winresource = { version = "=0.1.34", default-features = false }`（为 PE VERSIONINFO 资源，构建期调用 MSVC `rc.exe`；不启用 TOML 便利特性，字段由 `build.rs` 显式设置），其传递构建依赖为 `version_check 0.9.5`；**没有 `dev-dependencies` 或 `cc` build-dependency**（测试依赖 `tempfile` 与旧 `cc` 已移除）。`Cargo.lock` 记录全部解析结果（`rbri18n-rust` 版本 `1.1.1`，新增 `winresource 0.1.34` 与 `version_check 0.9.5`）。
- `.cargo/config.toml`：`[build] target = "i686-pc-windows-msvc"`；并增加
  ```toml
  [target.i686-pc-windows-msvc]
  rustflags = ["-C", "target-feature=+crt-static"]
  ```
  即 **静态链接 CRT**，对齐原 C++ Release 的 `/MT`；所有 Rust 依赖（含纯 Rust 的 `detour`/`iced-x86`）继承同一静态 CRT 设置。`rust-toolchain.toml` 指定 `stable` 与 targets `i686-pc-windows-msvc`。
- `build.rs`（现 3,768 B）：强制目标为 x86 + Windows + MSVC（读取 `CARGO_CFG_TARGET_ARCH/OS/ENV`，不满足则 panic 并提示 `--target i686-pc-windows-msvc`）；从 `CARGO_PKG_VERSION` 读取包版本，校验为 `MAJOR.MINOR.PATCH` 且主版本非零，派生四段 PE 版本（`1.1.1` → `1.1.1.0`）；通过 `winresource 0.1.34`（`default-features = false`）设置 VERSIONINFO 字段并 `compile()`，由 MSVC `rc.exe`（Windows SDK）在**构建期**生成并链接资源（language `0x0409`/block `040904B0`、`FILETYPE VFT_DLL`(2)、`FileVersion`/`ProductVersion`=`1.1.1.0`、`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`）；输出 `cargo:rerun-if-changed=build.rs`、`cargo:rerun-if-changed=Cargo.toml`、`cargo:rerun-if-env-changed=CARGO_PKG_VERSION`。**不编译任何 C 源码、不使用 `cc`**；`rc.exe` 仅构建期需要，`third_party/` 已删除。宽字符变参格式化所需的 UCRT `__stdio_common_vsnwprintf_s` / `__local_stdio_printf_options` 由**静态链接的 CRT** 解析；`build.rs` 不显式输出 `cargo:rustc-link-lib=ucrt`。
- **hook 引擎**：`src/inline_hook.rs` 封装纯 Rust `detour = "=0.11.1"`（`RawDetour` + `Transaction` + `Threads`；内部用纯 Rust `iced-x86` 做 x86 解码/重定位/编码），不是 C 库、也不是 FFI 绑定；上层 `hooks.rs` 用 `DETOURS: Mutex<Vec<InlineHook>>` 持有 6 个 detour，启用/禁用均为单个事务（`Threads::All`，失败回退 `Threads::None` 并记日志）。`third_party/` 目录不存在；`Cargo.toml` 无 `cc` build-dependency。DLL 因编入 `iced-x86` 而明显增大（v1.1.1 本地构建，2026-12-24：839,168 B / 819.5 KiB；v1.1.1 已发布，Release 资产为 CI clean 构建 834,560 B / 815.0 KiB。历史：v1.1.0 本地构建 2026-12-23 为 838,144 B / 818.5 KiB，正式 Release 的 CI clean 构建为 833,536 B；v1.0.0 及更早的历史构建见 §10.4）。
- 产物：Cargo 原始产物 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll`；`scripts/build.ps1` 构建后将其暂存为 `Release\RBRi18n-rust.dll`（Debug 也暂存到同一路径；校验两文件大小相等且为 i386 PE）；无 `Release\` MSBuild 输出。静态 CRT 使 DLL 不依赖 `VCRUNTIME140.dll` / `api-ms-win-crt-*`（`dumpbin /dependents` 仅见 `kernel32.dll`、`gdi32.dll`、`winhttp.dll`、`user32.dll`、`oleaut32.dll`、`api-ms-win-core-synch-l1-2-0.dll`、`bcryptprimitives.dll`、`ntdll.dll` 等系统 DLL），运行时不要求 VC++ 可再发行组件。
- 版本资源（**v1.1.1 起已嵌入**）：`Cargo.toml` 当前版本 `1.1.1`；`build.rs` 通过 `winresource = "=0.1.34"`（`default-features = false`，传递 `version_check 0.9.5`）调用 MSVC `rc.exe`，把从 `CARGO_PKG_VERSION` 派生的 `1.1.1.0` 写入 PE `VERSIONINFO` 并链接进 DLL（语言 `0x0409`/块 `040904B0`、`FILETYPE VFT_DLL`(2)、`FileVersion`/`ProductVersion`=`1.1.1.0`、`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`）；`scripts/build.ps1` 在构建后读取 `Cargo.toml` 版本并断言 DLL 的 `FileVersion`/`ProductVersion` 均等于 `<version>.0`。本地 `Release\RBRi18n-rust.dll`（839,168 B）实测：`GetVersionInfo` 返回 `FileVersion=ProductVersion=1.1.1.0`、语言 `en-US`、上述字段齐全；PE 解析资源目录 RVA `0x000CB000`、大小 848、位于 `.rsrc` 段，根条目 `RT_VERSION`（id 16）存在。**启动器 UI 未实际打开验证**；按资源值预期 RBR 启动器显示 `RBRi18n-rust (1.1.1.0)`。历史：v1.1.0 及更早的 DLL 未嵌入 PE 版本资源（资源目录 RVA=0），版本号仅体现在 `Cargo.toml`、zip 名与发布 tag；本项即 R-35 的修复。
- 脚本：
  - `scripts/build.ps1`：定位项目根；需 MSVC Build Tools 与 Windows SDK（`build.rs` 用 `rc.exe` 在构建期编译 VERSIONINFO）；检查 Windows、`cargo`、`rustup`；`i686-pc-windows-msvc` 缺失时自动 `rustup target add`；直接 `cargo build --target i686-pc-windows-msvc`（Release 加 `--release`，`-Configuration Debug` 可切；不运行任何测试）；校验 cargo 产物 `target\...\RBRi18n_rust.dll` 存在并暂存为 `Release\RBRi18n-rust.dll`、两者大小一致、非空、PE machine 为 `0x014C`（i386）；随后读取 `Cargo.toml` 的包版本，断言 DLL 的 `FileVersion`/`ProductVersion` 均等于 `<version>.0`（当前 `1.1.1.0`）并打印两者；打印 `Cargo DLL` / `Product DLL` 路径与大小；出错非零退出。
  - `scripts/package.ps1`：`-Version`（默认 `1.1.1`，可带前导 `v`）、`-SkipBuild`、`-OutputDir`（默认 `<root>\Release`）；必要时调用 `build.ps1`；重建 `<OutputDir>\Package\{Plugins,RBRi18n-rust}`，复制 `Release\RBRi18n-rust.dll` 与 `RBRi18n-rust\Translation.*.json`；用 .NET `ZipFile.CreateFromDirectory(..., includeBaseDirectory=false)` 生成 `<OutputDir>\RBRi18n-rust-v<Version>.zip`（根为 `Plugins/`、`RBRi18n-rust/`）；重新打开 zip 校验条目集合与 DLL 字节数；退出码正确。
  - `scripts/release-notes.ps1`：按 [CONTRIBUTING.md](../CONTRIBUTING.md) 的 Conventional Commits 规范，从当前 `v*` 标签到上一个 `v*` 标签（首次发布为当前标签全部提交）之间的**非合并提交**生成中文 release notes；按提交类型分组（破坏性变更/新功能/问题修复/性能优化/重构/文档/构建/CI-CD/测试/样式/维护/回滚/其他变更），保留 scope、提交短哈希链接与正文 `- `/`* ` 子项；未遵循格式的提交仍进入其他变更。提交摘要/正文按纯文本转义（HTML 实体与 Markdown 标点），UTF-8 无 BOM Markdown，可本地预览；`release-notes.md` 已加入 `.gitignore`。
  - `.github/workflows/build-release.yml`：Windows runner、tag `v*` 触发、`contents: write`；`actions/checkout@v4` 使用 `fetch-depth: 0` + `fetch-tags: true` 以取得完整历史与标签；`dtolnay/rust-toolchain@stable`（targets i686）、`scripts\build.ps1 -Configuration Release`、从 tag 取版本、`scripts\package.ps1 -Version ... -SkipBuild`、`scripts\release-notes.ps1 -Version ... -Tag ... -OutputPath release-notes.md`；`softprops/action-gh-release@v2` 以 `name: RBRi18n-rust <tag>`、`body_path: release-notes.md` 创建 Release 并上传 `Release/RBRi18n-rust-v<ver>.zip`。
- 文档：`README.md`（英文）/`README_zh.md`（中文）已按要求精简为项目说明、原项目仓库地址、项目原理、配置与构建流程（末尾链接提交规范/release notes）；`CONTRIBUTING.md` 定义 Conventional Commits、提交信息模板 `.gitmessage`、版本号同步位置与发布流程；配置默认字体 `SimHei`。旧英文 `README.md` 的 `Arial Unicode MS` 是上游陈旧文档，本文件与 PARITY 已注明。

### 8.3 为什么必须是 i686 / 32 位

- RBR 本身是 **32 位进程**；Windows 的 WoW64 只能让 32 位进程加载 32 位 DLL，不能加载 x64 DLL（`ERROR_BAD_EXE_FORMAT`）。因此插件必须 `i686-pc-windows-msvc`，目标产物是 32 位 PE（machine `0x014C`）。
- 所有内存地址与结构布局都是 32 位进程的：基址 `0x400000`、绝对 VA（`0x7EAC48` 等）、指针宽度 4 字节、`RBRMenuSystem` 的 `pad2` 计算、`sizeof(void*)==4`、`#pragma pack(1)`。x64 下这些布局全部不同。
- 调用约定与 vtable 钩子（`__thiscall`/`__fastcall`、`cdecl` 变参裸函数、MSVC x86 vtable 布局）也按 32 位设计；`EndScene` 的 vtable[42] 在 x86 下按 thiscall 约定。
- hook 引擎与架构：原 C++ 版链接 x86 的 `libMinHook.x86.lib`（用 `hde32` 反汇编）；Rust 版改用纯 Rust `detour` + `iced-x86`（纯 Rust x86/x86-64 解码/重定位/编码），不编译任何 C，仍只对 x86 目标放行（`build.rs` 对非 x86/非 Windows/非 MSVC 目标 panic；`iced-x86` 本身支持 x64，但本插件不构建 x64）。
- `.cargo/config.toml`、`rust-toolchain.toml`、`build.ps1` 的 PE 校验均强制这一约束；在 x64 主机上交叉编译 32 位是正常路径（Windows 上 MSVC 的 x86 链接器随 Build Tools 提供），产物在 WoW64 下运行。

---

## 9. 源项目缺陷与风险清单

以下列出源码中可确认的缺陷/风险，以及 Rust 版的处置。编号在 `PARITY.md` 中引用；行号均指 `RBRi18n/` 下源文件。“处置”均为对照最终 Rust 源码核实的结果，未修复项如实标注。

### 9.1 资源、内存与渲染

| 编号 | 位置 | 现象与影响 | Rust 处置（已核实） |
| --- | --- | --- | --- |
| R-01 | `SharedFont.cpp:59-63` | `Cleanup()` 写为 `if (m_font == NULL) { DeleteObject(m_font); }`，条件**写反**：HFONT 永远不删（`DeleteObject(NULL)` 恰好无害），每个字体对象泄漏一个 GDI 字体句柄 | **修复**：`SharedFont::drop` 先清纹理（释放 `IDirect3DTexture9`）再 `DeleteObject(HFONT)`；`GdiSelectionGuard` 在删除前选回旧位图/旧字体。 |
| R-02 | `D3DFont.cpp:47`、`:517`、`:524`、`:559`；`SharedFont.h:35-36` | 顶点缓冲容量 300 个顶点（`50*6`），但刷新条件用三角形计数 `trianglesCount >= MAX_NUM_VERTICES - 6`（294）；每字 4 顶点/2 三角形，第 **147** 个非空字形后写入 588 顶点才刷新，**越界写约 8 KB**；字符串 >146 个非空字符触发 | **修复**：`Font::draw_text` 在写入每个四边形前判断 `vertex_count + 4 > 300`，先 Unlock → 逐纹理绘制 → 重新 Lock；每批最多 75 字形；仍保留 300 顶点/8400 字节 VB 与逐纹理 `DrawPrimitive`。 |
| R-02b | `SharedFont.h:35-36`、`HackMenuText.cpp:352-353` | `m_textures[USHRT_MAX]`、`m_textureSize[USHRT_MAX]` 各 65535 项，每字体常驻约 1 MB；每字一张纹理，逐字 `SetTexture`/`DrawPrimitive`（无图集）→ 新字符时 GDI 创建 + 上传，负载较重 | **改进**：`GlyphCache { HashMap<u16, Glyph> }` 按需分配；**保留**逐字贴图/逐字 draw（度量/视觉一致），不改为图集；共享字体注册表只存 `Weak`，及时清理。 |
| R-02c | `D3DFont.cpp:487`、`SharedFont.h:35`、`SharedFont.cpp:90,115-119` | `c > USHRT_MAX` 对无符号 16 位 `wchar_t` 恒假；`c==0xFFFF` 时 `m_textures[65535]` 越界 1 项；`GetCharacterTexture` 无边界检查 | **修复**：`HashMap<u16, Glyph>`，`0xFFFF` 作为普通 BMP 码元安全缓存。 |
| R-03 | `HackMenuText.cpp:447-453`、`D3DFont.cpp:185-237`、`SharedFont.cpp:134-136` | 未处理 `IDirect3DDevice9::Reset`/设备丢失：`D3DPOOL_DEFAULT` 的 VB、状态块在 Reset 后失效；`CD3DFont` 只在安装时 `RestoreDeviceObjects` 一次；共享字体缓存不随设备 Reset 清理/重建；分辨率/全屏切换后可能绘制失败或访问失效对象 | **未修复（保留限制）**：Rust 提供幂等的 `invalidate_device_objects`/`restore_device_objects`（重复 restore 先释放旧对象），但**没有** Reset/设备丢失钩子或自动重建调用点；MANAGED 纹理保留共享缓存。列为已知限制（PARITY §7.2），不宣称支持设备重置。 |
| R-04 | `dllmain.cpp:16-22`、`HackMenuText.cpp:539-667`、`RBRi18n.cpp:10` | 更新线程 `CreateThread` 后立即 `CloseHandle`（detach），`GetName` 无等待/取消；DLL 卸载（`FreeLibrary`）时线程可能仍在 `Sleep(5000)`/下载中，随后执行已卸载 DLL 的代码；`DllMain(PROCESS_DETACH)` 已 `MH_Uninitialize` → 潜在崩溃/访问冲突 | **部分缓解、未根除**：Rust 线程具名 `RBRi18n-rust-Update`，仍为 detached（无 join/取消，与原版同）；增加 WinHTTP 超时（解析/连接/发送 10 s、接收 20 s）、panic 捕获与日志、单响应 16 MiB / 单源暂存 64 MiB 上限；`AutoUpdate=false` 或 `RBR_I18N_RUST_DISABLE_UPDATE=1`/`true` 时不启动线程（因而不存在该次运行的线程风险）；`uninstall` 不等待已启动的更新线程。残余风险见 PARITY §7 第 5 条。 |
| R-05 | `HackMenuText.cpp:374-454` | `hookInstalled = true` 在安装前设置；任一 `MH_CreateHook/EnableHook` 失败直接 `return`，不回滚已启用钩子、不记录、不重试；`WriteText` 成功而 `EndScene` 失败 → 译文被吞且不绘制、队列增长；`0x4728F0` 成功而菜单字体/`EndScene` 缺失 → 菜单文本消失 | **修复**：所有钩子先以禁用状态准备（`InlineHook::new`/`RawDetour`），再由 `inline_hook::enable_all` 以单个 `Transaction`（`Threads::All`，失败回退 `Threads::None` 并记日志）全有或全无启用；失败时事务回滚、丢弃已准备 detour，`teardown_installed()` 释放字体、清队列，记录 `[i18n] Hook installation failed: ...`，`INSTALLED=false`；panic 时记 `[i18n] Hook installation panicked; rolling back` 并回滚。安装成功后不会自动重试（`GetName` 只初始化一次）。 |
| R-06 | `HackMenuText.cpp:377-380`、`:384-402`、`:441-453`、`RBRAPI.cpp:36-37` | 设备/全局只在 `GetName` 解析一次；若设备此刻为空：不创建字体、不钩 `EndScene`，但 `WriteText` 等与 `0x4728F0` 仍安装 → 译文/菜单文本被吞且永不绘制，`g_pendingTexts`/`g_pendingMenuTexts` 无限增长；后续不重试解析 | **保留（与原版一致）**：`install_inner` 在设备为空时建 `FontSet::empty()`、仍安装 4 个 vtable 钩子与可读的菜单钩子，跳过 `EndScene`；不重试解析。Rust 只额外保证安全读取、安装失败回滚、卸载时清队列。列为已知限制（PARITY §7.6）。 |
| R-07 | `SharedFont.cpp:118-143` | 零尺寸字形（空格以外宽度/高度为 0 的字符，如控制字符/不可见组合符）时 `CreateDIBSection`/`CreateTexture(0,0)` 失败；失败路径未校验 `hbmBitmap`；`LockRect` 失败仍写 `pBits`；位图仍选中时删除 | **修复**：`cx==0||cy==0` → 缓存 `Glyph{size, texture:None}`（不建纹理、不产生 quad、仍推进笔位、不失败）；`GdiSelectionGuard` 负责选回旧对象/删除；`CreateTexture`/`LockRect`/`pBits`/`UnlockRect` 全部检查并清理。 |
| R-08 | `Utils/LogUtil.h:14-20` | `FormatLog` 固定 256 字节缓冲；`snprintf` 返回 >255 时 `resize(len)` 扩展出带 NUL 的串，后续按 UTF-8 转宽串写出内嵌 NUL/脏日志；返回负值时 `resize` 极大 → 异常/崩溃；长路径+长缺失键可触发 | **修复**：`log::write(format_args!(...))` 用 `fmt::write` 写入 `String`，无长度限制。 |
| R-09 | `HackMenuText.cpp:317-334` | 菜单格式化 `wchar_t wbuf[512]`（`_vsnwprintf_s` 截断即返回 -1 → 整行丢弃）；UTF-8 缓冲 1024 字节，512 个宽字符的 CJK 文本最多 ~1536 字节 UTF-8 → `WideCharToMultiByte` 失败返回 0 → 整行丢弃 | **保留（与原版一致）**：`menu_text_core` 仍用 512 wchar 格式缓冲与 1024 字节（含 NUL）UTF-8 键缓冲，超限/截断整行不绘制；未扩容。 |
| R-10 | `D3DFont.cpp:451-492`、`:427` | `DrawText` 中途 `GetCharacterTexture` 失败直接 `return E_FAIL`：VB 未 `Unlock`、`m_pStateBlockSaved` 已 `Capture()` 未 `Apply()`、未恢复状态；`Lock` 返回值未检查。可能导致后续绘制状态异常/死锁 | **修复**：`SavedStateGuard`（所有出口 `Apply`）与 `VbLockGuard`（所有出口 `Unlock`）；`Capture`/`Apply`/`Lock`/`Set*`/`DrawPrimitive` 失败返回 `false` 且不遗留状态。 |
| R-11 | `HackMenuText.cpp:277-296` | 主菜单右对齐在 `EndScene` 时按“当前”菜单判断，而非入队时；同一帧内菜单切换时某行可能按错误菜单对齐。视觉边缘问题 | **保留**（`state::draw_pending` 在绘制时调 `rbr::menu_is_main`，与源一致）；列为边缘行为。 |
| R-12 | `HackMenuText.cpp:623-627` | `FontFamily` 用 `std::wstring(s.begin(), s.end())` 逐字节扩宽；非 ASCII 字体名（如“微软雅黑”）变成乱码 → `CreateFontW` 回退系统字体 | **修复**：`config.rs` 以 UTF-8 `String` 保存；`font.rs::create_gdi_font` 用 `encode_utf16()` + NUL 生成 `CreateFontW` 的宽字符串。 |
| R-21 | `HackMenuText.cpp:397-399`、`:436-438`；`D3DFont.cpp:401-406` | `InitDeviceObjects`/`RestoreDeviceObjects` 返回值全部忽略；创建 VB/状态块失败时 `CD3DFont` 仍被使用，`DrawText` 解引用空 `m_pStateBlockSaved` → 崩溃；`InitDeviceObjects` 失败也继续 | **修复崩溃路径**：`create_fonts` 仍保存字体但记录 `[i18n] Font i init status...`/`[i18n] Menu font init status...`；`Font::draw_text` 对空设备/VB/状态块/共享字体返回 `false`，`get_text_extent` 返回 `None`；`state::draw_pending` 忽略单次失败继续。 |
| R-22 | `D3DFont.cpp:79`、`:253-262` | `g_bD3DFontReleaseStateBlocks` 全局开关默认为 TRUE；注释说明全屏 RBR 下若 Pacenote 未安装应在退出时置 FALSE（状态块已被 DX9 释放），否则析构释放可能崩溃 | **不移植开关（默认行为等价）**：Rust 始终在 Invalidate/Drop 释放 VB/状态块（= C++ 默认 TRUE）；没有“仅置空不 Release”的规避。全屏退出时 DX 对象是否已销毁、析构释放是否安全**未验证**（PARITY §7.3）。 |
| R-23 | `HackMenuText.cpp:74-91` | `g_pendingTexts`/`g_pendingMenuTexts` 在钩子里无锁 push、`EndScene` 无锁遍历/clear；假定游戏只在渲染线程调用；跨线程则数据竞争/迭代器失效 | **修复**：两个队列各自 `Mutex<Vec<...>>`；`draw_pending` 用 `mem::take` 取出后在锁外绘制（绘制期间新入队项归下一帧）；`PendingText`/`PendingMenuText` 为 `Vec<u16>` 拥有数据。 |

### 9.2 配置、翻译与逻辑

| 编号 | 位置 | 现象与影响 | Rust 处置（已核实） |
| --- | --- | --- | --- |
| R-13 | `HackMenuText.cpp:628-632` | 字号用 `GetLongValue`：带引号的数字、尾随垃圾、空值都回落默认；无范围校验（负数/极大值原样传入 → `max(8, ...)` 可得到巨大高度）；`0x` 十六进制可被接受 | **保留（与原版一致）**：`config.rs::get_long_value`/`strtol_i32` 逐边界复刻（含 64 字节缓冲、溢出钳制、`0x` 前缀），不做额外范围校验；`hooks::scaled_font_height` 复刻 `max(8, ...)`。 |
| R-14 | `RBRAPI.cpp:12-21`、`dllmain.cpp:31-34` | 路径全部走 ANSI `GetModuleFileNameA`；非 ACP 字符安装路径被替换成 `?` → INI/翻译/日志路径错误 | **修复**：`rbr::root_path()` 用 `std::env::current_exe()`（宽字符）；Rust 文件 API 均宽字符。 |
| R-15 | `RBRi18n.cpp:12-21` | 以 `g_pRBRGame` 作为初始化守卫；`m_pGame==nullptr` 时每次 `GetName` 都重复 `LoadTranslations`（重复起更新线程、重复加载）；`pGame` 为空未校验 | **修复**：`Plugin::initialized: AtomicBool`（`swap`）保证只初始化一次；空 game 时 `hooks::install` 报错回滚并记录，插件直通；`RBR_CreatePlugin` 的 `game` 存入 `Plugin.game` 并 `rbr::set_game`。 |
| R-16 | `HackMenuText.cpp:521-528` | `directory_iterator` 顺序未定义 → 多个 `*.{lang}.json` 存在同名键时覆盖结果不确定 | **修复**：`translations::load_dir` 收集候选后按 `OsString` 文件名排序（升序）；后加载文件覆盖先加载的同名键。 |
| R-17 | `HackMenuText.cpp:539-606` | 自动更新：`URLDownloadToFileA` 无 User-Agent（GitHub API 403）；无超时；下载直接覆盖本地再解析（坏数据破坏缓存）；只合并不清旧键；无签名 | **修复/改进**：改从本项目 GitHub 主源 `XCLHove/RBRi18n-rust` 更新，失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`（不再使用上游仓库）；WinHTTP + `User-Agent: RBRi18n-rust/1.1.1` + Accept/API 版本头 + 超时 + 显式重定向策略；API 响应入内存解析；两阶段暂存（全部下载并 JSON 校验到内存，单响应 16 MiB、单源累计 64 MiB，全部成功后才逐文件写同目录临时文件、原子 rename 并热重载；下载/校验失败不改动本地文件）；仅 200 成功；`AutoUpdate` 与环境变量可关闭更新线程；`parse_remote_entries` 跳过按语言缺失清单（`missing-translation.<Language>.json`），不会下载/覆盖清单；下载/回退/替换/热重载链路见 §7.3。 |
| R-18 | `D3DFont.cpp:429-443`、`SharedFont.cpp:115` | `wchar_t` 逐 UTF-16 码元处理：非 BMP 字符（emoji 等）被当作两个孤立代理项，各建字形/贴图 → 乱码或缺失 | **保留（与原版一致）**：`font.rs` 逐 `u16` token/字形；非 BMP 不支持；随附翻译为 BMP 字符。 |
| R-19 | `HackMenuText.cpp:442-445`、`:413-418`、`:462-471` | 硬编码 `0x4728F0` 对 RBR 版本/校验和敏感；`EndScene` 卸载时重读设备 `vtable[42]`（设备/vtable 变化或已销毁 → 错误地址/崩溃）；`MH_DisableHook` 返回值不检查 | **加固（硬编码保留）**：6 个目标在安装时解析并封装进 `InlineHook`（`DETOURS` 持有）；卸载用 `inline_hook::disable_all` 事务恢复原始字节（不重读设备 vtable；`Threads::All`，失败回退并记日志；失败记 `[i18n] Failed to restore hooks cleanly: ...`）；菜单目标先探测可读性再准备 detour；仍依赖 RBR 1.3.2 的固定偏移（版本约束）。 |
| R-20 | `HackMenuText.cpp:163-181`、`:339-352` | 空翻译值在两条路径语义不同（WriteText 回退原文；MenuText 吞掉原文显示空白）；非空值才算“翻译命中”；容易误读为统一行为 | **保留（精确复刻 A）**：`translate_for` 返回 `Some("")` 且不算缺失（不写入清单、不写日志）；`hook_write_text` 遇空串回退原函数；`menu_text_core` 遇空串不入队、不回退（视觉空白）。 |
| R-24 | `HackMenuText.cpp:155-199` | `SetColor` 的 `(int)(v*255)` 截断且不 clamp；越界值未定义；`SetMenuColor` 未知枚举保持旧色 | **部分改进**：0..=1 逐位一致（截断）；越界值 clamp 到 0..=255（`state::rgba_to_argb`）；`SetMenuColor` 未知枚举保持原色（同源）。 |
| R-25 | `HackMenuText.cpp:190-199`、`:202-231` | 颜色/字体影子状态在 `WriteText` 调用时快照；若游戏绕过钩子改状态，影子状态可能不一致；`WriteText` 命中后自行绘制，`SetDrawMode` 的阴影/对齐失效 | **保留**（架构使然）；README/PARITY 列为已知行为。 |
| R-26 | `HackMenuText.cpp:247-298` | 绘制失败/字体缺失时静默跳过并清空队列（文本消失）；`g_pRBRMenuSystem`/`g_pRBRGameConfig` 解引用无空检查（`offsetX` 行直接访问 `g_pRBRGameConfig->resolutionX`）；`g_rectRBRWndClient` 可能为 0 | **修复崩溃面**：`rbr.rs` 缺失对象回退（640/0/false），`state::draw_pending` 对空设备/无字体安全跳过并清空；单次 `draw_text` 失败仍被忽略并清队列（同源语义）。 |
| R-27 | `HackMenuText.cpp:302-364` | `0x4728F0` 原函数永不调用：原始排版/阴影/日志等副作用全部丢失；返回恒 0；`a2/a3` 当 int 坐标、`a4` 当宽格式串是从反汇编得到的假设 | **保留**（功能所需）；列为版本依赖/未验证风险。 |
| R-28 | `HackMenuText.cpp:193`、`:241-244` | 颜色/字体在 `EndScene` 绘制时使用入队时快照（`pt.color`/`pt.font`）；但主菜单对齐用绘制时状态（R-11）——两种状态时机不一致 | **保留**。 |
| R-29 | `HackMenuText.cpp:133-140` | `ParseHexColor` 不 trim/去引号；`strtoul` 部分解析/溢出/负值回绕；`strlen<=6` 用原始长度判断 alpha；带引号颜色变透明/黑 | **保留（逐边界复刻）**：`config::parse_hex_color`/`strtoul_hex_u32` 复刻上述边界（如 `0x123456`、`1234567`、`GGGGGG`、`  FFFFFF`、`-1`、`100000000`）；README 提醒不要给颜色加引号。 |
| R-30 | `HackMenuText.cpp:583-604` | 远程无匹配文件时视为成功（返回 0）不重试；损坏/部分下载直接覆盖；无哈希校验；API 限流/离线只有一行日志；`_api_response.tmp` 异常退出残留 | **部分改进**：改从本项目 GitHub 主源更新并整批回退 Gitee 镜像；下载/校验失败不改动本地文件，提交阶段失败保留已替换前序文件并由下一源整批重试；HTTP 200 检查、单响应 16 MiB/单源暂存 64 MiB 上限、安全文件名、无临时 API 文件；**仍无**同一源内重试/退避、签名/哈希校验；限流/离线只记日志；两个源都不删除本地旧键；`_api_response.tmp` 不再创建。 |

### 9.3 构建、文档与版本

| 编号 | 位置 | 现象与影响 | Rust 处置（已核实） |
| --- | --- | --- | --- |
| R-31 | `README.md:48` vs `HackMenuText.cpp:56` | 英文 README 的默认 `FontFamily=Arial Unicode MS` 与代码 `SimHei` 不一致；`README_zh.md` 为 `SimHei`；照英文 README 配置会换成不同字体 | **修复文档**：Rust 中英文 README 均以 `SimHei` 为准，并明确旧英文 README 为陈旧文档。 |
| R-32 | `README.md:14`、`:63` | “`Language=zh/en`” 支持与“可用类别：cars, stages, **menu**, …”与随附数据不符：没有 `Translation.en.json`，`menu` 类别不存在（实际 9 类为 cars, dailystages, misc, options, rally, stages, tuning, tutorial, weather） | **修复文档**：Rust README 按实际数据/行为说明；不宣称内置英文翻译或 `menu` 类别（`en` 表示直接用英文原文；类别列表按实际数据）。 |
| R-33 | `Package.cmd:8`、`README*.md` | 打包默认版本 `1.0.0` 与 `version.h`/rc 的 1.3.2 不一致；README 未提及 SharedFont 的 LGPL 来源；致谢不统一 | **修复/调整**：Rust 版初始产品版本（`v1.0.0` 首次发布）按用户要求定为 `1.0.0`，`package.ps1` 初始默认 `1.0.0`；当前产品版本为 `1.1.1`（`v1.1.0` 为上一发布，历史），`package.ps1` 当前默认 `1.1.1`（可 `-Version` 覆盖）；归属与致谢统一记录在 LICENSE、ANALYSIS §11 与 PARITY §9（精简后的 README 不再单列致谢）。 |
| R-34 | `RBRi18n.vcxproj` | x64 配置存在但不可用（未链 MinHook、地址/布局仅 32 位）；`Release|x64` 等具有误导性 | **修复构建约束**：仅支持 `i686-pc-windows-msvc`；`build.rs` 强制 x86 + Windows + MSVC（非 x86/非 Windows/非 MSVC 目标 panic）；README/ANALYSIS 说明不支持 x64。 |
| R-35 | `RBRi18n.rc`/`version.h` vs Rust | C++ 嵌入 PE 版本资源 1.3.2.0；Rust v1.1.0 及更早未嵌入 PE 版本资源 | **已在 v1.1.1 修复**：`build.rs` 通过 `winresource = "=0.1.34"`（`default-features = false`）调用 MSVC `rc.exe`，从 `CARGO_PKG_VERSION` 派生四段版本并生成/链接 `VERSIONINFO`（`1.1.1` → `1.1.1.0`；语言 `0x0409`/`040904B0`、`FILETYPE VFT_DLL`(2)、`FileVersion`/`ProductVersion`、`ProductName`、`FileDescription`、`OriginalFilename`、`InternalName`、`LegalCopyright` 见 §8.2）；`scripts/build.ps1` 断言 DLL 的 `FileVersion`/`ProductVersion` 均等于 `<version>.0`。v1.1.1 本地 DLL 实测 `GetVersionInfo` 为 `1.1.1.0`、PE 资源目录 RVA `0x000CB000`/大小 848/`.rsrc`、`RT_VERSION` 根条目存在（§10.3）；启动器 UI 未实际打开验证，按资源值预期显示 `RBRi18n-rust (1.1.1.0)`。 |

### 9.4 其它观察（非缺陷）

- 翻译键是游戏文本的精确 UTF-8 字节（`WriteText` 的 `const char*` 被当作 UTF-8；RBR 原文为英文 ASCII）；译文是 UTF-8，经 `MultiByteToWideChar(CP_UTF8)` 转 UTF-16。Rust 采用相同的 UTF-8/UTF-16 约定。
- 随附 `hu` 是 legacy flat，说明两种格式都需长期支持。
- 所有随附文件的类别数量和键数见 §5.1；`Translation.zh.json` 比其它语言多 7 个键（4050 vs 4043）；空值数量见 §5.1。
- Rust `Font::invalidate_device_objects` 返回 `()`（C++ `HRESULT`；调用方不依赖返回值）；`draw_text`/`restore_device_objects` 等返回 `bool`（C++ 为 `HRESULT`/`BOOL`）。

---

## 10. Rust 重实现对照（按最终源码核对）

> 完整逐项矩阵、配置/钩子/日志表见 [PARITY.md](PARITY.md)。本节只给架构与关键流程的落地说明；源码为准。

### 10.1 模块划分（`src/`，已核对最终源码）

| 模块 | 职责与关键项 |
| --- | --- |
| `lib.rs` | `#![cfg(windows)]`；模块声明（含 `mod inline_hook`）；`DllMain`（ATTACH 无操作——纯 Rust detour 无需全局初始化；DETACH → `hooks::on_process_detach`）；`RBR_CreatePlugin`（`catch_unwind` → `plugin::create`，panic 时记日志并返回 null）。 |
| `plugin.rs` | `PluginVtable`（9 槽 `#[repr(C)]`，`extern "thiscall"`：标量删除析构 `(this, flags)`、GetName、7 个空回调）、`Plugin { vtable, game, initialized: AtomicBool }`、`INSTANCE` 单例 CAS、`create`（根目录 + `create_dir_all("RBRi18n-rust")` + `log::init`）、`initialize`（`set_game` → `initialize_obj_references` → 读 INI → `translations::init/load_dir` → `enable_missing_report(&i18n_dir, &settings.language)` → 日志 → `updater::spawn_update` → `hooks::install`）、`plugin_get_name`（`initialized.swap` 只初始化一次）、`plugin_destroy`（`hooks::uninstall`、清空 `INSTANCE`、`flags&1` 时释放）。 |
| `inline_hook.rs` | 纯 Rust inline hook 封装（`detour = "=0.11.1"`）：`InlineHook { raw: RawDetour }`、`InlineHook::new`（禁用态）、`trampoline()`；`enable_all`/`disable_all` 单事务启用/禁用（`Transaction` + `Threads::All` 挂起线程/迁移 PC；失败记日志并回退 `Threads::None`）。 |
| `hooks.rs` | 纯 Rust detour 安装/回滚/卸载：`DETOURS: Mutex<Vec<InlineHook>>`、5 个 `ORIG_*` trampoline 原子、`reset_original_slots`、`add_detour`、`teardown_installed`、`install`/`install_inner`、`uninstall`、`on_process_detach`；4 个 IRBRGame 钩子；`#[unsafe(naked)] hook_menu_text_draw` + `menu_text_hook_entry` + `menu_text_core`；`hook_end_scene`；`scaled_font_height`/`compute_font_scale`/`create_fonts`/`release_fonts`。 |
| `rbr.rs` | 基址、全局/设备链（`ReadProcessMemory` 探测）、根路径（宽字符 `current_exe`）、`map_point_pure`/`map_rbr_point_to_screen`、`menu_offset_x`、`menu_is_main`、`menu_text_draw_target`。 |
| `state.rs` | `PendingText`/`PendingMenuText`（`Vec<u16>`）、`FontSet`（4 + 菜单字体）、`SETTINGS: OnceLock<Settings>`、原子字体/颜色、`rgba_to_argb`（越界 clamp）、`menu_color_for`、字体/颜色 setter、`install_fonts`/`take_fonts`、队列 `push_pending_*`/`clear_pending`、`draw_pending`。 |
| `font.rs` | `Font2DVertex`（28 字节/FVF 0x144）、`D3DFONT_*`/`FONT_*` 常量、`parse_color_tag`/`token_at`/`resolve_color_tag`、`layout_metrics_with`、`mul_div`/`scaled_font_height`、`create_gdi_font`、`create_glyph`（`GdiSelectionGuard`）、`SharedFont`/`GlyphCache`/`SHARED_FONTS`（`Weak`）、`Font::{new, init_device_objects, restore_device_objects, invalidate_device_objects, delete_device_objects, draw_text, get_text_extent, get_text_height, is_font_identical, device}` + `Drop`。 |
| `config.rs` | `DEFAULT_LANGUAGE`/`DEFAULT_AUTO_UPDATE`/`DEFAULT_FONT_FAMILY`、`FontSizes`/`MenuColors`/`Settings`（`auto_update: bool`）、`load`/`from_ini_str`、`normalize_ini_token`、`parse_bool`、`parse_hex_color`、SimpleIni 兼容的 `Ini::parse`、`get_long_value`/`strtol_i32`/`strtoul_hex_u32`。 |
| `log.rs` | `init`/`write`/`info`/`timestamp`；全局 `Mutex<Option<File>>`；UTF-8 行。 |
| `translations.rs` | `MISSING_TRANSLATION_PREFIX`、`missing_translation_file_name`、`is_missing_translation_report_name`（前缀 `missing-translation.` + 当前后缀，Unicode 小写不敏感）、`TranslationStore`（`map`、`disabled`、`missing`）、`MissingReport`（按语言 `missing-translation.<Language>.json` 的读取/记录/清理/原子写；`is_active_report_path` 按文件名 Unicode 小写不敏感比较）、`load_file`/`load_json_str`/`translate_for(key)`、全局 `STORE: OnceLock<Mutex<TranslationStore>>`、`init`/`enable_missing_report(i18n_dir, language)`/`load_dir`/`load_file`/`translate_for`。`TextSource`、`TextSource::log_label`、`logged_misses`、`MISSING_TRANSLATION_FILE` 已删除；`load_dir` 与更新器跳过保留清单名，`load_file` 直接传活动清单返回 `false`（不加载/不改表/不记日志）。 |
| `updater.rs` | `GITHUB_REPO`/`GITEE_REPO`/`GITHUB_API_BASE`/`GITEE_API_BASE`/`TRANSLATIONS_DIR`/`UPDATE_REF`/`STARTUP_DELAY`/`USER_AGENT`/`UPDATE_THREAD_NAME`/`DISABLE_UPDATE_ENV`、`MAX_RESPONSE_BYTES`/`MAX_STAGED_BYTES`；`UpdateSource { name, repo, api_base, raw_base }`（`github`/`gitee`/`api_url`/`download_url`）；`UpdateContext { sources, language, i18n_dir, delay }`（`production`）；`AttemptResult`/`StagedFile`；`spawn_update(language, i18n_dir, auto_update)`/`updates_disabled`/`disable_update_flag`/`run_update`/`run_update_inner`/`update_from_source`/`write_and_replace`/`parse_remote_entries`（按 `name` 与 URL 末段跳过保留清单名）/`is_safe_filename`（另拒绝尾随点/空格）/`parse_url`/`http_get`（WinHTTP）。旧 `REPO`/`DEFAULT_API_BASE`/`download_and_replace`/`FileUpdateError` 已移除。 |

### 10.2 关键流程落地

- **初始化（首次 `GetName`）**：`plugin::initialize`：`rbr::set_game` → `rbr::initialize_obj_references()`（安全读取，失败仅意味着空对象）→ `root_path/RBRi18n-rust` `create_dir_all` → `Settings::load(root/RichardBurnsRally.ini)`（含 `AutoUpdate`，默认 `true`）→ `state::set_settings` → `translations::init(disabled)` → `translations::load_dir(dir, lang)`（跳过所有以 `missing-translation.` 开头并以 `.<Language>.json` 结尾的保留清单名）→ `translations::enable_missing_report(&i18n_dir, &settings.language)`（按语言读写 `missing-translation.<Language>.json`、读已有清单、按当前 map 清理已翻译项；语言非法则禁用清单）→ 日志 `[i18n] Loaded N local translation file(s) for language '<lang>'` → `updater::spawn_update(lang, dir, settings.auto_update)`（`AutoUpdate=false` 写 `Auto-update disabled by configuration`；否则 `RBR_I18N_RUST_DISABLE_UPDATE` 为 `1`/`true` 时写 `... by RBR_I18N_RUST_DISABLE_UPDATE`；两者都只跳过更新线程，本地翻译已加载；未禁用时 5 s 后从 GitHub 主源更新、失败回退 Gitee，更新时跳过保留清单名）→ `hooks::install()`。
- **hook 安装**：`hooks::install`（`INSTALLED.swap(true)`）→ `catch_unwind(install_inner)`；`install_inner`：`reset_original_slots` → 校验 game/vtable、读槽 2/10/11/12 → 字体（或 `FontSet::empty()`）→ 逐个 `add_detour`（`InlineHook::new` 禁用态；`ORIG_*` 存入非零 trampoline）→ 菜单目标可读则 `add_detour`（无 trampoline 槽）→ 设备非空则 `EndScene` → 存入 `DETOURS` → `inline_hook::enable_all` 单事务启用（`Threads::All`，失败回退 `Threads::None` 并记日志）；成功 `[i18n] Hooks installed`，失败回滚并记 `[i18n] Hook installation failed: {error}`。
- **`WriteText`**：`hook_write_text` → `translate_for(key)`（命中含空值 → `Some`；缺失 → 记入当前语言缺失清单并返回 `None`，**不写缺失日志**）→ 非空 `Some`：UTF-16（到 NUL）入 `PendingText`，返回不调原函数；`Some("")` / `None` / 非法 UTF-8 / 空指针：调原 `WriteText`（`ORIG_WRITE_TEXT`）。
- **菜单文本**：`hook_menu_text_draw` naked shim → `menu_text_hook_entry`（panic 捕获）→ `menu_text_core`：`__stdio_common_vsnwprintf_s` 512 wchar → 截到首个 NUL → UTF-16→UTF-8（lossy）→ 超 1024 字节（含 NUL）丢弃 → `translate_for(key)`：`Some(nonempty)` 译文入队；`Some("")` 不入队（吞原文）；`None` 原文入队（缺失 key 记入当前语言清单，不写日志）；`a2/a3` 作为 x/y，`current_color()` 快照；恒返回 0。
- **`EndScene`**：`state::draw_pending()`：设备空 → 清队列返回；`mem::take` 两队；无 `FontSet` → 直接返回；`WriteText` 项按 `font` 索引 → `map_rbr_point_to_screen` → `draw_text`；菜单项 `menu_offset_x + x`（`wrapping_add`）、`y`、主菜单时按 `get_text_extent().0 > 0` 右对齐（`wrapping_sub`）→ `draw_text`；随后调用原 `EndScene` 并返回其结果。
- **卸载**：`plugin_destroy` 或 `DllMain(DETACH)` → `hooks::uninstall` → `teardown_installed`：取走 `DETOURS` → `inline_hook::disable_all` 单事务恢复原始字节（`Threads::All`，失败回退 `Threads::None` 并记日志；失败记 `[i18n] Failed to restore hooks cleanly: ...`）→ `reset_original_slots` → drop detours（释放 trampoline/补丁元数据）→ `take_fonts` → `Invalidate`→`Delete`→drop（释放 VB/状态块、共享字形引用、HFONT、纹理）→ `clear_pending`。纯 Rust detour 无全局反初始化；DETACH 末尾不再有 `MH_Uninitialize`。
- **更新**：`spawn_update(language, i18n_dir, auto_update)`：`!auto_update` → `Auto-update disabled by configuration` 并返回；否则环境变量 `1`/`true` → `... by RBR_I18N_RUST_DISABLE_UPDATE` 并返回；未禁用 → `thread::Builder::name("RBRi18n-rust-Update").spawn` → `run_update`（`sleep(5s)`）→ `run_update_inner` 按 `sources`（GitHub → Gitee）逐个 `update_from_source`：`http_get(api_url, UA, "application/vnd.github+json")` → `parse_remote_entries`（后缀、`download_url`、跳过保留清单名、拒绝尾随点/空格、安全文件名、顺序保持）→ 先把全部匹配文件 `http_get` 到内存并 JSON 校验（单响应 16 MiB、单源暂存 64 MiB）→ 全部通过后逐文件 `write_and_replace`（临时文件 + rename）→ `translations::load_file` 热重载；失败源整批回退下一源（`Update from ... failed; trying ... mirror`），GitHub 完整成功时不触达 Gitee；全部失败记 `Update failed from all sources`；汇总与新增日志见 §7.3、PARITY §5。
- **日志**：`log::write(format_args!(...))`；UTF-8、LF、`[ts] msg`、flush；`log::init` 在 `plugin::create`。缺失 key 不再写日志；缺失清单的读/解析/写失败诊断日志见 PARITY §5，均不改变原文回退。

### 10.3 构建与静态产物核对（2026-12-24，当前 v1.1.1：本地构建 + CI Release 资产；v1.1.0 历史记录见 §10.4）

> 本仓库**不包含自动化测试**：开发期的单元测试与 E2E 宿主/测试脚本已按要求移除；以下为构建、打包、PE/zip 静态核对与仓库外临时验证（未提交）结果。

| 项目 | 结果 |
| --- | --- |
| 自动化测试 | `src/*.rs` 中 `#[cfg(test)]`/`#[test]` 为 0；无 `tests/`、无 E2E 宿主或测试脚本；`Cargo.toml` 无 dev-dependencies；有 1 个 build-dependency `winresource = "=0.1.34"`（`default-features = false`，仅构建期生成 PE VERSIONINFO），传递 `version_check 0.9.5`；无 `cc`（`tempfile`/`cc` 已移除） |
| 静态检查（2026-12-24，v1.1.1） | `cargo fmt --all -- --check` 通过；`cargo check --target i686-pc-windows-msvc` 通过（含 build script 运行） |
| `scripts/build.ps1`（无测试步骤） | 2026-12-24 v1.1.1 本地构建（PE VERSIONINFO 修复；`build.rs` 经 `winresource` 调用 MSVC `rc.exe` 生成资源）：直接 `cargo build --target i686-pc-windows-msvc --release` → `Build succeeded`；cargo 产物 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` 由脚本暂存为 `Release\RBRi18n-rust.dll`，**839,168 bytes**（819.5 KiB）；PE machine `0x014C`；脚本读取 `Cargo.toml` 版本并断言 `FileVersion`=`ProductVersion`=`1.1.1.0` 通过、打印两值；退出 0。**v1.1.1 已发布，正式 Release 资产为 CI clean 构建 834,560 B（见 §10.4）** |
| `scripts/package.ps1 -Version 1.1.1 -SkipBuild` | 2026-12-24 v1.1.1 本地构建：生成 `Release\Package\{Plugins\RBRi18n-rust.dll, RBRi18n-rust\Translation.*.json}` 与 `Release\RBRi18n-rust-v1.1.1.zip`（**777,391 bytes，759.2 KiB**，**8 条目**）；重开 zip 校验通过；退出 0。**v1.1.1 Release 资产为 CI clean 构建 `RBRi18n-rust-v1.1.1.zip` 778,200 B / 8 条目（见 §10.4）** |
| PE / zip 静态核对 | machine `0x014C`；导出名 `RBR_CreatePlugin`、`DllMain`；`GetFileVersionInfo`：`FileVersion`=`ProductVersion`=`1.1.1.0`、语言 `en-US`，`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`；PE 资源目录 RVA `0x000CB000`、大小 848、段 `.rsrc`、根条目 `RT_VERSION`（id 16）存在；二进制含 `RBRi18n-rust/1.1.1` UA，不含旧 `RBRi18n-rust/1.1.0`；导入仅系统 DLL（`kernel32/gdi32/winhttp/user32/oleaut32/api-ms-win-core-synch-l1-2-0/bcryptprimitives/ntdll`，`kernel32` 出现两次）——无 `VCRUNTIME140.dll`/`api-ms-win-crt-*`；zip 内 `Plugins/RBRi18n-rust.dll` 为 **839,168 B**，与磁盘 DLL 逐字节一致（SHA-256 均为 `D0573CA4…`，全值见“哈希”行）、`testzip()` 无损坏（zip 文件本身的 SHA-256 为 `3F5FDD04…`）；7 个 `Translation.*.json` 资源未变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes）。启动器 UI 未实际打开验证；按资源值预期显示 `RBRi18n-rust (1.1.1.0)`。 |
| CI Release 资产核对（v1.1.1，已下载验证） | GitHub Release 资产 + PE 解析：资产 `RBRi18n-rust-v1.1.1.zip` **778,200 bytes（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`（与 GitHub digest 同值）；内含 `Plugins/RBRi18n-rust.dll` **834,560 bytes（815.0 KiB）**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`；CI DLL：PE machine `0x014C`、opt magic `0x10B`；资源目录 RVA `0x000CA000`、大小 848、段 `.rsrc`、根条目 `RT_VERSION`（id 16）存在；`GetFileVersionInfo`：`FileVersion`=`ProductVersion`=`1.1.1.0`、语言 `en-US`，`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`；二进制含 `RBRi18n-rust/1.1.1` UA、不含旧 `RBRi18n-rust/1.1.0`；7 个 `Translation.*.json` 大小未变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes）。CI clean 构建与本地不同，正式 Release 以本行为准。启动器 UI 未实际打开验证；按资源值预期显示 `RBRi18n-rust (1.1.1.0)`。 |
| 哈希 | **不固定记录**：DLL 的 SHA-256 会随 clean 重建（Rust/MSVC 链接）变化；zip 的大小/哈希也会随打包时间与构建变化。**当前本地 v1.1.1 构建（2026-12-24，未上传）**：DLL 大小 **839,168 B**，SHA-256 `D0573CA495AFA907D7F8C34836D51AB9630019CF87076B55DB2F85EB8FCAD8A8`；zip **777,391 bytes / 8 条目**，SHA-256 `3F5FDD04D79F846C7BF4AF9407AA9057C624ACED7D3E36ADDEADE535402E65E4`；zip 内 DLL 与磁盘 DLL 的 SHA-256 均为 `D0573CA4…`。**已发布 v1.1.1 的 CI clean 构建（已下载验证，与本地不同，以 Release 资产为准）**：zip **778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`（GitHub digest 同值）；zip 内 CI DLL **834,560 B（815.0 KiB）**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`。**历史记录（不是当前产物）**：v1.1.0 本地构建（2026-12-23）为 DLL 838,144 B / zip 776,964 B / SHA-256 `CB5EFFF2…` / `4DC7F1ED…`；已发布 v1.1.0 的 Release 资产为 **CI clean 构建**（zip 777,668 B / DLL 833,536 B，SHA-256 `b972f0ca…` / `61254b64…`）；v1.0.0 时期本地重建的 838,144 B / 776,961 B / `1E52C130…`。 |
| 自动更新临时验证（仓库外，未提交；v1.1.0 时期 2026-12-23，v1.1.1 未重跑） | 本地 HTTP mock、临时 harness 与真实 WinHTTP：`AutoUpdate` 解析/禁用、GitHub 各阶段失败回退、下载/校验/暂存失败不改本地文件、暂存上限、提交阶段失败边界、成功不触达 Gitee；真实 GitHub `zh` 主源下载；主源仓库名错误触发 GitHub 404 后 Gitee API + 302 真实下载成功 |
| 缺失翻译清单临时验证（仓库外，未提交；v1.1.0 时期 2026-12-23，v1.1.1 未重跑） | 临时校验与源码核对：缺失 key 不再写 `[WriteText]`/`[MenuText] Missing translation` 日志；`Language=zh` 写 `missing-translation.zh.json`、`zh-Hant` 写 `missing-translation.zh-Hant.json`；清单不作为翻译加载（`load_dir` 跳过；`parse_remote_entries` 不返回清单）；**保留清单名按前缀+后缀匹配**（`missing-translation.foo.zh.json` 在 `Language=zh` 下也不加载/不更新）；**直接 `load_file` 当前活动清单返回 `false`**、不加载/不改表/不记日志；更新器按 `name` 与 URL 末段跳过保留清单名，**拒绝以 `.` 或空格结尾的 URL 文件名**（如 `missing-translation.zh.json.`、`missing-translation.zh.json `、`BadName.zh.json.`）；热重载后已翻译 key 从清单清理；空、`.`/`..`、含路径分隔符等非法 `Language` 禁用清单；同语言旧 `null` 迁移为 `""`，非空手填值保留；旧共享 `missing-translation.json` 不读取/不写入。以上临时测试已移除，仓库不保留测试。 |
| GitHub Actions | **`v1.0.0`、`v1.1.0` 与 `v1.1.1` 均已实跑成功**（前两者为历史）：**`v1.1.1`（2026-12-24）**：run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.1`，head_sha `ef3129b…`；创建 2026-12-23T16:16:52Z、更新/完成 2026-12-23T16:18:34Z）completed/success；job `build` 16:16:55Z–16:18:34Z；步骤 [1] Set up job、[2] Checkout、[3] Install Rust toolchain（stable + i686 target）、[4] Show toolchain versions、[5] Build release DLL、[6] Extract version from tag、[7] Package release zip、[8] Generate release notes from commits、[9] Upload zip to GitHub Release、[18] Post Checkout、[19] Complete job 全部 success，无测试步骤（步骤成功状态来自 run 摘要，未下载 CI 日志）。GitHub Release id 494871775，名称 `RBRi18n-rust v1.1.1`，tag `v1.1.1`，非 draft/非 prerelease，created 2026-12-23T16:16:36Z，published 2026-12-23T16:18:30Z（上海时间 2026-12-24 00:18:30），作者 `github-actions[bot]`，<https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.1>。CI 资产 `RBRi18n-rust-v1.1.1.zip` **778,200 B（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a…`，内含 CI DLL **834,560 B（815.0 KiB）** / SHA-256 `1a2c277d…`（PE machine `0x014C`、opt magic `0x10B`、资源目录 RVA `0x000CA000`/大小 848/`.rsrc`、`RT_VERSION` 根条目、`GetFileVersionInfo` 为 `1.1.1.0`、UA `RBRi18n-rust/1.1.1`）；已下载验证；与本地构建（zip 777,391 B / DLL 839,168 B）不同，以 Release 资产为准；Gitee 镜像 `main`/tag `v1.1.1` 已同步到 `ef3129b`。历史：`v1.0.0` 首次发布——推送 `v1.0.0` 标签触发 `Build & Release` 成功（仓库重建后重新运行），Release <https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.0.0>，CI 资产 `RBRi18n-rust-v1.0.0.zip` 为 769,802 B（CI clean 构建，大小与本地产物可能略有差异）。`v1.1.0` 增量发布——版本提交 `d1914f6…` 的附注标签 `v1.1.0` 触发 run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（run_number=2，`Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.0`，head_sha `d1914f6…`；2026-12-23 15:43:52 UTC 创建、15:45:24 UTC 更新）completed/success；Checkout、Rust toolchain、Show versions、Build、Extract version、Package、Generate release notes、Upload zip、Post Checkout 全部 success，无测试步骤。Release id 494825872，名称 `RBRi18n-rust v1.1.0`，tag `v1.1.0`，非 draft/非 prerelease，published 2026-12-23 15:45:19 UTC（上海 23:45:19）：<https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.0>。CI 资产 `RBRi18n-rust-v1.1.0.zip` **777,668 B / SHA-256 `b972f0ca…`**，内含 CI DLL **833,536 B / SHA-256 `61254b64…`**（均与本地 776,964 B / 838,144 B 不同，详见 §10.4）。Gitee 镜像 `main` 与 tag `v1.1.0` 已同步到 `d1914f6` |

### 10.4 最终一致性记录

- 当前版本与本地产物（2026-12-24，RBRi18n-rust **1.1.1**，**已发布（2026-12-24）**；纯 Rust hook 引擎版，相对 v1.1.0 的主要变更是修复缺失的 PE 版本元数据：DLL 嵌入 VERSIONINFO，预期启动器显示 `RBRi18n-rust (1.1.1.0)`；**本地构建，非 Release 资产**）：`Release\RBRi18n-rust.dll` **839,168 bytes**（819.5 KiB；Cargo 原始产物 `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` 同字节），SHA-256 `D0573CA495AFA907D7F8C34836D51AB9630019CF87076B55DB2F85EB8FCAD8A8`；`Release\RBRi18n-rust-v1.1.1.zip` **777,391 bytes（759.2 KiB）/ 8 条目**，SHA-256 `3F5FDD04D79F846C7BF4AF9407AA9057C624ACED7D3E36ADDEADE535402E65E4`；zip 内 `Plugins/RBRi18n-rust.dll` 与磁盘 DLL 逐字节一致（SHA-256 均为 `D0573CA4…`）；Translation 7 个文件未变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes；合计约 1.68 MiB）。PE machine `0x014C`；`GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`；资源目录 RVA `0x000CB000`/大小 848/`.rsrc`、`RT_VERSION` 根条目存在。zip 大小/哈希随打包时间与构建变化，DLL 的 SHA-256 同样可能随 clean 重建变化，因此不固定记录。**本地产物未上传；正式 Release 资产是 CI clean 构建（zip 778,200 B / DLL 834,560 B，见下条），与本地数字不同，不混用。**
- v1.1.1 变更与本地验证记录（2026-12-24，已发布）：主要修复为 PE 版本元数据缺失——`Cargo.toml` 版本 `1.1.1`，新增 `[build-dependencies] winresource = { version = "=0.1.34", default-features = false }`（`Cargo.lock` 新增 `winresource 0.1.34` 与 `version_check 0.9.5`，`rbri18n-rust` 版本 `1.1.1`）；`build.rs`（3,768 B）强制 x86 + Windows + MSVC，从 `CARGO_PKG_VERSION` 派生四段版本 `1.1.1.0`，经 `winresource` 调用 MSVC `rc.exe` 生成并链接 VERSIONINFO（language `0x0409`/`040904B0`、`FILETYPE VFT_DLL`(2)、`FileVersion`/`ProductVersion`=`1.1.1.0`、`ProductName`=`RBRi18n-rust`、`FileDescription`=`RBRi18n-rust - Internationalization plugin for Richard Burns Rally`、`OriginalFilename`=`RBRi18n-rust.dll`、`InternalName`=`RBRi18n-rust`、`LegalCopyright`=`MIT License`），仍不编译 C 源码，`rc.exe` 仅构建期使用；`scripts/build.ps1` 在 PE machine 检查后读取 `Cargo.toml` 版本并断言 `FileVersion`/`ProductVersion` 均为 `<version>.0`（当前 `1.1.1.0`）、打印两值；`scripts/package.ps1` 默认 `-Version 1.1.1`；`src/updater.rs` 的 `USER_AGENT` 为 `RBRi18n-rust/1.1.1`；README 中英文补充 `rc.exe` 前置条件、当前版本 `1.1.1`、预期启动器显示与 1.1.1 打包示例；workflow 仅注释示例改为 `v1.1.1`，行为不变。修复提交 `0e7bfdb`（`fix(build): 为 DLL 嵌入 PE 版本资源`）。本地验证：`cargo fmt --all -- --check` 通过、`cargo check --target i686-pc-windows-msvc` 通过、`scripts/build.ps1` 通过、`scripts/package.ps1 -Version 1.1.1 -SkipBuild` 通过；`GetFileVersionInfo` 与 PE 解析确认资源（见 §10.3）；DLL 含 `RBRi18n-rust/1.1.1`、不含旧 `RBRi18n-rust/1.1.0`。**启动器 UI 未实际打开验证**，仅确认资源值；预期显示 `RBRi18n-rust (1.1.1.0)`。**v1.1.1 已发布并验证：CI run、GitHub Release、标签与 Gitee 同步及 CI 资产见下条发布记录。**
- v1.1.1 发布记录（2026-12-24，已发布）：修复提交 `0e7bfdb0f04c20d5d610244cf0694a4130cbf799`（`fix(build): 为 DLL 嵌入 PE 版本资源`），版本提交 `ef3129bd62cd438fbd201e568c5802ebc280d45a`（`chore(release): 发布 RBRi18n-rust 1.1.1`）；发布时本地/远端 `origin/main` 与附注标签 `v1.1.1` 均指向 `ef3129b`（标签对象 `d2890c4b05c293b889e98da919f1816332b8870c`，tagger 时间 2026-12-24T00:16:36+08:00，标签消息 `RBRi18n-rust 1.1.1`）；发布后 `main` 追加了回填提交 `c402205` 及后续文档提交，标签 `v1.1.1` 保持指向 `ef3129b`；Gitee 镜像 `main` 已同步发布提交与回填提交（tag 对象 `d2890c4…`）。GitHub Actions run [51379414134](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51379414134)（run_number=3，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.1`，head_sha `ef3129bd62cd438fbd201e568c5802ebc280d45a`；创建 2026-12-23T16:16:52Z、更新/完成 2026-12-23T16:18:34Z）completed/success；job `build` 2026-12-23T16:16:55Z–16:18:34Z；步骤 [1] Set up job、[2] Checkout、[3] Install Rust toolchain（stable + i686 target）、[4] Show toolchain versions、[5] Build release DLL、[6] Extract version from tag、[7] Package release zip、[8] Generate release notes from commits、[9] Upload zip to GitHub Release、[18] Post Checkout、[19] Complete job 全部 success，无测试步骤（步骤成功状态来自 run 摘要，未下载 CI 日志）。GitHub Release id 494871775，名称 `RBRi18n-rust v1.1.1`，tag `v1.1.1`，非 draft、非 prerelease，created 2026-12-23T16:16:36Z，published 2026-12-23T16:18:30Z（上海时间 2026-12-24 00:18:30），作者 `github-actions[bot]`，URL <https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.1>。Release 资产（**CI clean 构建，已下载验证，与本地不同**）：`RBRi18n-rust-v1.1.1.zip` **778,200 bytes（759.96 KiB ≈ 760.0 KiB）/ 8 条目**，SHA-256 `709d226a21361f89db20e4f105be3eb826a72f58422bd672c6f93d2b2f053819`（GitHub digest 同值）；内含 `Plugins/RBRi18n-rust.dll` **834,560 bytes（815.0 KiB）**，SHA-256 `1a2c277d57bb6086fe466bfd0a9d20bf8e02b7ec24e5d3214281b79ba7871ad8`；CI DLL：PE machine `0x014C`、opt magic `0x10B`，资源目录 RVA `0x000CA000`/大小 848/`.rsrc`、`RT_VERSION` 根条目存在；`GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`、语言 `en-US`，`ProductName`、`FileDescription`、`OriginalFilename`、`InternalName`、`LegalCopyright` 均正确；二进制含 `RBRi18n-rust/1.1.1` UA、不含旧 `RBRi18n-rust/1.1.0`；其余 7 个 `Translation.*.json` 大小不变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes）。**CI 与本地构建不同**：本地 DLL 839,168 B / zip 777,391 B（SHA-256 `D0573CA4…` / `3F5FDD04…`，未上传），正式 Release 以 CI 834,560 B / 778,200 B 为准。**启动器 UI 未实际打开验证**；资源经 `GetFileVersionInfo` 与 PE 解析确认，预期显示 `RBRi18n-rust (1.1.1.0)`。
- v1.1.1 Release notes（2026-12-24）：由 `scripts/release-notes.ps1` 按 `v1.1.0...v1.1.1` 区间生成，覆盖 4 个提交（`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`；其中 `00065e5`/`66e5220` 为 v1.1.0 之后合入的两个文档提交，故为 4 个而非仅修复/版本提交），发布日期 2026-12-24，共 1327 字符、3 个 `##` 分组：`## 问题修复`（build 0e7bfdb）、`## 文档`（readme 00065e5、release 66e5220）、`## 维护`（release ef3129b 及子项），末尾 `**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.1.0...v1.1.1`；本地脚本输出与 GitHub Release 实际正文完全一致（仅换行归一化；实际正文见 CONTRIBUTING.md）。previous-tag 增量 release notes 由此在 `v1.1.0...v1.1.1` 区间再次验证。
- 历史 v1.0.0 记录（均为历史，不是当前产物）：`v1.0.0` 标签（提交 `3d99504`，2026-12-23）为首次发布，GitHub Actions 实跑成功，Release <https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.0.0> 的 CI 资产 `RBRi18n-rust-v1.0.0.zip` 为 **769,802 B**（CI clean 构建）；该标签时期的本地构建为 DLL **821,760 B** / zip **768,820 B**。此后合入 `main` 的 `885057a`（支持关闭自动更新并增加 Gitee 镜像回退）与 `8fcb14f`（缺失翻译按语言写入清单且不再写日志）在版本号仍为 1.0.0 时做过本地重建：先为 827,904 B DLL / 771,676 B zip，后为 838,144 B DLL / 776,961 B zip（SHA-256 `1E52C130…`）；这些重建**从未重新打标签、未上传、未更新 `v1.0.0` Release**。`Release` 目录中仍留存的旧本地 `RBRi18n-rust-v1.0.0.zip`（776,961 B）只是这段历史的本地留存，不是当前产物；上述功能已随 v1.1.0 发布（见下一条）。
- 历史 v1.1.0 发布记录（2026-12-23，已发布；不是当前版本）：版本提交 `d1914f6174510b9cf7dccba9b6b9558f0779222d`（`chore(release): 发布 RBRi18n-rust 1.1.0`），本地/远端 `main` 与附注标签 `v1.1.0` 均指向它（标签对象 `32e88337511c5d24f17d3efb2d8c896dc2383ef5`，标签消息 `RBRi18n-rust 1.1.0`）；Gitee 镜像 `main` 与 tag `v1.1.0` 已同步到该提交。GitHub Actions run [51372345100](https://github.com/XCLHove/RBRi18n-rust/actions/runs/51372345100)（run_number=2，workflow `Build & Release`，title `chore(release): 发布 RBRi18n-rust 1.1.0`，head_sha `d1914f6174510b9cf7dccba9b6b9558f0779222d`；创建 2026-12-23 15:43:52 UTC、更新 15:45:24 UTC）completed/success，Checkout、Rust toolchain、Show versions、Build、Extract version、Package、Generate release notes、Upload zip、Post Checkout 等全部 success，无测试步骤。GitHub Release id 494825872，名称 `RBRi18n-rust v1.1.0`，tag `v1.1.0`，非 draft、非 prerelease，published 2026-12-23 15:45:19 UTC（上海时间 23:45:19），URL <https://github.com/XCLHove/RBRi18n-rust/releases/tag/v1.1.0>。Release 资产（**CI clean 构建，已下载验证，与本地不同**）：`RBRi18n-rust-v1.1.0.zip` **777,668 bytes（759.4 KiB，约 759 KB）/ 8 条目**，SHA-256 `b972f0caa2bcb1622f6406244c17e00bfb4f73acbf8e8dddf48af781cc27da06`（GitHub digest 同值）；内含 `Plugins/RBRi18n-rust.dll` **833,536 bytes（814.0 KiB）**，SHA-256 `61254b64117c7bd95b3b283aab65321a809e38b562d907071214888a7759b8cf`，PE machine `0x014C`，含 `RBRi18n-rust/1.1.0` UA、不含旧 `RBRi18n-rust/1.0.0`；其余 7 个 `Translation.*.json` 大小不变（fi 244,474、hu 234,578、jp 261,887、pt 244,725、ru 300,455、zh-Hant 239,069、zh 240,387 bytes）。本地历史构建为 DLL 838,144 B / zip 776,964 B（本地 SHA-256 `CB5EFFF2…` / `4DC7F1ED…`），与 CI 资产不同，以 Release 资产为准。
- 自动更新配置与回退（2026-12-23 最终源码）：`[RBRi18n-rust] AutoUpdate` 默认 `true`，`false`/`0`/`no`/`off` 禁用，`true`/`1`/`yes`/`on` 启用（ASCII 大小写不敏感、允许首尾四种空白与成对双引号、无效值保持默认 `true`）；`RBR_I18N_RUST_DISABLE_UPDATE=1|true` 仍可禁用并覆盖 `AutoUpdate=true`；禁用只跳过更新线程，本地翻译照常加载。更新主源 GitHub `XCLHove/RBRi18n-rust`（`RBRi18n-rust` 目录、`main`），失败后整批回退 Gitee 镜像 `xclhove/RBRi18n-rust`；单源先下载并校验全部匹配文件到内存（单响应 16 MiB、单源暂存 64 MiB），全部成功后才逐文件临时文件 + 原子 rename + `load_file`，GitHub 完整成功时不触达 Gitee；回退/全失败/禁用日志见 §7.3 与 PARITY §5。详见 §7.3、PARITY P-111..P-126/D-40。本次在仓库外用临时验证（未提交）覆盖配置/禁用、mock 下的回退/失败保留/暂存与提交边界，并用真实 WinHTTP 跑通 GitHub 主源下载及 GitHub 404 后 Gitee API + 302 下载；Actions 工作流不包含这些网络验证，真实服务中断/限流、镜像滞后与真实 RBR 端到端未覆盖。
- 缺失翻译清单与缺失日志移除（D-39/D-41）：`plugin::initialize` 在初始 `load_dir` 后调用 `enable_missing_report(&i18n_dir, &settings.language)`；`translate_for(key)` 未命中时只记入按语言清单并原子写入 `missing-translation.<Language>.json`（`zh` / `zh-Hant` 各自独立），**不再写 `[WriteText]`/`[MenuText] Missing translation` 日志**；`TextSource`、`logged_misses`、`MISSING_TRANSLATION_FILE` 已删除。`load_dir` 与 `parse_remote_entries` 跳过**所有保留清单名**（任何以 `missing-translation.` 开头且以 `.<Language>.json` 结尾的名字，Unicode 小写不敏感；含带点语言/别名，如 `missing-translation.foo.zh.json` 在 `Language=zh` 下）；`load_file` 直接传当前活动清单路径返回 `false`（不加载/不改表/不记日志）；更新器对 `name` 与 URL 末段过滤，并拒绝尾随 `.`/空格的 URL 文件名；清单不是翻译源（非空手填值保留但不生效）；旧共享 `missing-translation.json` 不再读取或写入、不自动迁移；同语言旧 `null` 迁移为 `""`；启动/热重载自动清理已翻译项。本次仓库外临时验证（未提交、已移除）覆盖：无缺失日志、zh/zh-Hant 分文件、清单不加载、带点语言/别名保留名不加载不更新、`load_file` 对活动清单兜底、更新器拒绝尾随点/空格文件名、热重载清理、更新器跳过清单、非法语言禁用、旧 `null` 迁移。实现与维护流程见 §5.6、PARITY P-104/D-39/D-41；未在真实 RBR 内实跑（PARITY §7 第 14 条）。
- 发布自动化（2026-12-23）：Git 仓库重建后重新初始化并推送 `main`；首提交为 `feat: 首次发布 RBRi18n-rust 1.0.0`（中文提交信息）；附注标签 `v1.0.0` 触发 GitHub Actions 成功（历史记录），Release 名称 `RBRi18n-rust v1.0.0`，正文由 `scripts/release-notes.ps1` 从提交信息生成（新功能分组 + 正文子项 + 完整变更记录，中文标题/标签），上传 zip。`release-notes.ps1` 已在 PowerShell 7 与 Windows PowerShell 5.1 下验证（含无标签/多提交、previous tag 区间、破坏性变更、其他变更、Markdown 转义）。**`v1.1.0` 增量发布已验证（2026-12-23）**：版本提交 `d1914f6174510b9cf7dccba9b6b9558f0779222d`（`chore(release): 发布 RBRi18n-rust 1.1.0`）与附注标签 `v1.1.0`（标签对象 `32e88337511c5d24f17d3efb2d8c896dc2383ef5`，消息 `RBRi18n-rust 1.1.0`）推送后，run 51372345100 的 `Generate release notes` 成功按 `v1.0.0...v1.1.0` 区间（3 个提交：`885057a`、`8fcb14f`、`d1914f6`）生成中文 release notes：`## 新功能`（`translations` 8fcb14f、`updater` 885057a，各带正文子项）与 `## 维护`（`release` d1914f6 及子项），发布日期 2026-12-23，末尾 `**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.0.0...v1.1.0`；正文共 1136 字符、2 个 `##` 分组，与 Release 正文一致（实际正文见 CONTRIBUTING.md 的同段引用）。previous-tag 增量 release notes 由此在真实 CI 中验证；Gitee 镜像 `main` 与 tag `v1.1.0` 已同步到 `d1914f6`。**`v1.1.1` 增量发布已验证（2026-12-24）**：版本提交 `ef3129bd62cd438fbd201e568c5802ebc280d45a`（`chore(release): 发布 RBRi18n-rust 1.1.1`）与附注标签 `v1.1.1`（标签对象 `d2890c4b05c293b889e98da919f1816332b8870c`，消息 `RBRi18n-rust 1.1.1`）推送后，run 51379414134 的 `Generate release notes` 成功按 `v1.1.0...v1.1.1` 区间（4 个提交：`0e7bfdb`、`00065e5`、`66e5220`、`ef3129b`）生成中文 release notes：`## 问题修复`（`build` 0e7bfdb）、`## 文档`（`readme` 00065e5、`release` 66e5220）、`## 维护`（`release` ef3129b 及子项），发布日期 2026-12-24，末尾 `**完整变更记录**：https://github.com/XCLHove/RBRi18n-rust/compare/v1.1.0...v1.1.1`；正文共 1327 字符、3 个 `##` 分组，与 Release 正文一致（本地脚本输出与实际正文一致，仅换行归一化；实际正文见 CONTRIBUTING.md 的同段引用）。previous-tag 增量 release notes 在 `v1.1.0...v1.1.1` 区间再次验证；Gitee 镜像 `main` 与 tag `v1.1.1` 已同步到 `ef3129b`。
- PE 依赖仅系统 DLL（无 VC++ 运行库）；静态 CRT 生效；v1.1.1 起资源目录含 `RT_VERSION` 版本资源（本地 DLL：RVA `0x000CB000`/大小 848/`.rsrc`；CI Release DLL：RVA `0x000CA000`/大小 848/`.rsrc`；两者 `GetFileVersionInfo` 的 `FileVersion`/`ProductVersion` 均为 `1.1.1.0`）；历史：v1.1.0 及更早资源目录为空（无 PE 版本资源）。`third_party/` 不存在；`scripts/` 仅 `build.ps1`、`package.ps1`、`release-notes.ps1`（发布说明生成，不是测试）；`tools/` 与图片资源已删除。
- **仓库不含自动化测试**：单元测试、E2E 宿主与测试脚本已按要求移除；本文档与 PARITY 不引用任何测试数量/断言结果。
- 已知限制/未验证项：见 [PARITY.md](PARITY.md) §7；README 按用户要求仅保留项目说明、上游仓库地址、项目原理、配置与构建流程，不再包含差异/限制摘要（自动更新源/回退与 `AutoUpdate`、按语言缺失清单属于配置说明）。剩余未验证主要是**真实 RBR 游戏内运行**（真实 D3D9/Reset/全屏/字体观感/多 DPI）及按语言缺失清单/缺失日志移除与保留清单名/加载/更新器加固的真实 RBR 端到端（仓库外临时验证已覆盖逻辑，测试未保留）；GitHub Actions 已针对 `v1.0.0`（首次发布）、`v1.1.0`（增量发布，run 51372345100）与 `v1.1.1`（增量发布，run 51379414134）各实跑成功一次（前两者为历史），`v1.0.0...v1.1.0` 与 `v1.1.0...v1.1.1` 的增量 release notes 均已在真实 CI 验证；**`v1.1.1` 的步骤成功状态来自 run 摘要，未下载/核对 CI 日志**；GitHub/Gitee API 限流、镜像滞后/一致性、真实服务中断等未覆盖（主源下载与 GitHub 404→Gitee 回退已用真实 WinHTTP 临时验证）；纯 Rust hook 引擎的线程挂起/回退路径亦未在真实 RBR 多线程环境中验证。**启动器 UI 未实际打开验证**：本地与 CI Release DLL 的 PE VERSIONINFO 仅由 `GetFileVersionInfo` 与 PE 解析确认，预期显示 `RBRi18n-rust (1.1.1.0)`；真实 RBR 启动器中的显示效果仍需实机确认。本地 v1.1.1 构建的 DLL/zip 未上传；`v1.1.1` Release 使用 CI clean 构建（834,560 B DLL / 778,200 B zip），历史 `v1.1.0` Release 使用 CI clean 构建（833,536 B DLL / 777,668 B zip），`v1.0.0` Release 仍为历史 CI 资产 769,802 B，均不随本地重建更新。

---

## 11. 致谢与许可（源项目）

- `LICENSE`：MIT License，Copyright (c) 2026 Steven Lee and RBRi18n Contributors。
- `RBR/RBRAPI.h` 文件头：RBR API 内存地址与结构参考 [MIKA-N RBRAPI](https://github.com/mika-n)，MIT 风格许可（要求保留版权/许可声明；衍生作品开源并公开修改）。Rust 版保留了该归属说明。
- `DirectX/D3D9Font/SharedFont.*` 文件头：源自 [agrippa1994/DX9-Overlay-API](https://github.com/agrippa1994/DX9-Overlay-API)（注释称其以 **LGPL v3** 许可分发）；`D3DFont` 源自 DX9 SDK 的 `CD3DFont` 并改写为 2D。Rust 版字体模块是依据该思路/行为重写的干净实现，仍需在 README 与源码头保留对 DX9-Overlay-API（LGPL v3）与 DX9 `CD3DFont` 的 attribution；不直接复制其代码。具体许可兼容性以项目 `LICENSE` 与最终发布说明为准。
- `ThirdParty/MinHook`（**仅上游原版**）：BSD 2-Clause（`LICENSE.txt`，Copyright (C) 2009-2017 Tsuda Kageyu）；原 C++ 工程链接 `libMinHook.x86.lib`。**RBRi18n-rust 不 vendor、不链接 MinHook**：`third_party/` 已删除，hook 引擎改由纯 Rust 的 `detour 0.11.1`（BSD-2-Clause，Copyright (C) 2017 Elliott Linder，[darfink/detour-rs](https://github.com/darfink/detour-rs)）及其依赖 `iced-x86 1.22.0`（MIT，[icedland/iced](https://github.com/icedland/iced)）、`region 4.0.2`（MIT）等实现；`Cargo.lock` 记录全部传递依赖。
- 原 C++ 使用 `nlohmann/json`（MIT）与 `SimpleIni`（MIT）；Rust 版改用 `serde`/`serde_json`（MIT/Apache-2.0）与自研 INI 解析，不再包含这两个库。
- Rust 依赖许可：`windows`（MIT/Apache-2.0）、`serde`/`serde_json`（MIT/Apache-2.0）、`detour`（BSD-2-Clause）、`iced-x86`（MIT）、`region`（MIT）、`windows-sys`（MIT/Apache-2.0）、`mach2`（BSD-2-Clause OR MIT OR Apache-2.0）、`lazy_static`（MIT OR Apache-2.0）、`libc`/`cfg-if`/`bitflags` 等传递依赖。**构建依赖（仅构建期，不随 DLL 分发）**：`winresource 0.1.34`（MIT）、其传递依赖 `version_check 0.9.5`（MIT/Apache-2.0）；`Cargo.toml` 对 `winresource` 设置 `default-features = false`。**没有 dev-dependencies**（`tempfile` 已移除）；`cc` 已移除，不编译 C 源码。
