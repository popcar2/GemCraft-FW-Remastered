//! Hand-written versions of some of the game's hottest methods.
//!
//! Each one does exactly what the translated method does, value for value
//! (the same IEEE operations in the same order, the same library functions,
//! the same boxing of results), but reads the fields straight from the
//! object. Before it changes anything it checks that the object and its
//! arrays are what it expects; when they are not, the translated method
//! runs instead, so unusual cases behave as they always did. In a changed
//! game (a mod) the ones whose methods were changed are not used at all
//! (see `copies` and fingerprint.rs).
//!
//! GCFW_NO_FAST=1: use the translated methods only.
//! GCFW_FAST_ONLY=K,K: only those of them (their places in ENTRIES).
//! GCFW_STATE_LOG=1: hash the game's state after every frame, to compare a
//! run with the ports against one without them.

use swf::avm2::types::AbcFile;

use crate::gc::Val;
use crate::object::{Binding, ClassRt, CompiledFn, Obj, ObjKind};

type Imp = unsafe extern "C" fn(u64, u64, u64, *const u64) -> u64;

struct Entry {
    name: &'static str,
    fast: Imp,
}

const RENDER_MONSTERS: usize = 0;
const RENDER_HEALTH_BARS: usize = 1;
const FIND_TARGET: usize = 2;
const ADJUST_ARMS: usize = 3;
const ENUMBER_G: usize = 4;
const BASE64_DECODE: usize = 5;
const ENTER_FRAME: usize = 6;

const ENTRIES: &[Entry] = &[
    Entry { name: "com.giab.games.gcfw.ingame:IngameRenderer/renderMonsters", fast: render_port::render_monsters },
    Entry { name: "com.giab.games.gcfw.ingame:IngameRenderer2/renderHealthBars", fast: render_port::render_health_bars },
    Entry { name: "com.giab.games.gcfw.entity:Tower/tryToFindCreatureTarget", fast: units_port::find_target },
    Entry { name: "com.giab.games.gcfw.entity:Monster/adjustArmFrames", fast: units_port::adjust_arm_frames },
    Entry { name: "com.giab.common.data:ENumber/g", fast: units_port::enumber_g },
    Entry { name: "com.giab.common.utils:StringToolbox/base64DecodeByteArray", fast: base64_decode },
    Entry { name: "com.giab.games.gcfw.entity:Monster/doEnterFrame", fast: monsters_port::enter_frame },
];

const N: usize = ENTRIES.len();
/// the translated methods
static ORIG: [std::sync::OnceLock<CompiledFn>; N] = [const { std::sync::OnceLock::new() }; N];

#[inline(always)]
fn orig(k: usize) -> CompiledFn {
    // (set before the port of it can be called: see overrides)
    *ORIG[k].get().expect("no translated method")
}

/// The game's methods that entry `k` copies, itself included, or relies on:
/// it is used only when all are the ones it was made from.
fn copies(k: usize) -> &'static [&'static str] {
    const G: &str = "com.giab.common.data:ENumber/g";
    const ARMS: &str = "com.giab.games.gcfw.entity:Monster/adjustArmFrames";
    match k {
        RENDER_MONSTERS => &["com.giab.games.gcfw.ingame:IngameRenderer/renderMonsters"],
        RENDER_HEALTH_BARS => &["com.giab.games.gcfw.ingame:IngameRenderer2/renderHealthBars", G],
        FIND_TARGET => &["com.giab.games.gcfw.entity:Tower/tryToFindCreatureTarget", G],
        ADJUST_ARMS => &[ARMS],
        ENUMBER_G => &[G],
        BASE64_DECODE => &["com.giab.common.utils:StringToolbox/base64DecodeByteArray"],
        ENTER_FRAME => &[
            "com.giab.games.gcfw.entity:Monster/doEnterFrame",
            // (the loop over the monsters)
            "com.giab.games.gcfw.ingame:IngameCore/private:doEnterFrameGeneral",
            ARMS,
            G,
            "com.giab.common.data:ENumber/s",
            "com.giab.games.gcfw.entity:Monster/getNextPatrolSector",
            "com.giab.games.gcfw.ingame:IngameCalculator/getNextSector",
            "com.giab.games.gcfw.entity:Monster/adjustBodyRotationToNextSector",
            "com.giab.games.gcfw.entity:Monster/adjustBodyRotationAfterTurning",
            "com.giab.games.gcfw.entity:Monster/adjustHeadArmPositions",
            "com.giab.games.gcfw.entity:Monster/adjustSpeedCosSin",
            // (what happens at the orb: World::banished_quietly foresees it)
            "com.giab.games.gcfw.ingame:IngameController/monsterReachesTargetNode",
            "com.giab.games.gcfw.ingame:IngameController/monsterAttacksOrb",
            "com.giab.games.gcfw.ingame:IngameCore/getMana",
        ],
        _ => &[],
    }
}

