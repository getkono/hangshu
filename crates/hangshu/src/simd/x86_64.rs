#![allow(unsafe_code)]

use std::arch::x86_64::*;

use super::{ByteSet, Masks};

pub(super) fn classify(blocks: &[[u8; 64]], set: &ByteSet, out: &mut Vec<Masks>) -> Option<bool> {
    if is_x86_feature_detected!("avx2") {
        // SAFETY: AVX2 was just detected.
        Some(unsafe { avx2(blocks, set, out) })
    } else if is_x86_feature_detected!("ssse3") {
        // SAFETY: SSSE3 was just detected.
        Some(unsafe { ssse3(blocks, set, out) })
    } else {
        None
    }
}

macro_rules! backend {
    ($name:ident, $feature:literal, $lanes:literal, $vector:ident, $load:ident, $table:expr,
     $splat:ident, $and:ident, $or:ident, $shr:ident, $shuffle:ident, $eq:ident, $sub:ident,
     $min:ident, $movemask:ident, $zero:ident, $bits:ty) => {
        #[target_feature(enable = $feature)]
        pub(super) fn $name(blocks: &[[u8; 64]], set: &ByteSet, out: &mut Vec<Masks>) -> bool {
            const WIDTH: usize = 64 / $lanes;
            // SAFETY: both tables are 16 readable bytes.
            let (low, high) = unsafe {
                (
                    $table(_mm_loadu_si128(set.low.as_ptr().cast())),
                    $table(_mm_loadu_si128(set.high.as_ptr().cast())),
                )
            };
            let nibble = $splat(15);
            let mut wide = 0;
            for block in blocks {
                let mut masks = Masks::default();
                for lane in 0..$lanes {
                    // SAFETY: `lane * WIDTH + WIDTH <= 64`, the size of the block.
                    let bytes: $vector = unsafe { $load(block.as_ptr().add(lane * WIDTH).cast()) };
                    let shift = lane * WIDTH;
                    let mask = |v| u64::from($movemask(v) as $bits) << shift;
                    let hit = $and(
                        $shuffle(low, $and(bytes, nibble)),
                        $shuffle(high, $and($shr::<4>(bytes), nibble)),
                    );
                    let newline = mask($eq(bytes, $splat(b'\n' as i8)));
                    let control = $sub(bytes, $splat(9));
                    let space =
                        $or($eq(bytes, $splat(b' ' as i8)), $eq($min(control, $splat(4)), control));
                    let all = u64::from(<$bits>::MAX) << shift;
                    masks.newline |= newline;
                    masks.event |= newline | (all & !mask($eq(hit, $zero())));
                    masks.ink |= all & !mask(space);
                    wide |= mask(bytes);
                }
                out.push(masks);
            }
            wide != 0
        }
    };
}

backend!(
    avx2,
    "avx2",
    2,
    __m256i,
    _mm256_loadu_si256,
    _mm256_broadcastsi128_si256,
    _mm256_set1_epi8,
    _mm256_and_si256,
    _mm256_or_si256,
    _mm256_srli_epi16,
    _mm256_shuffle_epi8,
    _mm256_cmpeq_epi8,
    _mm256_sub_epi8,
    _mm256_min_epu8,
    _mm256_movemask_epi8,
    _mm256_setzero_si256,
    u32
);
backend!(
    ssse3,
    "ssse3",
    4,
    __m128i,
    _mm_loadu_si128,
    std::convert::identity,
    _mm_set1_epi8,
    _mm_and_si128,
    _mm_or_si128,
    _mm_srli_epi16,
    _mm_shuffle_epi8,
    _mm_cmpeq_epi8,
    _mm_sub_epi8,
    _mm_min_epu8,
    _mm_movemask_epi8,
    _mm_setzero_si128,
    u16
);
