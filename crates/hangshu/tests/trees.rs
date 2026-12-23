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

#[cfg(unix)]
#[test]
fn only_regular_files_are_read() {
    let root = tree("irregular", &[("a.rs", b"x\n")]);
    std::os::unix::fs::symlink("a.rs", root.join("b.rs")).unwrap();
    std::os::unix::fs::symlink("gone.rs", root.join("c.rs")).unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(root.join("d.rs"));
    let counter = Counter::new();
    let listed = counter.count_files(&root, &["a.rs", "b.rs", "c.rs", "."]);
    let walked = Walk::new(&root).count(&counter).unwrap();
    for report in [listed, walked] {
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.skipped.len(), 3, "{:?}", report.skipped);
        assert!(report.skipped.iter().all(|(_, skip)| matches!(skip, Skip::Irregular)));
    }
    let linked = Walk::new(root.join("b.rs")).count(&counter).unwrap();
    assert_eq!(linked.files.len(), 1, "a link asked for by name is followed");
}

#[test]
fn generated_files_have_the_role() {
    let root = tree("generated", FILES);
    let report = Walk::new(&root).hidden(true).count(&Counter::new()).unwrap();
    for file in &report.files {
        let role = file.role(Roles::GENERATED).lines();
        assert_eq!(role > 0, file.generated.is_some(), "{:?}", file.path);
    }
    let all: hangshu::Tally = report.files.iter().map(|file| file.tally()).sum();
    assert_eq!(all.counts(hangshu::Rule::DEFAULT), report.counts());
}

#[test]
fn git_attributes_reach_down_from_the_top_of_the_repository() {
    let top = b"[attr]made linguist-generated\n*.made.rs made\n\"a b.rs\" made\nb/c.rs -made\nd.rs made !linguist-generated\n";
    let root = tree(
        "attributes",
        &[
            (".gitattributes", b"*.rs linguist-generated\n"),
            ("top/.git/HEAD", b""),
            ("top/.gitattributes", top),
            ("top/b/a.made.rs", b"x\n"),
            ("top/b/a b.rs", b"x\n"),
            ("top/b/c.rs", b"x\n"),
            ("top/b/d.rs", b"x\n"),
        ],
    );
    let counter = Counter::new();
    let expected = [("a b.rs", true), ("a.made.rs", true), ("c.rs", false), ("d.rs", false)];
    let listed = counter.count_files(root.join("top/b"), &expected.map(|(path, _)| path));
    let walked = Walk::new(root.join("top/b")).count(&counter).unwrap();
    for report in [listed, walked] {
        let found = report.files.iter().map(|file| {
            (file.path.file_name().unwrap().to_str().unwrap(), file.generated.is_some())
        });
        assert_eq!(found.collect::<Vec<_>>(), expected);
    }
}

#[test]
fn a_flag_stops_the_count() {
    let root = tree("cancel", FILES);
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let counter = Counter::new().cancelled_by(flag.clone());
    let count =
        || [Walk::new(&root).count(&counter).unwrap(), counter.count_files(&root, &["gen/a.rs"])];
    assert!(count().iter().all(|report| !report.cancelled && !report.files.is_empty()));
    flag.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(count().iter().all(|report| report.cancelled && report.files.is_empty()));
}
