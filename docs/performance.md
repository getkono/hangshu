# Performance

hangshu is three to four times as fast as tokei on large C and Python trees, and somewhat faster on
Rust ones. It is about as fast as [mezura](https://github.com/subamanis/mezura), which is still ahead
on CPython, where it counts a quarter fewer lines, and takes fewer instructions on Rust.

| | Files | Lines | Elapsed, ms | median | CPU, ms | Memory, MB | Instructions, M |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **tree-tui**, a small Rust project | | | | | | | |
| hangshu | 51 | 20,566 | 9.0 | 11.8 | 9 | < 8 | 32 |
| tokei | 49 | 14,980 | 10.2 | 17.8 | 13 | < 8 | 50 |
| mezura | 39 | 14,115 | 11.7 | 17.7 | 13 | 8.6 | 19 |
| **tokio**, a larger one | | | | | | | |
| hangshu | 770 | 170,296 | 16.4 | 20.3 | 32 | < 8 | 168 |
| tokei | 770 | 170,244 | 21.9 | 28.7 | 48 | < 8 | 203 |
| mezura | 733 | 162,607 | 15.4 | 20.2 | 31 | 8.9 | 103 |
| **CPython** | | | | | | | |
| hangshu | 4,698 | 2,719,653 | 67.7 | 84.4 | 197 | 18.8 | 1,144 |
| tokei | 4,537 | 2,666,461 | 243.2 | 263.8 | 791 | 18.4 | 7,333 |
| mezura | 3,345 | 2,012,440 | 48.1 | 62.0 | 151 | 14.6 | 923 |
| **Linux**: `fs`, `net`, `sound` and `kernel` | | | | | | | |
| hangshu | 8,030 | 5,123,446 | 97.4 | 121.1 | 271 | 13.6 | 1,351 |
| tokei | 7,748 | 5,091,142 | 385.5 | 440.4 | 1128 | 14.8 | 9,973 |
| mezura | 7,738 | 5,089,878 | 102.6 | 122.2 | 269 | 13.5 | 1,481 |
| **CPython**, only `.py`, `.c` and `.h` | | | | | | | |
| hangshu | 3,199 | 1,960,719 | 61.7 | 81.0 | 149 | 12.3 | 872 |
| tokei | 3,199 | 1,960,719 | 244.8 | 321.7 | 653 | 12.2 | 6,044 |
| mezura | 3,196 | 1,960,710 | 74.2 | 86.0 | 147 | 12.7 | 853 |

How far to trust this:

- `mise run bench` gives these figures, for tokei 15.0, mezura 3.5 and pinned sources. Each is the
  minimum of 15 interleaved runs, with the median beside it for elapsed time.
- One machine: 4 virtual cores of a Ryzen 7 7800X3D, Linux, files already in memory. Elapsed times
  there vary by half from run to run. Instructions hardly do.
- The tools know different languages, skip different files and report different things. Only the last
  table rows are the same work, to within three files.
- Nothing here ran on a cold cache, on macOS or on Windows. No benchmark runs in CI, so nothing
  there catches a regression.

## Where the speed comes from

Each block of 64 bytes becomes bitmasks of the bytes that matter to its language, and the scanner
jumps from one set bit to the next. Lines without any are counted from the masks, many at a time.
The first step alone, on one thread:

| | Scalar | SIMD |
| --- | ---: | ---: |
| x86-64, SSSE3 | 0.47 GB/s | 7.5 GB/s |
| x86-64, AVX2 | 0.47 GB/s | 17.1 GB/s |
| arm64, NEON, on GitHub's runner | 0.50 GB/s | 5.6 GB/s |

The scalar version is the plain fallback, not one tuned to compete. `mise run bench` fails if SIMD is
not at least twice as fast. Both fill the same masks, so neither takes more memory.
