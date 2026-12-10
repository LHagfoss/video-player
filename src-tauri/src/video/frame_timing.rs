//! When to draw the next video frame, and the main-queue timer that does it.

use crate::player::ffi;
use std::ffi::c_void;
use std::time::Duration;

/// mpv hands frames over about 50 ms early; anything longer is a clock jump.
const MAX_WAIT_US: i64 = 100_000;
const CLOCK_JUMP_US: i64 = 10_000_000;

type Work = unsafe extern "C" fn(*mut c_void);

unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: Work);
    fn dispatch_after_f(when: u64, queue: *const c_void, context: *mut c_void, work: Work);
    fn dispatch_time(when: u64, delta_ns: i64) -> u64;
}

/// How long until the queued frame should show. Zero when there is none, or it
/// is a redraw. Call on the render (main) thread.
pub unsafe fn until_next_frame(
    render_ctx: *mut ffi::mpv_render_context,
    mpv: *mut ffi::mpv_handle,
) -> Duration {
    if render_ctx.is_null() {
        return Duration::ZERO;
    }
    let mut info = ffi::mpv_render_frame_info::default();
    let param = ffi::mpv_render_param {
        r#type: ffi::MPV_RENDER_PARAM_NEXT_FRAME_INFO,
        data: (&raw mut info).cast::<c_void>(),
    };
    if unsafe { ffi::mpv_render_context_get_info(render_ctx, param) } < 0 {
        return Duration::ZERO;
    }
    wait(info.target_time, unsafe { ffi::mpv_get_time_us(mpv) })
}

fn wait(target_us: i64, now_us: i64) -> Duration {
    if target_us == 0 {
        return Duration::ZERO;
    }
    // render.h says microseconds, but mpv 0.42 hands out nanoseconds.
    let target_us = if target_us.saturating_sub(now_us) > CLOCK_JUMP_US {
        target_us / 1000
    } else {
        target_us
    };
    let us = target_us.saturating_sub(now_us).clamp(0, MAX_WAIT_US);
    Duration::from_micros(us.unsigned_abs())
}

pub unsafe fn on_main(context: *mut c_void, work: Work) {
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, context, work) };
}

pub unsafe fn on_main_after(delay: Duration, context: *mut c_void, work: Work) {
    const NOW: u64 = 0;
    let delta = i64::try_from(delay.as_nanos()).unwrap_or(i64::MAX);
    unsafe {
        let when = dispatch_time(NOW, delta);
        dispatch_after_f(when, &raw const _dispatch_main_q, context, work);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_target_time() {
        assert_eq!(wait(10_000, 4_000), Duration::from_millis(6));
    }

    #[test]
    fn draws_redraws_and_late_frames_now() {
        assert_eq!(wait(0, -5_000), Duration::ZERO);
        assert_eq!(wait(4_000, 10_000), Duration::ZERO);
    }

    #[test]
    fn reads_nanoseconds() {
        let wait = wait(3_086_884_567, 3_076_884);
        assert_eq!(wait, Duration::from_millis(10));
    }

    #[test]
    fn caps_a_clock_jump() {
        assert_eq!(wait(9_000_000, 0), Duration::from_millis(100));
    }
}