/// The fingerprints of the methods the entries were made from.
/// (GCFW_FAST_PRINTS=1 prints those of the game that is run.)
const MADE_FROM: &[(&str, u64)] = &[
    ("com.giab.common.data:ENumber/g", 0x60adb9a5e888db1b),
    ("com.giab.common.data:ENumber/s", 0x11d13c369e53a1a2),
    ("com.giab.common.utils:StringToolbox/base64DecodeByteArray", 0x39297abb4fa63891),
    ("com.giab.games.gcfw.entity:Monster/adjustArmFrames", 0xa87c0ecf03e4984a),
    ("com.giab.games.gcfw.entity:Monster/adjustBodyRotationAfterTurning", 0x8469184523fba9c3),
    ("com.giab.games.gcfw.entity:Monster/adjustBodyRotationToNextSector", 0x05a5fc0f622c6de3),
    ("com.giab.games.gcfw.entity:Monster/adjustHeadArmPositions", 0x097f8aeff821738a),
    ("com.giab.games.gcfw.entity:Monster/adjustSpeedCosSin", 0xcd9f6d17684a9b8d),
    ("com.giab.games.gcfw.entity:Monster/doEnterFrame", 0xf18adb687632e3b0),
    ("com.giab.games.gcfw.entity:Monster/getNextPatrolSector", 0xe9378edf09793f80),
    ("com.giab.games.gcfw.entity:Tower/tryToFindCreatureTarget", 0x9b41d8a6858dcb86),
    ("com.giab.games.gcfw.ingame:IngameCalculator/getNextSector", 0xace6303be080803c),
    ("com.giab.games.gcfw.ingame:IngameController/monsterAttacksOrb", 0x0ba2a6c12733c310),
    ("com.giab.games.gcfw.ingame:IngameController/monsterReachesTargetNode", 0x640b99dceeff8868),
    ("com.giab.games.gcfw.ingame:IngameCore/getMana", 0xdcc4ad609f44e1f2),
    ("com.giab.games.gcfw.ingame:IngameCore/private:doEnterFrameGeneral", 0x9056a2bcf5ebb733),
    ("com.giab.games.gcfw.ingame:IngameRenderer/renderMonsters", 0x233e316ac966eefc),
    ("com.giab.games.gcfw.ingame:IngameRenderer2/renderHealthBars", 0x31d5f4aa751770cc),
];

/// The replacements for methods of `abc`, by method index; `code` holds the
/// translated methods.
pub fn overrides(abc: &AbcFile, code: &[Option<CompiledFn>]) -> Vec<Option<CompiledFn>> {
    let mut out = vec![None; abc.methods.len()];
    if crate::log::env_flag!("GCFW_NO_FAST") {
        return out;
    }
    let only: Option<Vec<usize>> = std::env::var("GCFW_FAST_ONLY").ok().map(|v| v.split(',').filter_map(|k| k.parse().ok()).collect());
    let prints = crate::fingerprint::Fingerprints::new(abc);
    let print = |name: &str| prints.find(name).and_then(|m| prints.of(m));
    if crate::log::env_flag!("GCFW_FAST_PRINTS") {
        let mut names: Vec<&str> = (0..N).flat_map(copies).copied().collect();
        names.sort_unstable();
        names.dedup();
        for name in names {
            eprintln!("    (\"{name}\", {:#018x}),", print(name).unwrap_or(0));
        }
    }
    let changed: Vec<&str> = MADE_FROM.iter().filter(|(name, made_from)| print(name) != Some(*made_from)).map(|(name, _)| *name).collect();
    for name in &changed {
        eprintln!("[fast] this game's {name} is not the one known: it runs as translated");
    }
    for (k, e) in ENTRIES.iter().enumerate() {
        if only.as_ref().is_some_and(|o| !o.contains(&k)) || copies(k).iter().any(|name| changed.contains(name)) {
            continue;
        }
        // exactly one method of that name, with code
        let Some((mi, f)) = prints.find(e.name).and_then(|mi| Some((mi, code.get(mi).copied().flatten()?))) else {
            if crate::log::env_flag!("GCFW_FAST_WHY") {
                eprintln!("[fast] no single method {}", e.name);
            }
            continue;
        };
        let _ = ORIG[k].set(f);
        out[mi] = Some(e.fast);
    }
    out
}

