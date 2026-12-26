# hangshu

[![HAI Scale: A2 — Almost fully automated](https://haiscale.amolven.com/badge/A2.svg)](https://haiscale.amolven.com/A2/)

Counts lines of code, comments and blanks in [over 350 languages](docs/languages.md). A Rust library,
and a command built on it.

```console
$ hangshu --tests --compact --sort lines cpython
Language                Files    Lines     Code  Comments  Blanks   Tests
─────────────────────────────────────────────────────────────────────────
Python                   2117  1032366   750734    126816  154816  646821
C                         468   629054   488708     69737   70609    7444
ReStructuredText          658   467662        0    332301  135361       0
C Header                  613   298762   252864     16688   29210       0
…
─────────────────────────────────────────────────────────────────────────
Total                    4698  2719653  1654726    660939  403988  714669
```

- Every line is counted once, so the numbers add up, embedded languages included.
- Each line can be inspected: its kind, its language, and whether it is test code.
- What cannot be read with certainty is [reported](docs/counting.md), not hidden.
- [Three to four times as fast](docs/performance.md) as tokei on large C and Python trees.

## Library

```toml
hangshu = "0.1"
```

```rust
use hangshu::{Counter, Kind, Roles, Walk};

let counter = Counter::new();

let source = b"/// Adds.\nfn add() {}\n\n#[test]\nfn adds() {}\n";
let file = counter.inspect("src/add.rs".as_ref(), source, |line, text| {
    if line.kind == Kind::Comment {
        println!("{}: {}", line.number, String::from_utf8_lossy(text));
    }
})?;
assert_eq!(file.counts().code, 3);
assert_eq!(file.role(Roles::TEST).lines(), 2);

let tree = Walk::new("src").exclude("vendor").count(&counter)?;
println!("{} lines in {} files", tree.counts().lines(), tree.files.len());
# Ok::<(), Box<dyn std::error::Error>>(())
```

Without its default feature `walk`, the library counts bytes you hand it and depends on `memchr`
alone. The feature `serde` serializes what it returns.

## Command

```sh
cargo install hangshu-cli   # or cargo binstall, or a binary from the releases

hangshu src
git ls-files -z | hangshu --files-from - -0 --format csv
```

## Out of scope

- Git revisions and diffs: check out what you want counted.
- Keyword and complexity counts: they need a parser.
- Badges and HTML reports: build them from `--format json`.
- An MCP server or history database: other programs can run this one.

## More

[Languages](docs/languages.md) · [How lines count](docs/counting.md) ·
[Performance](docs/performance.md) · [Validation](docs/validation.md)

Contributions are welcome, languages above all: one is a row in `crates/hangshu/src/language/table`.
`mise run check` runs every gate.

Licensed under MIT or Apache-2.0, at your choice. Many language definitions derive from
[tokei](https://github.com/XAMPPRocky/tokei), and many file names from
[Linguist](https://github.com/github-linguist/linguist): [their notices](LICENSE-THIRD-PARTY).
