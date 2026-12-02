# Noia DNF

Noia DNF 是一款用 Rust 和 GPUI Kit 构建的 Windows x64 桌面工具。它支持在 DNF 前台按住选定的按键连发，松开即停。可以在键盘布局上选择按键，并通过滑块或手动输入调整间隔，从 5 到 1000 ms，默认 50 ms。应用提供简体中文和英文界面，支持系统托盘和单实例运行。

## 安装和使用

从 [GitHub Releases](https://github.com/ZDYoung0519/noia-dnf/releases) 下载安装器，或解压便携版 ZIP 后运行 `noia-dnf.exe`。安装器支持自定义目录和桌面快捷方式。应用直接使用当前进程权限运行，不会自动请求 UAC 提权。点击主窗口关闭按钮或按 Alt+F4 会隐藏到后台，连发等功能继续运行；单击托盘图标、选择托盘“显示”或再次启动程序可恢复窗口，托盘“退出”才会结束程序。语言和连发设置保存在可执行文件旁的 `settings/`。

DPS 悬浮窗的开关和各显示器上的拖动位置保存在可执行文件旁的 `settings/dps.json`，下次启动时自动恢复。

在 **设置 → DNF 经典版客户端** 选择客户端目录，路径和主题、语言、开机启动一起保存在可执行文件旁的 `settings/general.json`。支持选择安装根目录、`DNFC_Data` 或 `StreamingAssets/aa`，试衣间统一读取这项设置。

点击侧边栏 **休闲暖暖 → 试衣间** 打开独立窗口，再次点击激活现有窗口。独立窗口使用可拖动的自定义标题栏，支持最小化和关闭；关闭会销毁试衣间视图、取消后台加载并释放资源索引、纹理、图标和预览缓存，主程序继续运行。试衣间提供六职业动画、九宫格换装、武器选择和搜索。顶部从客户端创建角色 UI 直接读取六职业头像。人物预览使用 264×224 画布和固定 1.25 倍像素比例，套装卡片使用 136×176 画布和 1 倍比例；统一按客户端动作原点定位，保留职业身高差异，切换动作不重新缩放。播放/暂停按钮位于预览左上角，穿戴图标为 44×44、槽位为 48×48，右侧穿戴槽垂直居中。部位图标每页 7 行 × 12 列，穿戴栏优先加载、候选图标整页提交显示，最近图标按职业缓存（最多 512 个、4 MiB），过期页面任务会取消；套装画廊每页 2 行 × 4 列。内置 85 套按客户端物品名称及商城商品排序整理的预设，另有六职业默认装扮；原有本地搭配仍可浏览。包括此前未命中的 9 组：试衣间仅跳过未找到的图集，保留同部位可读取图层，不额外标记；这是一项预览容错策略，不代表资源完整。应用单件或套装时保留当前人物并显示加载圆环，完成后替换动画。未配置客户端时居中显示设置入口，已配置时显示独立加载状态。画廊只合成 rest 第一帧，并缓存最近 32 张缩略图；PNG 缓存位于窗口专用临时目录，每个客户端资源版本最多 256 张；关闭后待在途任务结束自动删除，也清理旧 settings/cache/wardrobe 下可识别的缓存 PNG。窗口内回看复用缓存，关闭后再次打开重新加载；缓存不可写时仍可正常预览。预设来源保留在卡片提示中，不标为官方套装或猜测发行年份。**模型补丁** 当前仅提供入口。

在设置中打开 **登录 Windows 时启动到托盘** 后，当前 Windows 用户下次登录时即可从托盘打开 NoiA。开关默认关闭，以 `general.json` 为准，启动时同步 Windows 任务计划程序；设置失败会显示错误，保留原来的配置值。管理员使用受保护的安装目录时，登录启动沿用已授权的高权限。便携版、普通账户和普通用户可修改的安装目录使用常规权限任务，应用启动时不再自动提权。原地升级保留该选项，卸载时清理指向该安装目录的任务。删除便携版前可先关闭开关。

侧边栏左下角的版本号会打开关于页，显示 Logo、当前版本和最近的更新日志。启动时会自动检查更新。检查期间显示转圈，发现新版后自动下载，圆环显示实际下载百分比。校验通过后，点击 **等待升级** 并确认即可重启安装。选择 **稍后** 可以继续使用当前版本。点击 **最新版本** 可再次检查，网络或校验失败时可点击 **重试更新**。

## 本地开发

开发构建对 `noia-dnf-resources` 和 `texture2ddecoder` 单独启用优化，减少首次预览时的解析、解码和合成耗时；UI 仍使用普通开发构建，纹理缓存容量保持不变。

在 Windows x64 上安装 Rust 的 `stable-x86_64-pc-windows-msvc` 工具链、Visual Studio C++ Build Tools 和 Windows SDK。制作安装器还需要 NSIS 3。

```powershell
$env:RUST_BACKTRACE = "1"
cargo run --locked -p noia-dnf
cargo test --workspace --locked --release
```

程序保持 Windows GUI 子系统，不弹出控制台窗口。Rust panic 会将位置和调用栈写入 EXE 同目录的 `crash.log`；该位置无法写入时使用 `%TEMP%/Noia-DNF/crash.log`。原生系统异常不一定触发 Rust panic 日志。

主程序和 GPUI 界面在 `src/`。独立库 `crates/noia-updater/` 负责读取清单、比较语义版本、下载并校验安装器，以及启动升级。`crates/noia-dnf-resources/` 负责只读解析本地经典版客户端的物品、时装、武器、图集与基础动作，使用和导出示例见[资源库说明](crates/noia-dnf-resources/README.md)。工作区不依赖其他 Noia 项目的源码。

### 应用结构与配置

试衣间保留在主应用 crate，按功能组织模块：

```text
src/
  main.rs                  # 入口与 panic 日志
  app/                     # 启动、主窗口、导航、全局状态、托盘
  config/                  # AppSettings、客户端路径校验、JSON 原子读写
  features/
    settings/              # 通用设置页面
    rapid_fire/            # 连发设置、键盘布局、引擎和页面
    dps/                   # 悬浮窗及自己的设置
    wardrobe/              # 独立窗口、会话、加载、动画、缓存、局部组件
    about/                 # 关于页面
    update/                # 更新交互
  ui/                      # 通用组件、资源和翻译辅助
  platform/windows/        # 启动任务、单实例、游戏窗口和权限
```

`app` 负责连接功能模块；功能各自维护自己的状态、视图和配置。`config` 不依赖 GPUI；`AppState` 将 `AppSettings` 应用到界面和系统，保存成功后再更新界面状态。试衣间通过应用传入的客户端路径加载资源，不单独保存路径。

所有配置均位于 EXE 旁的 `settings/`，首次使用时创建。此次配置结构从头实现，不迁移或读取旧的配置文件。

| 文件 | 负责的设置 |
| --- | --- |
| `general.json` | 主题、语言、开机启动、客户端路径 |
| `rapid_fire.json` | 连发按键与间隔 |
| `dps.json` | DPS 开关与各显示器位置 |
| `wardrobe.json` | 本地试衣间预设 |

`general.json` 的默认内容：

```json
{
  "theme": "system",
  "language": "zh-CN",
  "autostart": false,
  "client_path": null
}
```

主题支持 `dark`、`light` 和 `system`，跟随系统时响应系统外观变化；语言支持 `zh-CN` 和 `en`。选择客户端后，`client_path` 为本地目录的绝对路径。配置使用临时文件替换写入，解析失败时保留原文件并显示错误。

## 配置更新源

仓库根目录的 `.env` 指定 GitHub Releases 地址。构建环境中同名变量优先，适合 CI 和 fork。地址在构建时写入客户端，打包脚本也用它生成附件链接。

```dotenv
NOIA_RELEASE_URL=https://github.com/ZDYoung0519/noia-dnf/releases
```

客户端通过 GitHub 和六个镜像并行读取 `<NOIA_RELEASE_URL>/latest/download/latest.json`，按完整清单的响应耗时选择下载渠道。它用 GitHub API 的 SHA-256 或 GitHub 直连清单核对镜像内容，跳过过期或不匹配的镜像。如果两种官方来源都不可用，本次检查会提示重试。下载中断或安装包校验失败时自动尝试下一条渠道。

清单使用 `schema_version: 1`，包含版本、双语更新日志和 `assets.windows-x86_64` 下的安装器 URL、字节数及 SHA-256。客户端只接受配置仓库中对应版本标签的安装器。安装版原地升级，便携版只替换当前目录的主程序，两种方式均保留 `settings/`。

## 打包和发布

第一次发布前安装 GitHub CLI，运行 `gh auth login` 登录对发布仓库有写入权限的账号。CI 可以设置 `GH_TOKEN`。

先在根目录 `change_log.json` 的 `releases` 数组开头写好新版本的中英文更新内容，保留历史条目。仓库已包含 `0.1.0` 和预写的 `0.1.1`。发布时只需运行：

```powershell
.\scripts\build-release.ps1
```

根据提示选 Patch、Minor、Major，也可以输入完整版本号。选择 `0.1.1` 时，脚本先核对该条日志，再更新主程序的 `Cargo.toml` 和 `Cargo.lock`。它将**全部未被 Git 忽略的项目改动**（含已暂存、未暂存、新增及删除）一起提交。测试和打包成功后，脚本推送当前分支到 `origin`，为发布提交创建 GitHub 标签，并核验安装器、便携版和清单的 SHA-256 后将草稿发布为 **Latest**。`latest.json` 与 GitHub Release 正文均使用所选版本的日志。

| 命令 | 用途 |
| --- | --- |
| `.\scripts\build-release.ps1 -Version 0.1.1` | 直接选择已写好日志的新版本 |
| `.\scripts\build-release.ps1 -Increment 1` | 自动选择下一个 Patch；2 为 Minor，3 为 Major |
| `.\scripts\build-release.ps1 -Resume` | 版本已提交后，按当前提交重试构建、推送或继续上传草稿 |
| `.\scripts\build-release.ps1 -BuildOnly` | 本地测试及打包当前版本，不修改版本、不提交、不上传 |

发布命令使用 `origin` 同步源码，并使用 `.env` 指向的 GitHub Releases 仓库发布。该仓库需要包含对应的源码提交。需要指定 NSIS 路径时，可传入 `-MakeNsis 'C:\Tools\NSIS\makensis.exe'`。单独制作安装包也可以使用 `.\scripts\build-installer.ps1`。

| 默认输出路径 | 用途 |
| --- | --- |
| `target/installer/Noia-DNF-<版本>-windows-x64-setup.exe` | 安装和应用内升级 |
| `target/installer/latest.json` | 客户端更新清单 |
| `target/Noia-DNF-windows-x64.zip` | 便携版 |

发布后可查看[线上更新清单](https://github.com/ZDYoung0519/noia-dnf/releases/latest/download/latest.json)。首个支持更新器的版本需手动安装一次，后续版本可在客户端升级。
