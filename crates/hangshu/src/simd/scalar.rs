use super::{ByteSet, Masks};

pub(super) fn classify(blocks: &[[u8; 64]], set: &ByteSet, out: &mut Vec<Masks>) -> bool {
    let mut wide = false;
    for block in blocks {
        let mut masks = Masks::default();
        for (i, &byte) in block.iter().enumerate() {
            let newline = byte == b'\n';
            masks.newline |= u64::from(newline) << i;
            masks.event |= u64::from(newline || set.has(byte)) << i;
            masks.ink |= u64::from(!matches!(byte, b' ' | 9..=13)) << i;
            wide |= byte >= 0x80;
        }
        out.push(masks);
    }
    wide
}
