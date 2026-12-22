# hangshu

Counts lines of code, comments and blanks in over 350 languages. A Rust library first, with a
command that shows what it can do.

```console
$ hangshu --tests --compact cpython
Language                Files    Lines     Code  Comments  Blanks   Tests
─────────────────────────────────────────────────────────────────────────
Python                   2117  1032366   751540    126010  154816  646821
C                         468   629054   488708     69737   70609    7444
ReStructuredText          658   467662        0    332301  135361       0
C Header                  614   298846   252947     16689   29210       0
Plain Text                156   107733        0    104906    2827    7553
…
─────────────────────────────────────────────────────────────────────────
Total                    4688  2710918  1648881    658809  403228  714669
```

- **Every line, once.** Code, comments and blanks always add up to the number of lines in the file,
  embedded languages included.
- **Line by line.** Each line reports its kind, its language, and what it holds.
- **Strings are strings.** `"/*"` opens no comment, in here-documents, raw strings, templates and
  regular expressions too. All 113 active [LineJudge](https://github.com/loc-conformance/linejudge)
  cases pass, on every commit.
- **Languages inside languages.** Scripts and styles in HTML, Vue, Svelte and Astro, fenced code in
  Markdown, PHP and ERB templates, Jupyter cells.
- **Tests, benchmarks, examples and generated files** are told apart, down to the `#[cfg(test)]`
  module.
- **Your languages.** Add a definition at run time.
- **Fast.** SIMD on x86-64 and arm64.

## The library

```toml
hangshu = "0.1"
```

```rust
use hangshu::{Counter, Kind, Roles, Walk};

let counter = Counter::new();
let source = b"/// Adds.\nfn add() {}\n\n#[test]\nfn adds() {}\n";

let file = counter.count("src/add.rs".as_ref(), source)?;
assert_eq!(file.language.name(), "Rust");
assert_eq!(file.counts().code, 3);
assert_eq!(file.role(Roles::TEST).lines(), 2);

counter.inspect("src/add.rs".as_ref(), source, |line, text| {
    if line.kind == Kind::Comment {
        println!("{}: {}", line.number, String::from_utf8_lossy(text));
    }
})?;

let tree = Walk::new("src").exclude("vendor").count(&counter)?;
println!("{} lines in {} files", tree.counts().lines(), tree.files.len());
# Ok::<(), Box<dyn std::error::Error>>(())
```

Without its default feature `walk`, the library counts bytes you hand it and depends on `memchr`
alone. The feature `serde` serializes what it returns.

## The command

```sh
cargo install hangshu-cli   # or cargo binstall hangshu-cli, or a binary from the releases
hangshu --help
```

Data goes to standard output and notices to standard error, so it composes:

```sh
git ls-files -z | hangshu --files-from - -0 --format csv
hangshu --files --sort comments --format jsonl | jq -r .path
git show HEAD~1:setup.py | hangshu --stdin-name setup.py --lines -
```

It exits with 1 when a file cannot be read, with 2 when the command line is wrong, and with 1 under
`--strict` when a file has problems.

## How lines count

A line of only whitespace is blank, wherever it is. Otherwise a line holding any code is code, and a
line holding only comments is a comment. Strings are code, but Python's docstrings are comments, as
are Rust's doc comments and Markdown's prose. A `Rule` changes this in the library, to count as tokei
does for one, without reading the files again.

## Files it cannot fully read

hangshu splits text into tokens and does not parse, so source that does not compile, such as Rust
missing a `;`, counts as usual. What it cannot be sure of is counted anyway and reported:

| Problem | Counted as |
| --- | --- |
| A string that never closes | A string to the end of the line, or of the file if it may span lines |
| A comment that never closes | A comment to the end of the file |
| An embedded block that never closes | A fence runs to the end of the file; any other is text |
| Bytes that are not UTF-8 or UTF-16 | Lines, from the bytes as they are |
| An extension several languages share, and no sign of which | The most common of them |

Binary files, unknown languages and unreadable files are listed as skipped, never counted as zero.
`Language::confidence` tells the languages with tests of their own from those with only a
definition.

## Compared to tokei

| CPU seconds | hangshu | tokei 15.0 | scc 4.1 | mezura 3.5 |
| --- | ---: | ---: | ---: | ---: |
| Linux 6.17, 40.8 million lines | 2.5 | 8.2 | 6.6 | **1.8** |
| CPython 3.14, 2.7 million lines | 0.16 | 0.76 | 0.47 | **0.14** |

Measured on x86-64 with a warm cache. Next to tokei, hangshu adds the per-line results, issues, test
and generated code, languages of your own, and totals that add up. The command keeps tokei's
`--exclude`, `--files`, `--types`, `--compact` and `--hidden`, and parts with it here:

| tokei | hangshu |
| --- | --- |
| `--sort KEY`, `--rsort KEY` | `--sort KEY`, and `--reverse` |
| `--output json` | `--format table`, `json`, `jsonl` or `csv` |
| `--streaming json` | `--format jsonl` |
| `--input FILE` | `jq` |
| `--verbose` | `--issues` |
| `--num-format`, `--columns` | plain digits, as wide as they need |

## Not here

- Git revisions and diffs: check out what you want counted, or pipe in `git show`.
- Keyword and complexity counts: they need a parser.
- Badges and HTML reports: build them from `--format json`.
- An MCP server or history database: other programs can run this one.

## Contributing

Wanted, languages above all: one is a row in `crates/hangshu/src/language/table`. `mise run check`
runs every gate.

Licensed under MIT or Apache-2.0, at your choice. Language definitions derive in part from
[tokei](https://github.com/XAMPPRocky/tokei).
