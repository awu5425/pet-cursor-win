use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Media::Audio::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
    waveOutWrite, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use crate::pet::PetId;
use crate::pose::ClipId;

const SAMPLE_RATE: u32 = 22_050;
const CHUNK_SAMPLES: usize = 512;
const NUM_BUFS: usize = 3;
const MAX_SHOTS: usize = 16;
const CALLBACK_EVENT: u32 = 0x0005_0000;
const WHDR_DONE: u32 = 0x0000_0001;
const SLEEP_LOOP_LIMIT_S: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SfxId {
    Pat = 0,
    Pats = 1,
    Rub = 2,
    Drop = 3,
    Fall = 4,
    Roll = 5,
    Purr = 6,
    Sleep = 7,
    Bark1 = 8,
    Bark2 = 9,
    Yip1 = 10,
    TugSnap = 11,
    TugGrowl = 12,
    TugWhip = 13,
}

const SFX_COUNT: usize = 14;
const WAV_COUNT: usize = 11;

const WAV_BYTES: [&[u8]; WAV_COUNT] = [
    include_bytes!("../assets/sfx/pat.wav"),
    include_bytes!("../assets/sfx/pats.wav"),
    include_bytes!("../assets/sfx/rub.wav"),
    include_bytes!("../assets/sfx/drop.wav"),
    include_bytes!("../assets/sfx/fall.wav"),
    include_bytes!("../assets/sfx/roll.wav"),
    include_bytes!("../assets/sfx/purr.wav"),
    include_bytes!("../assets/sfx/sleep.wav"),
    include_bytes!("../assets/sfx/bark1.wav"),
    include_bytes!("../assets/sfx/bark2.wav"),
    include_bytes!("../assets/sfx/yip1.wav"),
];

/// Exact loop windows `(start_s, duration_s)` matching `JV.loops` in `app.js`.
fn loop_window(id: SfxId) -> Option<(f32, f32)> {
    match id {
        SfxId::Roll => Some((0.1, 0.46)),
        SfxId::Purr => Some((0.1, 8.03263)),
        SfxId::Sleep => Some((0.1, 5.37363)),
        _ => None,
    }
}

/// Minimal RIFF/WAVE PCM16 mono parser.
pub fn parse_wav_pcm16(bytes: &[u8]) -> Option<Vec<i16>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut off = 12usize;
    while off + 8 <= bytes.len() {
        let id = &bytes[off..off + 4];
        let sz = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?) as usize;
        let data_start = off + 8;
        let data_end = data_start.saturating_add(sz).min(bytes.len());
        if id == b"data" {
            let pcm_bytes = &bytes[data_start..data_end];
            let mut out = Vec::with_capacity(pcm_bytes.len() / 2);
            for ch in pcm_bytes.chunks_exact(2) {
                out.push(i16::from_le_bytes([ch[0], ch[1]]));
            }
            return Some(out);
        }
        off = data_start + sz + (sz & 1);
    }
    None
}

#[derive(Clone, Copy)]
struct OneShot {
    id: SfxId,
    pos: f32,
    rate: f32,
    gain: f32,
}

#[derive(Clone, Copy)]
struct LoopVoice {
    id: SfxId,
    pos: f32,
    start: f32,
    end: f32,
    rate: f32,
    gain: f32,
    target: f32,
    fade_in_rate: f32,
    fade_out_rate: f32,
    active: bool,
}

struct MixerState {
    enabled: bool,
    quit: bool,
    shots: Vec<OneShot>,
    loops: [LoopVoice; 3], // 0: Purr, 1: Roll, 2: Sleep
    meow_idx: usize,
    last_meow_at: Option<Instant>,
    last_paw_at: Option<Instant>,
    sleep_started_at: Option<Instant>,
    rng_seed: u32,
}

impl MixerState {
    fn push_shot(&mut self, shot: OneShot) {
        if self.shots.len() >= MAX_SHOTS {
            self.shots.remove(0);
        }
        self.shots.push(shot);
    }

    fn rand_unit(&mut self) -> f32 {
        // Tiny xorshift32 for pitch jitter with zero dependencies.
        let mut x = self.rng_seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_seed = x;
        (x as f32 / u32::MAX as f32) - 0.5
    }

    fn loop_slot(id: SfxId) -> Option<usize> {
        match id {
            SfxId::Purr => Some(0),
            SfxId::Roll => Some(1),
            SfxId::Sleep => Some(2),
            _ => None,
        }
    }

