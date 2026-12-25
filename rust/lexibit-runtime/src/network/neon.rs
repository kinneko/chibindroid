// Added in chibindroid (not in LexiBit-Yomi).
//! The wasm32 SIMD operations that simd.rs uses, by the same names, on NEON.
#![allow(non_camel_case_types)]

use core::arch::aarch64::*;

pub(super) type v128 = float32x4_t;

macro_rules! ops {
    ($($(#[$doc:meta])* $name:ident($($a:ident: $t:ty),*) -> $r:ty = $e:expr;)*) => {
        // NEON is part of every aarch64 target that has the standard library.
        $($(#[$doc])* #[inline(always)] pub(super) fn $name($($a: $t),*) -> $r { unsafe { $e } })*
    };
}

ops! {
    f32x4_splat(a: f32) -> v128 = vdupq_n_f32(a);
    f32x4_add(a: v128, b: v128) -> v128 = vaddq_f32(a, b);
    f32x4_sub(a: v128, b: v128) -> v128 = vsubq_f32(a, b);
    f32x4_mul(a: v128, b: v128) -> v128 = vmulq_f32(a, b);
    f32x4_div(a: v128, b: v128) -> v128 = vdivq_f32(a, b);
    f32x4_relaxed_madd(a: v128, b: v128, c: v128) -> v128 = vfmaq_f32(c, a, b);
    f32x4_neg(a: v128) -> v128 = vnegq_f32(a);
    f32x4_pmin(a: v128, b: v128) -> v128 = vminq_f32(a, b);
    f32x4_pmax(a: v128, b: v128) -> v128 = vmaxq_f32(a, b);
    f32x4_nearest(a: v128) -> v128 = vrndnq_f32(a);
    f32x4_lt(a: v128, b: v128) -> v128 = vreinterpretq_f32_u32(vcltq_f32(a, b));
    /// a and not b
    v128_andnot(a: v128, b: v128) -> v128 = vreinterpretq_f32_u32(vbicq_u32(vreinterpretq_u32_f32(a), vreinterpretq_u32_f32(b)));
    /// The sum of the four lanes
    hsum(a: v128) -> f32 = vaddvq_f32(a);
    /// 2^n for whole n
    exp2i(n: v128) -> v128 = vreinterpretq_f32_s32(vshlq_n_s32::<23>(vaddq_s32(vcvtq_s32_f32(n), vdupq_n_s32(127))));
}

/// # Safety
/// `p` points to 16 readable bytes.
#[inline(always)]
pub(super) unsafe fn v128_load(p: *const v128) -> v128 {
    unsafe { vld1q_f32(p.cast()) }
}

/// # Safety
/// `p` points to 16 writable bytes.
#[inline(always)]
pub(super) unsafe fn v128_store(p: *mut v128, a: v128) {
    unsafe { vst1q_f32(p.cast(), a) }
}
