# 架构说明

本项目采用 **双分层窗口 + 全局鼠标/音量键钩子 + 灰色小圆点系统指针 + WinMM 三缓冲混音线程**，聚焦 **椒盐灰雪纳瑞** 3D 贴纸形象与洞洞球 / 网球玩法，仅依赖两个 crate：
- `tiny-skia`：CPU 抗锯齿矢量绘制（及预览/QA PNG 导出），单帧约 `1.6 ms`。
- `windows-sys`：轻量 Win32 FFI（分层窗口、系统光标、托盘、全局热键、低级鼠标/键盘钩子、WinMM 音频）。

## 模块职责与数据流

```text
WH_MOUSE_LL (Down/Move/Up) + WH_KEYBOARD_LL (hook.rs)
   └─ try_lock 入队 ─▶ AppState::tick (win32/app.rs, 16ms)
                          ├─ GetCursorPos / GetAsyncKeyState 兜底
                          ├─ PetController::step (controller.rs)
                          │     ├─ sin(22°) 地面追随 (REACH=41.8 + 后退/侧闪避让)
                          │     ├─ ShakeDetector + 画圈检测 (Purr360 / SpinFall)
                          │     ├─ 玩球模式 (InterceptCatch / Chase / CatchHold / Return / Pant)
                          │     ├─ 按距离与起跳计算的动态体力/疲劳模型 + 16s 喘气/趴喘冷却
                          │     ├─ 随机闲暇生态 (ScratchBeg / EarScratch / HeadTilt / DogStretch / PlayBow / BellyUp / Sploot)
                          │     └─ 返回 Pose / 地面原点 / mouth_ball / ball_drop / 音效事件
                          ├─ AudioEngine (audio.rs) ── WinMM 三缓冲混音线程 (in_flight 跟踪)
                          ├─ YarnBall (yarn.rs) ────── 3D 滚动玩具、抛物线与落点预测
                          ├─ RigRenderer (renderer.rs) ─ CatOverlay (WS_EX_TRANSPARENT, 支持叼球分层渲染)
                          └─ depth-sort Z 序 (SetWindowPos)
```

## 玩具、抛球与音效要点

- **玩具与抛物线物理（`src/yarn.rs`）**：
  - 支持 `Yarn`（毛线球）、`TennisBall`（网球）和 `HoleyBall`（珊瑚橙紫孔洞洞球），`predict_landing` 与 `step` 共用空气阻力（`0.35`）与重力（`980.0`）估算落点。
  - **玩球模式拖拽抛球**：因 `WS_EX_NOACTIVATE` 窗口无法稳定持有 `SetCapture`，雪纳瑞抓球/拖拽/松手完全由全局 `WH_MOUSE_LL`（含 `WM_LBUTTONUP`）+ `GetCursorPos` 轨迹历史驱动，确保松手抛物线顺滑可控。
  - **像素级叼球渲染**：嘴里叼球时通过 `render_at_with_toy` 直接画在宠物图层上并锁定于 `rig.hp(0.0, -12.6, 32.0)`（上层覆以胡子夹口，压制伸舌与闭嘴线），隐藏独立玩具窗消除 1 帧滞后。
  - `opaque_hit_test` 匹配实际不透明像素；`Mask` 缓冲按尺寸跨帧复用。
- **动态体力与休息（`src/controller.rs`）**：
  - 单趟疲劳值 = `0.090 + min(dist_px * 0.000145, 0.28) + (起跳 ? 0.020 : 0)`，在 `step_fetch_run` 中按实际逻辑距离累加，未疲惫且 `Idle` 时每秒自然恢复 `0.012`。
  - 累计满 `1.0` 进入 `FetchPhase::Pant`（`16s`）：奇数轮先坐喘 `5.5s` 再趴平（`Sploot`）吐舌喘气 `10.5s`，偶数轮直接趴平喘气 `16s`；期间不因鼠标移动打断，`fx.zzz = 0.0`。
- **音频（`src/audio.rs`）**：
  - 内嵌 **11 条** 22.05kHz mono PCM16 WAV（含合成狗叫 `bark1..2` / `yip1` 与互动/喘气/环境音；已移除猫叫音频）。
  - `audio_thread_main` 以 `in_flight: [bool; 3]` 跟踪缓冲归还状态，`shots` 队列上限 `MAX_SHOTS = 16`；`--test-sound` 实测写入并等待 `WHDR_DONE`。
  - `VolumeUp` 触发大声叫，`VolumeDown` / `VolumeMute` 触发轻柔短叫（不拦截系统音量）。

## 关键渲染管线（`src/renderer.rs`）