    fn set_loop(&mut self, id: SfxId, on: bool, rate: f32, fade_in: f32, fade_out: f32, clips: &[Vec<i16>; SFX_COUNT]) {
        let Some(slot) = Self::loop_slot(id) else { return };
        let Some((s_sec, dur_sec)) = loop_window(id) else { return };
        let len = clips[id as usize].len() as f32;
        if len < 2.0 {
            return;
        }
        let lv = &mut self.loops[slot];
        let start = (s_sec * SAMPLE_RATE as f32).clamp(0.0, len - 2.0);
        let end = ((s_sec + dur_sec) * SAMPLE_RATE as f32).clamp(start + 1.0, len - 1.0);
        lv.id = id;
        lv.start = start;
        lv.end = end;
        lv.rate = rate.clamp(0.4, 2.5);
        lv.fade_in_rate = 1.0 / (fade_in.max(0.02) * SAMPLE_RATE as f32);
        lv.fade_out_rate = 1.0 / (fade_out.max(0.02) * SAMPLE_RATE as f32);
        if on {
            if !lv.active {
                lv.pos = start;
                lv.active = true;
            }
            lv.target = 1.0;
        } else {
            lv.target = 0.0;
        }
    }

    fn mix_into(&mut self, out: &mut [i16], clips: &[Vec<i16>; SFX_COUNT]) -> bool {
        if !self.enabled {
            out.fill(0);
            self.shots.clear();
            for lv in &mut self.loops {
                lv.active = false;
                lv.gain = 0.0;
                lv.target = 0.0;
            }
            return false;
        }
        let any_active = !self.shots.is_empty() || self.loops.iter().any(|l| l.active || l.target > 0.0);
        if !any_active {
            out.fill(0);
            return false;
        }

        for sample in out.iter_mut() {
            let mut acc = 0.0f32;

            // One-shot voices
            for sh in &mut self.shots {
                let data = &clips[sh.id as usize];
                let idx = sh.pos as usize;
                if idx + 1 < data.len() {
                    let frac = sh.pos - idx as f32;
                    let s = data[idx] as f32 * (1.0 - frac) + data[idx + 1] as f32 * frac;
                    acc += s * sh.gain;
                }
                sh.pos += sh.rate;
            }

            // Looping voices with smooth linear fade-in/out
            for lv in &mut self.loops {
                if !lv.active {
                    continue;
                }
                if lv.gain < lv.target {
                    lv.gain = (lv.gain + lv.fade_in_rate).min(lv.target);
                } else if lv.gain > lv.target {
                    lv.gain = (lv.gain - lv.fade_out_rate).max(lv.target);
                    if lv.gain <= 0.0005 && lv.target == 0.0 {
                        lv.active = false;
                        lv.gain = 0.0;
                        continue;
                    }
                }
                let data = &clips[lv.id as usize];
                let idx = lv.pos as usize;
                if idx + 1 < data.len() {
                    let frac = lv.pos - idx as f32;
                    let s = data[idx] as f32 * (1.0 - frac) + data[idx + 1] as f32 * frac;
                    acc += s * lv.gain;
                }
                lv.pos += lv.rate;
                if lv.pos >= lv.end {
                    let span = (lv.end - lv.start).max(1.0);
                    lv.pos = lv.start + (lv.pos - lv.start) % span;
                }
            }

            *sample = acc.clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        }

        self.shots.retain(|sh| (sh.pos as usize) + 1 < clips[sh.id as usize].len());
        true
    }
}

pub struct AudioEngine {
    state: Arc<Mutex<MixerState>>,
    clips: Arc<[Vec<i16>; SFX_COUNT]>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let clips = Arc::new(load_sfx_clips());
        let mk_loop = |id: SfxId| LoopVoice {
            id,
            pos: 0.0,
            start: 0.0,
            end: 1.0,
            rate: 1.0,
            gain: 0.0,
            target: 0.0,
            fade_in_rate: 0.001,
            fade_out_rate: 0.001,
            active: false,
        };
        let state = Arc::new(Mutex::new(MixerState {
            enabled: true,
            quit: false,
            shots: Vec::with_capacity(12),
            loops: [mk_loop(SfxId::Purr), mk_loop(SfxId::Roll), mk_loop(SfxId::Sleep)],
            meow_idx: 0,
            last_meow_at: None,
            last_paw_at: None,
            sleep_started_at: None,
            rng_seed: 0x9E37_79B9,
        }));

