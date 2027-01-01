use std::path::PathBuf;

use crate::pet::RenderStyle;

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
    Ja,
    Ko,
}

impl Lang {
    pub const fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        let primary = lower.split(['-', '_']).next().unwrap_or("");
        match primary {
            "zh" | "cn" => Some(Lang::Zh),
            "en" => Some(Lang::En),
            "ja" | "jp" => Some(Lang::Ja),
            "ko" | "kr" => Some(Lang::Ko),
            _ => None,
        }
    }

    pub const fn from_primary_lang_id(primary: u16) -> Self {
        match primary {
            0x04 => Lang::Zh,
            0x11 => Lang::Ja,
            0x12 => Lang::Ko,
            _ => Lang::En,
        }
    }
}

pub fn detect_system_lang() -> Lang {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    Lang::from_primary_lang_id(lang_id & 0x03ff)
}

fn lang_config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("PetCursor").join("lang.txt"))
}

pub fn load_or_detect_lang(cli_override: Option<Lang>) -> Lang {
    if let Some(l) = cli_override {
        return l;
    }
    if let Some(path) = lang_config_path() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Some(l) = Lang::from_code(&text) {
                return l;
            }
        }
    }
    detect_system_lang()
}

pub fn save_lang(lang: Lang) {
    let Some(path) = lang_config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, lang.code());
}

fn style_config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("PetCursor").join("style.txt"))
}

pub fn load_style(cli_override: Option<RenderStyle>) -> RenderStyle {
    if let Some(s) = cli_override {
        return s;
    }
    if let Some(path) = style_config_path() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Some(s) = RenderStyle::from_code(&text) {
                return s;
            }
        }
    }
    RenderStyle::Soft3d
}

pub fn save_style(style: RenderStyle) {
    let Some(path) = style_config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, style.code());
}

fn scale_config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("PetCursor").join("scale.txt"))
}

pub fn load_scale() -> f32 {
    if let Some(path) = scale_config_path() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(v) = text.trim().parse::<f32>() {
                if v.is_finite() && (0.5..=2.0).contains(&v) {
                    return v;
                }
            }
        }
    }
    1.16
}

pub fn save_scale(scale: f32) {
    let Some(path) = scale_config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, format!("{scale:.2}"));
}

fn sound_config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("PetCursor").join("sound.txt"))
}

pub fn load_sound() -> bool {
    if let Some(path) = sound_config_path() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            match text.trim().to_ascii_lowercase().as_str() {
                "off" | "false" | "0" => return false,
                "on" | "true" | "1" => return true,
                _ => {}
            }
        }
    }
    true
}

pub fn save_sound(on: bool) {
    let Some(path) = sound_config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, if on { "on" } else { "off" });
}

fn cursor_config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("PetCursor").join("cursor.txt"))
}

pub fn load_grey_dot_mode() -> bool {
    if let Some(path) = cursor_config_path() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            match text.trim().to_ascii_lowercase().as_str() {
                "system" | "original" | "off" | "false" | "0" => return false,
                "dot" | "on" | "true" | "1" => return true,
                _ => {}
            }
        }
    }
    true
}

pub fn save_grey_dot_mode(use_dot: bool) {
    let Some(path) = cursor_config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, if use_dot { "dot" } else { "system" });
}

