//! Counting files on disk.
#![cfg(feature = "walk")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use hangshu::{Counter, Generated, Roles, Skip, TreeReport, Walk};

/// A tree under a directory called `tests`, which must not make its files test code.
fn tree(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tests").join(name);
    let _ = fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

const FILES: &[(&str, &[u8])] = &[
    (".gitattributes", b"gen/* linguist-generated\n*.lock -linguist-generated\n"),
    ("Cargo.lock", b"version = 4\n"),
    ("gen/a.rs", b"fn a() {}\n"),
    ("gen/.gitattributes", b"kept.rs linguist-generated=false\n"),
    ("gen/kept.rs", b"fn a() {}\n"),
    ("src/lib.rs", b"#[cfg(test)]\nmod checks;\nfn a() {}\n"),
    ("src/checks.rs", b"fn b() {}\n"),
    ("src/checks/more.rs", b"fn c() {}\n"),
    ("src/image.rs", b"\0"),
    ("tests/it.rs", b"fn d() {}\n"),
    ("what", b"?\n"),
];

fn facts(report: &TreeReport, root: &Path) -> Vec<(String, u64, Option<Generated>)> {
    let name =
        |path: &Path| path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
    let files = report.files.iter();
    files.map(|file| (name(&file.path), file.role(Roles::TEST).lines(), file.generated)).collect()
}

#[test]
fn a_walk_and_a_list_agree() {
    let root = tree("agree", FILES);
    let expected = [
        ("Cargo.lock", 0, None),
        ("gen/a.rs", 0, Some(Generated::Attribute)),
        ("gen/kept.rs", 0, None),
        ("src/checks.rs", 1, None),
        ("src/checks/more.rs", 1, None),
        ("src/lib.rs", 2, None),
        ("tests/it.rs", 1, None),
    ]
    .map(|(path, tests, generated)| (path.to_owned(), tests, generated));
    let counter = Counter::new();
    let list: Vec<_> = FILES.iter().map(|(path, _)| path).collect();
    let listed = counter.count_files(&root, &list);
    let shown = |report| {
        facts(report, &root)
            .into_iter()
            .filter(|(path, ..)| !path.contains("/.git") && !path.starts_with(".git"))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&listed), expected);
    let walked = Walk::new(&root).hidden(true).count(&counter).unwrap();
    assert_eq!(shown(&walked), expected);
    for report in [listed, walked] {
        let skipped: Vec<_> = report
            .skipped
            .iter()
            .map(|(path, skip)| (path.file_name().unwrap().to_str().unwrap(), skip))
            .collect();
        assert!(
            matches!(skipped[..], [("image.rs", Skip::Binary), ("what", Skip::Unrecognized)]),
            "{skipped:?}"
        );
    }
}

#[test]
fn what_cannot_be_read_is_listed() {
    let report = Counter::new().count_files("", &["no/such.rs"]);
    assert!(matches!(report.skipped[..], [(_, Skip::Unreadable(_))]));
    let report = Walk::new("no/such").count(&Counter::new()).unwrap();
    assert!(
        matches!(&report.skipped[..], [(path, Skip::Unreadable(_))] if path == Path::new("no/such"))
    );
}

#[test]
fn ignore_rules_are_obeyed_until_told_otherwise() {
    let root = tree(
        "ignore",
        &[(".ignore", b"a.rs\n"), ("a.rs", b"x\n"), ("b.rs", b"x\n"), (".c.rs", b"x\n")],
    );
    let count = |walk: Walk| walk.count(&Counter::new()).unwrap().files.len();
    assert_eq!(count(Walk::new(&root)), 1);
    assert_eq!(count(Walk::new(&root).ignore_files(false)), 2);
    assert_eq!(count(Walk::new(&root).hidden(true)), 3, "with .ignore itself");
    assert_eq!(count(Walk::new(&root).exclude("b.*")), 0);
    assert!(Walk::new(&root).exclude("{").count(&Counter::new()).is_err());
}
