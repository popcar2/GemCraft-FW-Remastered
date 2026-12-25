//! Math functions with the results of the original's runtime (32-bit Adobe
//! AIR for Windows), bit for bit.
//!
//! The ways to compute them were found by comparing with what that runtime
//! returns for thousands of arguments. Sines and cosines take ordinary
//! arithmetic; for the rest it has the processor's x87 unit compute them,
//! whose 64-bit precision shows in the last bits, so here it does too.
//! Processors without one get results that may differ in the last bits.

/// From here on Adobe's sine and cosine are the x87's, which divides by a pi
/// of 66 bits.
const ACCURATE: f64 = 90112.0;

#[cfg(target_arch = "x86_64")]
mod x87 {
    use std::arch::asm;

    /// An x87 computation: pushes the doubles given, runs `$op`s, pops the
    /// result as a double.
    macro_rules! x87 {
        ([$($arg:expr),*] $($op:literal)*) => {{
            let args = [$($arg),*];
            let mut r = 0f64;
            // SAFETY: reads `args`, writes `r`, and leaves the x87 stack as
            // empty as Rust keeps it (all of it is declared as clobbered)
            unsafe {
                asm!($($op,)* "fstp qword ptr [{r}]", a = in(reg) args.as_ptr(), r = in(reg) &mut r,
                    out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _, out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                    options(nostack));
            }
            r
        }};
    }

    pub fn atan2(y: f64, x: f64) -> f64 {
        x87!([y, x] "fld qword ptr [{a}]" "fld qword ptr [{a} + 8]" "fpatan")
    }
    pub fn ln(x: f64) -> f64 {
        x87!([x] "fldln2" "fld qword ptr [{a}]" "fyl2x")
    }
    pub fn log2(x: f64) -> f64 {
        x87!([x] "fld1" "fld qword ptr [{a}]" "fyl2x")
    }
    /// 2^x - 1, for x from -1 to 1
    pub fn exp2_m1(x: f64) -> f64 {
        x87!([x] "fld qword ptr [{a}]" "f2xm1")
    }
    /// for |x| < 2^63
    pub fn sin(x: f64) -> f64 {
        x87!([x] "fld qword ptr [{a}]" "fsin")
    }
    pub fn cos(x: f64) -> f64 {
        x87!([x] "fld qword ptr [{a}]" "fcos")
    }
}

/// The sines of 0, 1, ... 16 32nds of half a turn: the bits of the double and
/// of the (single precision) rest.
const SINES: [(u64, u32); 17] = [
    (0x0000000000000000, 0x00000000),
    (0x3FB917A6BC29B42C, 0xA1F138C7),
    (0x3FC8F8B83C69A60B, 0xA31368CE),
    (0x3FD294062ED59F06, 0xA3AE946D),
    (0x3FD87DE2A6AEA963, 0xA339676F),
    (0x3FDE2B5D3806F63B, 0x22F06C49),
    (0x3FE1C73B39AE68C8, 0x24592EE9),
    (0x3FE44CF325091DD6, 0x23403B51),
    (0x3FE6A09E667F3BCD, 0xA45EE9A1),
    (0x3FE8BC806B151741, 0xA4162F09),
    (0x3FEA9B66290EA1A3, 0x21CFB187),
    (0x3FEC38B2F180BDB1, 0xA3B7058C),
    (0x3FED906BCF328D46, 0x23A2BF31),
    (0x3FEE9F4156C62DDA, 0x243B058F),
    (0x3FEF6297CFF75CB0, 0x23AB10B9),
    (0x3FEFD88DA3D12526, 0xA443EFB2),
    (0x3FF0000000000000, 0x80000000),
];

/// For an angle b of n/32 half turns.
#[derive(Clone, Copy)]
struct Turn {
    /// cos b - `sigma`
    c: f64,
    /// sin b, and what the double leaves out
    s: f64,
    s_low: f64,
    /// about cos b: a power of 2, or 0
    sigma: f64,
}

