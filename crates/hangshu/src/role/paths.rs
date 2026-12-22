use std::path::Path;

use crate::Roles;

const TEST_DIRS: &[&str] = &["tests", "test", "__tests__", "spec", "testdata"];
/// For languages whose tests are found in the source: there `src/test/` is as likely shipped.
const TEST_DIRS_IN_SOURCE: &[&str] = &["tests"];
const BENCH_DIRS: &[&str] = &["benches", "bench", "benchmarks"];
const EXAMPLE_DIRS: &[&str] = &["examples", "example"];

/// What test runners' and build tools' naming conventions say `path` is for.
pub(super) fn roles(path: &Path, tests_in_source: bool) -> Roles {
    let mut parts: Vec<_> = path.iter().filter_map(|part| part.to_str()).collect();
    let Some(name) = parts.pop() else { return Roles::NONE };
    let test_dirs = if tests_in_source { TEST_DIRS_IN_SOURCE } else { TEST_DIRS };
    let mut roles = Roles::NONE;
    if parts.iter().any(|part| test_dirs.contains(part)) || is_test_name(name) {
        roles |= Roles::TEST;
    }
    // Below `src`, `example` is as often a package: `src/main/java/com/example`.
    for part in parts.iter().take_while(|part| **part != "src") {
        if BENCH_DIRS.contains(part) {
            roles |= Roles::BENCH;
        } else if EXAMPLE_DIRS.contains(part) {
            roles |= Roles::EXAMPLE;
        }
    }
    roles
}

fn is_test_name(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else { return false };
    let ends = |suffixes: &[&str]| suffixes.iter().any(|suffix| stem.ends_with(suffix));
    match extension {
        "go" | "dart" | "exs" | "c" => ends(&["_test"]),
        "cc" | "cpp" => ends(&["_test", "_unittest"]),
        "py" => stem.starts_with("test_") || ends(&["_test"]) || stem == "conftest",
        "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts" => ends(&[".test", ".spec"]),
        "rb" => ends(&["_spec", "_test"]),
        "java" | "kt" | "php" | "swift" | "cs" => stem.len() > 4 && ends(&["Test", "Tests"]),
        _ => false,
    }
}
