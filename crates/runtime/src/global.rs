//! Global variables of the game's thread that hold one word: atomics, which
//! need no `unsafe` and cost what a plain variable does (relaxed loads and
//! stores are ordinary ones).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::gc::Val;

/// A global Val.
pub struct GlobalVal(AtomicU64);

impl GlobalVal {
    pub const fn new(v: Val) -> Self {
        GlobalVal(AtomicU64::new(v.0))
    }
    #[inline(always)]
    pub fn get(&self) -> Val {
        Val(self.0.load(Relaxed))
    }
    #[inline(always)]
    pub fn set(&self, v: Val) {
        self.0.store(v.0, Relaxed);
    }
}
