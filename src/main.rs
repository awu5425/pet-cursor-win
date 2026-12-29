#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod controller;
mod pet;
mod pose;
mod renderer;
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

    let initial_pet = PetId::Schnauzer;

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

    if let Err(e) = win32::app::run(initial_pet, cli_lang, cli_style) {
        win32::cursor::restore_system_cursors();
        eprintln!("pet-cursor error: {e}");
        std::process::exit(1);
    }
}
