use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK,
    MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, SW_SHOWNORMAL,
};

use super::i18n::{strings, Lang};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO_BASE_URL: &str = "https://github.com/awu5425/pet-cursor-win";
const RELEASES_TAG_PREFIX: &str = "/releases/tag/";
const RELEASES_API_URL: &str = "https://api.github.com/repos/awu5425/pet-cursor-win/releases/latest";
const RELEASES_PAGE_URL: &str = "https://github.com/awu5425/pet-cursor-win/releases/latest";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static UPDATE_RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub setup_url: Option<String>,
}

struct RunningGuard;

impl Drop for RunningGuard {
    fn drop(&mut self) {
        UPDATE_RUNNING.store(false, Ordering::Release);
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn show_msg(title: &str, body: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(body).as_ptr(),
            wide(title).as_ptr(),
            flags | MB_SETFOREGROUND | MB_TOPMOST,
        )
    }
}

fn open_url_or_file(target: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        );
    }
}

fn parse_version_tuple(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(|c| c == 'v' || c == 'V');
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest_tag: &str) -> bool {
    match (parse_version_tuple(current), parse_version_tuple(latest_tag)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn unescape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('/') => out.push('/'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn extract_json_string(haystack: &str, key: &str) -> Option<(String, usize)> {
    let needle = format!("\"{key}\"");
    let key_pos = haystack.find(&needle)?;
    let rest = &haystack[key_pos + needle.len()..];
    let colon_pos = rest.find(':')?;
    let after_colon = rest[colon_pos + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let content = &after_colon[1..];
    let mut escaped = false;
    for (idx, ch) in content.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            let abs_end = key_pos + needle.len() + colon_pos + 1
                + (rest[colon_pos + 1..].len() - after_colon.len())
                + 1
                + idx
                + 1;
            return Some((unescape_json_str(&content[..idx]), abs_end));
        }
    }
    None
}

pub fn parse_latest_release_json(json: &str) -> Option<ReleaseInfo> {
    let (tag_name, _) = extract_json_string(json, "tag_name")?;
    let html_url = extract_json_string(json, "html_url")
        .map(|(u, _)| u)
        .unwrap_or_else(|| RELEASES_PAGE_URL.to_string());

    let mut setup_url = None;
    let mut cursor = 0usize;
    while cursor < json.len() {
        let slice = &json[cursor..];
        let Some((url, rel_end)) = extract_json_string(slice, "browser_download_url") else {
            break;
        };
        if url.contains("PetCursor-Setup-") && url.ends_with(".exe") {
            setup_url = Some(url);
            break;
        }
        cursor += rel_end;
    }

    Some(ReleaseInfo {
        tag_name,
        html_url,
        setup_url,
    })
}

fn sanitize_tag(tag: &str) -> String {
    tag.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect()
}

fn download_installer(lang: Lang, tag: &str, url: &str) -> Result<PathBuf, String> {
    let s = strings(lang);
    let safe_tag = sanitize_tag(tag);
    let file_name = if safe_tag.is_empty() {
        "PetCursor-Setup-latest.exe".to_string()
    } else {
        format!("PetCursor-Setup-{safe_tag}.exe")
    };
    let dest = std::env::temp_dir().join(file_name);
    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-fSL", "--max-time", "120", "-o"])
        .arg(&dest)
        .arg(url)
        .output()
        .map_err(|e| format!("{}: {e}", s.upd_err_curl))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&dest);
        return Err(format!("{} (exit {:?})", s.upd_err_dl_exit, output.status.code()));
    }
    let len = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if len < 100_000 {
        let _ = std::fs::remove_file(&dest);
        return Err(format!("{} ({len} B)", s.upd_err_dl_size));
    }
    Ok(dest)
}

