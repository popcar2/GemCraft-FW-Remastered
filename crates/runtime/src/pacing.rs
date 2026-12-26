//! When the window draws: the frame rate limit, and turning vsync on and
//! off while the window is open.

use std::time::{Duration, Instant};

/// Holds the window's drawings to a frame rate.
pub struct Limiter {
    /// when the last drawing was due
    last: Instant,
}

/// Sleeps end late by about this much; the rest is waited out awake.
const SPIN: Duration = if cfg!(windows) { Duration::from_micros(1000) } else { Duration::from_micros(150) };

impl Limiter {
    pub fn new() -> Limiter {
        Limiter { last: Instant::now() }
    }

    /// Wait until the next drawing is due at `fps` a second (0: no limit).
    pub fn wait(&mut self, fps: u32, vsync: bool) {
        let now = Instant::now();
        if fps == 0 {
            self.last = now;
            return;
        }
        let (at, sleep) = next(self.last, now, Duration::from_secs_f64(1.0 / fps as f64), vsync);
        self.last = at;
        if !sleep {
            return;
        }
        if let Some(d) = at.checked_duration_since(Instant::now() + SPIN) {
            std::thread::sleep(d);
        }
        while Instant::now() < at {
            std::hint::spin_loop();
        }
    }
}

/// When the drawing after the one due at `last` counts as due, and whether
/// to wait for that moment.
fn next(last: Instant, now: Instant, period: Duration, vsync: bool) -> (Instant, bool) {
    let due = last + period;
    if now >= due {
        // a little late: keep the rhythm, so the average rate holds; more
        // than a drawing late: start again from here
        return (if now - due < period { due } else { now }, false);
    }
    // a limit at the screen's own rate (60 on a 60.05 Hz screen) leaves the
    // timing to vsync: waiting as well would miss a refresh now and then
    if vsync && due - now < period / 25 {
        return (now, false);
    }
    (due, true)
}

/// The refreshes the window's drawings are shown at, with vsync. Drivers
/// queue drawings and hand control back in uneven bursts (0.5 ms, then
/// 12), while the screen shows them evenly: movement timed by when each
/// drawing began would jerk. This follows the beginnings' steady rhythm.
pub struct Refreshes {
    at: f64,
    period: f64,
    /// the run of drawings now measured: when it began, drawings so far,
    /// and the average time between those of the run before (0: none)
    run_at: f64,
    run_n: u32,
    run_before: f64,
}

/// Drawings in a run: enough for a driver's bursts to average out.
const RUN: u32 = 8;

impl Refreshes {
    pub fn new() -> Refreshes {
        Refreshes { at: 0.0, period: 1.0 / 60.0, run_at: 0.0, run_n: 0, run_before: 0.0 }
    }

    /// A drawing began at `t` (seconds): the even time it stands for.
    pub fn next(&mut self, t: f64) -> f64 {
        if let Some(p) = self.new_rate(t) {
            (self.at, self.period) = (t, p);
            return t;
        }
        let off = t - (self.at + self.period);
        if off.abs() > 0.05 {
            // a pause (or the start): begin again
            self.at = t;
            return t;
        }
        self.at += self.period + off * 0.1;
        self.period = (self.period + off * 0.005).clamp(0.0005, 0.05);
        self.at
    }

    /// The time between drawings when it has become another one (the frame
    /// rate limit, vsync or the screen was changed): two runs in a row agree
    /// on it, which a slow drawing or two do not make them do. Following a
    /// new rate from the old one in small steps took up to ten seconds, and
    /// movement jerked meanwhile as if drawn at the game's own 30 a second.
    fn new_rate(&mut self, t: f64) -> Option<f64> {
        self.run_n += 1;
        if self.run_n < RUN {
            return None;
        }
        let now = ((t - self.run_at) / RUN as f64).clamp(0.0005, 0.05);
        let before = std::mem::replace(&mut self.run_before, now);
        (self.run_at, self.run_n) = (t, 0);
        let differ = |a: f64, b: f64, by: f64| (a - b).abs() > a.min(b) * by;
        (!differ(now, before, 0.15) && differ(now, self.period, 0.25)).then_some(now)
    }
}

/// Turn vsync on or off for the window whose OpenGL context is current.
/// False if the system offers no way to.
pub fn set_vsync(on: bool) -> bool {
    sys::swap_interval(on as i32)
}

