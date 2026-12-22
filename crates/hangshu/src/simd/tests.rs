use proptest::prelude::*;

use super::{ByteSet, Masks, classify, scalar};

fn by_scalar(source: &[u8], set: &ByteSet) -> (Vec<Masks>, bool) {
    let mut padded = source.to_vec();
    padded.resize((source.len() / 64 + 1) * 64, b' ');
    let mut out = Vec::new();
    let wide = scalar::classify(padded.as_chunks().0, set, &mut out);
    (out, wide)
}

proptest! {
    #[test]
    fn every_backend_matches_scalar(source: Vec<u8>, set: Vec<u8>) {
        let set = ByteSet::new(set);
        let expected = by_scalar(&source, &set);
        let mut out = Vec::new();
        let wide = classify(&source, &set, &mut out);
        prop_assert_eq!(&(out, wide), &expected);

        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("ssse3") {
            let mut padded = source.clone();
            padded.resize((source.len() / 64 + 1) * 64, b' ');
            let mut out = Vec::new();
            #[allow(unsafe_code)]
            // SAFETY: SSSE3 was just detected.
            let wide = unsafe { super::x86_64::ssse3(padded.as_chunks().0, &set, &mut out) };
            prop_assert_eq!(&(out, wide), &expected);
        }
    }

    #[test]
    fn a_set_holds_every_byte_it_was_given(bytes: Vec<u8>) {
        let set = ByteSet::new(bytes.iter().copied());
        prop_assert!(bytes.iter().all(|&b| set.has(b)));
    }
}
