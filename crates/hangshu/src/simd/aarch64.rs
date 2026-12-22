#![allow(unsafe_code)]

use std::arch::aarch64::*;

use super::{ByteSet, Masks};

pub(super) fn classify(blocks: &[[u8; 64]], set: &ByteSet, out: &mut Vec<Masks>) -> Option<bool> {
    // SAFETY: NEON was just detected.
    std::arch::is_aarch64_feature_detected!("neon").then(|| unsafe { neon(blocks, set, out) })
}

/// One bit per byte, from four vectors of all-ones or all-zeros bytes.
#[target_feature(enable = "neon")]
fn movemask(v: [uint8x16_t; 4]) -> u64 {
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    // SAFETY: `BITS` is 16 readable bytes.
    let bits = unsafe { vld1q_u8(BITS.as_ptr()) };
    let low = vpaddq_u8(vandq_u8(v[0], bits), vandq_u8(v[1], bits));
    let high = vpaddq_u8(vandq_u8(v[2], bits), vandq_u8(v[3], bits));
    let all = vpaddq_u8(low, high);
    vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(all, all)))
}

#[target_feature(enable = "neon")]
pub(super) fn neon(blocks: &[[u8; 64]], set: &ByteSet, out: &mut Vec<Masks>) -> bool {
    // SAFETY: both tables are 16 readable bytes.
    let (low, high) = unsafe { (vld1q_u8(set.low.as_ptr()), vld1q_u8(set.high.as_ptr())) };
    let mut wide = vdupq_n_u8(0);
    for block in blocks {
        // SAFETY: the four loads cover exactly the block's 64 bytes.
        let v = [0, 16, 32, 48].map(|at| unsafe { vld1q_u8(block.as_ptr().add(at)) });
        let newline = movemask(v.map(|b| vceqq_u8(b, vdupq_n_u8(b'\n'))));
        let hit = movemask(v.map(|b| {
            vtstq_u8(
                vqtbl1q_u8(low, vandq_u8(b, vdupq_n_u8(15))),
                vqtbl1q_u8(high, vshrq_n_u8::<4>(b)),
            )
        }));
        let space = movemask(v.map(|b| {
            vorrq_u8(
                vceqq_u8(b, vdupq_n_u8(b' ')),
                vcleq_u8(vsubq_u8(b, vdupq_n_u8(9)), vdupq_n_u8(4)),
            )
        }));
        wide = v.into_iter().fold(wide, |wide, b| vorrq_u8(wide, b));
        out.push(Masks { newline, event: newline | hit, ink: !space });
    }
    vmaxvq_u8(wide) >= 0x80
}