pub fn parse_release_redirect_url(url: &str) -> Option<ReleaseInfo> {
    let trimmed = url.trim();
    let pos = trimmed.find(RELEASES_TAG_PREFIX)?;
    let after = &trimmed[pos + RELEASES_TAG_PREFIX.len()..];
    let tag = after.split(['/', '?', '#']).next()?.trim();
    if tag.is_empty() || parse_version_tuple(tag).is_none() {
        return None;
    }
    Some(ReleaseInfo {
        tag_name: tag.to_string(),
        html_url: format!("{REPO_BASE_URL}/releases/tag/{tag}"),
        setup_url: Some(format!(
            "{REPO_BASE_URL}/releases/download/{tag}/PetCursor-Setup-{tag}.exe"
        )),
    })
}

fn fetch_latest_via_redirect(lang: Lang) -> Result<Option<ReleaseInfo>, String> {
    let s = strings(lang);
    let attempts: [&[&str]; 2] = [
        &[
            "-sSI",
            "--max-time",
            "12",
            "-H",
            "User-Agent: pet-cursor-win",
            "-o",
            "NUL",
            "-w",
            "%{redirect_url}",
            RELEASES_PAGE_URL,
        ],
        &[
            "-sSLI",
            "--max-time",
            "12",
            "--max-redirs",
            "5",
            "-H",
            "User-Agent: pet-cursor-win",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            RELEASES_PAGE_URL,
        ],
    ];
    for args in attempts {
        let output = Command::new("curl.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(args)
            .output()
            .map_err(|e| format!("{}: {e}", s.upd_err_curl))?;
        if output.status.success() {
            let effective = String::from_utf8_lossy(&output.stdout);
            if let Some(info) = parse_release_redirect_url(&effective) {
                return Ok(Some(info));
            }
        }
    }
    Ok(None)
}

fn fetch_latest_via_api(lang: Lang) -> Result<ReleaseInfo, String> {
    let s = strings(lang);
    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-sSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: pet-cursor-win",
            RELEASES_API_URL,
        ])
        .output()
        .map_err(|e| format!("{}: {e}", s.upd_err_curl))?;
    if !output.status.success() {
        return Err(format!("{} (exit {:?})", s.upd_err_http, output.status.code()));
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_latest_release_json(&body).ok_or_else(|| {
        if body.to_ascii_lowercase().contains("rate limit") {
            "GitHub API rate limit exceeded".to_string()
        } else {
            s.upd_err_parse.to_string()
        }
    })
}

fn fetch_latest_release(lang: Lang) -> Result<ReleaseInfo, String> {
    if let Some(info) = fetch_latest_via_redirect(lang)? {
        return Ok(info);
    }
    fetch_latest_via_api(lang)
}

fn run_check_worker(lang: Lang) {
    let _guard = RunningGuard;
    let s = strings(lang);
    let info = match fetch_latest_release(lang) {
        Ok(i) => i,
        Err(err) => {
            let text = s.upd_check_failed_body.replace("{err}", &err);
            if show_msg(s.upd_title_check, &text, MB_YESNO | MB_ICONWARNING) == IDYES {
                open_url_or_file(RELEASES_PAGE_URL);
            }
            return;
        }
    };

    if !is_newer_version(CURRENT_VERSION, &info.tag_name) {
        let text = s
            .upd_up_to_date_body
            .replace("{cur}", CURRENT_VERSION)
            .replace("{tag}", &info.tag_name);
        show_msg(s.upd_title_check, &text, MB_OK | MB_ICONINFORMATION);
        return;
    }

    if let Some(setup_url) = info.setup_url.as_deref() {
        let text = s
            .upd_new_with_setup_body
            .replace("{cur}", CURRENT_VERSION)
            .replace("{tag}", &info.tag_name);
        if show_msg(s.upd_title_new, &text, MB_YESNO | MB_ICONQUESTION) == IDYES {
            match download_installer(lang, &info.tag_name, setup_url) {
                Ok(path) => {
                    let p_str = Path::new(&path).to_string_lossy().to_string();
                    open_url_or_file(&p_str);
                }
                Err(err) => {
                    let warn = s.upd_dl_fail_fallback.replace("{err}", &err);
                    show_msg(s.upd_title_dl_fail, &warn, MB_OK | MB_ICONWARNING);
                    open_url_or_file(&info.html_url);
                }
            }
        }
    } else {
        let text = s
            .upd_new_no_setup_body
            .replace("{cur}", CURRENT_VERSION)
            .replace("{tag}", &info.tag_name);
        if show_msg(s.upd_title_new, &text, MB_YESNO | MB_ICONQUESTION) == IDYES {
            open_url_or_file(&info.html_url);
        }
    }
}

