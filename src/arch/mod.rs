//! The one place for `core::arch`: instructions of a processor that the compiler does not find on its own.
//!
//! The rest of the encoder is safe Rust, and `unsafe` is denied there. Here it is allowed, on these terms:
//!
//! - Each function has a fallback in plain Rust beside it, which is what the other processors run.
//! - Both give the same bits for the same input, so the output of the encoder stays the same everywhere. That
//!   means no fused multiply-add, and no sums in another order than the fallback's. The one exception is a NaN,
//!   whose sign and payload are the processor's business; the encoder has none.
//! - Only instructions that every processor of the target has: NEON on arm64, SSE2 on x86-64. Nothing is chosen
//!   at run time.
//! - A test compares the two with proptest, on the values where they could differ (NaN, zeros of both signs,
//!   subnormal numbers, infinity) and on lengths that are no multiple of the vector. The tests also run in Miri,
//!   which finds a read or a write outside of a slice: `cargo +nightly miri test --lib arch`.
#![allow(unsafe_code)]

/// `out[i] = a[i] + b[i]`, eight at a time. The slices must be of one length.
///
/// Nothing in the encoder calls this yet: it is here to set the pattern.
#[allow(dead_code)]
pub(crate) fn add_f32x8(a: &[f32], b: &[f32], out: &mut [f32]) {
    assert!(a.len() == b.len() && a.len() == out.len());
    let (mut a8, mut b8, mut out8) = (a.chunks_exact(8), b.chunks_exact(8), out.chunks_exact_mut(8));
    for ((a, b), out) in (&mut a8).zip(&mut b8).zip(&mut out8) {
        add8(a.try_into().unwrap(), b.try_into().unwrap(), out.try_into().unwrap());
    }
    scalar_fallback(a8.remainder(), b8.remainder(), out8.into_remainder());
}