        let st_bg = Arc::clone(&state);
        let cl_bg = Arc::clone(&clips);
        let worker = thread::Builder::new()
            .name("pet-cursor-audio".into())
            .spawn(move || audio_thread_main(st_bg, cl_bg))
            .ok();

        Self { state, clips, worker }
    }

    #[inline]
    fn coat_rate(_pet: PetId) -> f32 {
        0.96
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.enabled = enabled;
            if !enabled {
                st.shots.clear();
                for lv in &mut st.loops {
                    lv.target = 0.0;
                    lv.active = false;
                    lv.gain = 0.0;
                }
            }
        }
    }

    pub fn play_paw(&self, both: bool) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            let now = Instant::now();
            if st.last_paw_at.is_some_and(|t| now.duration_since(t) < Duration::from_millis(40)) {
                return;
            }
            st.last_paw_at = Some(now);
            let jitter = st.rand_unit() * 0.16;
            st.push_shot(OneShot {
                id: if both { SfxId::Pats } else { SfxId::Pat },
                pos: 0.0,
                rate: (1.0 + jitter).clamp(0.5, 2.0),
                gain: 0.95,
            });
        }
    }

    pub fn play_catch(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            st.push_shot(OneShot { id: SfxId::Pat, pos: 0.0, rate: 1.24, gain: 0.85 });
        }
    }

    pub fn play_drop(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            st.push_shot(OneShot { id: SfxId::Drop, pos: 0.0, rate: 1.05, gain: 0.85 });
        }
    }

    pub fn play_scratch_tap(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            st.push_shot(OneShot { id: SfxId::Pat, pos: 0.0, rate: 1.15, gain: 0.45 });
        }
    }

    pub fn play_pant_breath(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            st.push_shot(OneShot { id: SfxId::Rub, pos: 0.0, rate: 1.55, gain: 0.18 });
        }
    }

    pub fn play_tug_snap(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            let jitter = st.rand_unit() * 0.12;
            st.push_shot(OneShot { id: SfxId::TugSnap, pos: 0.0, rate: 1.0 + jitter, gain: 0.78 });
        }
    }

    pub fn play_tug_growl(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            let jitter = st.rand_unit() * 0.10;
            st.push_shot(OneShot { id: SfxId::TugGrowl, pos: 0.0, rate: 1.0 + jitter, gain: 0.56 });
        }
    }

    pub fn play_tug_whip(&self) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            let jitter = st.rand_unit() * 0.16;
            st.push_shot(OneShot { id: SfxId::TugWhip, pos: 0.0, rate: 1.0 + jitter, gain: 0.62 });
        }
    }

    pub fn play_meow(&self, _pet: PetId, loud: f32) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            let now = Instant::now();
            let gap = if loud > 0.5 { 700 } else { 450 };
            if st.last_meow_at.is_some_and(|t| now.duration_since(t) < Duration::from_millis(gap)) {
                return;
            }
            st.last_meow_at = Some(now);
            let jitter = st.rand_unit() * 0.1;
            let (id, gain) = if loud > 0.5 {
                st.meow_idx = (st.meow_idx + 1) % 2;
                ([SfxId::Bark1, SfxId::Bark2][st.meow_idx], 0.92)
            } else {
                (SfxId::Yip1, 0.72)
            };
            let rate = (1.0 + jitter * 0.8).clamp(0.85, 1.18);
            st.push_shot(OneShot { id, pos: 0.0, rate, gain });
        }
    }

    pub fn on_state_change(&self, prev: ClipId, next: ClipId) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled {
                return;
            }
            let is_stretch = |c: ClipId| matches!(c, ClipId::Stretch | ClipId::DogStretch);
            if is_stretch(next) && !is_stretch(prev) {
                let jitter = st.rand_unit() * 0.1;
                st.push_shot(OneShot { id: SfxId::Rub, pos: 0.0, rate: 1.0 + jitter, gain: 0.9 });
            } else if is_stretch(prev) && !is_stretch(next) && next != ClipId::SpinFall {
                let jitter = st.rand_unit() * 0.1;
                st.push_shot(OneShot { id: SfxId::Drop, pos: 0.0, rate: 1.0 + jitter, gain: 0.9 });
            }
            if next == ClipId::SpinFall && prev != ClipId::SpinFall {
                st.push_shot(OneShot { id: SfxId::Fall, pos: 0.0, rate: 1.0, gain: 0.95 });
            }
            if next == ClipId::Sleep && prev != ClipId::Sleep {
                st.sleep_started_at = Some(Instant::now());
            }
        }
    }

    pub fn update_loops(&self, pet: PetId, state: ClipId, active: bool, belly_rub: bool) {
        if let Ok(mut st) = self.state.lock() {
            if !st.enabled || !active {
                for id in [SfxId::Purr, SfxId::Roll, SfxId::Sleep] {
                    st.set_loop(id, false, 1.0, 0.2, 0.08, &self.clips);
                }
                return;
            }
            let rate = Self::coat_rate(pet);
            let sleep_ok = state == ClipId::Sleep
                && st
                    .sleep_started_at
                    .is_some_and(|t| t.elapsed().as_secs_f32() < SLEEP_LOOP_LIMIT_S);
            let purr_on = state == ClipId::Purr360 || (pet.is_dog() && belly_rub);
            let purr_rate = if pet.is_dog() && belly_rub { 0.84 } else { rate };
            st.set_loop(SfxId::Purr, purr_on, purr_rate, 0.35, 0.6, &self.clips);
            st.set_loop(SfxId::Roll, state == ClipId::Roll, 1.0, 0.08, 0.12, &self.clips);
            st.set_loop(SfxId::Sleep, sleep_ok, rate, 1.2, 1.6, &self.clips);
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        if let Ok(mut st) = self.state.lock() {
            st.quit = true;
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

fn audio_thread_main(state: Arc<Mutex<MixerState>>, clips: Arc<[Vec<i16>; SFX_COUNT]>) {
    unsafe {
        let ev: HANDLE = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
        if ev.is_null() {
            return;
        }
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut hwo: HWAVEOUT = std::ptr::null_mut();
        if waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, ev as usize, 0, CALLBACK_EVENT) != 0 || hwo.is_null() {
            CloseHandle(ev);
            return;
        }

        let mut bufs: [Vec<i16>; NUM_BUFS] = std::array::from_fn(|_| vec![0i16; CHUNK_SAMPLES]);
        let mut hdrs: [WAVEHDR; NUM_BUFS] = std::mem::zeroed();
        for i in 0..NUM_BUFS {
            hdrs[i].lpData = bufs[i].as_mut_ptr() as *mut u8;
            hdrs[i].dwBufferLength = (CHUNK_SAMPLES * 2) as u32;
            let res = waveOutPrepareHeader(hwo, &mut hdrs[i], std::mem::size_of::<WAVEHDR>() as u32);
            if res != 0 {
                for j in 0..i {
                    waveOutUnprepareHeader(hwo, &mut hdrs[j], std::mem::size_of::<WAVEHDR>() as u32);
                }
                waveOutClose(hwo);
                CloseHandle(ev);
                return;
            }
        }

        let mut in_flight = [false; NUM_BUFS];
        loop {
            let (quit, has_work) = match state.lock() {
                Ok(st) => {
                    let active = st.enabled
                        && (!st.shots.is_empty() || st.loops.iter().any(|l| l.active || l.target > 0.0));
                    (st.quit, active)
                }
                Err(_) => break,
            };
            if quit {
                break;
            }

            for i in 0..NUM_BUFS {
                if in_flight[i] && (hdrs[i].dwFlags & WHDR_DONE) != 0 {
                    in_flight[i] = false;
                }
            }
            let any_in_flight = in_flight.iter().any(|&f| f);

            if !has_work && !any_in_flight {
                thread::sleep(Duration::from_millis(16));
                continue;
            }

            for i in 0..NUM_BUFS {
                if !in_flight[i] {
                    let mixed = if let Ok(mut st) = state.lock() {
                        st.mix_into(&mut bufs[i], &clips)
                    } else {
                        false
                    };
                    if mixed {
                        let res = waveOutWrite(hwo, &mut hdrs[i], std::mem::size_of::<WAVEHDR>() as u32);
                        if res == 0 {
                            in_flight[i] = true;
                        }
                    }
                }
            }

            if in_flight.iter().any(|&f| f) {
                WaitForSingleObject(ev, 25);
            } else {
                thread::sleep(Duration::from_millis(8));
            }
        }

        waveOutReset(hwo);
        for hdr in &mut hdrs {
            waveOutUnprepareHeader(hwo, hdr, std::mem::size_of::<WAVEHDR>() as u32);
        }
        waveOutClose(hwo);
        CloseHandle(ev);
    }
}

/// Real WinMM smoke test: opens WAVE_MAPPER, mixes and plays `SfxId::Pat`, waits for WHDR_DONE.
fn synth_tug_snap() -> Vec<i16> {
    let n = (SAMPLE_RATE as f32 * 0.095) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let mut rng = 0x1234_5678u32;
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = i as f32 / n as f32;
        let freq = 210.0 - 120.0 * u;
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let env = (u * 28.0).min(1.0) * (-t * 36.0).exp();
        let s = (phase.sin() * 0.72 + noise * 0.28) * env * 18_500.0;
        out.push(s.clamp(i16::MIN as f32, i16::MAX as f32) as i16);
    }
    out
}

fn synth_tug_growl() -> Vec<i16> {
    let n = (SAMPLE_RATE as f32 * 0.44) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let mut lp = 0.0f32;
    let mut rng = 0xCAFE_BABEu32;
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let u = i as f32 / n as f32;
        let env = (u / 0.14).min(1.0) * ((1.0 - u) / 0.28).min(1.0);
        let flutter = 0.62 + 0.38 * (std::f32::consts::TAU * 26.0 * t).sin();
        let f0 = 128.0 + 18.0 * (std::f32::consts::TAU * 2.4 * t).sin();
        phase += std::f32::consts::TAU * f0 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let n_raw = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        lp += (n_raw - lp) * 0.09;
        let voice = phase.sin() * 0.48 + (phase * 2.0).sin() * 0.24 + lp * 0.75;
        let s = voice * env * flutter * 13_500.0;
        out.push(s.clamp(i16::MIN as f32, i16::MAX as f32) as i16);
    }
    out
}

