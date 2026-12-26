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

/// Gigabytes a second, at best. Every backend fills the same buffer, so none takes more memory.
fn speed(classify: impl Fn(&[[u8; 64]], &ByteSet, &mut Vec<Masks>) -> bool) -> f64 {
    let source = "    let value = other(\"text\") + 1; // Why.\n".repeat(25_000);
    let set = ByteSet::new(*b"/*\"'\\");
    let mut out = Vec::with_capacity(source.len() / 64);
    let times = (0..50).map(|_| {
        out.clear();
        let start = std::time::Instant::now();
        std::hint::black_box(classify(source.as_bytes().as_chunks().0, &set, &mut out));
        start.elapsed().as_secs_f64()
    });
    source.len() as f64 / times.fold(f64::MAX, f64::min) / 1e9
}

#[test]
#[ignore = "timed: `mise run bench` runs it, optimized"]
fn every_backend_is_faster_than_scalar() {
    let slow = speed(scalar::classify);
    println!("scalar: {slow:.2} GB/s");
    #[allow(unused_mut)]
    let mut backends: Vec<(&str, f64)> = Vec::new();
    #[cfg(target_arch = "x86_64")]
    #[allow(unsafe_code)]
    {
        if is_x86_feature_detected!("ssse3") {
            // SAFETY: SSSE3 was just detected.
            let run = |b: &_, s: &_, o: &mut _| unsafe { super::x86_64::ssse3(b, s, o) };
            backends.push(("ssse3", speed(run)));
        }
        if is_x86_feature_detected!("avx2") {
            // SAFETY: AVX2 was just detected.
            let run = |b: &_, s: &_, o: &mut _| unsafe { super::x86_64::avx2(b, s, o) };
            backends.push(("avx2", speed(run)));
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        let run = |b: &[[u8; 64]], s: &_, o: &mut _| super::aarch64::classify(b, s, o).unwrap();
        backends.push(("neon", speed(run)));
    }
    for (name, fast) in backends {
        println!("{name}: {fast:.2} GB/s");
        assert!(fast > 2.0 * slow, "{name} is not worth its code");
    }
}