const TURNS: [Turn; 64] = {
    /// The sine of n/32 half turns, in two parts.
    const fn sine(n: usize) -> (f64, f64) {
        let k = n % 32;
        let (hi, low) = SINES[if k > 16 { 32 - k } else { k }];
        let (hi, low) = (f64::from_bits(hi), f32::from_bits(low) as f64);
        if n % 64 < 32 { (hi, low) } else { (-hi, -low) }
    }
    let mut t = [Turn { c: 0.0, s: 0.0, s_low: 0.0, sigma: 0.0 }; 64];
    let mut n = 0;
    while n < 64 {
        let ((s, s_low), (cos, cos_low)) = (sine(n), sine(n + 16));
        // 32nds between the angle and the nearest one whose cosine is 1 or -1
        let k = if n % 32 > 16 { 32 - n % 32 } else { n % 32 };
        let sigma = match k {
            0..=7 => 1.0,
            8..=12 => 0.5,
            13 | 14 => 0.25,
            15 => 0.125,
            _ => 0.0,
        };
        let sigma = if cos < 0.0 { -sigma } else { sigma };
        t[n] = Turn { c: (cos - sigma) + cos_low, s, s_low, sigma };
        n += 1;
    }
    t
};

/// The sine of `x` + `turn`/32 half turns, for |x| from 2^-252 to
/// [`ACCURATE`]: Intel's method, which the C library of Adobe's runtime has.
/// The order of the operations matters: each one rounds.
#[inline]
fn sine(x: f64, turn: i32) -> f64 {
    /// pi/32 in three parts; the products of the first two with n are exact
    const PARTS: [f64; 3] = [f64::from_bits(0x3FB9_21FB_5440_0000), f64::from_bits(0x3D90_B461_1A60_0000), f64::from_bits(0x3B63_198A_2E03_7073)];
    // adding this rounds to a whole number (ties to even), found in the low bits
    const SHIFT: f64 = 6_755_399_441_055_744.0;
    let shifted = x * f64::from_bits(0x4024_5F30_6DC9_C883) + SHIFT;
    let n = shifted - SHIFT;
    let t = &TURNS[((shifted.to_bits() as i32).wrapping_add(turn) & 63) as usize];
    // x = n*pi/32 + r - c
    let far = x - n * PARTS[0];
    let m = n * PARTS[1];
    let r = far - m;
    let c = n * PARTS[2] - ((far - r) - m);
    let (r2, cos) = (r * r, t.c + t.sigma);
    let r4 = r2 * r2;
    // sin r - r = r^3 * of_sin, cos r - 1 = r^2 * of_cos
    let of_sin = (-1.0 / 6.0 + r2 * (1.0 / 120.0)) + r4 * (-1.0 / 5040.0 + far * (1.0 / 362_880.0) * r);
    let of_cos = (-0.5 + r2 * (1.0 / 24.0)) + r4 * (-1.0 / 720.0 + far * (1.0 / 40320.0) * r);
    // the big parts, and what adding them up loses
    let (a, b) = (t.sigma * r, t.c * r);
    let sum = t.s + a;
    let all = b + sum;
    let lost = (((c * (t.s * r - cos) + t.s_low) + ((t.s - sum) + a)) + ((sum - all) + b)) + of_sin * (cos * r * r2);
    all + (lost + of_cos * (t.s * r2))
}

/// Below this (2^-252) a sine is the angle itself.
const TINY: f64 = f64::from_bits(0x3030_0000_0000_0000);

pub fn sin(x: f64) -> f64 {
    let size = x.abs();
    if size < ACCURATE {
        return if size < TINY { x } else { sine(x, 0) };
    }
    #[cfg(target_arch = "x86_64")]
    if size < 9e18 {
        return x87::sin(x);
    }
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    let size = x.abs();
    if size < ACCURATE {
        return if size < TINY { 1.0 } else { sine(x, 16) };
    }
    #[cfg(target_arch = "x86_64")]
    if size < 9e18 {
        return x87::cos(x);
    }
    libm::cos(x)
}

