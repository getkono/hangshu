# Performance

hangshu is about three times as fast as tokei. [mezura](https://github.com/subamanis/mezura) is
faster still.

| | hangshu | tokei 15.0 | scc 4.1 | mezura 3.5 |
| --- | ---: | ---: | ---: | ---: |
| **Linux 6.17**, 40.8 million lines | | | | |
| Elapsed, ms | 288 | 838 | 687 | **187** |
| CPU, s | 2.49 | 8.10 | 6.46 | **1.83** |
| Instructions, billions | 14.8 | 70.0 | 53.8 | **11.6** |
| **CPython 3.14**, 2.7 million lines | | | | |
| Elapsed, ms | 34 | 108 | 76 | **26** |
| CPU, s | 0.18 | 0.73 | 0.47 | **0.13** |
| Instructions, billions | 1.24 | 7.33 | 3.94 | **0.89** |

How far to trust this:

- One machine: a Ryzen 7 7800X3D, Linux, files already in memory. It was busy with other work (load
  30 on 16 threads), so each figure is the minimum of 9 interleaved runs. Instructions, which load
  hardly moves, are the steadiest.
- Each counter ran as it comes, and they do not do the same work: they know different languages, skip
  different files and report different things.
- Nothing here ran on a cold cache, on macOS or on Windows. No benchmark runs in CI, so nothing yet
  catches a regression.

## Where the speed comes from

Each block of 64 bytes becomes bitmasks of the bytes that matter to its language, and the scanner
jumps from one set bit to the next. That first step alone, on one thread:

| | Scalar | SIMD |
| --- | ---: | ---: |
| x86-64, AVX2 | 0.38 GB/s | 12.6 GB/s |
| arm64, NEON, on GitHub's runner | 0.50 GB/s | 5.6 GB/s |

The scalar version is the plain fallback, not one tuned to compete.
