//! Classifies source bytes 64 at a time into bitmasks the scanner jumps through.

#[cfg(target_arch = "aarch64")]
mod aarch64;
mod scalar;
#[cfg(target_arch = "x86_64")]
mod x86_64;

/// One bit per byte of a 64-byte block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Masks {
    pub(crate) newline: u64,
    /// Newlines, plus bytes that may start or end a token.
    pub(crate) event: u64,
    /// Everything but ASCII whitespace.
    pub(crate) ink: u64,
}

/// A byte set as two nibble tables: a byte is in the set when its entries share a bit.
///
/// Past eight distinct high nibbles, bits are shared and the set may hold extra bytes. The scanner
/// checks every hit, so extra bytes only cost time.
#[derive(Clone, Debug)]
pub(crate) struct ByteSet {
    low: [u8; 16],
    high: [u8; 16],
}

impl ByteSet {
    pub(crate) fn new(bytes: impl IntoIterator<Item = u8>) -> Self {
        let mut set = Self { low: [0; 16], high: [0; 16] };
        let mut groups = 0;
        for byte in bytes {
            let high = usize::from(byte >> 4);
            if set.high[high] == 0 {
                set.high[high] = 1 << (groups % 8);
                groups += 1;
            }
            set.low[usize::from(byte & 15)] |= set.high[high];
        }
        set
    }

    fn has(&self, byte: u8) -> bool {
        self.low[usize::from(byte & 15)] & self.high[usize::from(byte >> 4)] != 0
    }
}

/// Appends one [`Masks`] per block of `source`, padding the last with spaces. Returns whether any
/// byte is outside ASCII.
pub(crate) fn classify(source: &[u8], set: &ByteSet, out: &mut Vec<Masks>) -> bool {
    let (blocks, tail) = source.as_chunks::<64>();
    let mut last = [b' '; 64];
    last[..tail.len()].copy_from_slice(tail);
    out.reserve(blocks.len() + 1);
    let wide = dispatch(blocks, set, out);
    dispatch(&[last], set, out) | wide
}

/// Calls `each` with where in `source` every byte of `set` is.
pub(crate) fn each_event(source: &[u8], set: &ByteSet, mut each: impl FnMut(usize)) {
    let mut masks = Vec::new();
    classify(source, set, &mut masks);
    for (block, masks) in masks.iter().enumerate() {
        let mut events = masks.event & !masks.newline;
        while events != 0 {
            each(block * 64 + events.trailing_zeros() as usize);
            events &= events - 1;
        }
    }
}

fn dispatch(blocks: &[[u8; 64]], set: &ByteSet, out: &mut Vec<Masks>) -> bool {
    #[cfg(target_arch = "x86_64")]
    if let Some(wide) = x86_64::classify(blocks, set, out) {
        return wide;
    }
    #[cfg(target_arch = "aarch64")]
    if let Some(wide) = aarch64::classify(blocks, set, out) {
        return wide;
    }
    #[allow(unreachable_code)]
    scalar::classify(blocks, set, out)
}

#[cfg(test)]
mod tests;
