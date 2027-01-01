# Pet Cursor for Windows — Schnauzer Edition (Rust)

**简体中文** | [English](README.en.md) | [日本語](README.ja.md) | [한국어](README.ko.md)

原生 Windows 雪纳瑞桌面宠物鼠标（Rust + Win32 三分层透明穿透窗口），仅依赖 `tiny-skia`、`windows-sys`、`serde`、`serde_json`。内置 **椒盐灰雪纳瑞** 3D 贴纸形象、**14 条音效（11 条内嵌 + 3 条程序化拔河音效）**、**空心拔河小蛇** 与 **洞洞球 / 网球** 多选玩具，以及 **悬空跳咬/站立拔河/趴地锚定/甩头/抡飞追回**、**抛物线玩球模式与半空咬球**、**桌面图标互动**、**托盘四语切换与本地偏好记忆**。

> **致谢与原版官网引流**：本项目创意与基础架构受原版网页 **Cat Cursor** 启发。为尊重原作者创作，本公开版仅保留原创**雪纳瑞**形象（已移除黑猫/橘猫预设及猫叫音频）。想体验原版超可爱的黑猫 / 橘猫鼠标，请直接访问原作者 **Bitan Paul** 的官方网站 👉 **[cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/)**（X: [@bitan_builds](https://x.com/bitan_builds)）。

> **说明**：本公开版（`v0.4.0`）已完全聚焦于雪纳瑞形象，移除了黑猫 / 橘猫形象预设与猫叫音频文件，仅保留原创雪纳瑞角色与专属玩法。

## 实机动作预览

### 🆕 `v0.4.0` 空心拔河小蛇玩具演示（2×2 实机物理）

![Pet Cursor 空心拔河小蛇 4 玩法演示](docs/assets/pet_cursor_snake_tug.gif)

### 8 动作总览（2 倍大图版）

![Pet Cursor 雪纳瑞 8 动作演示（2 倍大图版）](docs/assets/pet_cursor_2x4.gif)

## 下载与安装（Windows）

前往 [Releases 页面](https://github.com/awu5425/pet-cursor-win/releases) 下载 `v0.4.0`：

- **安装版（推荐）**：`PetCursor-Setup-v0.4.0.exe` — 免管理员权限按用户安装（Zero-UAC），内置开始菜单快捷方式（雪纳瑞 / 恢复原始鼠标 / 卸载）、可选桌面快捷方式与开机自启；升级与卸载前会自动结束进程（含旧版 `cat-cursor.exe`）并安全还原系统光标。
- **便携版**：`PetCursor-Portable-v0.4.0-win64.zip` — 解压即用，含 `pet-cursor.exe`、`LICENSE`、`THIRD_PARTY_NOTICES.md` 与一键启动 / 恢复 `.bat` 脚本。
- **多语言切换与偏好记忆**：首次启动自动检测 Windows 系统语言；托盘中可实时切换 **语言 / 画风 / 尺寸 / 音效 / 指针模式** 并自动持久化保存至 `%APPDATA%\PetCursor\`（`lang.txt`、`style.txt`、`scale.txt`、`sound.txt`、`cursor.txt`）。亦支持 `--lang zh|en|ja|ko` 与 `--style soft|line`。
- **托盘一键检查更新**：右键系统托盘图标 → 「检查更新 (Update · v0.4.0)」，后台自动检测最新 Release 并可一键下载启动安装程序。
- **本地打包安装包**：安装 [Inno Setup 6](https://jrsoftware.org/isinfo.php) 后执行 `iscc installer\pet-cursor.iss`（输出至 `dist\`）。

## 致谢原作者（Credits & Acknowledgments）

- 本项目的桌面宠物鼠标创意、基础 3D 骨骼管线与贴纸视觉风格受网页作品 **Cat Cursor** 启发 —— 感谢原作者 **Bitan Paul**（[@bitan_builds](https://x.com/bitan_builds)）及原站 [cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/)。
- 本公开版不包含原版的黑猫 / 橘猫形象及猫叫音频；`assets/sfx/` 中的雪纳瑞吠叫与轻叫音效（`bark1`、`bark2`、`yip1`）为本项目程序化合成生成，其余基础互动拟音（`pat`/`pats`/`rub`/`drop`/`fall`/`roll`/`purr`/`sleep`）仅作学习与非商业演示，如用于再分发或商业用途请自行替换。

## 雪纳瑞外观与专属玩法

### 外观设计与 `v0.4.0` 精修亮点
- **空心拔河小蛇玩具（`v0.4.0`）**：全新黄紫 50/50 挺括空心四节菱形褶皱布料漏食蛇（无填充、立体折面与内壁漏食黑孔、红色分叉舌头与尾部黄织带拉环），兼容 **柔光立体 / 清晰勾边** 双画风；配套 3 条程序化拔河音效（叼咬、低吼、布料甩响，共 14 条音效）。
- **多玩具子菜单与一键收纳（`v0.4.0`）**：托盘「玩具 / Toys」子菜单支持同时多选显示 **洞洞球** 与 **拔河小蛇**，并附带 **一键收纳全部玩具**。
- **输入钩子隔离与桌面扫描异步化（`v0.4.0`）**：移除全局 `WH_KEYBOARD_LL` 键盘钩子（音量键改为无侵入 `GetAsyncKeyState` 边沿轮询），`WH_MOUSE_LL` 隔离至独立消息泵线程，彻底消除对中文输入法/文本编辑器的光标干扰；桌面图标 MSAA 扫描迁入后台 STA 线程，主线程零卡顿。
- **全项偏好记忆（`v0.4.0`）**：自动保存并加载 `lang.txt`、`style.txt`、`scale.txt`（小/中/大）、`sound.txt`（开关）与 `cursor.txt`（灰点/保留原始系统鼠标）。
- **双画风实时切换（`v0.3.3`）**：托盘右键新增「**画风：柔光晕染（立体）**」与「**画风：清晰勾边（手绘）**」两种渲染风格，支持实时切换与托盘图标同步刷新，自动保存至 `%APPDATA%\PetCursor\style.txt`（亦支持 `--style soft|line` 启动参数）。
- **多屏自适应防出界与贴边自动落座（`v0.3.2`）**：新增按显示器探测的视口边界钳制，鼠标移至四边或四角时雪纳瑞始终留在视界内不穿帮；右边缘自动镜像至指针左侧，贴紧上下边/角落直接落座不反复折腾，多屏接缝自动放行不卡边。
- **免限流更新检查（`v0.3.2`）**：托盘更新优先走 GitHub 网页 `HEAD /releases/latest` 302 重定向解析最新 tag，彻底避开共享代理 / VPN IP 的 REST API 匿名 60 次/小时限流（`HTTP 403`），并保留 API 兜底。
- **应用内四语切换（`v0.3.1`）**：托盘菜单、悬停提示与更新弹窗均完整支持 **简体中文 / English / 日本語 / 한국어**，自动跟随系统语言并记忆选择。
- **3D 柔光手办质感 & 逐像素 Z-buffer 平滑融合**：躯干与四肢改用细分网格的逐像素 3D Z-buffer 毛层渲染（跨部位柔化深度融合 + 遮罩分离模糊 + 5×5 距离加权折痕），消除旧版 2D 分层产生的黑弧线、锯齿与背面斜线。
- **椒盐灰多层渐变毛色**：背部深灰鞍斑、侧腹银灰过渡、珍珠灰腹部与奶白色胸毛，正后背坐姿喘气渐变自然连续。
- **标志性面部细节**：雪白络腮胡与对称侧颜眉骨转折、自然远侧眉毛随视角平滑过渡、单线翘睫毛、随跑动起伏的倒三角折耳、立卧均清晰可见的圆球形银尾（开心时会高频摇尾巴）、厚实墩墩白腿与双前爪趾线。
- **雪纳瑞专属紧凑防交叉步态**：采用 `DOG_WALK_STRIDE = 26.0` 与步幅限幅，斜向下、斜向上慢走时前后腿清晰分离、绝不交叉对调。
- **桌面图标外沿精准搭爪**：校准 `IconPawStretch` 停靠间距（`30.0 * sc`），双前爪恰好搭在图标外沿。
- **专属玩具**：**珊瑚橙紫孔洞洞球（Holey Ball）**（默认）与 **网球（Tennis Ball）**。
- **托盘一键检查更新**：右下角托盘右键新增「检查更新 (Update · v0.4.0)」，零新增依赖，自动检测 GitHub Releases 最新版并可一键下载安装。
- **2 倍大图演示 GIF**：README 预览图升级为 2× 放大比例的 8 动作循环动图（`--promo-2x4` 生成）与 2×2 空心拔河小蛇动图（`--promo-snake-2x2` 生成）。

### 空心拔河小蛇玩法（Tug Snake · `v0.4.0`）
在托盘「**玩具 / Toys**」菜单勾选「**拔河小蛇**」后，用左键抓住黄织带拉环即可与 Pepper 玩拔河与抛接：

- **悬空逗狗 · 跳咬挂住（`TugWatch` / `TugLeap` / `Hang`）**：拎起小蛇悬空晃动，Pepper 会真实奔跑追到蛇头下方（零瞬移），抬眼紧盯后纵身跃起咬住蛇头。
- **站立拉锯 · 趴地锚定（`TugStand` / `TugSploot`）**：咬住后可与她拉锯拔河，会随机交替「撑地站立拔河」与标志性的「四肢伸直趴地锚定」（肚子稳稳扒地不乱滑），期间低吼喘气；悬空拎在头顶时深度与死区防抖稳定不闪烁。
- **松手狂甩 · 胜利甩头（`TugShake`）**：拔河途中松开鼠标，Pepper 会得意地高频甩头抖动空心布蛇，随后自然吐落并短暂停顿，再平滑跑回鼠标旁。
- **抡飞小蛇 · 追回叼还（`FetchChase` / `FetchCatch` / `FetchReturn`）**：未咬住时快速甩飞小蛇，它会按抛物线弧度飞出并静摩擦落定（静止 0 漂移）；Pepper 会冲过去咬起、纵向跑回时**自然侧挂随步摆动**（不成僵直竖棍），送到鼠标旁放下。

### 玩球模式（Play Ball Mode）
在托盘菜单开启「玩球模式」（或按 `Ctrl + Alt + B`）后，鼠标不再牵着小狗跑，而是变为你的抛球之手——左键按住洞洞球顺着滑动轨迹拖拽并甩出，松手按真实抛物线（重力 + 空气阻力 + 地面弹跳 + 边界反弹）飞出：

- **远近皆追（零瞬移）**：自动预测抛物线落点，雪纳瑞以真实物理奔跑追球，抵达后将球叼在嘴里（图层与胡子像素级锁定），再跑回鼠标停留点把球吐在地上，摇尾等待你再次抛出。
- **近距离半空咬球（`MidAirCatch`）**：朝雪纳瑞方向近距离轻抛时，她会在球落地前抬起双前爪腾空跃起，一口把球咬住后落地送回。
- **抛球力度调校**：轻甩即可打出近距离柔和弧线方便接球，重甩则飞向屏幕远处。
- **按跑动距离计算的动态体力与喘气冷却**：
  - 每次接抛按实际跑动距离与是否腾空起跳累计疲劳值；
  - **近距离抛接 / 追球**可连续玩 **7–10 次**，**跨屏远抛冲刺**约 **3–5 次**；
  - 体力耗尽后进入 `16s` 休息冷却，持续吐舌头喘气（奇数轮先坐着喘气 `5.5s` 再趴平喘气 `10.5s`，偶数轮直接四腿伸直 `Sploot` 趴地喘气 `16s`），期间播放呼哧喘气声且移动鼠标不会打断；冷却结束自动清零恢复，随时继续追球。

### 桌面图标立体互动
基于零注入 Windows MSAA 接口自动识别**未被窗口遮挡**的桌面图标（托盘菜单可随时开关）：
- **绕图标转圈（`IconOrbit`）**：在可见图标周围沿椭圆轨道欢快跑圈。
- **蹦上图标（`IconHop`）**：蓄力起跳落到图标顶端停靠观望，鼠标移动或图标被遮挡时自动快跳回地面。
- **前爪搭图标伸懒腰（`IconPawStretch`）**：自动选未贴边的空旷一侧，双前爪前伸搭上图标边缘惬意伸懒腰。

### 日常互动与随机闲暇生态
- **翻肚皮求摸（`BellyUp`）**：翻过肚皮后，用鼠标在肚皮区域来回轻抚，会眯眼微笑、冒小红心、发出呼噜声并蹬后腿。
- **间隔随机闲暇动作（防连播）**：坐下闲暇时随机间隔触发前爪扒拉主人求互动（`ScratchBeg`）、后腿挠耳朵（`EarScratch`）、歪头看主人（`HeadTilt`）、下犬式伸懒腰（`DogStretch`）、翘屁股摇尾巴捉迷藏（`PlayBow`，凑近会轻叫闪避两次，第三次翻肚皮讨摸）、以及四肢伸直趴平休息（`Sploot`）。
- **原地转圈 / 摇晃互动**：鼠标围绕小狗画圈或轻晃可触发 `Purr360` 转圈卖萌；快转或猛晃会触发 `SpinFall` 晕倒。
- **清脆汪汪声与音量键互动**：托盘右键可随时点击「汪一下 (Woof!)」，全局监听且不拦截系统音量调节——**`VolumeUp`** 触发清脆大声汪叫，**`VolumeDown` / `VolumeMute`** 触发轻柔短叫。
- **地面灰点追随**：灰色小圆点始终处于小狗脚下的 `y = 0` 地面（`REACH = 41.8`），支持前向牵引与后退/侧闪避让；保留 `I-Beam` 文本与缩放光标，禁用额头转圈动画。

## 快捷操控与安全恢复

- **`Ctrl + Alt + R`**：一键恢复系统原始指针、隐藏小狗与球并静音。
- **`Ctrl + Alt + C`**：快速开关。
- **`Ctrl + Alt + B`**：切换玩球模式（原地待命接抛球）。
- **托盘左键单击**：快速开关。
- **托盘右键菜单**：顶置「一键恢复原始鼠标」，支持切换指针模式、音效开关、洞洞球显示、**玩球模式**、**桌面图标互动**、尺寸（小 / 中 / 大）、骨骼调试、「汪一下 (Woof!)」与 **检查更新 (Update)**。
- **异常/退出自愈**：`panic` hook、`Drop`、`WM_ENDSESSION` 及命令行 `--restore` 均会调用 `SystemParametersInfoW(SPI_SETCURSORS)` 安全还原系统光标。

## 快速构建与运行

```powershell
# 运行全部单元测试（含多角度不透明/零闪烁、抛物线预测、体力距离曲线与 WinMM 实机回放）
cargo test

# 编译 Release 版本（无控制台窗口，内嵌全部 11 条音效）
cargo build --release

# 启动（或双击 启动雪纳瑞鼠标.bat；加 --style line 可切换清晰勾边画风）
.\target\release\pet-cursor.exe

# 自检 WinMM 实机音频回放
.\target\release\pet-cursor.exe --test-sound

# 导出雪纳瑞分镜与玩具预览图（GUI 子系统，建议用 Start-Process -Wait 等待结束）
Start-Process -FilePath .\target\release\pet-cursor.exe -ArgumentList '--snapshot','.\snapshot_preview' -Wait

# 导出空心拔河小蛇预览图与 2x2 宣传动图帧
Start-Process -FilePath .\target\release\pet-cursor.exe -ArgumentList '--preview-snake','.\snake_preview.png' -Wait
Start-Process -FilePath .\target\release\pet-cursor.exe -ArgumentList '--promo-snake-2x2','.\promo_snake_2x2' -Wait

# 紧急恢复系统原始鼠标指针（或双击 恢复原始鼠标.bat）
.\target\release\pet-cursor.exe --restore
```

## 目录结构

```text
assets/sfx/          # 11 条 22.05kHz mono PCM16 WAV 音效（编译期内嵌）
installer/           # Inno Setup 6 安装包脚本 (pet-cursor.iss)
src/
  main.rs            # CLI (--restore / --snapshot / --preview-snake / --promo-snake-2x2 / --promo-2x4 / --test-sound)
  pet.rs             # 雪纳瑞配置数据模型
  pose.rs            # 3D 骨骼姿态、Fritsch-Carlson 插值、动作采样、拔河姿态与紧凑防交叉步态
  renderer.rs        # 2D 凸包胶囊 SDF + Marching Squares + 逐像素 3D Z-buffer 毛层 + 柔光/勾边双风格渲染
  controller.rs      # 地面追随、画圈/摇晃识别、玩球/拔河小蛇状态机、按距离体力冷却、随机闲暇生态
  snake.rs           # 7 节点 2.5D 空心拔河小蛇 Verlet 物理（休眠零漂移、抛飞、侧挂叼回）与折面渲染
  yarn.rs            # 3D 滚动玩具、抛物线物理、落点预测与叼球渲染
  audio.rs           # WinMM 三缓冲实时混音器（11 内嵌 + 3 程序化拔河音效）
  win32/
    app.rs           # 三分层窗口、托盘多玩具子菜单、全局热键与无 Capture 拖拽/抛飞
    cursor.rs        # 灰色小圆点光标 (straight alpha) 与 SPI_SETCURSORS 还原
    desktop.rs       # 后台 STA 线程零注入 MSAA 桌面图标扫描与 Z 序遮挡过滤
    hook.rs          # 独立消息泵线程 WH_MOUSE_LL 鼠标钩子（已移除 WH_KEYBOARD_LL）
    i18n.rs          # 四语国际化与本地偏好持久化（lang/style/scale/sound/cursor）
    update.rs        # 后台异步检查 GitHub Release 最新版并一键下载启动安装程序
docs/ARCHITECTURE.md # 架构说明、渲染管线与玩法设计要点
docs/assets/         # README 演示动图（pet_cursor_2x4.gif / pet_cursor_snake_tug.gif）
```

## 已知边界

- **提权窗口（UAC）**：普通权限下悬浮层无法覆盖管理员窗口，且低级钩子收不到提权窗口输入。
- **全屏独占游戏 / 反作弊**：部分游戏对全局钩子/顶层窗敏感，游戏前请按 `Ctrl + Alt + R` 暂停。
- **多平台**：当前仅支持 Windows（Win32 分层窗口与 WinMM）。
- **代码签名**：安装包暂未签名，首次运行可能触发 Windows SmartScreen「仍要运行」提示。

## 开源许可（License）

- 本项目源代码、打包脚本、文档及程序合成的雪纳瑞吠叫音频（`bark1.wav`、`bark2.wav`、`yip1.wav`）基于 **[MIT License](LICENSE)** 开源。
- 再次致谢原作者 **Bitan Paul**（[@bitan_builds](https://x.com/bitan_builds) / [cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/)）。`assets/sfx/` 中其余 8 条基础互动拟音素材版权归原权利人所有，仅作学习与非商业演示，详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