// ------------------------------------------------------------------ text

/// StringToolbox.base64DecodeByteArray(text).
unsafe extern "C" fn base64_decode(env: u64, this: u64, argc: u64, argv: *const u64) -> u64 {
    let text = if argc == 1 { Val(*argv).as_str() } else { None };
    // (shorter than one group: the values it lacks are undefined)
    let Some(text) = text.filter(|t| t.chars.len() >= 4) else {
        why("base64");
        return orig(BASE64_DECODE)(env, this, argc, argv);
    };
    let data = base64_bytes(&text.chars);
    let bytes = crate::builtins::bytearray::ByteArrayData { data, ..Default::default() };
    Val::obj(crate::vm::vm().alloc(crate::builtins::class_named("flash.utils::ByteArray"), ObjKind::ByteArray(bytes))).0
}

/// The bytes of `text` (4 characters or more) as the game decodes them:
/// other characters count as -1, and a last group cut short takes what it
/// lacks from the group before.
fn base64_bytes(text: &[u16]) -> Vec<u8> {
    const CHARS: &[u8; 65] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";
    const VALUE: [i8; 128] = {
        let mut t = [-1; 128];
        let mut i = 0;
        while i < CHARS.len() {
            t[CHARS[i] as usize] = i as i8;
            i += 1;
        }
        t
    };
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let mut v = [0i32; 4];
    for group in text.chunks(4) {
        for (v, &c) in v.iter_mut().zip(group) {
            *v = VALUE.get(c as usize).map_or(-1, |&x| x as i32);
        }
        let bytes = [(v[0] << 2) + ((v[1] & 48) >> 4), ((v[1] & 15) << 4) + ((v[2] & 60) >> 2), ((v[2] & 3) << 6) + v[3]];
        // ("=" ends the group)
        out.extend(bytes.iter().zip(&v[1..]).take_while(|(_, &v)| v != 64).map(|(&b, _)| b as u8));
    }
    out
}

// ------------------------------------------------------------------ values

const FIRST_TAGGED: u64 = abi::FIRST_TAGGED;
const PI: f64 = std::f64::consts::PI;

/// A number as the translated code reads it (double, or int converted).
#[inline(always)]
fn num(v: Val) -> Option<f64> {
    if v.0 < FIRST_TAGGED {
        Some(f64::from_bits(v.0))
    } else if v.is_int() {
        Some(v.as_i32() as f64)
    } else {
        None
    }
}

/// A Number slot: always a double.
#[inline(always)]
fn dbl(v: Val) -> Option<f64> {
    (v.0 < FIRST_TAGGED).then(|| f64::from_bits(v.0))
}

/// The result of arithmetic, boxed as the translated code does (no
/// canonicalization).
#[inline(always)]
fn raw(d: f64) -> Val {
    Val(d.to_bits())
}

/// A runtime function's result read back as a double (Val::num).
#[inline(always)]
fn via_val(d: f64) -> f64 {
    f64::from_bits(abi::double(d))
}

#[inline(always)]
fn cos(x: f64) -> f64 {
    via_val(crate::flash_math::cos(x))
}
#[inline(always)]
fn sin(x: f64) -> f64 {
    via_val(crate::flash_math::sin(x))
}
/// (sin(x), cos(x)), as from the two above.
#[inline(always)]
fn sin_cos(x: f64) -> (f64, f64) {
    (sin(x), cos(x))
}
#[inline(always)]
fn atan2(y: f64, x: f64) -> f64 {
    via_val(crate::flash_math::atan2(y, x))
}

