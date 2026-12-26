# hangshu

[![HAI Scale: A2 — Almost fully automated](https://haiscale.amolven.com/badge/A2.svg)](https://haiscale.amolven.com/A2/)

hangshu counts lines of code, comments and blanks in [over 350 languages](docs/languages.md). It is a
Rust library and a command-line tool built on it.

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

- Every line is counted exactly once, including embedded languages, so the totals always add up.
- You can inspect any line to see its kind, its language and whether it is test code.
- Files that cannot be counted with certainty are [reported](docs/counting.md), not hidden.
- It is [three to four times as fast](docs/performance.md) as tokei on large C and Python trees.

## Install

The package is called `hangshu-cli`, and the command it installs is `hangshu`.

With [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), which downloads a prebuilt binary:

```sh
cargo binstall hangshu-cli
```

From source, with Rust 1.92 or later:

```sh
cargo install hangshu-cli --locked
```

## Usage

```sh
hangshu                      # count the current directory
hangshu src --files          # show each file in src
hangshu --lines src/main.rs  # show how each line was counted
hangshu --format json        # or jsonl, or csv

# count only the files Git tracks
git ls-files -z | hangshu --files-from - -0
```

`hangshu --help` lists every option.

## Library

```sh
cargo add hangshu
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

The default feature, `walk`, finds and counts the files in a directory. Without it, the library counts
only the bytes you pass in, and its one dependency is `memchr`. The `serde` feature makes the results
serializable.

## Out of scope

hangshu leaves these to other tools:

- Git revisions and diffs. Check out the revision you want to count.
- Keyword and complexity counts, which need a parser.
- Badges and HTML reports, which you can build from `--format json`.
- An MCP server or a history database. Other programs can run hangshu instead.

## Documentation

- [Supported languages](docs/languages.md)
- [How lines are counted](docs/counting.md)
- [Performance](docs/performance.md)
- [Validation](docs/validation.md)

## Contributing

Contributions are welcome, especially new languages: each is one row in
`crates/hangshu/src/language/table`. Run `mise run check` before you submit a change.

## License

Licensed under either MIT or Apache-2.0, at your option. Many language definitions derive from
[tokei](https://github.com/XAMPPRocky/tokei), and many file names from
[Linguist](https://github.com/github-linguist/linguist). See [their notices](LICENSE-THIRD-PARTY).
