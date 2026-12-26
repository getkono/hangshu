//! Runs the binary as a shell would.

use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

/// A directory of its own for each test, holding `files`.
fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

fn run(root: &PathBuf, args: &[&str], input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hangshu"));
    let command = command.args(args).current_dir(root);
    let piped = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = piped.spawn().unwrap();
    // It may exit without reading.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

#[track_caller]
fn check(root: &PathBuf, args: &[&str], input: &str, code: i32, out: &str, err: &str) {
    let output = run(root, args, input);
    let text = |bytes| String::from_utf8(bytes).unwrap().replace('\\', "/");
    assert_eq!(text(output.stdout), out, "{args:?}");
    assert_eq!(text(output.stderr), err, "{args:?}");
    assert_eq!(output.status.code(), Some(code), "{args:?}");
}

const FILES: &[(&str, &str)] = &[
    ("a.rs", "// a\nfn a() {}\n\n#[test]\nfn b() {}\n"),
    ("b/c.md", "# C\n```rust\nfn c() {}\n```\n"),
    ("b/bad.py", "x = 'open\n"),
    ("b/skip.xyz", "?\n"),
    (".hidden.rs", "fn h() {}\n"),
];

#[test]
fn the_table_splits_embedded_languages_out() {
    let table = "\
Language  Files  Lines  Code  Comments  Blanks  Tests
─────────────────────────────────────────────────────
Rust          1      6     4         1       1      2
Python        1      1     1         0       0      0
Markdown      1      3     0         3       0      0
─────────────────────────────────────────────────────
Total         3     10     5         4       1      2
";
    let root = tree("table", FILES);
    let notice = "hangshu: 1 file counted with problems; --issues lists them\n";
    check(&root, &["--tests"], "", 0, table, notice);
}

#[test]
fn colour_changes_nothing_but_colour() {
    let root = tree("colour", FILES);
    let out = |args: &[&str], color: &[&str]| {
        String::from_utf8(run(&root, &[args, color].concat(), "").stdout).unwrap()
    };
    let views: [&[&str]; 4] = [&["--tests"], &["--files"], &["--languages"], &["--lines", "a.rs"]];
    for args in views {
        let plain = out(args, &[]);
        assert!(!plain.contains('\x1b'), "{args:?}");
        assert_eq!(out(args, &["--color", "never"]), plain);
        let coloured = out(args, &["--color", "always"]);
        assert!(coloured.contains('\x1b'), "{args:?}");
        let mut parts = coloured.split('\x1b');
        let first = parts.next().unwrap().to_owned();
        let stripped = parts.fold(first, |text, part| text + part.split_once('m').unwrap().1);
        assert_eq!(stripped, plain);
    }
    for format in ["csv", "json", "jsonl"] {
        assert!(!out(&["--format", format], &["--color", "always"]).contains('\x1b'), "{format}");
    }
}

#[test]
fn csv_follows_sort_and_filters() {
    let root = tree("csv", FILES);
    let header = "file,language,files,lines,code,comments,blanks\n";
    let rust = "./a.rs,Rust,1,5,3,1,1\n";
    let hidden = "./.hidden.rs,Rust,1,1,1,0,0\n";
    let csv = ["--files", "--format", "csv", "--types", "rust"];
    check(&root, &csv, "", 0, &format!("{header}{rust}"), "");
    let args = [&csv[..], &["--hidden", "--sort", "lines", "--reverse"]].concat();
    check(&root, &args, "", 0, &format!("{header}{hidden}{rust}"), "");
    let args = [&csv[..], &["--exclude", "a.*"]].concat();
    check(&root, &args, "", 0, header, "");
}

#[test]
fn standard_input_and_file_lists() {
    let root = tree("stdin", FILES);
    let csv = ["--format", "csv"];
    let header = "language,files,lines,code,comments,blanks\n";
    let rust = format!("{header}Rust,1,2,1,1,0\n");
    check(&root, &[&csv[..], &["--stdin-name", "x.rs", "-"]].concat(), "// a\nx", 0, &rust, "");
    let rust = format!("{header}Rust,1,5,3,1,1\n");
    check(&root, &[&csv[..], &["--files-from", "-"]].concat(), "a.rs\n", 0, &rust, "");
    check(&root, &[&csv[..], &["-0", "--files-from", "-"]].concat(), "a.rs\0", 0, &rust, "");
}

#[test]
fn exit_codes_say_what_happened() {
    let root = tree("exit", FILES);
    let code = |args: &[&str]| run(&root, args, "").status.code();
    assert_eq!(code(&["b"]), Some(0));
    assert_eq!(code(&["b", "--strict"]), Some(1));
    assert_eq!(code(&["a.rs", "--strict"]), Some(0));
    assert_eq!(code(&["missing"]), Some(1));
    assert_eq!(code(&["--types", "klingon"]), Some(2));
    assert_eq!(code(&["--no-such-flag"]), Some(2));
    assert_eq!(code(&["--exclude", "{"]), Some(2));
}

#[test]
fn issues_name_the_file_and_line() {
    let root = tree("issues", FILES);
    let output = run(&root, &["b", "--issues"], "");
    let notices = String::from_utf8(output.stderr).unwrap().replace('\\', "/");
    let wanted = "\
hangshu: b/skip.xyz: unrecognized language
hangshu: b/bad.py:1: unterminated string
";
    assert_eq!(notices, wanted);
}

#[test]
fn json_adds_up_and_lines_show_every_line() {
    let root = tree("json", FILES);
    let output = run(&root, &["--format", "json"], "");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["total"]["lines"], 10);
    assert_eq!(json["files"][2]["embedded"][0]["language"], "Rust");
    assert_eq!(json["files"][0]["tests"]["code"], 2);
    let jsonl = run(&root, &["--format", "jsonl"], "").stdout;
    assert_eq!(jsonl.iter().filter(|&&byte| byte == b'\n').count(), 3);
    let lines = "\
1  comment  Markdown  # C
2  comment  Markdown  ```rust
3  code     Rust      fn c() {}
4  comment  Markdown  ```
";
    check(&root, &["--lines", "b/c.md"], "", 0, lines, "");
    fs::write(root.join("wide.rs"), b"\xff\xfex\0\n\0/\0/\0a\0").unwrap();
    check(
        &root,
        &["--lines", "wide.rs"],
        "",
        0,
        "1  code     Rust  x\n2  comment  Rust  //a\n",
        "",
    );
}

#[test]
fn version_says_how_it_was_built() {
    let output = run(&tree("version", &[]), &["-V"], "");
    let text = String::from_utf8(output.stdout).unwrap();
    let keys: Vec<_> = text.lines().map(|line| line.split([' ', ':']).next().unwrap()).collect();
    assert_eq!(keys, ["hangshu", "commit", "built", "profile", "rustc", "target"]);
}
