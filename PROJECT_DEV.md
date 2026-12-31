# PROJECT_DEV.md（初雪 FirstSnow Windows 原生版开发文档）

## 架构概览

- **产品名称**：初雪 / FirstSnow（二进制名 `FirstSnow.exe`，包名 `firstsnow`）
- **语言与构建**：Rust 2021 + `windows` 0.61 crate + `build.rs`（自动调用 Windows SDK `rc.exe` 嵌入多尺寸 `assets/app.ico`，并并行调用 `fxc.exe /O1` 离线预编译全部 12 份 HLSL 着色器为 `.cso` 字节码）
- **渲染管线**：Direct3D 11 + DXGI Flip-Sequential (`DXGI_ALPHA_MODE_PREMULTIPLIED`) + DirectComposition 硬件零拷贝透明覆盖层
  - 零耗时 `include_bytes!` 加载 12 份离线 `.cso` 字节码，消除启动时运行时 `D3DCompile` 约 40s 阻塞
  - 显式设置 `D3D11_CULL_NONE` 光栅化状态（防止 `figV` Y 轴翻转导致 8 种住客被背面剔除）
  - 全屏暂停检测使用 `SHQueryUserNotificationState() == QUNS_RUNNING_D3D_FULL_SCREEN`（避免任务栏自动隐藏时普通最大化窗口误判为全屏）
  - 全世界物理/绘图统一采用主屏逻辑 DIPs 坐标系，`Uniforms.scale` 负责亚像素抗锯齿
- **着色器（1:1 移植自原版全部 10 份 Metal Shader）**：
  - `src/shaders/common.hlsl`：三层视差雪/花瓣/落叶/雨丝与高度场堆积物（含 `saturate` 防高亮截断）
  - `src/shaders/sprites.hlsl`：全部 31 种程序化 SDF Sprite（SK 0..30）及 NASA 月面/银河贴图（已修复 `SK::Glow` / `SK::Star` / `SK::Beam` 在 DirectComposition 透明区域 Premultiplied Alpha 截断）
  - `src/shaders/residents.hlsl`：全部 8 种 SDF 黏土质感住客（雪人/浴衣小孩/醒狮/玉兔/绣眼鸟/青蛙/松鼠/喜鹊）
  - `src/shaders/fireworks.hlsl`：解析式烟花星轨（8 段拖尾、变色、闪烁、点灭、白热辉光，已修复透明区域 Alpha 输出）
  - `src/shaders/label.hlsl`：DirectWrite/GDI 文字贴图集（福字、春联卷轴、愿望签）
- **GPU 缓冲与流畅度**：
  - `DynStructuredBuffer` 严格按 `StructureByteStride` 整数倍对齐 `ByteWidth`（防止 D3D11 `CreateBuffer` 对 48B/80B 结构体返回 `E_INVALIDARG`）
  - 拆分 `occ`（天空/远景雪花/烟花遮挡：排除全屏铺满底窗）与 `win_occ`（窗口积雪遮挡：保留全量真实 Z 序），并拆分三层雪花独立动态缓冲（`b_flakes_far` / `b_flakes_mid` / `b_flakes_near`）与复用 `tmp_far` / `tmp_mid` / `tmp_near`
  - 升级三缓冲 `DXGI_SWAP_EFFECT_FLIP_DISCARD` + 硬件 VSync（插电 `SyncInterval=1`，电池 `SyncInterval=2`），移除双重 `sleep` 节流
- **穿透与自动隐藏任务栏**：
  - 覆盖层使用 `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`（严禁调用 `SetLayeredWindowAttributes`）+ `WM_NCHITTEST` 返回 `HTTRANSPARENT`
  - 通过 `SHAppBarMessage(ABM_GETSTATE / ABM_GETTASKBARPOS)` 检测 `ABS_AUTOHIDE` 与停靠边，在该边内缩 2px 物理像素保留 Windows 自动隐藏唤醒热区
- **控制面板**：Direct2D + DirectWrite + DWM 圆角，内嵌原版 `assets/icon.png` 与 9 张 `assets/scenes/*.jpg` 实景缩略图；完整支持 `system` / `light` / `dark` 三种主题模式，严格遵守 `SetDpi(dpi, dpi)` 自适应缩放
- **音频引擎**：Windows 原生 `waveOut` 实时合成（1:1 移植原版 5 泛音列音齿合成器 + 4097 点正弦查找表 + 立体声大厅混响 28% 湿声 + 4 首完整长乐谱含和弦伴奏与末两小节渐慢 + 立体声距离延迟烟花/鞭炮音效）
- **数据存储**：`%APPDATA%\FirstSnow\config.json`（兼容迁移旧路径 `%APPDATA%\com.chuxue.windows\config.json`）

## 构建产物与维护

- 唯一产物路径：`dist-release/FirstSnow.exe`（已加入 `.gitignore`）
- 覆盖前结束旧 `chuxue` / `FirstSnow` 进程，校验复制成功后清理 `target/` 缓存

## 环境变量与密钥

- 软件运行时无外部云服务、无 API 密钥、无需联网
- 本地发布配置（存放于根目录 `.env`，已加入 `.gitignore`，严禁提交）：
  - `GITHUB_TOKEN`（GitHub 推送/发版用 Token）
  - `GITHUB_REPO`（目标仓库，当前为 `69fl/FirstSnow`）