/// Slot index of field `name` in `t` (a single slot of that name of `kind`).
fn slot_of(t: &crate::object::Traits, name: &str, kind: u8) -> Option<usize> {
    let n = crate::vm::vm().intern(name);
    let list = t.by_name.get(&n)?;
    let mut found = None;
    for (_, b) in list.iter() {
        match b {
            Binding::Slot { idx, kind: k, .. } if *k == kind && found.is_none() => found = Some(*idx as usize),
            _ => return None,
        }
    }
    found
}

macro_rules! layout {
    ($v:vis $ty:ident { $($f:ident: $name:expr, $kind:expr;)* } statics { $($s:ident: $sname:expr, $skind:expr;)* }) => {
        $v struct $ty {
            $($f: usize,)*
            $($s: usize,)*
        }
        impl $ty {
            $v fn resolve(c: *mut ClassRt) -> Option<$ty> {
                let it = unsafe { &(*c).itraits };
                #[allow(unused_variables)]
                let ct = unsafe { &(*c).ctraits };
                Some($ty { $($f: slot_of(it, $name, $kind)?,)* $($s: slot_of(ct, $sname, $skind)?,)* })
            }
        }
    };
}

/// A layout resolved once, for the first object of the class met.
struct LayoutCell<T>(std::sync::OnceLock<Option<(usize, T)>>);

impl<T> LayoutCell<T> {
    const fn new() -> Self {
        LayoutCell(std::sync::OnceLock::new())
    }

    /// The layout, if `c` is exactly the class of full name `name`.
    #[inline(always)]
    fn get(&'static self, c: *mut ClassRt, name: &str, resolve: fn(*mut ClassRt) -> Option<T>) -> Option<&'static T> {
        let l = match self.0.get() {
            Some(l) => l,
            None => {
                // (another class: not the first of this one)
                if c.is_null() || unsafe { (*c).full_name != name } {
                    return None;
                }
                self.0.get_or_init(|| {
                    let l = resolve(c).map(|t| (c as usize, t));
                    if l.is_none() {
                        why(name_of(c));
                    }
                    l
                })
            }
        };
        let (k, t) = l.as_ref()?;
        (*k == c as usize).then_some(t)
    }
}

fn name_of(c: *mut ClassRt) -> &'static str {
    unsafe { &(*(c as *const ClassRt)).full_name }
}

/// GCFW_FAST_WHY=1: say (once each) which fast method left the work to the
/// translated one, or which class has other fields than expected.
#[cold]
fn why(what: &'static str) {
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    if crate::log::env_flag!("GCFW_FAST_WHY") {
        let mut s = SEEN.lock().unwrap();
        if !s.contains(&what) {
            s.push(what);
            eprintln!("[fast] fell back: {what}");
        }
    }
}

#[path = "fast_monsters.rs"]
mod monsters_port;
#[path = "fast_render.rs"]
mod render_port;
#[path = "fast_units.rs"]
mod units_port;

/// A Boolean slot.
#[inline(always)]
fn boolean(v: Val) -> Option<bool> {
    match v.0 {
        abi::TRUE => Some(true),
        abi::FALSE => Some(false),
        _ => None,
    }
}

/// The elements of an Array.
#[inline(always)]
fn items(a: Val) -> Option<&'static [Val]> {
    match &a.as_obj()?.kind {
        ObjKind::Array(x) => Some(unsafe { &*(x.as_slice() as *const [Val]) }),
        _ => None,
    }
}

/// Math.round
#[inline(always)]
fn round(x: f64) -> f64 {
    via_val(crate::builtins::math::round(x))
}

layout! {
    ENumber {
        a: "a", abi::K_NUMBER;
        b: "b", abi::K_BOOLEAN;
    }
    statics {}
}
static ENUMBER: LayoutCell<ENumber> = LayoutCell::new();