pub struct Strings {
    pub toggle_disable: &'static str,
    pub toggle_enable: &'static str,
    pub mode_dot: &'static str,
    pub mode_system: &'static str,
    pub sound_on: &'static str,
    pub menu_toys: &'static str,
    pub toy_ball_dog: &'static str,
    pub toy_ball_cat: &'static str,
    pub toy_snake_dog: &'static str,
    pub toys_hide_all: &'static str,
    pub play_ball_mode: &'static str,
    pub icon_interact: &'static str,
    pub pet_prefix: &'static str,
    pub pet_schnauzer: &'static str,
    #[allow(dead_code)]
    pub pet_black_cat: &'static str,
    #[allow(dead_code)]
    pub pet_orange_cat: &'static str,
    pub style_soft: &'static str,
    pub style_line: &'static str,
    pub size_small: &'static str,
    pub size_medium: &'static str,
    pub size_large: &'static str,
    pub debug_bones: &'static str,
    pub woof: &'static str,
    pub meow: &'static str,
    pub menu_language: &'static str,
    pub check_update_prefix: &'static str,
    pub exit_restore: &'static str,
    pub tip_ball_mode: &'static str,
    pub tip_running_dot: &'static str,
    pub tip_running_system: &'static str,
    pub tip_paused: &'static str,
    pub upd_title_check: &'static str,
    pub upd_title_new: &'static str,
    pub upd_title_dl_fail: &'static str,
    pub upd_err_curl: &'static str,
    pub upd_err_http: &'static str,
    pub upd_err_parse: &'static str,
    pub upd_err_dl_exit: &'static str,
    pub upd_err_dl_size: &'static str,
    pub upd_check_failed_body: &'static str,
    pub upd_up_to_date_body: &'static str,
    pub upd_new_with_setup_body: &'static str,
    pub upd_new_no_setup_body: &'static str,
    pub upd_dl_fail_fallback: &'static str,
}

pub const ZH: Strings = Strings {
    toggle_disable: "一键恢复原始鼠标 (Ctrl+Alt+R)",
    toggle_enable: "启用桌宠鼠标 (Ctrl+Alt+C)",
    mode_dot: "指针模式：灰色小圆点",
    mode_system: "指针模式：保留系统原指针（仅伴随）",
    sound_on: "音效：开启",
    menu_toys: "玩具",
    toy_ball_dog: "洞洞球",
    toy_ball_cat: "毛线球",
    toy_snake_dog: "拔河小蛇",
    toys_hide_all: "一键收纳全部玩具",
    play_ball_mode: "玩球模式：原地待命接抛球 (Ctrl+Alt+B)",
    icon_interact: "桌面图标互动（转圈 / 蹦上 / 搭爪伸懒腰）",
    pet_prefix: "形象：",
    pet_schnauzer: "雪纳瑞（灰白）",
    pet_black_cat: "黑猫",
    pet_orange_cat: "橘猫",
    style_soft: "画风：柔光晕染（立体）",
    style_line: "画风：清晰勾边（手绘）",
    size_small: "尺寸：小",
    size_medium: "尺寸：中",
    size_large: "尺寸：大",
    debug_bones: "显示骨骼 (Debug)",
    woof: "汪一下 (Woof!)",
    meow: "喵一下 (Meow!)",
    menu_language: "语言 / Language",
    check_update_prefix: "检查更新 (Update · v",
    exit_restore: "退出并恢复原始鼠标",
    tip_ball_mode: "Pet Cursor (玩球模式·原地待命) | Ctrl+Alt+B 退出",
    tip_running_dot: "Pet Cursor (运行中·小圆点) | Ctrl+Alt+R 恢复原始鼠标",
    tip_running_system: "Pet Cursor (运行中·伴随模式) | Ctrl+Alt+R 恢复原始鼠标",
    tip_paused: "Pet Cursor (已暂停·原始鼠标) | Ctrl+Alt+C 启用",
    upd_title_check: "Pet Cursor 检查更新",
    upd_title_new: "Pet Cursor 发现新版本",
    upd_title_dl_fail: "Pet Cursor 下载失败",
    upd_err_curl: "无法调用 curl.exe",
    upd_err_http: "网络请求失败",
    upd_err_parse: "无法解析 GitHub Release 信息",
    upd_err_dl_exit: "下载失败",
    upd_err_dl_size: "安装包体积异常",
    upd_check_failed_body: "检查更新失败：{err}\n\n是否打开浏览器前往 GitHub Releases 页面手动查看？",
    upd_up_to_date_body: "当前已是最新版本！\n\n当前版本：v{cur}\n最新版本：{tag}",
    upd_new_with_setup_body: "发现新版本：{tag}（当前：v{cur}）\n\n点击「是」将自动下载并启动新版安装程序（安装时会自动安全结束旧进程并恢复鼠标）；\n点击「否」取消。",
    upd_new_no_setup_body: "发现新版本：{tag}（当前：v{cur}）\n\n未检测到安装包直链，是否打开浏览器前往 Release 页面？",
    upd_dl_fail_fallback: "{err}\n\n即将打开浏览器前往下载页面。",
};

