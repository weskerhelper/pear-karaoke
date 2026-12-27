#![allow(dead_code)]
// The console timing test and the VISE companion share one lyric matcher and media reader.
mod lyrics;
use lyrics::{Song, Word, find_lyrics, active_line_window, tick};
use std::time::Duration;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

static STOP: AtomicBool = AtomicBool::new(false);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct LineTiming { start_ms: u64, end_ms: u64, position_ms: u64, sample_tick_ms: u64 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct WordTiming { start_ms: u64, end_ms: u64, start_byte: u64, end_byte: u64 }

#[derive(Default)]
struct DisplayState { text: String, timing: LineTiming, words: Vec<WordTiming> }

#[link(name = "kernel32")]
extern "system" { fn GetTickCount64() -> u64; }
fn monotonic_ms() -> u64 { unsafe { GetTickCount64() } }

const MUSIC_NOTE: &str = "♪";

static DISPLAY: OnceLock<Mutex<DisplayState>> = OnceLock::new();

fn display() -> &'static Mutex<DisplayState> { DISPLAY.get_or_init(|| Mutex::new(DisplayState::default())) }

fn set_display(value: &str, timing: LineTiming, words: &[Word]) {
    if let Ok(mut slot) = display().lock() {
        if slot.text != value { slot.text.clear(); slot.text.push_str(value); }
        slot.timing = timing;
        slot.words.clear();
        slot.words.extend(words.iter().map(|word| WordTiming {
            start_ms: word.start_ms, end_ms: word.end_ms,
            start_byte: word.start_byte as u64, end_byte: word.end_byte as u64,
        }));
    }
}

fn worker() {
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() { return; }
    let mut current: Option<Song> = None;
    let mut lyrics = Vec::new();
    let mut manager: Option<Manager> = None;
    while !STOP.load(Ordering::Acquire) {
        let snapshot = (|| -> lyrics::Result<_> {
            if manager.is_none() { manager = Some(Manager::RequestAsync()?.join()?); }
            tick(manager.as_ref().unwrap())
        })();
        match snapshot {
            Ok(Some((song, position, playing))) if !song.title.is_empty() => {
                if current.as_ref() != Some(&song) {
                    set_display(if playing { MUSIC_NOTE } else { "" }, LineTiming::default(), &[]);
                    lyrics = find_lyrics(&song).unwrap_or_default();
                    current = Some(song);
                }
                if playing {
                    if let Some((line, start_ms, end_ms)) =
                        active_line_window(&lyrics, position, current.as_ref().unwrap().duration_ms) {
                        if line.text.is_empty() || position >= end_ms {
                            set_display(MUSIC_NOTE, LineTiming::default(), &[]);
                        } else {
                            set_display(&line.text, LineTiming { start_ms, end_ms,
                                position_ms: position, sample_tick_ms: monotonic_ms() }, &line.words);
                        }
                    } else { set_display(MUSIC_NOTE, LineTiming::default(), &[]); }
                } else { set_display("", LineTiming::default(), &[]); }
            }
            Ok(_) => {
                current = None; lyrics.clear(); set_display("", LineTiming::default(), &[]);
            }
            Err(_) => {
                manager = None;
                current = None; lyrics.clear(); set_display("", LineTiming::default(), &[]);
            }
        }
        for _ in 0..5 {
            if STOP.load(Ordering::Acquire) { break; }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    set_display("", LineTiming::default(), &[]);
}

#[no_mangle]
pub extern "system" fn pear_karaoke_start() -> u32 {
    let Ok(mut thread) = THREAD.lock() else { return 0 };
    if thread.is_some() { return 1; }
    STOP.store(false, Ordering::Release);
    match std::thread::Builder::new().name("pear karaoke lyrics".into()).spawn(worker) {
        Ok(handle) => { *thread = Some(handle); 1 }
        Err(_) => 0,
    }
}

#[no_mangle]
pub extern "system" fn pear_karaoke_copy_line(out: *mut u8, cap: usize) -> usize {
    pear_karaoke_copy_state(out, cap, std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn pear_karaoke_copy_state(out: *mut u8, cap: usize,
    timing: *mut LineTiming) -> usize {
    if out.is_null() || cap == 0 { return 0; }
    let Ok(state) = display().lock() else { return 0 };
    if state.text.len() + 1 > cap { return 0; }
    unsafe {
        std::ptr::copy_nonoverlapping(state.text.as_ptr(), out, state.text.len());
        *out.add(state.text.len()) = 0;
        if !timing.is_null() { *timing = state.timing; }
    }
    state.text.len()
}

#[no_mangle]
pub extern "system" fn pear_karaoke_copy_state_v2(out: *mut u8, cap: usize,
    timing: *mut LineTiming, words: *mut WordTiming, word_cap: usize,
    out_word_count: *mut usize) -> usize {
    if out.is_null() || cap == 0 || timing.is_null() || out_word_count.is_null() { return 0; }
    let Ok(state) = display().lock() else { return 0 };
    if state.text.len() + 1 > cap { return 0; }
    unsafe {
        std::ptr::copy_nonoverlapping(state.text.as_ptr(), out, state.text.len());
        *out.add(state.text.len()) = 0;
        *timing = state.timing;
        let count = if words.is_null() || state.words.len() > word_cap { 0 }
            else { state.words.len() };
        if count != 0 { std::ptr::copy_nonoverlapping(state.words.as_ptr(), words, count); }
        *out_word_count = count;
    }
    state.text.len()
}

#[no_mangle]
pub extern "system" fn pear_karaoke_stop() {
    STOP.store(true, Ordering::Release);
    if let Ok(mut thread) = THREAD.lock() {
        if let Some(handle) = thread.take() { let _ = handle.join(); }
    }
}