fn synth_tug_whip() -> Vec<i16> {
    let n = (SAMPLE_RATE as f32 * 0.17) as usize;
    let mut out = Vec::with_capacity(n);
    let mut lp = 0.0f32;
    let mut hp_prev = 0.0f32;
    let mut rng = 0xBEEF_F00Du32;
    for i in 0..n {
        let u = i as f32 / n as f32;
        let env = (std::f32::consts::PI * u).sin().max(0.0).powf(1.4);
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let n_raw = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        lp += (n_raw - lp) * (0.20 + 0.35 * u);
        let bp = lp - hp_prev * 0.65;
        hp_prev = lp;
        let s = bp * env * 19_000.0;
        out.push(s.clamp(i16::MIN as f32, i16::MAX as f32) as i16);
    }
    out
}

fn load_sfx_clips() -> [Vec<i16>; SFX_COUNT] {
    std::array::from_fn(|i| match i {
        0..WAV_COUNT => parse_wav_pcm16(WAV_BYTES[i]).unwrap_or_default(),
        11 => synth_tug_snap(),
        12 => synth_tug_growl(),
        _ => synth_tug_whip(),
    })
}

pub fn run_winmm_smoke_test() -> Result<usize, String> {
    let clips = load_sfx_clips();
    let mk_loop = |id: SfxId| LoopVoice {
        id,
        pos: 0.0,
        start: 0.0,
        end: 1.0,
        rate: 1.0,
        gain: 0.0,
        target: 0.0,
        fade_in_rate: 0.001,
        fade_out_rate: 0.001,
        active: false,
    };
    let mut mixer = MixerState {
        enabled: true,
        quit: false,
        shots: vec![OneShot { id: SfxId::Pat, pos: 0.0, rate: 1.0, gain: 0.9 }],
        loops: [mk_loop(SfxId::Purr), mk_loop(SfxId::Roll), mk_loop(SfxId::Sleep)],
        meow_idx: 0,
        last_meow_at: None,
        last_paw_at: None,
        sleep_started_at: None,
        rng_seed: 0x9E37_79B9,
    };

    unsafe {
        let ev: HANDLE = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
        if ev.is_null() {
            return Err("CreateEventW failed".into());
        }
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut hwo: HWAVEOUT = std::ptr::null_mut();
        let open_res = waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, ev as usize, 0, CALLBACK_EVENT);
        if open_res != 0 || hwo.is_null() {
            CloseHandle(ev);
            return Err(format!("waveOutOpen failed: MMRESULT={open_res}"));
        }

        let mut bufs: [Vec<i16>; 2] = std::array::from_fn(|_| vec![0i16; CHUNK_SAMPLES]);
        let mut hdrs: [WAVEHDR; 2] = std::mem::zeroed();
        for i in 0..2 {
            hdrs[i].lpData = bufs[i].as_mut_ptr() as *mut u8;
            hdrs[i].dwBufferLength = (CHUNK_SAMPLES * 2) as u32;
            let res = waveOutPrepareHeader(hwo, &mut hdrs[i], std::mem::size_of::<WAVEHDR>() as u32);
            if res != 0 {
                for j in 0..i {
                    waveOutUnprepareHeader(hwo, &mut hdrs[j], std::mem::size_of::<WAVEHDR>() as u32);
                }
                waveOutClose(hwo);
                CloseHandle(ev);
                return Err(format!("waveOutPrepareHeader[{i}] failed: MMRESULT={res}"));
            }
        }

        let mut in_flight = [false; 2];
        let mut buffers_written = 0usize;
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut write_err: Option<String> = None;

        while Instant::now() < deadline {
            for i in 0..2 {
                if in_flight[i] && (hdrs[i].dwFlags & WHDR_DONE) != 0 {
                    in_flight[i] = false;
                }
            }
            for i in 0..2 {
                if !in_flight[i] && !mixer.shots.is_empty() {
                    if mixer.mix_into(&mut bufs[i], &clips) {
                        let res = waveOutWrite(hwo, &mut hdrs[i], std::mem::size_of::<WAVEHDR>() as u32);
                        if res != 0 {
                            write_err = Some(format!("waveOutWrite[{i}] failed: MMRESULT={res}"));
                            break;
                        }
                        in_flight[i] = true;
                        buffers_written += 1;
                    }
                }
            }
            if write_err.is_some() {
                break;
            }
            if mixer.shots.is_empty() && !in_flight.iter().any(|&f| f) {
                break;
            }
            WaitForSingleObject(ev, 50);
        }

        let timed_out = in_flight.iter().any(|&f| f);
        waveOutReset(hwo);
        for hdr in &mut hdrs {
            waveOutUnprepareHeader(hwo, hdr, std::mem::size_of::<WAVEHDR>() as u32);
        }
        waveOutClose(hwo);
        CloseHandle(ev);

        if let Some(e) = write_err {
            return Err(e);
        }
        if timed_out {
            return Err(format!("WinMM timeout waiting for WHDR_DONE (wrote {buffers_written} buffers)"));
        }
        if buffers_written < 3 {
            return Err(format!("expected >= 3 buffers written, got {buffers_written}"));
        }
        Ok(buffers_written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_11_embedded_wav_clips_decode_non_empty() {
        for (i, bytes) in WAV_BYTES.iter().enumerate() {
            let pcm = parse_wav_pcm16(bytes).expect("valid wav");
            assert!(pcm.len() > 500, "clip {i} too short: {}", pcm.len());
        }
        for (name, buf) in [
            ("tug_snap", synth_tug_snap()),
            ("tug_growl", synth_tug_growl()),
            ("tug_whip", synth_tug_whip()),
        ] {
            assert!(buf.len() > 1000, "{name} too short: {}", buf.len());
            let peak = buf.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(peak > 2000, "{name} peak too quiet: {peak}");
        }
    }

    #[test]
    fn mixer_advances_and_wraps_loop_window() {
        let clips = load_sfx_clips();
        let mk_loop = |id: SfxId| LoopVoice {
            id,
            pos: 0.0,
            start: 0.0,
            end: 1.0,
            rate: 1.0,
            gain: 0.0,
            target: 0.0,
            fade_in_rate: 0.001,
            fade_out_rate: 0.001,
            active: false,
        };
        let mut st = MixerState {
            enabled: true,
            quit: false,
            shots: vec![OneShot { id: SfxId::Pat, pos: 0.0, rate: 1.06, gain: 1.0 }],
            loops: [mk_loop(SfxId::Purr), mk_loop(SfxId::Roll), mk_loop(SfxId::Sleep)],
            meow_idx: 0,
            last_meow_at: None,
            last_paw_at: None,
            sleep_started_at: None,
            rng_seed: 12345,
        };
        st.set_loop(SfxId::Roll, true, 1.0, 0.02, 0.02, &clips);
        let mut out = vec![0i16; 1024];
        assert!(st.mix_into(&mut out, &clips));
        assert!(out.iter().any(|&s| s != 0));
        let lv = st.loops[1];
        assert!(lv.pos >= lv.start && lv.pos < lv.end);
    }

    #[test]
    fn winmm_smoke_test_writes_real_buffers() {
        let written = run_winmm_smoke_test().expect("WinMM smoke test failed");
        assert!(written >= 3, "expected >= 3 buffers, got {written}");
    }
}
