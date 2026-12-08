use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct StartupTimings {
    pub window_shown_ms: Option<f64>,
    pub file_loaded_ms: Option<f64>,
    pub first_frame_ms: Option<f64>,
    pub ui_ready_ms: Option<f64>,
}

pub struct TimingRecorder {
    start: Instant,
    bench_mode: bool,
    bench_json: bool,
    timings: Mutex<StartupTimings>,
    finished: AtomicBool,
}

impl TimingRecorder {
    pub fn new(start: Instant, bench_mode: bool, bench_json: bool) -> Self {
        Self {
            start,
            bench_mode,
            bench_json,
            timings: Mutex::new(StartupTimings {
                window_shown_ms: None,
                file_loaded_ms: None,
                first_frame_ms: None,
                ui_ready_ms: None,
            }),
            finished: AtomicBool::new(false),
        }
    }

    fn elapsed_ms(&self) -> f64 {
        (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0
    }

    pub fn mark_window_shown(&self) {
        let ms = self.elapsed_ms();
        let mut t = self.timings.lock().unwrap();
        if t.window_shown_ms.is_none() {
            t.window_shown_ms = Some(ms);
            eprintln!("[timing] window_shown: {ms:.2} ms");
        }
    }

    pub fn mark_file_loaded(&self) {
        let ms = self.elapsed_ms();
        let mut t = self.timings.lock().unwrap();
        if t.file_loaded_ms.is_none() {
            t.file_loaded_ms = Some(ms);
            eprintln!("[timing] file_loaded: {ms:.2} ms");
        }
    }

    pub fn mark_first_frame(&self) -> bool {
        let ms = self.elapsed_ms();
        let mut t = self.timings.lock().unwrap();
        if t.first_frame_ms.is_none() {
            t.first_frame_ms = Some(ms);
            eprintln!("[timing] first_frame: {ms:.2} ms");
        }
        self.check_bench_done(&t)
    }

    pub fn mark_ui_ready(&self) -> bool {
        let ms = self.elapsed_ms();
        let mut t = self.timings.lock().unwrap();
        if t.ui_ready_ms.is_none() {
            t.ui_ready_ms = Some(ms);
            eprintln!("[timing] ui_ready: {ms:.2} ms");
        }
        self.check_bench_done(&t)
    }

    pub fn snapshot(&self) -> StartupTimings {
        self.timings.lock().unwrap().clone()
    }

    fn check_bench_done(&self, t: &StartupTimings) -> bool {
        if !self.bench_mode {
            return false;
        }
        let all_ready = t.window_shown_ms.is_some()
            && t.file_loaded_ms.is_some()
            && t.first_frame_ms.is_some()
            && t.ui_ready_ms.is_some();
        if all_ready && !self.finished.swap(true, Ordering::SeqCst) {
            if self.bench_json {
                if let Ok(json) = serde_json::to_string(t) {
                    println!("{json}");
                }
            } else {
                println!(
                    "window_shown: {:.2} ms\nfile_loaded: {:.2} ms\nfirst_frame: {:.2} ms\nui_ready: {:.2} ms",
                    t.window_shown_ms.unwrap_or(0.0),
                    t.file_loaded_ms.unwrap_or(0.0),
                    t.first_frame_ms.unwrap_or(0.0),
                    t.ui_ready_ms.unwrap_or(0.0),
                );
            }
            return true;
        }
        false
    }
}