## 更新日志

- **v2.0.2**（2026-12-31）：
  - **彻底根治积雪缺失与细节时有时无**：修复 `DynStructuredBuffer::upload` 的 `ByteWidth` 未按 `StructureByteStride` 整数倍对齐（`4096 % 48 = 16 ≠ 0`、`4096 % 80 = 16 ≠ 0`）导致 D3D11 `CreateBuffer` 返回 `E_INVALIDARG` 的致命 bug；同时修复 `SK::Glow` / `SK::Star` / `SK::Beam` / `starF` 在 DirectComposition Premultiplied Alpha 下的发光截断问题与 `flakeF` 高亮溢出。
  - **1:1 复刻底部雪面彩灯带与厚实积雪**：将 C7 彩灯带从顶部移回底部雪坡 `s.top_at(x)`，铺设连贯黑电线 + 34px 间隔 5 色微倾灯泡 + 双层暖光晕；新增 `Surface.vis[]` 遮挡标记、`prefill` 初始厚雪与贴顶窗口过滤；自动隐藏任务栏下将底边 `ground_surfs` 设于 `max_y - 4.0`（`cap = 18.0, mean = 12.0`），住客站位严格跟随 `top_at(x)`；补齐鼠标划过吹雪与新春自动鞭炮音效。
  - **拆分遮挡数组与优化窗口过滤**：拆分 `occ`（排除铺满全屏底窗，保留满屏三层飘雪与天空/烟花特效）与 `win_occ`（全量窗口 Z 序供窗口积雪遮挡）；过滤第三方透明穿透覆盖层与系统幽灵宿主类。
  - **极致流畅度优化**：SwapChain 升级为三缓冲 `DXGI_SWAP_EFFECT_FLIP_DISCARD`，拆分三层雪花缓冲并复用打包 Vec，移除主循环双重 `sleep` 节流，改为插电 `SyncInterval=1` / 电池 `SyncInterval=2` 硬件 VSync 驱动。
  - **1:1 完整升级八音盒与烟花音效**：移植原版 4 首完整乐谱（含和弦伴奏、末尾两小节渐慢与人性化微抖动）、5 泛音列音齿合成器（4097 点查表、1.8ms 起音）及立体声大厅混响（28% 湿声）；对齐烟花 `Boom`（3.2s）、`Crackle`（2.2s）、`Launch`（0.9s）参数。
  - **新增单测与真机多场景截屏核验**：新增 `structured_buffer_alignment_valid` 单元测试（3/3 passed, `0.00s`）；真机截屏确认记事本窗口顶边厚实圆角白雪、屏幕底部厚雪 + 连贯黑电线 + 五彩发光 C7 灯带 + 三只雪人、满屏三层飘雪、跨年倒数金色光点及鼠标穿透（`hit_firstsnow=False`）全部正常。
- **v2.0.1**（2026-12-31）：
  - **修复启动无响应/无托盘/无画面**：将全部 12 份 HLSL 着色器由运行时 `D3DCompile`（阻塞 ~40.5s）改为 `build.rs` 并行调用 `fxc.exe /O1` 离线预编译为 `.cso` 字节码，移除 `Win32_Graphics_Direct3D_Fxc` 依赖；同时将 `Shell_NotifyIconW(NIM_ADD)` 提前至 `CreateWindowExW` 后立即注册，并回拨 `last` 时间戳实现启动即刻渲染首帧。
  - **修复自动隐藏任务栏下全屏误判**：`Desk::is_foreground_fullscreen()` 改为调用 `SHQueryUserNotificationState()`，仅在 `QUNS_RUNNING_D3D_FULL_SCREEN` 时暂停渲染。
  - **二次启动自动弹出控制面板**：单实例检测到已运行实例时发送 `WM_SHOW_PANEL`（`WM_APP + 2`）唤醒已有控制面板并置前。
  - **修复控制面板底部裁切**：调整布局至 `380×736` DIPs，压缩纵向间距，确保「抖落积雪」「再倒数一次」「自启开关」「退出」等全部控件在 1080p @ 125% DPI 下完整可见。
  - **真机验证通过**：1.57s 启动就绪、窗口响应 `WM_NULL`、覆盖层底边内缩 2px (`1920×1078`)、`WindowFromPoint` 屏幕中央及底边均穿透不命中自身、桌面飘雪/雪人及完整控制面板均已截屏目视确认。
- **v2.0.0**（2026-12-31）：完整 1:1 移植原版全部 10 份 Metal Shader 与 9 大场景/住客交互；导入原版 9 张场景缩略图与高清多尺寸图标并更名为 **FirstSnow**；修复 D3D11 背面剔除导致雪人/住客不可见的致命问题；统一高 DPI 逻辑点坐标系；彻底修复覆盖层鼠标穿透与自动隐藏任务栏 2px 唤醒热区；新增着色器编译与农历节日单元测试。
- **v1.0.1**（2026-12-31）：修复高 DPI 面板裁切与初步鼠标穿透。
- **v1.0.0**（2026-12-30）：初始 Windows 版本。
