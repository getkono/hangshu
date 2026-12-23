use std::path::{Path, PathBuf};

use crate::{Counter, FileReport, Generated, Language, Roles};

fn lines(language: &str, text: &str, roles: Roles) -> Vec<u32> {
    let mut lines = Vec::new();
    Counter::new().scan(Language::named(language).unwrap(), text.as_bytes(), |line| {
        if line.roles.has(roles) {
            lines.push(line.number);
        }
    });
    lines
}

#[track_caller]
fn tests(text: &str, expected: impl IntoIterator<Item = u32>) {
    assert_eq!(lines("Rust", text, Roles::TEST), Vec::from_iter(expected), "{text}");
}

fn report(path: &str, text: &str) -> FileReport {
    Counter::new().count(Path::new(path), text.as_bytes()).unwrap()
}

#[test]
fn rust_items_with_their_attributes_and_comments() {
    tests(
        "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn b() {}\n}\n\nfn c() {}\n",
        3..=9,
    );
    tests(
        "fn a() {}\n#[test]\nfn b() {\n    x!(\"}\");\n}\n#[tokio::test(flavor = \"x\")]\nasync fn c() {}\nfn d() {}\n",
        2..=7,
    );
    tests(
        "#[cfg(not(test))]\nfn a() {}\n#[cfg(any(test, feature = \"x\"))]\nfn b() {}\n#[cfg(all(test, unix))]\nfn c() {}\n",
        5..=6,
    );
    tests(
        "fn a() {}\n\n/// Docs.\n// More.\n#[allow(dead_code)]\n#[cfg(test)]\n#[derive(Debug)]\nstruct F;\n",
        3..=8,
    );
    tests(
        "// Header.\n\n#[cfg(test)]\nfn a() {}\nfn b() {} // tail\n#[test]\nfn c() {}\n",
        [3, 4, 6, 7],
    );
    tests("fn a() {}\n// b\n\n/// Docs.\n\n#[test]\nfn b() {}\n", 4..=7);
    tests("#[test]\nfn a() -> B<{ C }> {\n    d\n}\nfn e() {}\n", 1..=4);
    tests("#[cfg(test)]\n// The tests.\n/* block */\nmod tests {}\n", 1..=4);
    tests("impl S {\n    fn a(&self) {}\n\n    #[cfg(test)]\n    fn b(&self) {}\n}\n", 4..=5);
    tests("mod m {\n    //! Docs.\n    #[cfg(test)]\n    fn a() {}\n}\n", 3..=4);
    tests("/* c */ fn a() {}\n#[test]\nfn t() {}\n", 2..=3);
    tests("#[test_case(1 => 2 ; \"named\")]\n#[test_case(-1)]\nfn f(x: i32) {}\n", 1..=3);
    tests(
        "#[quickcheck]\nfn p() {}\n#[cfg(test)]\npub(crate) const X: [u8; 2] = [1, 2];\nfn a() {}\n",
        1..=4,
    );
    tests(
        "#[cfg(test)]\nunsafe extern \"C\" {\n    fn a();\n}\n#[cfg(test)]\nthread_local! {\n    static A: u8 = 0;\n}\nfn b() {}\n",
        1..=8,
    );
}

#[test]
fn a_brace_in_a_character_closes_nothing() {
    for brace in ["'}'", "b'}'", "'{'"] {
        tests(&format!("#[test]\nfn a() {{\n    x({brace});\n}}\nfn b() {{}}\n"), 1..=4);
    }
}

#[test]
fn an_attribute_on_a_field_or_statement_marks_nothing() {
    tests(
        "struct S {\n    #[cfg(test)]\n    probe: u8,\n}\nfn a() {}\nfn f() {\n    #[cfg(test)]\n    let x = 1;\n}\nfn b() {}\n",
        [],
    );
}

#[test]
fn an_inner_attribute_marks_what_encloses_it() {
    tests("//! Helpers.\n#![cfg(test)]\nfn a() {}\n", 1..=3);
    tests("fn a() {}\nmod probes {\n    #![cfg(test)]\n    fn b() {}\n}\n", 2..=5);
    tests(
        "mod outer {\n    fn a() {}\n    mod inner {\n        #![cfg(test)]\n        fn b() {}\n    }\n}\n",
        3..=6,
    );
}

