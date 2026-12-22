//! flash.media.Video: the game file's embedded H.263 (Sorenson) clips.
//!
//! A timeline shows a clip frame by frame: each of its frames places the
//! same object with another `ratio`, the number of the video frame. The
//! object is a bitmap of the clip's size that the frame is decoded into.
//! Frames build on the ones before them; going back, or far ahead, starts
//! again at the nearest frame that stands alone.
//!
//! The decoder is Ruffle's h263-rs. Deblocking (H.263 Annex J, as the
//! clips ask for it) and the conversion to RGB follow Ruffle's too.

use std::cell::RefCell;

use h263_rs::parser::H263Reader;
use h263_rs::{DecoderOption, H263State, PictureOption};
use rustc_hash::FxHashMap;

use super::*;
use crate::swfdata::{lib, Char};

/// A clip being shown.
struct Playing {
    state: H263State,
    /// the last frame decoded
    at: Option<usize>,
}

thread_local! {
    static PLAYING: RefCell<FxHashMap<u16, Playing>> = RefCell::new(FxHashMap::default());
}

/// A new picture for the clip `id`: (BitmapData, smoothing).
pub fn picture(id: u16) -> Option<(Val, bool)> {
    let Some(Char::Video(v)) = lib().get(id) else { return None };
    let b = super::bitmapdata::BmpData::new(v.def.width as u32, v.def.height as u32, false, 0);
    let o = vm().alloc(cls().bitmap_data, ObjKind::Native(Box::new(b)));
    Some((Val::obj(o), v.def.is_smoothed))
}

/// Does this frame stand alone (an intra picture)? Its type is in the
/// header, after the start code, version, number and size.
fn is_key(d: &[u8]) -> bool {
    let bits = |at: usize, n: usize| (at..at + n).fold(0u32, |v, i| v << 1 | (d.get(i / 8).copied().unwrap_or(0) as u32 >> (7 - i % 8) & 1));
    let size = match bits(30, 3) {
        0 => 16,
        1 => 32,
        _ => 0,
    };
    bits(33 + size, 2) == 0
}

thread_local! {
    /// every Video object made from a timeline (weak), and the frame its
    /// picture holds
    static VIDEOS: RefCell<Vec<(*mut Obj, Option<u16>)>> = const { RefCell::new(Vec::new()) };
}

pub fn add(o: *mut Obj) {
    VIDEOS.with(|v| v.borrow_mut().push((o, None)));
}

/// After the marking of a collection: forget the objects it frees.
pub fn swept() {
    VIDEOS.with(|v| v.borrow_mut().retain(|x| crate::gc::reached(x.0)));
}

/// Once a game frame: decode what the clips on the stage show. The others
/// (their timelines run on) are decoded once they are put there.
pub fn update() {
    VIDEOS.with(|v| {
        for (o, held) in v.borrow_mut().iter_mut() {
            let d = super::display::disp(unsafe { &**o });
            if *held == Some(d.ratio) || !super::display::is_on_stage(*o) {
                continue;
            }
            if let (super::display::DKind::Bitmap { data, .. }, Some(id)) = (&d.kind, d.symbol) {
                show(id, d.ratio, *data);
                *held = Some(d.ratio);
            }
        }
    });
}