pub const EN: Strings = Strings {
    toggle_disable: "Restore System Cursor (Ctrl+Alt+R)",
    toggle_enable: "Enable Pet Cursor (Ctrl+Alt+C)",
    mode_dot: "Cursor Mode: Grey Dot",
    mode_system: "Cursor Mode: Keep System Pointer",
    sound_on: "Sound: Enabled",
    menu_toys: "Toys",
    toy_ball_dog: "Holey Ball",
    toy_ball_cat: "Yarn Ball",
    toy_snake_dog: "Tug Snake",
    toys_hide_all: "Put Away All Toys",
    play_ball_mode: "Play Ball Mode: Fetch & Throw (Ctrl+Alt+B)",
    icon_interact: "Desktop Icon Tricks (Orbit / Hop / Stretch)",
    pet_prefix: "Pet: ",
    pet_schnauzer: "Schnauzer (Salt & Pepper)",
    pet_black_cat: "Black Cat",
    pet_orange_cat: "Orange Cat",
    style_soft: "Style: Soft Shaded (3D)",
    style_line: "Style: Crisp Outline (2D)",
    size_small: "Size: Small",
    size_medium: "Size: Medium",
    size_large: "Size: Large",
    debug_bones: "Show Skeleton (Debug)",
    woof: "Bark (Woof!)",
    meow: "Meow (Meow!)",
    menu_language: "Language / 语言",
    check_update_prefix: "Check for Updates (v",
    exit_restore: "Exit & Restore Cursor",
    tip_ball_mode: "Pet Cursor (Play Ball Mode) | Ctrl+Alt+B to exit",
    tip_running_dot: "Pet Cursor (Active · Dot) | Ctrl+Alt+R restore",
    tip_running_system: "Pet Cursor (Active · Follow) | Ctrl+Alt+R restore",
    tip_paused: "Pet Cursor (Paused) | Ctrl+Alt+C enable",
    upd_title_check: "Pet Cursor — Check for Updates",
    upd_title_new: "Pet Cursor — Update Available",
    upd_title_dl_fail: "Pet Cursor — Download Failed",
    upd_err_curl: "Failed to launch curl.exe",
    upd_err_http: "Network request failed",
    upd_err_parse: "Could not parse GitHub Release info",
    upd_err_dl_exit: "Download failed",
    upd_err_dl_size: "Downloaded installer size looks invalid",
    upd_check_failed_body: "Update check failed: {err}\n\nOpen GitHub Releases in your browser?",
    upd_up_to_date_body: "You are up to date!\n\nCurrent: v{cur}\nLatest: {tag}",
    upd_new_with_setup_body: "New version available: {tag} (current: v{cur})\n\nClick Yes to download and launch the installer (it safely stops the old instance and restores your cursor).\nClick No to cancel.",
    upd_new_no_setup_body: "New version available: {tag} (current: v{cur})\n\nNo installer URL found. Open the Release page in your browser?",
    upd_dl_fail_fallback: "{err}\n\nOpening the download page in your browser.",
};

