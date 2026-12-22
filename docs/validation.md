# Validation

What shows that a line is counted right, strongest first.

## Against the languages' own lexers

Each line of real source, classified by hangshu and by a lexer its language's own project maintains:

| Language | Lexer | Source | Lines | Differ |
| --- | --- | --- | ---: | ---: |
| Go | `go/scanner` | Go's standard library | 2,513,058 | 0 |
| C | `clang -dump-raw-tokens` | 2,633 files of Linux 6.17 | 2,014,971 | 0 |
| Rust | `rustc_lexer` | Rust's standard library | 1,494,527 | 0 |
| Python | `tokenize` | CPython 3.14 | 1,032,327 | 12 |

- This found two bugs that every other check here had missed: one-line docstrings in plain quotes
  counted as code, and strings continued inside brackets counted as docstrings. The figures are from
  after the fix.
- The 12 lines left are in one file, `test_fstring.py`: an f-string whose `{}` spans lines, as Python
  3.12 allows, is read wrongly.
- It ran once, by scripts that are not in this repository. Files the lexers reject, and a few with
  form feeds or bare carriage returns, were left out.
- It covers 4 languages of the [354](languages.md).

## Tests, on every commit

- **Snippets** in each language marked ✓, of the syntax most likely to be misread.
- **Generated sources**, for every language, built from its own definition. They find a scanner that
  misreads a definition. They cannot find a definition that is wrong.
- **Arbitrary bytes**: nothing panics, every line is counted once, and SIMD agrees with scalar code.
- **Linux, macOS and Windows**, x86-64 and arm64.

## LineJudge

All 113 active cases of [LineJudge](https://github.com/loc-conformance/linejudge) pass, on every
commit. It is worth little as independent proof:

- It checks a counter against rules the counter declares for itself, and we wrote ours.
- It is a young project, written mostly by the author of mezura, which hangshu competes with.
- We fixed failures until it passed, so passing shows no more than that those cases pass.

It stays as a regression test.

## Mutation testing

Of 754 small faults put into the scanner by `cargo-mutants`, the tests missed 95. Tests were then added
for part of those; the full run was not repeated.

## What nothing here shows

- That the languages without ✓ are right. Most of their definitions derive from tokei's, and
  carry its mistakes.
- That test code, generated files or shared extensions such as `.h` are told apart correctly on real
  projects. These are heuristics, with tests of their own but no measured error rate.