#[test]
fn a_bench_in_a_test_module_is_both() {
    let text = "#[cfg(test)]\nmod tests {\n    #[bench]\n    fn b(b: &mut Bencher) {}\n}\n";
    assert_eq!(lines("Rust", text, Roles::TEST | Roles::BENCH), [3, 4]);
    assert_eq!(lines("Rust", text, Roles::TEST), [1, 2, 3, 4, 5]);
}

#[test]
fn blocks_of_other_languages() {
    let zig = "const std = @import(\"std\");\n\n/// Adds.\ntest \"a }\" {\n    try x();\n}\nfn test_a() void {}\ntest {\n}\n";
    assert_eq!(lines("Zig", zig, Roles::TEST), [3, 4, 5, 6, 8, 9]);
    let d = "int a;\nunittest\n{\n    assert(true);\n}\nint b;\n";
    assert_eq!(lines("D", d, Roles::TEST), [2, 3, 4, 5]);
}

#[test]
fn a_test_module_in_another_file_names_it() {
    let modules = |path: &str, text: &str| report(path, text).test_modules;
    let both = |path: &str| vec![PathBuf::from(format!("{path}.rs")), PathBuf::from(path)];
    assert_eq!(modules("src/lib.rs", "#[cfg(test)]\nmod tests;\nmod a;\n"), both("src/tests"));
    assert_eq!(
        modules("src/ui/view.rs", "#[cfg(test)]\npub(crate) mod tests;\n"),
        both("src/ui/view/tests")
    );
    assert_eq!(modules("src/ui/mod.rs", "#[cfg(test)]\nmod r#async;\n"), both("src/ui/async"));
    assert_eq!(modules("src/bin/x.rs", "#[cfg(test)]\nmod tests;\n"), both("src/bin/tests"));
    let nested = "mod a {\n    pub(crate) mod b {\n        #[cfg(test)]\n        mod c;\n    }\n    mod d;\n}\n";
    assert_eq!(modules("src/lib.rs", nested), both("src/a/b/c"));
    assert_eq!(modules("src/x.rs", nested), both("src/x/a/b/c"));
    let helpers = "#[cfg(test)]\nmod tests {\n    mod helpers;\n    fn a() { b; }\n}\nmod c;\n";
    assert_eq!(modules("src/lib.rs", helpers), both("src/tests/helpers"));
    assert_eq!(modules("src/a.rs", "#![cfg(test)]\nmod b;\n"), both("src/a/b"));
    let elsewhere = |path: &str, at: &str| {
        modules(path, &format!("#[cfg(test)]\n#[path = \"{at}\"]\nmod tests;\n"))
    };
    assert_eq!(elsewhere("src/a.rs", "a_tests.rs"), [Path::new("src/a_tests.rs")]);
    assert_eq!(elsewhere("src/a.rs", "../checks/a.rs"), [Path::new("checks/a.rs")]);
    assert_eq!(elsewhere("a.rs", "../b.rs"), [Path::new("../b.rs")]);
    assert_eq!(elsewhere("src/a.rs", "t/mod.rs"), ["src/t/mod.rs", "src/t"].map(Path::new));
    let inside = "#[cfg(test)]\nmod tests {\n    #[path = \"b.rs\"]\n    mod a;\n}\n";
    assert_eq!(modules("src/lib.rs", inside), [Path::new("src/tests/b.rs")]);
    for text in ["#[cfg(test)]\nmod tests {}\n", "mod tests;\n", "#[cfg(test)]\nuse a::mod_b;\n"] {
        assert!(modules("src/lib.rs", text).is_empty(), "{text}");
    }
}