pub const JA: Strings = Strings {
    toggle_disable: "元のカーソルに戻す (Ctrl+Alt+R)",
    toggle_enable: "ペットカーソルを有効化 (Ctrl+Alt+C)",
    mode_dot: "カーソル: グレーのドット",
    mode_system: "カーソル: 標準ポインターを維持（追従のみ）",
    sound_on: "サウンド: オン",
    menu_toys: "おもちゃ",
    toy_ball_dog: "穴あきボール",
    toy_ball_cat: "毛糸玉",
    toy_snake_dog: "引っ張りヘビ",
    toys_hide_all: "おもちゃをすべて片付ける",
    play_ball_mode: "ボール遊びモード (Ctrl+Alt+B)",
    icon_interact: "デスクトップアイコンと遊ぶ（周回 / ジャンプ / 伸び）",
    pet_prefix: "ペット：",
    pet_schnauzer: "シュナウザー（ソルト＆ペッパー）",
    pet_black_cat: "黒猫",
    pet_orange_cat: "茶トラ",
    style_soft: "スタイル：ソフト立体",
    style_line: "スタイル：くっきり線画",
    size_small: "サイズ：小",
    size_medium: "サイズ：中",
    size_large: "サイズ：大",
    debug_bones: "ボーン表示 (Debug)",
    woof: "ワン！(Woof!)",
    meow: "ニャー！(Meow!)",
    menu_language: "言語 / Language",
    check_update_prefix: "アップデートを確認 (v",
    exit_restore: "終了してカーソルを戻す",
    tip_ball_mode: "Pet Cursor (ボール遊び中) | Ctrl+Alt+B 終了",
    tip_running_dot: "Pet Cursor (動作中·ドット) | Ctrl+Alt+R 復元",
    tip_running_system: "Pet Cursor (動作中·追従) | Ctrl+Alt+R 復元",
    tip_paused: "Pet Cursor (一時停止) | Ctrl+Alt+C 再開",
    upd_title_check: "Pet Cursor アップデート確認",
    upd_title_new: "Pet Cursor 新バージョン",
    upd_title_dl_fail: "Pet Cursor ダウンロード失敗",
    upd_err_curl: "curl.exe を起動できません",
    upd_err_http: "ネットワークエラー",
    upd_err_parse: "GitHub Release 情報を解析できません",
    upd_err_dl_exit: "ダウンロードに失敗しました",
    upd_err_dl_size: "インストーラーのサイズが不正です",
    upd_check_failed_body: "更新確認に失敗しました：{err}\n\nブラウザで GitHub Releases ページを開きますか？",
    upd_up_to_date_body: "最新バージョンをお使いです！\n\n現在：v{cur}\n最新：{tag}",
    upd_new_with_setup_body: "新バージョン {tag} が利用可能です（現在：v{cur}）\n\n「はい」を押すとインストーラーをダウンロードして起動します（旧プロセスを安全に終了してカーソルを復元します）。",
    upd_new_no_setup_body: "新バージョン {tag} が利用可能です（現在：v{cur}）\n\nインストーラーのリンクが見つかりませんでした。リリースページを開きますか？",
    upd_dl_fail_fallback: "{err}\n\nブラウザでダウンロードページを開きます。",
};

pub const KO: Strings = Strings {
    toggle_disable: "원래 커서로 복원 (Ctrl+Alt+R)",
    toggle_enable: "펫 커서 켜기 (Ctrl+Alt+C)",
    mode_dot: "커서 모드: 회색 점",
    mode_system: "커서 모드: 기본 포인터 유지 (따라다니기)",
    sound_on: "소리: 켜짐",
    menu_toys: "장난감",
    toy_ball_dog: "구멍 공",
    toy_ball_cat: "실타래",
    toy_snake_dog: "터그 뱀",
    toys_hide_all: "모든 장난감 치우기",
    play_ball_mode: "공놀이 모드 (Ctrl+Alt+B)",
    icon_interact: "바탕화면 아이콘 놀이 (돌기 / 점프 / 기지개)",
    pet_prefix: "펫: ",
    pet_schnauzer: "슈나우저 (솔트&페퍼)",
    pet_black_cat: "검은 고양이",
    pet_orange_cat: "치즈 고양이",
    style_soft: "스타일: 부드러운 입체",
    style_line: "스타일: 깔끔한 외곽선",
    size_small: "크기: 작게",
    size_medium: "크기: 보통",
    size_large: "크기: 크게",
    debug_bones: "뼈대 표시 (Debug)",
    woof: "멍! (Woof!)",
    meow: "야옹! (Meow!)",
    menu_language: "언어 / Language",
    check_update_prefix: "업데이트 확인 (v",
    exit_restore: "종료 및 커서 복원",
    tip_ball_mode: "Pet Cursor (공놀이 모드) | Ctrl+Alt+B 종료",
    tip_running_dot: "Pet Cursor (실행 중·회색 점) | Ctrl+Alt+R 복원",
    tip_running_system: "Pet Cursor (실행 중·따라다니기) | Ctrl+Alt+R 복원",
    tip_paused: "Pet Cursor (일시중지) | Ctrl+Alt+C 켜기",
    upd_title_check: "Pet Cursor 업데이트 확인",
    upd_title_new: "Pet Cursor 새 버전",
    upd_title_dl_fail: "Pet Cursor 다운로드 실패",
    upd_err_curl: "curl.exe를 실행할 수 없습니다",
    upd_err_http: "네트워크 요청 실패",
    upd_err_parse: "GitHub Release 정보를 읽을 수 없습니다",
    upd_err_dl_exit: "다운로드 실패",
    upd_err_dl_size: "설치 파일 크기가 비정상입니다",
    upd_check_failed_body: "업데이트 확인 실패: {err}\n\n브라우저에서 GitHub Releases 페이지를 열까요?",
    upd_up_to_date_body: "최신 버전을 사용 중입니다!\n\n현재: v{cur}\n최신: {tag}",
    upd_new_with_setup_body: "새 버전 {tag}이(가) 있습니다 (현재: v{cur}).\n\n「예」를 누르면 설치 프로그램을 자동으로 다운로드하여 실행합니다 (기존 프로세스를 안전하게 종료하고 커서를 복원합니다).",
    upd_new_no_setup_body: "새 버전 {tag}이(가) 있습니다 (현재: v{cur}).\n\n설치 파일 링크를 찾지 못했습니다. 릴리스 페이지를 브라우저로 열까요?",
    upd_dl_fail_fallback: "{err}\n\n브라우저에서 다운로드 페이지를 엽니다.",
};