/// What `add_f32x8` does, one at a time.
#[allow(dead_code)]
pub(crate) fn scalar_fallback(a: &[f32], b: &[f32], out: &mut [f32]) {
    assert!(a.len() == b.len() && a.len() == out.len());
    for ((a, b), out) in a.iter().zip(b).zip(out) {
        *out = a + b;
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn add8(a: &[f32; 8], b: &[f32; 8], out: &mut [f32; 8]) {
    use core::arch::aarch64::{vaddq_f32, vld1q_f32, vst1q_f32};
    // SAFETY: each pointer is to eight floats, and the reads and writes are of four at offsets 0 and 4. These
    // loads and stores ask for no alignment. NEON is part of every arm64 target.
    unsafe {
        let (a, b, out) = (a.as_ptr(), b.as_ptr(), out.as_mut_ptr());
        vst1q_f32(out, vaddq_f32(vld1q_f32(a), vld1q_f32(b)));
        vst1q_f32(out.add(4), vaddq_f32(vld1q_f32(a.add(4)), vld1q_f32(b.add(4))));
    }
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn add8(a: &[f32; 8], b: &[f32; 8], out: &mut [f32; 8]) {
    use core::arch::x86_64::{_mm_add_ps, _mm_loadu_ps, _mm_storeu_ps};
    // SAFETY: each pointer is to eight floats, and the reads and writes are of four at offsets 0 and 4. These
    // loads and stores ask for no alignment. SSE is part of every x86-64 target.
    unsafe {
        let (a, b, out) = (a.as_ptr(), b.as_ptr(), out.as_mut_ptr());
        _mm_storeu_ps(out, _mm_add_ps(_mm_loadu_ps(a), _mm_loadu_ps(b)));
        _mm_storeu_ps(out.add(4), _mm_add_ps(_mm_loadu_ps(a.add(4)), _mm_loadu_ps(b.add(4))));
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[inline(always)]
fn add8(a: &[f32; 8], b: &[f32; 8], out: &mut [f32; 8]) {
    scalar_fallback(a, b, out);
}

/// Steps that stay inside the processor's registers. Three of them have two forms: Miri (of late 2025) does not
/// know the instruction, so under it that one instruction goes through memory and plain Rust. No pointer is
/// involved in what Miri does not run, so it misses nothing, and the tests compare the fast form with the
/// fallbacks on a real processor.
#[cfg(target_arch = "aarch64")]
mod neon {
    use core::arch::aarch64::*;

    /// The four lanes as whole numbers, like `as u32`: towards zero, 0 for less and for NaN, the largest for more.
    #[inline(always)]
    pub fn whole(x: float32x4_t) -> [u32; 4] {
        let mut out = [0u32; 4];
        // SAFETY: the stores are of four values into arrays of four, and ask for no alignment.
        unsafe {
            if cfg!(miri) {
                let mut lanes = [0f32; 4];
                vst1q_f32(lanes.as_mut_ptr(), x);
                out = lanes.map(|x| x as u32);
            } else {
                vst1q_u32(out.as_mut_ptr(), vcvtq_u32_f32(x));
            }
        }
        out
    }

    /// `table[index & 15]` for each of the four lanes, in one instruction instead of four loads.
    #[inline(always)]
    pub fn pick(table: &[f32; 16], index: uint32x4_t) -> float32x4_t {
        // SAFETY: the loads are of 16 bytes at offsets 0, 16, 32 and 48 of a table of 64 bytes. Under Miri the
        // stores are of 16 bytes at the same offsets of an array of 64, and of 16 into arrays of 16. None asks
        // for alignment.
        unsafe {
            let bytes = table.as_ptr().cast::<u8>();
            let table = uint8x16x4_t(vld1q_u8(bytes), vld1q_u8(bytes.add(16)), vld1q_u8(bytes.add(32)), vld1q_u8(bytes.add(48)));
            // the four bytes of entry i are 4 * i + 0, 1, 2, 3, in the order of the memory
            let first = vmulq_u32(vandq_u32(index, vdupq_n_u32(15)), vdupq_n_u32(0x0404_0404));
            let each = vreinterpretq_u8_u32(vaddq_u32(first, vdupq_n_u32(u32::from_ne_bytes([0, 1, 2, 3]))));
            if cfg!(miri) {
                // only the lookup itself goes through memory: Miri still sees the loads above
                let (mut all, mut which, mut found) = ([0u8; 64], [0u8; 16], [0u8; 16]);
                for (k, part) in [table.0, table.1, table.2, table.3].into_iter().enumerate() {
                    vst1q_u8(all.as_mut_ptr().add(16 * k), part);
                }
                vst1q_u8(which.as_mut_ptr(), each);
                for (f, w) in found.iter_mut().zip(which) {
                    *f = all[w as usize];
                }
                vreinterpretq_f32_u8(vld1q_u8(found.as_ptr()))
            } else {
                vreinterpretq_f32_u8(vqtbl4q_u8(table, each))
            }
        }
    }

    /// The four lanes as whole numbers, like `whole`, still in a register.
    #[inline(always)]
    pub fn whole_lanes(x: float32x4_t) -> uint32x4_t {
        // SAFETY: the load is of four values from an array of four, and asks for no alignment.
        unsafe {
            if cfg!(miri) {
                vld1q_u32(whole(x).as_ptr())
            } else {
                vcvtq_u32_f32(x)
            }
        }
    }

    /// `(a << 4 | b, c << 4 | d)` of lanes `a, b, c, d` below 16.
    #[inline(always)]
    pub fn pairs(x: uint32x4_t) -> (usize, usize) {
        // SAFETY: no memory is touched. NEON is part of every arm64 target.
        unsafe {
            // each lane beside its neighbour: the even lanes then hold the pairs
            let both = vorrq_u32(vshlq_n_u32::<4>(x), vrev64q_u32(x));
            (vgetq_lane_u32::<0>(both) as usize, vgetq_lane_u32::<2>(both) as usize)
        }
    }

    /// The sum of the four lanes.
    #[inline(always)]
    pub fn sum(x: uint32x4_t) -> u32 {
        // SAFETY: as above.
        unsafe {
            if cfg!(miri) {
                let mut lanes = [0u32; 4];
                vst1q_u32(lanes.as_mut_ptr(), x);
                lanes.iter().fold(0, |sum, &lane| sum.wrapping_add(lane))
            } else {
                vaddvq_u32(x)
            }
        }
    }
}

/// Sums over the lines of a band of which each becomes 0 or 1 at this step: the noise and what is left of the
/// energy, each in four lanes, and the bits. The slices are of one length, a multiple of 4.
///
/// A line is 1 where `root * inv + round >= 1`. `pair_quad`: the bits of four lines, by which of them are 1.
#[inline]
pub(crate) fn ones(abs_x: &[f32], root: &[f32], inv: f32, round: f32, step: f32, pair_quad: &[u32; 16]) -> ([f32; 4], [f32; 4], u32) {
    debug_assert!(abs_x.len() == root.len() && abs_x.len() % 4 == 0);
    #[cfg(target_arch = "aarch64")]
    {
        use core::arch::aarch64::*;
        let (mut noise, mut left, mut bits) = ([0f32; 4], [0f32; 4], 0u32);
        // SAFETY: every load is of four values from a chunk of four or from an array of four, every store is of
        // four values into an array of four, and none asks for alignment. NEON is part of every arm64 target.
        unsafe {
            let (inv, round, one) = (vdupq_n_f32(inv), vdupq_n_f32(round), vdupq_n_f32(1.0));
            let (step_bits, square_bits) = (vdupq_n_u32(step.to_bits()), vdupq_n_u32((step * step).to_bits()));
            let place = vld1q_u32([8u32, 4, 2, 1].as_ptr());
            let (mut n, mut l) = (vdupq_n_f32(0.0), vdupq_n_f32(0.0));
            for (ax, r) in abs_x.chunks_exact(4).zip(root.chunks_exact(4)) {
                // multiply, then add: never fused, like the fallback
                let on = vcgeq_f32(vaddq_f32(vmulq_f32(vld1q_f32(r.as_ptr()), inv), round), one);
                let d = vsubq_f32(vld1q_f32(ax.as_ptr()), vreinterpretq_f32_u32(vandq_u32(step_bits, on)));
                n = vaddq_f32(vmulq_f32(d, d), n);
                l = vaddq_f32(l, vreinterpretq_f32_u32(vandq_u32(square_bits, on)));
                bits += pair_quad[neon::sum(vandq_u32(on, place)) as usize & 15];
            }
            vst1q_f32(noise.as_mut_ptr(), n);
            vst1q_f32(left.as_mut_ptr(), l);
        }
        (noise, left, bits)
    }
    #[cfg(not(target_arch = "aarch64"))]
    ones_fallback(abs_x, root, inv, round, step, pair_quad)
}

/// What `ones` does, in plain Rust.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[inline]
pub(crate) fn ones_fallback(abs_x: &[f32], root: &[f32], inv: f32, round: f32, step: f32, pair_quad: &[u32; 16]) -> ([f32; 4], [f32; 4], u32) {
    let (step_bits, square_bits) = (step.to_bits(), (step * step).to_bits());
    let (mut noise, mut left, mut bits) = ([0f32; 4], [0f32; 4], 0u32);
    for (ax, r) in abs_x.chunks_exact(4).zip(root.chunks_exact(4)) {
        let mut mask = [0u32; 4];
        for k in 0..4 {
            mask[k] = 0u32.wrapping_sub((r[k] * inv + round >= 1.0) as u32);
        }
        for k in 0..4 {
            let d = ax[k] - f32::from_bits(step_bits & mask[k]);
            noise[k] += d * d;
            left[k] += f32::from_bits(square_bits & mask[k]);
        }
        let which = (((mask[0] & 8) | (mask[1] & 4)) | ((mask[2] & 2) | (mask[3] & 1))) as usize;
        bits += pair_quad[which];
    }
    (noise, left, bits)
}

/// The same sums for a band whose lines stay below 16: a line is `root * inv + round`, cut off, and its size
/// after the decoder is `power[line] * step`. `pair_bits`: the bits of two lines, by `first << 4 | second`.
#[inline]
pub(crate) fn small(abs_x: &[f32], root: &[f32], inv: f32, round: f32, step: f32, power: &[f32; 16], pair_bits: &[u8; 256]) -> ([f32; 4], [f32; 4], u32) {
    debug_assert!(abs_x.len() == root.len() && abs_x.len() % 4 == 0);
    #[cfg(target_arch = "aarch64")]
    {
        use core::arch::aarch64::*;
        let (mut noise, mut left, mut bits) = ([0f32; 4], [0f32; 4], 0u32);
        // SAFETY: as in `ones`. The tables are read with checked indices.
        unsafe {
            let (inv, round, step) = (vdupq_n_f32(inv), vdupq_n_f32(round), vdupq_n_f32(step));
            let (mut n, mut l) = (vdupq_n_f32(0.0), vdupq_n_f32(0.0));
            let low = vdupq_n_u32(15);
            for (ax, r) in abs_x.chunks_exact(4).zip(root.chunks_exact(4)) {
                let c = vandq_u32(neon::whole_lanes(vaddq_f32(vmulq_f32(vld1q_f32(r.as_ptr()), inv), round)), low);
                let y = vmulq_f32(neon::pick(power, c), step);
                let d = vsubq_f32(vld1q_f32(ax.as_ptr()), y);
                n = vaddq_f32(vmulq_f32(d, d), n);
                l = vaddq_f32(vmulq_f32(y, y), l);
                let (first, second) = neon::pairs(c);
                bits += pair_bits[first & 255] as u32 + pair_bits[second & 255] as u32;
            }
            vst1q_f32(noise.as_mut_ptr(), n);
            vst1q_f32(left.as_mut_ptr(), l);
        }
        (noise, left, bits)
    }
    #[cfg(not(target_arch = "aarch64"))]
    small_fallback(abs_x, root, inv, round, step, power, pair_bits)
}

/// What `small` does, in plain Rust.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[inline]
pub(crate) fn small_fallback(abs_x: &[f32], root: &[f32], inv: f32, round: f32, step: f32, power: &[f32; 16], pair_bits: &[u8; 256]) -> ([f32; 4], [f32; 4], u32) {
    let (mut noise, mut left, mut bits) = ([0f32; 4], [0f32; 4], 0u32);
    for (ax, r) in abs_x.chunks_exact(4).zip(root.chunks_exact(4)) {
        let mut c = [0usize; 4];
        for k in 0..4 {
            c[k] = ((r[k] * inv + round) as u32 & 15) as usize;
        }
        let size = [power[c[0]], power[c[1]], power[c[2]], power[c[3]]];
        for k in 0..4 {
            let y = size[k] * step;
            let d = ax[k] - y;
            noise[k] += d * d;
            left[k] += y * y;
        }
        bits += pair_bits[(c[0] << 4) | c[1]] as u32 + pair_bits[(c[2] << 4) | c[3]] as u32;
    }
    (noise, left, bits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use proptest::prelude::*;

    /// The same bits, or a NaN from both: which NaN is up to the processor (and Miri picks one at random).
    fn same(x: f32, y: f32) -> bool {
        x.to_bits() == y.to_bits() || x.is_nan() && y.is_nan()
    }

    /// Both functions on `a[skip..]` and `b[skip..]`, so that the slices do not start where the memory does.
    fn compare(a: &[f32], b: &[f32], skip: usize) {
        let (a, b) = (&a[skip.min(a.len())..], &b[skip.min(b.len())..]);
        // one more at each end, to see a write outside of the slice
        let mut fast = vec![7.0f32; a.len() + 2];
        let mut plain = vec![7.0f32; a.len() + 2];
        add_f32x8(a, b, &mut fast[1..=a.len()]);
        scalar_fallback(a, b, &mut plain[1..=a.len()]);
        for (i, (&x, &y)) in fast.iter().zip(&plain).enumerate() {
            assert!(same(x, y), "at {i} of {}: {x:e} ({:#010x}) and {y:e} ({:#010x})", a.len(), x.to_bits(), y.to_bits());
        }
        assert!(fast[0] == 7.0 && fast[a.len() + 1] == 7.0);
    }

    const EDGES: [f32; 14] = [
        0.0,
        -0.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MIN_POSITIVE,       // the smallest normal number
        f32::MIN_POSITIVE / 2.0, // subnormal
        -f32::MIN_POSITIVE / 2.0,
        1e-45, // the smallest subnormal number
        -1e-45,
        f32::MAX,
        f32::MIN,
        f32::EPSILON,
        1.0,
    ];

    #[test]
    fn every_pair_of_edges_at_every_place_in_the_vector() {
        // 196 pairs in a row: each lands in every lane as the start moves
        let pairs: Vec<(f32, f32)> = EDGES.iter().flat_map(|&x| EDGES.iter().map(move |&y| (x, y))).collect();
        let (a, b): (Vec<f32>, Vec<f32>) = pairs.into_iter().unzip();
        for skip in 0..8 {
            compare(&a, &b, skip);
        }
    }

    #[test]
    fn every_length_up_to_four_vectors() {
        let a: Vec<f32> = (0..33).map(|i| EDGES[i % EDGES.len()]).collect();
        let b: Vec<f32> = (0..33).map(|i| EDGES[(5 * i + 3) % EDGES.len()]).collect();
        for n in 0..=33 {
            compare(&a[..n], &b[..n], 0);
        }
    }

    #[test]
    #[should_panic]
    fn lengths_that_differ_are_refused() {
        add_f32x8(&[0.0; 9], &[0.0; 8], &mut [0.0; 9]);
    }

    /// Any float at all, with the edges about as often as the rest.
    fn float() -> impl Strategy<Value = f32> {
        prop_oneof![prop::num::f32::ANY, prop::sample::select(&EDGES[..])]
    }

    fn same_sums(fast: ([f32; 4], [f32; 4], u32), plain: ([f32; 4], [f32; 4], u32)) {
        for k in 0..4 {
            assert!(same(fast.0[k], plain.0[k]), "noise {k}: {:e} and {:e}", fast.0[k], plain.0[k]);
            assert!(same(fast.1[k], plain.1[k]), "left {k}: {:e} and {:e}", fast.1[k], plain.1[k]);
        }
        assert_eq!(fast.2, plain.2);
    }

    /// Lines as the encoder has them: not negative, with a step that puts them near the whole numbers in question.
    fn lines(most: f32) -> impl Strategy<Value = (Vec<f32>, Vec<f32>, f32, f32, f32)> {
        (prop::collection::vec((0f32..1e4, 0f32..1.0), 0..40), 1e-3f32..1e3, 0f32..0.5).prop_map(move |(v, step, round)| {
            let whole = v.len() / 4 * 4;
            let abs_x = v[..whole].iter().map(|x| x.0).collect();
            let root = v[..whole].iter().map(|x| x.1 * most * step).collect();
            (abs_x, root, 1.0 / step, round, step)
        })
    }

    /// Any floats at all, for what the encoder never has.
    fn wild() -> impl Strategy<Value = (Vec<f32>, Vec<f32>, f32, f32, f32)> {
        (prop::collection::vec((float(), float()), 0..40), float(), float(), float()).prop_map(|(v, inv, round, step)| {
            let whole = v.len() / 4 * 4;
            (v[..whole].iter().map(|x| x.0).collect(), v[..whole].iter().map(|x| x.1).collect(), inv, round, step)
        })
    }

    #[test]
    fn lines_at_the_edges_give_the_same_sums() {
        let pair_quad: [u32; 16] = core::array::from_fn(|i| 3 * i as u32 + 1);
        let power: [f32; 16] = core::array::from_fn(|i| (i as f32) * 1.3);
        let pair_bits: [u8; 256] = core::array::from_fn(|i| (i * 7 % 23) as u8);
        // exactly at a whole number, just below, and what no band has
        let root = [0.0, 0.5, 0.999_999_94, 1.0, 1.000_000_1, 1.5, 14.999_999, 15.0, 15.5, 16.0, 17.0, 1e9, 5e9, -1.0, f32::NAN, f32::INFINITY];
        let abs_x: Vec<f32> = (0..16).map(|i| EDGES[i % EDGES.len()]).collect();
        for round in [0.0, 0.4054, 0.5] {
            for n in [0, 4, 8, 12, 16] {
                same_sums(ones(&abs_x[..n], &root[..n], 1.0, round, 0.7, &pair_quad), ones_fallback(&abs_x[..n], &root[..n], 1.0, round, 0.7, &pair_quad));
                same_sums(
                    small(&abs_x[..n], &root[..n], 1.0, round, 0.7, &power, &pair_bits),
                    small_fallback(&abs_x[..n], &root[..n], 1.0, round, 0.7, &power, &pair_bits),
                );
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: if cfg!(miri) { 4 } else { 2000 }, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn ones_is_its_fallback(
            (abs_x, root, inv, round, step) in prop_oneof![lines(2.5), wild()],
            pair_quad in prop::array::uniform16(0u32..1 << 16),
        ) {
            same_sums(ones(&abs_x, &root, inv, round, step, &pair_quad), ones_fallback(&abs_x, &root, inv, round, step, &pair_quad));
        }

        #[test]
        fn small_is_its_fallback(
            (abs_x, root, inv, round, step) in prop_oneof![lines(17.0), wild()],
            power in prop::array::uniform16(0f32..40.0),
            pair_bits in prop::collection::vec(0u8..40, 256),
        ) {
            let pair_bits: [u8; 256] = pair_bits.try_into().unwrap();
            same_sums(
                small(&abs_x, &root, inv, round, step, &power, &pair_bits),
                small_fallback(&abs_x, &root, inv, round, step, &power, &pair_bits),
            );
        }
    }

    proptest! {
        // Miri takes some seconds for each case, and has no files to keep failures in.
        #![proptest_config(ProptestConfig { cases: if cfg!(miri) { 4 } else { 2000 }, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn add_f32x8_is_the_scalar_fallback(pairs in prop::collection::vec((float(), float()), 0..70), skip in 0usize..8) {
            let (a, b): (Vec<f32>, Vec<f32>) = pairs.into_iter().unzip();
            compare(&a, &b, skip);
        }
    }
}
