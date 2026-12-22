//! Hand-written versions of some of the game's hottest methods.
//!
//! Each one does exactly what the translated method does, value for value
//! (the same IEEE operations in the same order, the same library functions,
//! the same boxing of results), but reads the fields straight from the
//! object. Before it changes anything it checks that the object and its
//! arrays are what it expects; when they are not, the translated method
//! runs instead, so unusual cases behave as they always did.
//!
//! GCFW_NO_FAST=1: use the translated methods only.
//! GCFW_STATE_LOG=1: hash the game's state after every frame, to compare a
//! run with the ports against one without them.

use std::sync::atomic::Ordering;

use swf::avm2::types::AbcFile;

use crate::gc::Val;
use crate::object::{Binding, ClassRt, CompiledFn, Obj, ObjKind};

type Imp = unsafe extern "C" fn(u64, u64, u64, *const u64) -> u64;

struct Entry {
    name: &'static str,
    fast: Imp,
}

const ENTRIES: &[Entry] = &[];

const N: usize = ENTRIES.len();
/// the translated methods
static mut ORIG: [Option<CompiledFn>; N] = [None; N];

#[inline(always)]
fn orig(k: usize) -> CompiledFn {
    unsafe { ORIG[k].unwrap_unchecked() }
}

/// The replacements for methods of `abc`, by method index; `code` holds the
/// translated methods.
pub fn overrides(abc: &AbcFile, code: &[Option<CompiledFn>]) -> Vec<Option<CompiledFn>> {
    let mut out = vec![None; abc.methods.len()];
    if crate::log::env_flag!("GCFW_NO_FAST") {
        return out;
    }
    for (k, e) in ENTRIES.iter().enumerate() {
        let found: Vec<usize> = abc
            .methods
            .iter()
            .enumerate()
            .filter(|(_, m)| abc.constant_pool.strings.get((m.name.0 as usize).wrapping_sub(1)).is_some_and(|s| &s[..] == e.name.as_bytes()))
            .map(|(i, _)| i)
            .collect();
        // exactly one method of that name, with code
        let [mi] = found[..] else { continue };
        let Some(f) = code.get(mi).copied().flatten() else { continue };
        unsafe { ORIG[k] = Some(f) };
        out[mi] = Some(e.fast);
    }
    out
}

/// After every game frame.
pub fn frame_end() {}

/// Finish deferred work.
pub fn flush_anim() {}

/// Stop work ahead of time (before a collection).
pub fn stop_warm() {}

/// The Monster class, once a monster was made (vm::alloc puts its object
/// in a slab: region.rs).
pub static MONSTER_CLASS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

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
    via_val(libm::cos(x))
}
#[inline(always)]
fn sin(x: f64) -> f64 {
    via_val(libm::sin(x))
}
#[inline(always)]
fn atan2(y: f64, x: f64) -> f64 {
    via_val(libm::atan2(y, x))
}

/// MathToolbox.convertCoord(l1, l2, l3, l4, l5) = l4 + (l3-l1)/(l2-l1)*(l5-l4)
#[inline(always)]
fn convert_coord(l1: f64, l2: f64, l3: f64, l4: f64, l5: f64) -> f64 {
    l4 + (l3 - l1) / (l2 - l1) * (l5 - l4)
}

/// The frame of angle `a` in a 32-frame sheet: 1 + floor(convertCoord(-PI, PI, a, 0, 31.99)).
#[inline(always)]
fn angle_frame(a: f64) -> f64 {
    1.0 + libm::floor(convertCoord_angle(a))
}

#[allow(non_snake_case)]
#[inline(always)]
fn convertCoord_angle(a: f64) -> f64 {
    convert_coord(-PI, PI, a, 0.0, 31.99)
}

/// The translated `%` of two doubles.
#[inline(always)]
fn modulo(a: f64, b: f64) -> Val {
    let ia = sat_i32(a);
    let ib = sat_i32(b);
    if (ia as f64).to_bits() == a.to_bits() && (ib as f64).to_bits() == b.to_bits() && ia >= 0 && ib > 0 {
        raw(((ia as u32) % (ib as u32)) as i32 as f64)
    } else {
        Val(abi::double(a % b))
    }
}

/// fcvt_to_sint_sat
#[inline(always)]
fn sat_i32(f: f64) -> i32 {
    // Rust's `as` saturates and maps NaN to 0, as Cranelift's does
    f as i32
}

// ------------------------------------------------------------------ objects

#[inline(always)]
unsafe fn obj<'a>(v: u64) -> Option<&'a mut Obj> {
    Val(v).as_obj()
}

/// The elements of the Array in `v`, if it is one with at least `n` of them.
#[inline(always)]
unsafe fn array<'a>(v: Val, n: usize) -> Option<&'a mut Vec<Val>> {
    match &mut v.as_obj()?.kind {
        ObjKind::Array(a) if a.len() >= n => Some(&mut *(a as *mut Vec<Val>)),
        _ => None,
    }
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
    ($ty:ident { $($f:ident: $name:expr, $kind:expr;)* } statics { $($s:ident: $sname:expr, $skind:expr;)* }) => {
        struct $ty {
            #[allow(dead_code)]
            class: *mut ClassRt,
            $($f: usize,)*
            $($s: usize,)*
        }
        impl $ty {
            fn resolve(c: *mut ClassRt) -> Option<$ty> {
                let it = unsafe { &(*c).itraits };
                #[allow(unused_variables)]
                let ct = unsafe { &(*c).ctraits };
                Some($ty { class: c, $($f: slot_of(it, $name, $kind)?,)* $($s: slot_of(ct, $sname, $skind)?,)* })
            }
            /// bit k: slots 8k..8k+7 hold some of the fields
            #[allow(dead_code)]
            fn lines(&self) -> u64 {
                0 $(| 1u64 << (self.$f / 8).min(63))*
            }
        }
    };
}

// ------------------------------------------------------------------ whole-game check

/// GCFW_STATE_LOG=1: after every game frame, print a hash of the random
/// generator and of every value (numbers, booleans, strings, arrays, and
/// the fields of objects they hold, one level down) of every monster on
/// the field. Two runs that behave the same print the same lines; object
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
    eprintln!("[state] {frame} {n} {:016x}", h.0);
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
    static mut GV: u64 = 0;
    let v = crate::vm::vm();
    unsafe {
        if GV == 0 {
            let ns = v.ns_public_uri("com.giab.games.gcfw");
            match props::get_global(v.intern("GV"), &NsSpec::One(ns))? {
                Some(g) => GV = g.0,
                None => return Err(crate::errors::throw_error(crate::errors::ErrKind::Reference, "Error #1065: Variable GV is not defined.")),
            }
        }
        props::get_public(Val(GV), v.intern(name))
    }
}

/// A value as a double, as the translated code converts an untyped one.
#[inline(always)]
fn to_f64(v: Val) -> RF<f64> {
    match num(v) {
        Some(d) => Ok(d),
        None => crate::conv::to_number(v),
    }
}