#[cfg(unix)]
mod sys {
    use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};

    use crate::render::gpu::symbol;

    type Display = *mut c_void;

    /// The same calls miniquad makes when it opens the window, in its order:
    /// GLX, with EGL where there is none.
    pub fn swap_interval(n: i32) -> bool {
        // the functions have these signatures in the GLX and EGL headers
        unsafe {
            glx(n).or_else(|| egl(n)).unwrap_or(false)
        }
    }

    unsafe fn glx(n: i32) -> Option<bool> {
        let display: unsafe extern "C" fn() -> Display = std::mem::transmute(symbol(b"glXGetCurrentDisplay\0")?);
        let drawable: unsafe extern "C" fn() -> c_ulong = std::mem::transmute(symbol(b"glXGetCurrentDrawable\0")?);
        let extensions: unsafe extern "C" fn(Display, c_int) -> *const c_char = std::mem::transmute(symbol(b"glXQueryExtensionsString\0")?);
        let address: unsafe extern "C" fn(*const u8) -> *mut c_void = std::mem::transmute(symbol(b"glXGetProcAddressARB\0")?);
        let (d, w) = (display(), drawable());
        if d.is_null() || w == 0 {
            return None;
        }
        let e = extensions(d, 0);
        if e.is_null() {
            return Some(false);
        }
        // an address is returned even for functions the driver lacks: the
        // extension list says which exist
        let e = CStr::from_ptr(e).to_string_lossy();
        let has = |x: &str| e.split_whitespace().any(|w| w == x);
        if has("GLX_EXT_swap_control") {
            let p = address(b"glXSwapIntervalEXT\0".as_ptr());
            if !p.is_null() {
                let f: unsafe extern "C" fn(Display, c_ulong, c_int) = std::mem::transmute(p);
                f(d, w, n);
                return Some(true);
            }
        }
        if has("GLX_MESA_swap_control") {
            let p = address(b"glXSwapIntervalMESA\0".as_ptr());
            if !p.is_null() {
                let f: unsafe extern "C" fn(c_int) -> c_int = std::mem::transmute(p);
                return Some(f(n) == 0);
            }
        }
        Some(false)
    }

    unsafe fn egl(n: i32) -> Option<bool> {
        let display: unsafe extern "C" fn() -> Display = std::mem::transmute(symbol(b"eglGetCurrentDisplay\0")?);
        let interval: unsafe extern "C" fn(Display, c_int) -> u32 = std::mem::transmute(symbol(b"eglSwapInterval\0")?);
        let d = display();
        (!d.is_null()).then(|| interval(d, n) != 0)
    }
}

#[cfg(windows)]
mod sys {
    /// (how pictures are shown there is miniquad's: see its flip.rs)
    pub fn swap_interval(n: i32) -> bool {
        miniquad::window::set_swap_interval(n);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn keeps_the_rhythm() {
        let t = Instant::now();
        // early: wait
        assert_eq!(next(t, t + 3 * MS, 10 * MS, false), (t + 10 * MS, true));
        // a little late: the next one is due on time
        assert_eq!(next(t, t + 12 * MS, 10 * MS, false), (t + 10 * MS, false));
        // far too late: no burst to catch up
        assert_eq!(next(t, t + 50 * MS, 10 * MS, false), (t + 50 * MS, false));
    }

    #[test]
    fn evens_out_bursts() {
        // 165 Hz, beginnings up to 5 ms off in turns
        let mut r = Refreshes::new();
        let p = 1.0 / 165.0;
        let mut last = 0.0;
        for i in 0..4000 {
            let t = 100.0 + i as f64 * p + [0.0, 0.005, 0.001][i % 3];
            let at = r.next(t);
            if i > 2000 {
                assert!((at - last - p).abs() < 0.0008, "step {}", at - last);
                assert!((at - t).abs() < 0.006);
            }
            last = at;
        }
        // a pause does not have to be caught up
        assert_eq!(r.next(500.0), 500.0);
    }

    #[test]
    fn follows_a_new_rate_at_once() {
        // the frame rate limit moved about, and a window that was minimized
        // (drawn thousands of times a second) back on the screen
        let rates = [60.0, 30.0, 144.0, 30.0, 60.0, 240.0, 45.0, 2000.0, 60.0, 5000.0, 30.0];
        let mut r = Refreshes::new();
        let mut t = 100.0;
        for hz in rates {
            let mut last = 0.0;
            for i in 0..200 {
                // (with one slow drawing on the way)
                t += 1.0 / hz + if i == 100 { 0.02 } else { 0.0 };
                let at = r.next(t);
                if (2 * RUN + RUN..100).contains(&i) && hz <= 2000.0 {
                    assert!((at - last - 1.0 / hz).abs() < 0.0005 && (at - t).abs() < 0.002, "{hz} Hz, drawing {i}: step {}, off {}", at - last, at - t);
                }
                last = at;
            }
        }
    }

    #[test]
    fn slow_drawings_are_not_a_new_rate() {
        // 144 Hz with a 40 ms drawing every so often
        let mut r = Refreshes::new();
        let mut t = 100.0;
        for i in 0..3000 {
            t += if i % 37 == 0 { 0.040 } else { 1.0 / 144.0 };
            r.next(t);
            if i > 200 {
                assert!((r.period - 1.0 / 144.0).abs() < 0.0025, "period {}", r.period);
            }
        }
    }

    #[test]
    fn leaves_the_screens_own_rate_to_vsync() {
        let t = Instant::now();
        let now = t + Duration::from_micros(9900);
        assert_eq!(next(t, now, 10 * MS, true), (now, false));
        assert_eq!(next(t, now, 10 * MS, false), (t + 10 * MS, true));
        assert_eq!(next(t, t + 6 * MS, 10 * MS, true), (t + 10 * MS, true));
    }
}