pub fn atan2(y: f64, x: f64) -> f64 {
    #[cfg(target_arch = "x86_64")]
    if y.is_finite() && x.is_finite() {
        return x87::atan2(y, x);
    }
    libm::atan2(y, x)
}

pub fn atan(x: f64) -> f64 {
    atan2(x, 1.0)
}

pub fn log(x: f64) -> f64 {
    #[cfg(target_arch = "x86_64")]
    if x > 0.0 && x.is_finite() {
        return x87::ln(x);
    }
    libm::log(x)
}

/// x to the power of a whole number.
fn powi(mut x: f64, y: i32) -> f64 {
    let mut n = y.unsigned_abs();
    let mut r = 1.0;
    while n != 0 {
        if n & 1 != 0 {
            r *= x;
        }
        x *= x;
        n >>= 1;
    }
    if y < 0 {
        1.0 / r
    } else {
        r
    }
}

pub fn pow(x: f64, y: f64) -> f64 {
    if y.is_nan() || (x.abs() == 1.0 && y.is_infinite()) {
        return f64::NAN;
    }
    if !x.is_finite() || !y.is_finite() {
        return libm::pow(x, y);
    }
    if y == y as i32 as f64 {
        return powi(x, y as i32);
    }
    #[cfg(target_arch = "x86_64")]
    if x > 0.0 {
        let p = y * x87::log2(x);
        let n = libm::rint(p);
        if n.abs() < 2000.0 {
            return libm::scalbn(x87::exp2_m1(p - n) + 1.0, n as i32);
        }
    }
    libm::pow(x, y)
}

/// The number a decimal literal stands for: its digits (without the point),
/// times 10 to the power of `exp` (not below -300).
pub fn decimal(digits: impl Iterator<Item = u8>, exp: i32) -> f64 {
    // the digits, as the x87 adds them up: m * 2^e
    let (mut m, mut e) = (0u64, 0);
    for d in digits {
        // times 10, then plus the digit, each rounded
        (m, e) = to_64_bits(m as u128 * 10, e);
        (m, e) = if e == 0 {
            to_64_bits(m as u128 + d as u128, 0)
        } else {
            // (m has all of its 64 bits: a digit further down than 60 bits
            // does not change it)
            to_64_bits(((m as u128) << 60) + ((d as u128) << 60 >> e.min(100)), e - 60)
        };
    }
    if exp <= 0 {
        return libm::scalbn(m as f64, e) / powi(10.0, -exp);
    }
    let p = powi(10.0, exp);
    if m == 0 || !p.is_finite() {
        return if m == 0 { 0.0 } else { f64::INFINITY };
    }
    // (p: 53 bits times a power of two)
    let bits = p.to_bits();
    let (pm, pe) = ((bits & ((1 << 52) - 1)) | 1 << 52, (bits >> 52) as i32 - 1075);
    let (r, re) = to_64_bits(m as u128 * pm as u128, e + pe);
    libm::scalbn(r as f64, re)
}

/// x * 2^e in 64 bits, rounded to nearest, ties to even.
fn to_64_bits(x: u128, e: i32) -> (u64, i32) {
    let drop = (128 - x.leading_zeros()).saturating_sub(64);
    if drop == 0 {
        return (x as u64, e);
    }
    let (kept, rest, half) = (x >> drop, x & ((1 << drop) - 1), 1u128 << (drop - 1));
    let kept = kept + (rest > half || (rest == half && kept & 1 != 0)) as u128;
    // (one more bit after rounding up: a power of two)
    let more = (kept >> 64) as u32;
    ((kept >> more) as u64, e + (drop + more) as i32)
}

#[cfg(test)]
mod tests {
    include!("flash_math_tests.rs");
}