/// Put frame `n` of the clip `id` into the picture `data`.
fn show(id: u16, n: u16, data: Val) {
    let Some(Char::Video(v)) = lib().get(id) else { return };
    let n = n as usize;
    if n >= v.frames.len() {
        return;
    }
    let t0 = crate::log::env_flag!("GCFW_VIDEO_STATS").then(std::time::Instant::now);
    PLAYING.with(|p| {
        let mut p = p.borrow_mut();
        let c = p.entry(id).or_insert_with(|| Playing { state: H263State::new(DecoderOption::SORENSON_SPARK_BITSTREAM), at: None });
        // the nearest frame to start from, unless the decoder is closer
        let key = (0..=n).rev().find(|&i| is_key(v.frames[i])).unwrap_or(0);
        let from = match c.at {
            Some(a) if a <= n && a + 1 >= key => a + 1,
            _ => key,
        };
        for f in &v.frames[from..=n] {
            // an empty frame repeats the one before; a broken one is left out
            if !f.is_empty() {
                let _ = c.state.decode_next_picture(&mut H263Reader::from_source(*f));
            }
        }
        c.at = Some(n);
        if let (Some(pic), Ok(b)) = (c.state.get_last_picture(), super::bitmapdata::bmp(data)) {
            let (y, u, w) = pic.as_yuv();
            let (yw, cw) = (pic.luma_samples_per_row(), pic.chroma_samples_per_row());
            let h = pic.as_header();
            let deblock = match v.def.deblocking {
                swf::VideoDeblocking::UseVideoPacketValue => h.options.contains(PictureOption::USE_DEBLOCKER),
                swf::VideoDeblocking::None => false,
                _ => true,
            };
            let strength = if deblock { STRENGTH[h.quantizer as usize & 31] } else { 0 };
            let [y, u, w] = [(y, yw), (u, cw), (w, cw)].map(|(p, row)| smooth_edges(p.to_vec(), row, strength));
            b.write_all(|x, j| {
                let (x, j) = (x as usize, j as usize);
                let c = j / 2 * cw + x / 2;
                match (y.get(j * yw + x), u.get(c), w.get(c)) {
                    (Some(&y), Some(&u), Some(&w)) if x < yw => rgb(y, u, w),
                    _ => 0xFF00_0000,
                }
            });
        }
    });
    if let Some(t) = t0 {
        eprintln!("[video] clip {id} frame {n}: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
    }
}

/// Table J.2: strength of the filter for each quantizer.
const STRENGTH: [u8; 32] = [0, 1, 1, 2, 2, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10, 10, 11, 11, 11, 12, 12, 12];

/// Four samples across a block edge (figure J.1).
fn edge(p: &mut [u8], at: usize, step: usize, strength: i16) {
    let [a, b, c, d] = [0, 1, 2, 3].map(|k| p[at + k * step] as i16);
    let x = (a - 4 * b + 4 * c - d) >> 3;
    let d1 = x.signum() * (x.abs() - (2 * (x.abs() - strength)).max(0)).max(0);
    let lim = (d1 >> 1).abs();
    let d2 = ((a - d) >> 2).clamp(-lim, lim);
    for (k, v) in [a - d2, (b + d1).clamp(0, 255), (c - d1).clamp(0, 255), d + d2].into_iter().enumerate() {
        p[at + k * step] = v as u8;
    }
}

/// The edges of the 8x8 blocks: first those between rows, then those
/// between columns.
fn smooth_edges(mut p: Vec<u8>, w: usize, strength: u8) -> Vec<u8> {
    if strength == 0 || w == 0 {
        return p;
    }
    let (h, s) = (p.len() / w, strength as i16);
    for y in (8..h.saturating_sub(1)).step_by(8) {
        for x in 0..w {
            edge(&mut p, (y - 2) * w + x, w, s);
        }
    }
    for y in 0..h {
        for x in (8..w.saturating_sub(1)).step_by(8) {
            edge(&mut p, y * w + x - 2, 1, s);
        }
    }
    p
}

/// BT.601, limited range, in 16.16 fixed point.
fn rgb(y: u8, u: u8, v: u8) -> u32 {
    let (y, u, v) = ((y as i32 - 16) * 76309 + 32768, u as i32 - 128, v as i32 - 128);
    let f = |c: i32| (c >> 16).clamp(0, 255) as u32;
    0xFF00_0000 | f(y + v * 104597) << 16 | f(y - v * 53279 - u * 25675) << 8 | f(y + u * 132201)
}

pub fn install(c: &mut Classes) {
    let v = define_class("flash.media", "Video", c.display_object);
    c.video = v;
    unsafe { (*v).alloc = (*c.bitmap).alloc };
    getter(v, "videoWidth", |t, _| Ok(Val::int(clip_size(t).0)));
    getter(v, "videoHeight", |t, _| Ok(Val::int(clip_size(t).1)));
}

fn clip_size(t: Val) -> (i32, i32) {
    let id = t.as_obj().and_then(|o| super::display::disp(o).symbol);
    match id.and_then(|id| lib().get(id)) {
        Some(Char::Video(v)) => (v.def.width as i32, v.def.height as i32),
        _ => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_smoothed_by_strength() {
        let run = |v: [u8; 4], s: i16| {
            let mut p = v.to_vec();
            edge(&mut p, 0, 1, s);
            p
        };
        assert_eq!(run([0, 0, 4, 4], 1), [0, 1, 3, 4]);
        assert_eq!(run([0, 0, 8, 8], 2), [0, 1, 7, 8]);
        assert_eq!(run([0, 0, 20, 20], 12), [3, 7, 13, 17]);
        assert_eq!(run([0, 40, 40, 80], 10), [5, 30, 50, 75]);
    }

    #[test]
    fn grays_convert_to_full_range() {
        assert_eq!(rgb(16, 128, 128), 0xFF00_0000);
        assert_eq!(rgb(235, 128, 128), 0xFFFF_FFFF);
    }
}