#[test]
fn paths() {
    let roles = |path: &str| super::paths::roles(Path::new(path), path.ends_with(".rs"));
    for path in [
        "tests/cli.rs",
        "a/tests/common/mod.rs",
        "src/test/java/com/x/Foo.java",
        "web/__tests__/a.js",
        "spec/user.rb",
        "pkg/testdata/a.json",
        "pkg/walk_test.go",
        "test_models.py",
        "conftest.py",
        "src/app.test.ts",
        "src/app.spec.jsx",
        "lib/user_spec.rb",
        "src/FooTest.java",
        "src/FooTests.cs",
        "lib/widget_test.dart",
        "test_helper_test.exs",
        "src/walk_unittest.cpp",
    ] {
        assert_eq!(roles(path), Roles::TEST, "{path}");
    }
    for path in [
        "src/main.rs",
        "src/tests.rs",
        "src/test/mod.rs",
        "src/testing/a.py",
        "contest.py",
        "latest.go",
        "src/Test.java",
        "src/attest.ts",
        "tests",
        "src/spec.md",
        "src/walk_unittest.c",
        "src/main/java/com/example/demo/App.java",
        "src/lr1/example/mod.rs",
        "src/bench.rs",
    ] {
        assert_eq!(roles(path), Roles::NONE, "{path}");
    }
    assert_eq!(roles("benches/walk.rs"), Roles::BENCH);
    assert_eq!(roles("examples/demo/src/main.rs"), Roles::EXAMPLE);
    assert_eq!(roles("bench/x_test.go"), Roles::BENCH | Roles::TEST);
}

#[test]
fn test_annotations_mark_the_file() {
    let java = "class A {\n    @Test\n    void b() {}\n}\n";
    assert_eq!(report("src/A.java", java).role(Roles::TEST).lines(), 4);
    let code = "class A {\n    // @Test\n    @TestOnly\n    void b() {}\n}\n";
    assert_eq!(report("src/A.java", code).role(Roles::TEST).lines(), 0);
}

#[test]
fn generated_files() {
    let why = |path, text| report(path, text).generated;
    for (path, text) in [
        ("a.rs", "// @generated by build.rs\nfn a() {}\n"),
        (
            "a.go",
            "// Copyright\n\n\n\n\n\n\n\n\n\n\n// Code generated by protoc-gen-go. DO NOT EDIT.\n\npackage pb\n",
        ),
        ("a.py", "\"\"\"\nAuto-generated by the client generator.\n\"\"\"\nimport os\n"),
        ("a.cs", "//------\n// <auto-generated>\n"),
        ("a.c", "/*\n   This file is automatically generated.\n*/\nint x;\n"),
        ("a.html", "<!--\n DO NOT EDIT\n-->\n<p></p>\n"),
        ("a.h", "/* Generated by xdrgen. Manual edits will be lost. */\nint x;\n"),
        ("a.html", "<head>\n<meta\n name=\"generator\"\n content=\"Org mode\">\n"),
        ("a.json", "{\n  \"//\": \"auto-generated, do not edit\"\n}\n"),
    ] {
        assert_eq!(why(path, text), Some(Generated::Header), "{path}");
    }
    assert_eq!(why("Cargo.lock", "version = 4\n"), Some(Generated::Lockfile));
    for (path, text) in
        [("gradlew", "#!/bin/sh\n"), ("a/b.pb.go", "package b\n"), ("A.Designer.cs", "")]
    {
        assert_eq!(why(path, text), Some(Generated::Name), "{path}");
    }
    let long = "a();".repeat(40);
    for (path, text) in [
        ("a.js", long.as_str()),
        ("a.js", "a();\n//# sourceMappingURL=a.js.map\n"),
        ("a.css", "a {}\n/*# sourceMappingURL=a.css.map */\n"),
    ] {
        assert_eq!(why(path, text), Some(Generated::Minified), "{text}");
    }
    for (path, text) in [
        ("a.rs", "const A: &str = \"@generated\";\n"),
        ("a.md", "This file is generated.\n"),
        ("a.rs", long.as_str()),
        ("a.js", "let a = \"//# sourceMappingURL=\";\n"),
        ("a.c", "// Values generated by hand.\n"),
        ("a.html", "<meta name=\"generator\" content=\"Hugo\">\n<p></p>\n"),
        ("a.rs", "\n\n\n\n\n\n\n\n\n\n// @generated\n"),
        ("a.go", "package a\n\n// Code generated by x. DO NOT EDIT.\n"),
    ] {
        assert_eq!(why(path, text), None, "{text}");
    }
}
