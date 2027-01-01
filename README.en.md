# Pet Cursor for Windows — Schnauzer Edition (Rust)

[简体中文](README.md) | **English** | [日本語](README.ja.md) | [한국어](README.ko.md)

A native Windows desktop pet cursor written in Rust (Win32 triple layered transparent click-through windows). Features an original **Salt-and-Pepper Miniature Schnauzer** 3D figurine-style sticker companion, **14 sound effects (11 embedded + 3 procedural tug SFX)**, the **Hollow Tug Snake** & **Holey Ball / Tennis Ball** multi-select toys, **parabolic fetch & mid-air catch**, **distance-based stamina & panting cooldown**, **desktop icon interactions**, **4-language tray UI**, and **persisted preferences**.

> **Credits & Original Inspiration**: Inspired by the original web app **Cat Cursor**. To respect the original author's work, this public edition includes only the original **Schnauzer** preset (black/orange cat presets and cat audio are excluded). Try the original adorable black & orange cat cursors at **Bitan Paul**'s website: **[cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/)** (X: [@bitan_builds](https://x.com/bitan_builds)).

## Live Demo Previews

### New in `v0.4.0`: Hollow Tug Snake Toy (2×2 Real-Physics Demo)

![Pet Cursor Hollow Tug Snake 4-Mode Demo](docs/assets/pet_cursor_snake_tug.gif)

### 8-Action 2× Overview

![Pet Cursor Schnauzer 8-Action 2× Demo](docs/assets/pet_cursor_2x4.gif)

## Download & Install (Windows)

Grab `v0.4.0` from the [Releases page](https://github.com/awu5425/pet-cursor-win/releases):

- **Installer (recommended)**: `PetCursor-Setup-v0.4.0.exe` — Zero-UAC per-user Inno Setup installer with Start Menu shortcuts (Schnauzer / Restore Cursor / Uninstall), optional desktop shortcut & launch-at-startup. Safely stops previous instances (including legacy `cat-cursor.exe`) and restores the system cursor before upgrading/uninstalling.
- **Portable ZIP**: `PetCursor-Portable-v0.4.0-win64.zip` — Extract and run; includes `pet-cursor.exe`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, and helper `.bat` scripts.
- **In-App Multi-Language & Persisted Preferences**: Matches your Windows UI language on first launch. Switch language, render style, size, sound, and cursor mode (grey dot / original system cursor) anytime from the tray menu — automatically persisted under `%APPDATA%\PetCursor\` (`lang.txt`, `style.txt`, `scale.txt`, `sound.txt`, `cursor.txt`).
- **One-Click Update Check**: Right-click the tray icon → **Check for Updates (v0.4.0)** to query GitHub Releases in the background and optionally download & launch the latest installer.

## Highlights (`v0.4.0`)

### New Toy, Physics & Input Polish
- **Hollow Tug Snake Toy (`v0.4.0`)**: An unstuffed 4-pod pinched-diamond yellow/purple crisp-fabric treat snake with die-cut hollow holes, red forked felt tongue, and flat yellow webbing pull loop (supports both **Soft 3D** & **Crisp Outline** styles). Includes **3 procedural tug SFX** (snap bite, playful growl, fabric whip).
- **Multi-Toy Submenu & Hide All (`v0.4.0`)**: Independently toggle **Holey Ball** and **Tug Snake** from the **Toys** tray submenu, plus one-click **Hide All Toys**.
- **Isolated Mouse Hook & Async Icon Scan (`v0.4.0`)**: Removed the global `WH_KEYBOARD_LL` hook (volume keys use non-invasive `GetAsyncKeyState` polling) and moved `WH_MOUSE_LL` to a dedicated message-pump thread for zero IME/editor caret interference. Desktop icon MSAA scanning now runs on a background STA thread.
- **Full Preference Persistence (`v0.4.0`)**: Saves & restores `lang.txt`, `style.txt`, `scale.txt`, `sound.txt`, and `cursor.txt` (keep original Windows cursor shape or use the grey dot).
- **Selectable Dual Render Styles (`v0.3.3`)**: Switch anytime from the tray menu between **Soft Shaded (3D)** and **Crisp Outline (2D)** with silver-slate gradients and live tray icon refresh; persisted in `%APPDATA%\PetCursor\style.txt` (or pass `--style soft|line`).
- **Screen-Edge Clamping & Bounds-Aware Settling (`v0.3.2`)**: Per-monitor viewport clamping keeps the Schnauzer inside the visible screen on all four edges and corners. Mirrors cleanly to the left of the cursor on the right edge, settles calmly into `Sit`/`Sleep` on flush top/bottom/corners, and crosses open multi-monitor seams smoothly.
- **Rate-Limit-Free Tray Update Check (`v0.3.2`)**: Resolves the latest release via GitHub web `HEAD /releases/latest` 302 redirect (immune to shared VPN/proxy 60 req/hr REST API rate limits), with `api.github.com` fallback.
- **4-Language Tray UI (`v0.3.1`)**: Tray menu, tooltips, and update dialogs fully localized in **简体中文 / English / 日本語 / 한국어**.
- **3D Studio-Lit Figurine & Smoothed Per-Pixel Z-Buffer Coat**: Torso and legs rendered with a fine-grid per-pixel 3D Z-buffer, soft cross-part exponential depth blending, masked separable box blur, and distance-weighted 5×5 occlusion creases — eliminating dark shoulder arcs, staircase jaggies, zipper seams, and back-view diagonal lines.
- **Salt-and-Pepper Signature Details**: Deep slate saddle, soft silver transition, snowy beard & eyebrows with natural far-side elevation tracking, mirror-symmetric profile, single-stroke curved eyelashes, bouncing folded V-ears, raised round silver pom-pom tail (visible standing, sitting, and sleeping), and clean paw toe lines.
- **Compact Non-Crossing Walk Gait**: Dedicated `DOG_WALK_STRIDE = 26.0` with clamped stride stretch keeps front and hind paws cleanly separated at all diagonal-downward and diagonal-upward walking angles.
- **Calibrated Desktop Icon Paw Stretch**: Adjusted stand-off (`30.0 * sc`) so front paws rest right along the outer edge of desktop icons.

### Hollow Tug Snake (`v0.4.0`)
Enable **Tug Snake** from the tray **Toys** submenu and grab the flat yellow webbing loop:
- **Dangle & Leap-Bite**: Hold the snake aloft — Pepper sprints over (zero teleport), watches closely, and leaps up to latch onto the head.
- **Braced Tug & Frog-Leg Sploot**: Alternates between braced stand tugging (`TugStand`) and a solidly anchored frog-leg belly sploot (`TugSploot`) with jitter-free suspended depth stabilization.
- **Victory Death-Shake**: Release while latched and Pepper whips the flexible hollow snake side-to-side before dropping it and pausing calmly.
- **Fling & Fetch**: Whip and release while unlatched to launch the snake in a smooth arc — Pepper sprints after it, grabs it, carries it back with a natural side-draped sway (no stiff vertical stick), and sets it down at your cursor.

### Play Ball Mode (`Ctrl + Alt + B`)
- Drag and throw the coral-orange **Holey Ball** with parabolic physics (gravity, air drag, bounce, wall rebound).
- **Zero-Teleport Chase & Fetch**: Predicts landing point, runs out to grab the ball in her mouth (pixel-locked between chin and mustache), runs back to the cursor, drops it, and wags.
- **Mid-Air Bite Catch (`MidAirCatch`)**: A gentle lob toward her triggers a rear-up mid-air catch.
- **Distance-Based Stamina & Panting Cooldown**: Plays ~7–10 short tosses or ~3–5 cross-screen sprints before entering a `16s` panting/sploot rest cooldown (not interrupted by mouse movement), then recovers automatically.

### Desktop Icon Interactions
Zero-injection Windows MSAA (`oleacc.dll`) detects **unoccluded** desktop icons (toggleable from tray):
- **Orbit (`IconOrbit`)**: Happily runs around visible icons.
- **Hop (`IconHop`)**: Leaps onto the top edge of an icon and peeks down; hops back off on mouse move.
- **Paw Stretch (`IconPawStretch`)**: Picks the open side and rests both front paws on the icon's outer rim for a stretch.

### Everyday Tricks & Shortcuts
- **Belly Rub (`BellyUp`)**: Rub the cursor gently over her tummy for happy eyes, hearts, purring, and kicking paws.
- **Random Idle Life**: Spaced `ScratchBeg`, `EarScratch`, `HeadTilt`, `DogStretch`, `PlayBow`, and `Sploot`.
- **Spin / Dizzy**: Circle or shake the mouse to trigger `Purr360` or `SpinFall`.
- **Shortcuts**: `Ctrl + Alt + R` (restore system cursor & pause), `Ctrl + Alt + C` (toggle), `Ctrl + Alt + B` (Play Ball Mode).
- **Safe Restoration**: `panic` hook, `Drop`, `WM_ENDSESSION`, and `--restore` always call `SystemParametersInfoW(SPI_SETCURSORS)`.

## Build from Source

```powershell
cargo test
cargo build --release
.\target\release\pet-cursor.exe
.\target\release\pet-cursor.exe --lang en
.\target\release\pet-cursor.exe --style line
.\target\release\pet-cursor.exe --restore
```

## License

- Source code, installer script, documentation, and procedurally synthesized Schnauzer barks (`bark1.wav`, `bark2.wav`, `yip1.wav`) are licensed under the **[MIT License](LICENSE)**.
- Again, huge thanks to **Bitan Paul** ([@bitan_builds](https://x.com/bitan_builds) / [cat-cursor-xi.vercel.app](https://cat-cursor-xi.vercel.app/)). The 8 remaining reference interaction sound effects under `assets/sfx/` remain the property of their original rights holders and are for non-commercial demo only — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