/// ENumber.g(): the number it keeps, masked one of two ways.
#[inline(always)]
fn enumber_value(v: Val) -> Option<f64> {
    let o = v.as_obj()?;
    let l = ENUMBER.get(o.class, "com.giab.common.data::ENumber", ENumber::resolve)?;
    let a = dbl(o.slots[l.a])?;
    Some(if boolean(o.slots[l.b])? { a + 795841.0 } else { a + 223294.0 })
}

/// Cranelift's fmin (the translated Math.min of two numbers).
#[inline(always)]
fn clif_fmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        f64::from_bits(a.to_bits() | b.to_bits())
    } else if a < b {
        a
    } else {
        b
    }
}

#[inline(always)]
fn ret(r: RF<Val>) -> u64 {
    match r {
        Ok(v) => v.0,
        Err(_) => abi::EXC,
    }
}

/// A class object by its short name (None unless exactly one class has it).
fn class_named(n: &str) -> Option<Val> {
    thread_local! {
        static SEEN: std::cell::RefCell<Vec<(String, Val)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    if let Some(c) = SEEN.with(|s| s.borrow().iter().find(|(k, _)| k == n).map(|(_, c)| *c)) {
        return Some(c);
    }
    let suffix = format!("::{n}");
    let mut it = crate::vm::vm().classes_by_name.iter().filter(|(k, _)| k.ends_with(&suffix) || k.as_str() == n);
    let (_, &c) = it.next()?;
    // SAFETY: classes are never freed
    let c = unsafe { (*c).class_obj };
    if it.next().is_some() || c.is_null() {
        return None;
    }
    let v = Val::obj(c);
    SEEN.with(|s| s.borrow_mut().push((n.to_string(), v)));
    Some(v)
}

// ------------------------------------------------------------------ whole-game check

/// GCFW_STATE_LOG=1: after every game frame, print a hash of the random
/// generator and of every value (numbers, booleans, strings, arrays, and
/// the fields of objects they hold, one level down) of every monster on
/// the field, and one of the copies drawn (GPU). Two runs that behave the same print the same lines; object
/// addresses are left out, so runs of different builds can be compared.
pub fn state_log(frame: u32) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| crate::log::env_flag!("GCFW_STATE_LOG")) {
        return;
    }
    let v = crate::vm::vm();
    let mut get = || -> Option<(Val, Val, Val)> {
        let ns = v.ns_public_uri("com.giab.games.gcfw");
        let gv = crate::props::get_global(v.intern("GV"), &crate::object::NsSpec::One(ns)).ok()??;
        let core = crate::props::get_public(gv, v.intern("ingameCore")).ok()?;
        let stats = crate::props::get_public(gv, v.intern("ingameStats")).ok()?;
        Some((crate::props::get_public(core, v.intern("monstersOnScene")).ok()?, stats, core))
    };
    let mut h = Hash(0xcbf29ce484222325);
    let rng = crate::builtins::math::rng_state();
    h.u64(rng[0]);
    h.u64(rng[1]);
    let mut n = 0;
    if let Some((list, stats, core)) = get() {
        // the battle's statistics, and the plain values the battle holds
        h.val(stats, 1);
        if let Some(c) = core.as_obj() {
            for x in c.slots.iter() {
                if !x.is_obj() {
                    h.val(*x, 0);
                }
            }
        }
        if let Some(ObjKind::Array(a)) = list.as_obj().map(|o| &o.kind) {
            n = a.len();
            for m in a.iter() {
                h.val(*m, 2);
            }
        }
    }
    // (GPU) what was drawn into the bitmaps kept as lists of copies
    let mut d = Hash(0xcbf29ce484222325);
    crate::flash::bitmapdata::log_numbers(&mut |x| d.u64(x));
    eprintln!("[state] {frame} {n} {:016x} {:016x}", h.0, d.0);
    if crate::log::env_flag!("GCFW_STATE_DEEP") {
        let (n, h) = deep_hash();
        eprintln!("[deep] {frame} {n} {h:016x}");
    }
}

