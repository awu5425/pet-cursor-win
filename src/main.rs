#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod controller;
mod modular_coat;
mod pet;
mod pose;
mod renderer;
mod snake;
mod spec;
mod win32;
mod yarn;

use std::path::PathBuf;

use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

use crate::pet::PetId;

fn main() {
    // Always restore original system cursors if a panic ever occurs.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        win32::cursor::restore_system_cursors();
        default_hook(info);
    }));

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--restore") {
        win32::cursor::restore_system_cursors();
        return;
    }

    if args.iter().any(|a| a == "--test-sound") {
        match audio::run_winmm_smoke_test() {
            Ok(n) => {
                println!("winmm ok: wrote {n} buffers");
                return;
            }
            Err(e) => {
                eprintln!("winmm error: {e}");
                std::process::exit(2);
            }
        }
    }

    if let Some(idx) = args.iter().position(|a| a == "--snapshot") {
        let dir = args
            .get(idx + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("snapshot_preview"));
        for pet in PetId::all() {
            let out = dir.join(format!("{}_sheet.png", pet.slug()));
            if let Err(e) = renderer::render_sprite_sheet(*pet, &out) {
                eprintln!("snapshot error for {}: {e}", pet.slug());
                std::process::exit(1);
            }
            println!("wrote {}", out.display());
        }
        let tennis_out = dir.join("tennis_ball_preview.png");
        if let Err(e) = yarn::render_tennis_preview(&tennis_out) {
            eprintln!("snapshot error for tennis ball: {e}");
            std::process::exit(1);
        }
        println!("wrote {}", tennis_out.display());
        let holey_out = dir.join("holey_ball_preview.png");
        if let Err(e) = yarn::render_holey_ball_preview(&holey_out) {
            eprintln!("snapshot error for holey ball: {e}");
            std::process::exit(1);
        }
        println!("wrote {}", holey_out.display());
        let idle_out = dir.join("schnauzer_idle_sheet.png");
        if let Err(e) = renderer::render_schnauzer_idle_sheet(&idle_out) {
            eprintln!("snapshot error for schnauzer idle sheet: {e}");
            std::process::exit(1);
        }
        println!("wrote {}", idle_out.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--qa-angles") {
        let dir = args
            .get(idx + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("qa_angles"));
        if let Err(e) = renderer::render_schnauzer_qa_angles(&dir) {
            eprintln!("qa-angles error: {e}");
            std::process::exit(1);
        }
        println!("wrote qa sheets to {}", dir.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--qa-video-frames") {
        let dir = args
            .get(idx + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("qa_video_frames"));
        if let Err(e) = renderer::render_schnauzer_video_frames(&dir) {
            eprintln!("qa-video-frames error: {e}");
            std::process::exit(1);
        }
        println!("wrote video frames to {}", dir.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--promo-2x4") {
        let dir = args
            .get(idx + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("promo_2x4"));
        if let Err(e) = renderer::render_schnauzer_promo_2x4(&dir) {
            eprintln!("promo-2x4 error: {e}");
            std::process::exit(1);
        }
        println!("wrote promo 2x4 frames to {}", dir.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--style-compare") {
        let out = args
            .get(idx + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("style_compare.png"));
        if let Err(e) = renderer::render_style_comparison(&out) {
            eprintln!("style-compare error: {e}");
            std::process::exit(1);
        }
        println!("wrote style comparison to {}", out.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--preview-snake") {
        let out = args
            .get(idx + 1)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("snake_preview.png"));
        if let Err(e) = snake::render_snake_preview(&out) {
            eprintln!("preview-snake error: {e}");
            std::process::exit(1);
        }
        println!("wrote {}", out.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--promo-snake-2x2") {
        let dir = args
            .get(idx + 1)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("promo_snake_2x2"));
        if let Err(e) = snake::render_snake_promo_2x2(&dir) {
            eprintln!("promo-snake-2x2 error: {e}");
            std::process::exit(1);
        }
        println!("wrote snake promo 2x2 frames to {}", dir.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--validate-spec") {
        let path = match args.get(idx + 1) {
            Some(p) => PathBuf::from(p),
            None => {
                eprintln!("usage: --validate-spec <spec.json>");
                std::process::exit(2);
            }
        };
        match spec::PetSpec::load_from_file(&path) {
            Ok(s) => {
                println!(
                    "spec ok: id={} name={} species={:?} ear={:?} muzzle={:?} tail={:?} pattern={:?}",
                    s.id, s.name, s.species, s.ear.style, s.muzzle.style, s.tail.style, s.pattern.kind
                );
                return;
            }
            Err(e) => {
                eprintln!("spec invalid: {e}");
                std::process::exit(1);
            }
        }
    }

    if let Some(idx) = args.iter().position(|a| a == "--preview-spec") {
        let path = match args.get(idx + 1) {
            Some(p) => PathBuf::from(p),
            None => {
                eprintln!("usage: --preview-spec <spec.json> [out.png]");
                std::process::exit(2);
            }
        };
        let loaded = match spec::PetSpec::load_from_file(&path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("preview-spec load error: {e}");
                std::process::exit(1);
            }
        };
        let out = args
            .get(idx + 2)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(format!("{}_preview.png", loaded.id)));
        if let Err(e) = modular_coat::render_spec_preview(&loaded, &out) {
            eprintln!("preview-spec render error: {e}");
            std::process::exit(1);
        }
        println!("wrote {}", out.display());
        return;
    }

    if let Some(idx) = args.iter().position(|a| a == "--preview-all") {
        let presets_dir = args
            .get(idx + 1)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("presets"));
        let out_dir = args
            .get(idx + 2)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("preview_all"));
        let entries = match std::fs::read_dir(&presets_dir) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("preview-all read_dir error ({}): {e}", presets_dir.display());
                std::process::exit(1);
            }
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json"))
            .collect();
        files.sort();
        for p in files {
            let loaded = match spec::PetSpec::load_from_file(&p) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("preview-all load error ({}): {e}", p.display());
                    std::process::exit(1);
                }
            };
            let out = out_dir.join(format!("{}_preview.png", loaded.id));
            if let Err(e) = modular_coat::render_spec_preview(&loaded, &out) {
                eprintln!("preview-all render error ({}): {e}", loaded.id);
                std::process::exit(1);
            }
            println!("wrote {}", out.display());
        }
        return;
    }

    let cli_lang = args
        .iter()
        .position(|a| a == "--lang")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| win32::i18n::Lang::from_code(s));

    let cli_style = args
        .iter()
        .position(|a| a == "--style")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| pet::RenderStyle::from_code(s));

    let initial_spec = if let Some(idx) = args.iter().position(|a| a == "--spec") {
        let path = match args.get(idx + 1) {
            Some(p) => PathBuf::from(p),
            None => {
                eprintln!("usage: --spec <spec.json>");
                std::process::exit(2);
            }
        };
        match spec::PetSpec::load_from_file(&path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("failed to load --spec {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    } else if let Some(idx) = args.iter().position(|a| a == "--preset") {
        let slug = args.get(idx + 1).map(|s| s.as_str()).unwrap_or("schnauzer");
        if slug.eq_ignore_ascii_case("schnauzer") {
            spec::PetSpec::schnauzer_legacy()
        } else {
            let p = PathBuf::from("presets").join(format!("{slug}.json"));
            match spec::PetSpec::load_from_file(&p) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("failed to load preset {}: {e}", p.display());
                    std::process::exit(1);
                }
            }
        }
    } else if let Some(raw) = option_env!("PET_CURSOR_EMBED_SPEC") {
        spec::PetSpec::from_json_str(raw).unwrap_or_else(|e| {
            eprintln!("embedded spec error: {e}");
            spec::PetSpec::schnauzer_legacy()
        })
    } else {
        let exe_spec = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("pet_spec.json")));
        if let Some(p) = exe_spec.filter(|p| p.is_file()) {
            spec::PetSpec::load_from_file(&p).unwrap_or_else(|e| {
                eprintln!("adjacent pet_spec.json error: {e}");
                spec::PetSpec::schnauzer_legacy()
            })
        } else {
            spec::PetSpec::schnauzer_legacy()
        }
    };

    let effective_style = cli_style.or(if initial_spec.legacy_schnauzer {
        None
    } else {
        Some(initial_spec.default_style)
    });

    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name: Vec<u16> = "Local\\PetCursorWindowsMVP"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mutex = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }

    if let Err(e) = win32::app::run(initial_spec, cli_lang, effective_style) {
        win32::cursor::restore_system_cursors();
        eprintln!("pet-cursor error: {e}");
        std::process::exit(1);
    }
}
