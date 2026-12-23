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
- It is run by hand, by scripts that are not in this repository. Files the lexers reject, and a few with
  form feeds or bare carriage returns, were left out.
- It covers 4 languages of the [354](languages.md).

## Against other readers of the same files

`mise run validate` compares every line of 2,144 sample files with [Pygments](https://pygments.org) and
with the TextMate grammars GitHub highlights with, and the totals with tokei. Versions are fixed, it takes
about a minute, and CI fails if what it finds changes. The files are Linguist's, Pygments' and tokei's own.

| | |
| --- | ---: |
| Languages read by both Pygments and a grammar | 153 |
| By one of them | 117 |
| By tokei only, as totals | 49 |
| By nothing, for want of a file | 35 |
| Lines compared | 425,587 |

- A line is contested where every reader there is disagrees with hangshu. That is so in 37 of the 270
  languages. [Each has a reason](../validation/results/contested.tsv), of three kinds: *theirs*, a fault in
  the other reader; *rule*, a choice such as counting prose as comment; and *ours*, a known fault here, which
  [the list of languages](languages.md) notes too. We judged which is which.
- It found 23 wrong definitions. They are fixed, so these files are no longer unseen.
- Many languages have only one or two short files. No contested line there means little.

## Telling languages and generated files apart

The same run checks these against labels others gave:

| | Files | Right | Wrong | Not recognised |
| --- | ---: | ---: | ---: | ---: |
| Language, Linguist's samples | 1,697 | 1,541 | 44 | 112 |
| Language, Pygments' samples | 241 | 233 | 2 | 6 |
| Generated or not, Linguist's tests | 75 | 61 | 14 | |

- We tuned detection on Linguist's samples, so that rate flatters us. Pygments' were not used, and its two
  wrong ones differ only in what they are filed under.
- Of 1,828 more of Linguist's samples, in languages hangshu does not know, 355 are taken for another
  language, as `.m` files in M are for MATLAB. [All of them](../validation/results/detection.tsv).

Test code was compared, by hand, with `syn`, a Rust parser, on 12,306 files of published crates: 5,346,212
lines, of which `syn` finds 717,124 to be tests. hangshu marked all of those, and 9,341 more. The ones we looked
at were tests inside macros, which `syn` does not look into. Two faults were fixed on the way. For other
languages, test code is told by path and by annotation, and has not been measured.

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

- That the 84 languages no other reader has read line by line are right. Most of their definitions derive from
  tokei's, and carry its mistakes.
- That test code outside Rust is told apart correctly on real projects.
- How often a shared extension such as `.h` is misjudged on real projects, rather than on samples.