/// GCFW_STATE_DEEP=1 (with GCFW_STATE_LOG=1): hash everything the game can
/// reach from the static variables of its classes, however deep: each
/// field, array element and dynamic property, bit for bit, and which object
/// is which (objects are numbered as they are met). Not in it: what native
/// objects keep to themselves (display objects: see GCFW_SCENE_LOG) and the
/// variables of closures. Returns the number of objects, and the hash.
fn deep_hash() -> (usize, u64) {
    let mut classes: Vec<(&String, *mut ClassRt)> = crate::vm::vm().classes_by_name.iter().map(|(n, &c)| (n, c)).collect();
    classes.sort();
    let mut h = Deep { h: 0, seen: Default::default(), queue: Vec::new() };
    for x in crate::builtins::math::rng_state() {
        h.mix(x);
    }
    for (_, c) in classes {
        // SAFETY: classes are never freed
        h.val(Val::obj(unsafe { (*c).class_obj }));
    }
    let mut k = 0;
    while let Some(&o) = h.queue.get(k) {
        // SAFETY: reached from the classes, and nothing is freed meanwhile
        h.object(unsafe { &*o });
        k += 1;
    }
    (k, h.h)
}

struct Deep {
    h: u64,
    seen: rustc_hash::FxHashMap<*mut Obj, u64>,
    queue: Vec<*mut Obj>,
}