1. **3D 骨骼求解（`solve_rig`）**：根变换缩放挤压 → 脊柱曲线与头部朝向 → 四肢解析两段 IK → 12 段贴地防穿模尾巴 → 耳朵与圆球尾。
2. **投影椭球体与多层阴影（`build_ellipsoids` / `draw_shadow`）**：把躯干、四肢、尾巴、头骨、双耳投影为 2D 椭圆协方差与深度平面，先绘制柔边投影阴影。
3. **2D 凸包胶囊 SDF + `smin` + 盒滤波 + Marching Squares**：
   - 各部位独立生成 SDF 后柔和融合，单独保留耳尖锐度。
   - `d = +3.1` 绘制统一白边贴纸 `#F6F6F3`，雪纳瑞额外绘制柔和动漫描边。
   - `d = 0.0` 绘制毛色填充；雪纳瑞通过 `draw_schnauzer_body_legs_3d` 在细分网格（`a = 0.48 / 0.72`）上执行逐像素 3D Z-buffer 躯干与四肢着色、跨部位柔化深度融合（`sigma = 0.85`）、遮罩分离模糊与 5×5 距离加权折痕（背面视角 `body_gl` 缩小时自动回退竖直背毛渐变 `vert_bt`），再叠加 `draw_lit_shading` 柔光手办照明。
   - **对称头骨与紧凑防交叉步态**：`PART_SKULL` 采用镜像对称胶囊对消除左右侧颜眉骨不对称；雪纳瑞 `Walk` 使用 `DOG_WALK_STRIDE = 26.0` 并限制 `stretch <= 1.18`，确保斜向下与斜向上行走前后腿均不交叉对调。
   - **翻滚态与前排抬爪遮挡**：翻滚态（`BellyUp` / `SpinFall`）与前排抬爪保持 `vis_body` 配合 `head_depth` 分层排序，避免灰块闪烁与透明爪。
   - **托盘在线更新（`src/win32/update.rs`）**：通过内置 `curl.exe`（`CREATE_NO_WINDOW`）后台异步拉取 GitHub Releases API，解析 `tag_name` 与 `PetCursor-Setup-*.exe` 直链，弹窗确认后下载至 `%TEMP%` 并用 `ShellExecuteW` 启动安装器。
4. **3D 头骨贴花（`draw_face`）**：按头骨椭球面与深度遮挡测试绘制眼睛（含细长睫毛/半睁笑眼/螺旋晕眼）、张嘴/侧面汪叫嘴与粉红舌头。
5. **深度感知内部高光轮廓（`draw_rim`）**：比较各部位深度差，经形态学膨胀/腐蚀平滑后填充内轮廓高光。
6. **前景/背景特效（`draw_fx`）**：五角星、Zzz、红心、呼噜波纹、拍击光芒与抖动气泡。

## 地面追随防重叠机制（`src/controller.rs`）

- 灰点鼠标始终被映射到宠物脚下同一 `y = 0` 地面：`x_world = sx / scale`，`z_world = sy / (scale * sin(22°))`。
- 正常跟随时目标平衡位置位于正前方 `REACH = 41.8`，通过前向牵引（`tow`）+ 后退/侧闪避让（`back` / `dodge_side`）确保不与灰点重叠；玩球追逐与返程走专用 `step_fetch_run`，消除远距离单帧瞬移。

## 桌面图标立体互动（`src/win32/desktop.rs` / `src/controller.rs`）

- **零注入 MSAA 读取**：通过文档化 `oleacc.dll`（`AccessibleObjectFromWindow` → `IAccessible`）扫描 `Progman`/`WorkerW` → `SHELLDLL_DefView` → `SysListView32` 的图标矩形，结合 `EnumWindows` + `DwmGetWindowAttribute(DWMWA_CLOAKED)` 过滤被可见非最小化窗口遮挡的图标（每 `1.5s` 刷新，不跨进程注入内存）。
- **三种立体动作**：`IconTrick::Orbit`（绕图标椭圆跑圈）、`IconTrick::Hop`（`ClipId::IconLeap` 蓄力抛物线蹦上图标顶端停靠观望，鼠标移动或图标被遮挡时自动快跳回地面）、`IconTrick::PawStretch`（`ClipId::IconPawStretch` 选择未贴边的一侧朝向图标并前伸抬起双前爪搭住边缘伸懒腰，后足稳定贴合阴影）。
- 托盘菜单可随时开关「桌面图标互动」，且在玩球模式、喘气冷却与翻滚态下自动回避。

## 系统指针安全保障（`src/win32/cursor.rs`）

- `SetSystemCursor` 会消耗传入句柄，每次应用均使用 `CopyIcon(self.dot_cursor)`；写入 `CreateIconIndirect` 前还原非预乘 straight RGB。
- 恢复原始光标统一调用 `SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0)`，在热键 `Ctrl+Alt+R`、托盘菜单、`Drop`、`panic` hook、`WM_ENDSESSION` 与 `--restore` 全部兜底。

## 如何新增形象

1. 在 `src/pet.rs` 的 `PetId` 增加新形象枚举与配色/比例参数。
2. 在 `src/pose.rs` 补充物种专属动作采样分支，在 `src/renderer.rs` 增加可选毛发/耳尾装饰与遮挡校验。
3. 在 `src/win32/app.rs` 托盘菜单加入切换项，用 `Start-Process ... --snapshot` 与 `--qa-angles` 导出多角度预览核验。