pub const fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Zh => &ZH,
        Lang::En => &EN,
        Lang::Ja => &JA,
        Lang::Ko => &KO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_code_parsing_and_windows_primary_lang_mapping() {
        assert_eq!(Lang::from_code("zh"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("ZH-CN"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("en_US"), Some(Lang::En));
        assert_eq!(Lang::from_code("ja-JP"), Some(Lang::Ja));
        assert_eq!(Lang::from_code("jp"), Some(Lang::Ja));
        assert_eq!(Lang::from_code("ko-KR"), Some(Lang::Ko));
        assert_eq!(Lang::from_code("fr"), None);

        assert_eq!(Lang::from_primary_lang_id(0x04), Lang::Zh);
        assert_eq!(Lang::from_primary_lang_id(0x11), Lang::Ja);
        assert_eq!(Lang::from_primary_lang_id(0x12), Lang::Ko);
        assert_eq!(Lang::from_primary_lang_id(0x09), Lang::En);
        assert_eq!(Lang::from_primary_lang_id(0x0c), Lang::En);
    }

    #[test]
    fn all_four_languages_have_non_empty_strings() {
        assert_eq!(RenderStyle::from_code("soft3d"), Some(RenderStyle::Soft3d));
        assert_eq!(RenderStyle::from_code("SOFT"), Some(RenderStyle::Soft3d));
        assert_eq!(RenderStyle::from_code("3d"), Some(RenderStyle::Soft3d));
        assert_eq!(RenderStyle::from_code("line"), Some(RenderStyle::LineArt));
        assert_eq!(RenderStyle::from_code("lineart"), Some(RenderStyle::LineArt));
        assert_eq!(RenderStyle::from_code("outline"), Some(RenderStyle::LineArt));
        assert_eq!(RenderStyle::from_code("unknown"), None);

        for lang in [Lang::Zh, Lang::En, Lang::Ja, Lang::Ko] {
            let s = strings(lang);
            assert!(!s.toggle_disable.is_empty());
            assert!(!s.toggle_enable.is_empty());
            assert!(!s.mode_dot.is_empty());
            assert!(!s.mode_system.is_empty());
            assert!(!s.style_soft.is_empty());
            assert!(!s.style_line.is_empty());
            assert!(!s.menu_toys.is_empty());
            assert!(!s.toy_snake_dog.is_empty());
            assert!(!s.toys_hide_all.is_empty());
            assert!(!s.menu_language.is_empty());
            assert!(!s.check_update_prefix.is_empty());
            assert!(!s.exit_restore.is_empty());
            assert!(!s.tip_running_dot.is_empty());
            assert!(!s.upd_title_check.is_empty());
        }
    }
}