impl Deep {
    fn mix(&mut self, x: u64) {
        self.h = (self.h.rotate_left(23) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn text(&mut self, s: &crate::gc::Str) {
        self.mix(s.chars.len() as u64);
        for &c in s.chars.iter() {
            self.mix(c as u64);
        }
    }
    fn val(&mut self, v: Val) {
        if let Some(s) = v.as_str() {
            self.text(s);
        } else if v.is_obj() {
            let p = v.obj_ptr();
            if p.is_null() {
                return self.mix(1);
            }
            let next = self.seen.len() as u64;
            let id = *self.seen.entry(p).or_insert(next);
            if id == next {
                self.queue.push(p);
            }
            self.mix(id);
        } else {
            self.mix(v.0);
        }
    }
    fn object(&mut self, o: &Obj) {
        let class = o.class;
        if !class.is_null() {
            // SAFETY: classes are never freed
            for b in unsafe { (*class).full_name.bytes() } {
                self.mix(b as u64);
            }
        }
        // (in the ABC's order of the slots, whatever their layout)
        for i in 0..o.slots.len() {
            let k = if class.is_null() || matches!(o.kind, ObjKind::Class(_)) { i } else { o.class().itraits.place(i) };
            self.val(o.slots[k]);
        }
        if let Some(d) = &o.dynp {
            for (k, v) in d.keys.iter().zip(&d.vals) {
                // SAFETY: a name in use
                self.text(unsafe { &**k });
                self.val(*v);
            }
        }
        let list = match &o.kind {
            ObjKind::Array(a) => a,
            ObjKind::Vector(v) => &v.items,
            ObjKind::ByteArray(b) => return b.data.iter().for_each(|&b| self.mix(b as u64)),
            _ => return,
        };
        self.mix(list.len() as u64);
        for &v in list {
            self.val(v);
        }
    }
}

struct Hash(u64);

impl Hash {
    fn u64(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
    fn val(&mut self, v: Val, depth: u32) {
        if let Some(s) = v.as_str() {
            self.u64(0x5354);
            for c in s.to_string_lossy().bytes() {
                self.u64(c as u64);
            }
            return;
        }
        let Some(o) = v.as_obj() else {
            self.u64(v.0);
            return;
        };
        // an object: its class and, if not too deep, what it holds
        let name = if o.class.is_null() { "" } else { unsafe { (*o.class).full_name.as_str() } };
        self.u64(name.len() as u64);
        for c in name.bytes() {
            self.u64(c as u64);
        }
        if depth == 0 {
            return;
        }
        if let ObjKind::Array(a) = &o.kind {
            self.u64(a.len() as u64);
            for x in a.iter() {
                self.val(*x, depth - 1);
            }
        }
        // monsters hold the field's nodes, other monsters etc.: one level
        // below a monster only plain values and arrays are followed
        let next = if depth >= 2 { 1 } else { 0 };
        // (in the ABC's order of the slots, whatever their layout)
        for i in 0..o.slots.len() {
            let k = if o.class.is_null() || matches!(o.kind, ObjKind::Class(_)) { i } else { o.class().itraits.place(i) };
            self.val(o.slots[k], next);
        }
    }
}

// ------------------------------------------------------------------ calls into the game

use crate::object::{NsSpec, Thrown, NS_PUBLIC};
use crate::props;

type RF<T> = Result<T, Thrown>;

/// The single binding called `name` of the class of `o` (instance traits).
fn binding_of(o: Val, name: &str) -> Option<(*mut Obj, Binding)> {
    let p = o.as_obj()? as *mut Obj;
    let c = unsafe { (*p).class };
    if c.is_null() {
        return None;
    }
    let n = crate::vm::vm().intern(name);
    let list = unsafe { (*c).itraits.by_name.get(&n)? };
    match &list[..] {
        [(_, b)] => Some((p, *b)),
        _ => None,
    }
}

/// o.name, as the runtime reads it.
fn get_field(o: Val, name: &str) -> RF<Val> {
    match binding_of(o, name) {
        Some((p, b)) => props::read_binding(o, p, &b),
        None => props::get_public(o, crate::vm::vm().intern(name)),
    }
}

/// o.name = x, as the runtime writes it.
fn set_field(o: Val, name: &str, x: Val) -> RF<()> {
    match binding_of(o, name) {
        Some((p, b)) => props::write_binding(o, p, &b, x, false),
        None => props::set_named(o, crate::vm::vm().intern(name), &NsSpec::One(NS_PUBLIC), x, None, false),
    }
}

/// o.name(args...)
fn call_on(o: Val, name: &str, args: &[Val]) -> RF<Val> {
    match binding_of(o, name) {
        Some((_, Binding::Method(m))) => props::call_method(&m, o, args),
        _ => props::call_public(o, name, args),
    }
}

/// A static member of the game's GV class.
fn gv(name: &str) -> RF<Val> {
    thread_local! {
        static GV: std::cell::Cell<Val> = const { std::cell::Cell::new(Val::NULL) };
    }
    let v = crate::vm::vm();
    let mut g = GV.with(|g| g.get());
    if g.is_nullish() {
        let ns = v.ns_public_uri("com.giab.games.gcfw");
        g = props::get_global(v.intern("GV"), &NsSpec::One(ns))?
            .ok_or_else(|| crate::errors::throw_error(crate::errors::ErrKind::Reference, "Error #1065: Variable GV is not defined."))?;
        GV.with(|c| c.set(g));
    }
    props::get_public(g, v.intern(name))
}

#[cfg(test)]
mod tests {
    use super::{base64_bytes, copies, cos, sin, sin_cos, ENTRIES, MADE_FROM};

    #[test]
    fn sin_cos_is_sin_and_cos() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut check = |x: f64| {
            let (s, c) = sin_cos(x);
            assert_eq!((s.to_bits(), c.to_bits()), (sin(x).to_bits(), cos(x).to_bits()), "{x:e}");
        };
        for x in [0.0, -0.0, f64::NAN, f64::INFINITY, 5e-324, 1e-8, 1.2e-8, 2e-8, -2e-8, 0.785, 0.7854, std::f64::consts::PI] {
            check(x);
        }
        for _ in 0..200_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            check((seed >> 11) as f64 / (1u64 << 53) as f64 * 14.0 - 7.0);
            check(f64::from_bits(seed));
        }
    }

    #[test]
    fn base64_as_the_game_reads_it() {
        let of = |s: &str| base64_bytes(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(of("TWFuTWE="), b"ManMa");
        assert_eq!(of("TWFuTQ=="), b"ManM");
        assert_eq!(of("+/+/"), [0xFB, 0xFF, 0xBF]);
        // cut short: the rest comes from the group before
        assert_eq!(of("TWFuTQ"), of("TWFuTQFu"));
    }

    /// Every method an entry copies has a fingerprint, and each entry names
    /// itself among them.
    #[test]
    fn copies_are_known() {
        for (k, e) in ENTRIES.iter().enumerate() {
            assert!(copies(k).contains(&e.name), "{}", e.name);
            for name in copies(k) {
                assert!(MADE_FROM.iter().any(|(n, _)| n == name), "{name}");
            }
        }
    }
}