pub fn check_for_updates_async(lang: Lang) {
    if UPDATE_RUNNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    if std::thread::Builder::new()
        .name("pet-cursor-update".to_string())
        .spawn(move || run_check_worker(lang))
        .is_err()
    {
        UPDATE_RUNNING.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_multi_digit_parts() {
        assert!(is_newer_version("0.2.0", "v0.3.0"));
        assert!(is_newer_version("0.2.9", "v0.2.10"));
        assert!(is_newer_version("v0.9.9", "1.0.0-beta.1"));
        assert!(!is_newer_version("0.3.0", "v0.3.0"));
        assert!(!is_newer_version("0.3.1", "v0.3.0"));
        assert!(!is_newer_version("0.3.0", "invalid"));
    }

    #[test]
    fn parse_release_redirect_url_extracts_tag_and_setup_exe() {
        let info = parse_release_redirect_url(
            "https://github.com/awu5425/pet-cursor-win/releases/tag/v0.3.1\r\n",
        )
        .expect("should parse standard 302 redirect URL");
        assert_eq!(info.tag_name, "v0.3.1");
        assert_eq!(
            info.html_url,
            "https://github.com/awu5425/pet-cursor-win/releases/tag/v0.3.1"
        );
        assert_eq!(
            info.setup_url.as_deref(),
            Some("https://github.com/awu5425/pet-cursor-win/releases/download/v0.3.1/PetCursor-Setup-v0.3.1.exe")
        );

        let with_query = parse_release_redirect_url(
            "https://github.com/awu5425/pet-cursor-win/releases/tag/v0.4.0?ref=latest",
        )
        .expect("should parse redirect URL with query string");
        assert_eq!(with_query.tag_name, "v0.4.0");
        assert_eq!(
            with_query.html_url,
            "https://github.com/awu5425/pet-cursor-win/releases/tag/v0.4.0"
        );
        assert_eq!(
            with_query.setup_url.as_deref(),
            Some("https://github.com/awu5425/pet-cursor-win/releases/download/v0.4.0/PetCursor-Setup-v0.4.0.exe")
        );

        assert!(parse_release_redirect_url("").is_none());
        assert!(parse_release_redirect_url("https://github.com/awu5425/pet-cursor-win/releases").is_none());
        assert!(parse_release_redirect_url("https://github.com/awu5425/pet-cursor-win/releases/tag/not-a-version").is_none());
    }

    #[test]
    fn parse_latest_release_json_extracts_tag_html_and_setup_exe() {
        let sample = r#"{
            "tag_name": "v0.3.0",
            "html_url": "https:\/\/github.com\/awu5425\/pet-cursor-win\/releases\/tag\/v0.3.0",
            "assets": [
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://github.com/awu5425/pet-cursor-win/releases/download/v0.3.0/SHA256SUMS.txt"},
                {"name": "PetCursor-Setup-v0.3.0.exe", "browser_download_url": "https://github.com/awu5425/pet-cursor-win/releases/download/v0.3.0/PetCursor-Setup-v0.3.0.exe"}
            ]
        }"#;
        let info = parse_latest_release_json(sample).expect("should parse release json");
        assert_eq!(info.tag_name, "v0.3.0");
        assert_eq!(
            info.html_url,
            "https://github.com/awu5425/pet-cursor-win/releases/tag/v0.3.0"
        );
        assert_eq!(
            info.setup_url.as_deref(),
            Some("https://github.com/awu5425/pet-cursor-win/releases/download/v0.3.0/PetCursor-Setup-v0.3.0.exe")
        );
    }
}
