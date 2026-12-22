//! What a Rust attribute says about its item. Attributes arrive with strings and comments blanked.

use crate::Roles;

const TEST_ATTRIBUTES: &[&str] =
    &["test", "rstest", "test_case", "quickcheck", "proptest", "wasm_bindgen_test"];

/// The roles `body`, the inside of `#[…]`, gives its item.
pub(super) fn roles(body: &str) -> Roles {
    let (path, rest) = split(body);
    let test = match path.as_str() {
        "cfg" => arguments(rest).is_some_and(|predicate| requires_test(predicate) == Some(true)),
        path => TEST_ATTRIBUTES.contains(&path) || path.ends_with("::test"),
    };
    match path.as_str() {
        _ if !(rest.is_empty() || rest.starts_with(['(', '='])) => Roles::NONE,
        _ if test => Roles::TEST,
        "bench" => Roles::BENCH,
        _ => Roles::NONE,
    }
}

pub(super) fn is_path(body: &str) -> bool {
    split(body).0 == "path"
}

/// The leading path, without spaces, and what follows it.
fn split(text: &str) -> (String, &str) {
    let text = text.trim();
    let part_of_path = |c: char| c.is_alphanumeric() || c == '_' || c == ':' || c.is_whitespace();
    let end = text.find(|c| !part_of_path(c)).unwrap_or(text.len());
    let path = text[..end].chars().filter(|c| !c.is_whitespace()).collect();
    (path, &text[end..])
}

fn arguments(text: &str) -> Option<&str> {
    text.trim().strip_prefix('(')?.strip_suffix(')')
}

/// Whether `predicate` holds only in test builds, or `None` when it is not one.
fn requires_test(predicate: &str) -> Option<bool> {
    let (path, rest) = split(predicate);
    let each = || {
        let list = arguments(rest)?;
        let parts = top_level(list).filter(|part| !part.trim().is_empty());
        parts.map(requires_test).collect::<Option<Vec<_>>>()
    };
    match (path.as_str(), rest.trim()) {
        ("", _) => None,
        ("test", "") => Some(true),
        ("all", _) => Some(each()?.contains(&true)),
        ("any", _) => each().map(|parts| !parts.is_empty() && !parts.contains(&false)),
        _ => Some(false),
    }
}

/// `list` split at the commas outside parentheses.
fn top_level(list: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0;
    list.split(move |c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        c == ',' && depth == 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_attributes_and_required_cfgs_mark_tests() {
        for body in [
            "test",
            " test ",
            "tokio :: test",
            "tokio::test(flavor = \" \")",
            "rstest",
            "test_case(1 => 2 ; \" \")",
            "quickcheck",
            "cfg(test)",
            "cfg(all(test, unix))",
            "cfg(all(unix, any(test, test)))",
            "cfg(any(test, all(test, unix)))",
            "cfg(all(\n    test,\n    unix,\n))",
        ] {
            assert_eq!(roles(body), Roles::TEST, "{body}");
        }
    }

    #[test]
    fn nothing_else_does() {
        for body in [
            "cfg(not(test))",
            "cfg(any(test, feature = \" \"))",
            "cfg(any())",
            "cfg(all())",
            "cfg(unix)",
            "cfg(test, unix)",
            "cfg_attr(test, derive(Debug))",
            "derive(Debug)",
            "testing",
            "my::tested",
            "doc = \"    \"",
            "divan::bench",
            "cfg(test",
        ] {
            assert_eq!(roles(body), Roles::NONE, "{body}");
        }
        assert_eq!(roles("bench"), Roles::BENCH);
    }
}
