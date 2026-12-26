//! Each fixture line starts with what the line should count as: `c`ode, comment (`#`), `d`oc,
//! or blank (`.`), then `|`. A digit in between names an embedded language.

use crate::{Counter, Facts, Issue, Kind, Language};

fn issues(language: &str, embedded: &[&str], fixture: &str) -> Vec<Issue> {
    let rows: Vec<_> =
        fixture.lines().skip(1).map(|row| row.trim_start().split_once('|').unwrap()).collect();
    let source: String = rows.iter().map(|(_, text)| format!("{text}\n")).collect();
    let language = Language::named(language).unwrap();
    let mut wanted = rows.iter();
    let issues = Counter::new().scan(language, source.as_bytes(), |line| {
        let (mark, text) = wanted.next().unwrap();
        let kind = match line.kind {
            Kind::Code => 'c',
            Kind::Comment if line.facts.has(Facts::DOC) => 'd',
            Kind::Comment => '#',
            Kind::Blank => '.',
        };
        let at = embedded.iter().position(|name| *name == line.language.name());
        let digit = at.map_or(String::new(), |at| at.to_string());
        assert_eq!(format!("{kind}{digit}"), *mark, "line {}: {text}\n{source}", line.number);
    });
    assert!(wanted.next().is_none());
    issues
}

#[track_caller]
fn check(language: &str, embedded: &[&str], fixture: &str) {
    assert_eq!(issues(language, embedded, fixture), [], "{fixture}");
}

#[test]
fn pkl() {
    check(
        "Pkl",
        &[],
        r##"
        d|/// The port.
        c|port: Int = 80 // not alone
        c|a = #"say "hi" /* text"#
        c|b = """
        c|  // text
        .|
        c|  """
        c|c = #"""
        c|  """ // still text
        c|  """#
        #|/* a /* nested */ comment */
        c|d = "\(a) //"
    "##
        .trim_end(),
    );
}

#[test]
fn kdl() {
    check(
        "KDL",
        &[],
        r###"
        #|// a "
        #|/* a /* nested
        #|*/ */
        c|url "https://kdl.dev" /* a
        #|*/
        c|a "\" // text" #true
        c|b """
        c|  // "text"
        .|
        c|  """
        c|c #"""
        c|  """ // still text
        c|  """#
        c|d ##"C:"# // text
        c|// text"##
        c|e r"C:" r#"a " /*"#
        c|f "one
        c|// two"
        c|/-g {
        #|  // h
        c|}
    "###
        .trim_end(),
    );
}

#[test]
fn rust() {
    check(
        "Rust",
        &[],
        r###"
        d|//! Crate.
        #|//// rule
        d|/** doc */
        #|/**/
        #|/*** banner ***/
        c|let a = br##"
        c|// "# text
        c|"##;
        c|let b = "one
        .|
        c|  // two";
        c|fn f<'a>(x: &'a str) { m('"', b'"', '\u{1F600}', '\''); }
        #|/* open /* nested */
        .|
        #|*/
    "###
        .trim_end(),
    );
}

#[test]
fn python() {
    check(
        "Python",
        &[],
        r#"
        d|"""Module.
        .|
        d|# still doc"""
        c|x = """
        c|# data
        c|"""
        c|def f(a, b=(
        c|    """data""")):
        d|    r'''raw doc'''
        #|    # note
        c|    return f"{a}" 'b' # tail
        c|""".strip()
    "#
        .trim_end()
        .trim_end_matches("\n        c|\"\"\".strip()"),
    );
}

#[test]
fn shells_and_their_heredocs() {
    check(
        "Bash",
        &[],
        r#"
        #|#!/bin/bash
        c|cat <<A <<-'B' # two
        c|# in a
        c|A
        c|	# in b
        .|
        c|	B
        #|# out
        c|n=$((1 << shift)) s=${x#*/}
        c|echo "a
        c|# b" $'it\'s' \'
        #|# done
    "#
        .trim_end(),
    );
}

#[test]
fn php_starts_as_html() {
    check(
        "PHP",
        &["HTML", "JavaScript"],
        r#"
        c0|<p>it's</p>
        #0|<!-- page -->
        c|<?php
        #|# note
        c|#[Attribute]
        c|$a = <<<"X"
        c|  // text
        c|  X . '?';
        c|?>
        c0|<script>
        #1|// js
        c0|</script>
    "#
        .trim_end(),
    );
}

#[test]
fn javascript_literals() {
    check(
        "JavaScript",
        &[],
        r#"
        #|#!/usr/bin/env node
        c|const a = x / 2 / "/*".length;
        c|if (/[/"]\/*/.test(b)) return /'/;
        c|const c = `${a + `// ${'}'}`} /*
        c|text`;
        #|// end
    "#
        .trim_end(),
    );
}

#[test]
fn markup() {
    check(
        "Vue",
        &["TypeScript", "SCSS"],
        r#"
        c|<template><p v-if="a > b">it's</p></template>
        c|<script setup lang='ts'>
        #0|// ts
        .0|
        c0|const a = "</p>";
        c|</script>
        c|<style lang=scss>
        #1|// scss
        c|</style>
        #|<!-- end -->
    "#
        .trim_end(),
    );
    check(
        "Astro",
        &["TypeScript"],
        r"
        c|---
        #0|// ts
        c|---
        c|<p>{a}</p>
    "
        .trim_end(),
    );
    check(
        "ERB",
        &["Ruby"],
        r"
        #|<%# note %>
        c|<p><%= a %></p>
        c|<%
        #0|  # ruby
        c0|  b = 1
        c|%>
    "
        .trim_end(),
    );
    check(
        "Blade",
        &["PHP"],
        r"
        #|{{-- note --}}
        c|<p>{{ $a }}</p>
    "
        .trim_end(),
    );
    check(
        "XML",
        &[],
        r"
        c|<a b='<!--'><![CDATA[
        c|<!-- text
        c|]]></a>
        #|<!-- c -->
    "
        .trim_end(),
    );
}

#[test]
fn markdown() {
    check(
        "Markdown",
        &["YAML", "Rust", "Pkl"],
        r"
        #|---
        #0|# yaml
        c0|a: 1
        #|---
        #|Text with ```code```
        .|
        #|```rust,ignore
        c1|let a = 1;
        d1|/// doc
        #|```
        #|~~~~ {.pkl}
        c2|~~~
        #|~~~~
        #|```unheard-of
        #|x = 1
        #|```
    "
        .trim_end(),
    );
}

#[test]
fn notebooks() {
    check(
        "Jupyter Notebooks",
        &["Python", "Markdown"],
        r##"
        c|{
        c| "cells": [
        c|  {
        c|   "cell_type": "markdown",
        c|   "source": [
        #1|    "# Title\n",
        .1|    "\n",
        #1|    "text"
        c|   ]
        c|  },
        c|  {
        c|   "cell_type": "code",
        c|   "outputs": [],
        c|   "source": [
        #0|    "# note\n",
        c0|    "s = \"\"\"\n",
        c0|    "# text\n",
        c0|    "\"\"\""
        c|   ]
        c|  }
        c| ],
        c| "metadata": {"kernelspec": {"language": "python"}}
        c|}
    "##
        .trim_end(),
    );
}

#[test]
fn comments_that_depend_on_their_place() {
    check(
        "Batch",
        &[],
        "
        #|rem note
        c|remove a
        #|:: note
        c|@echo off
    "
        .trim_end(),
    );
    check(
        "TeX",
        &[],
        r"
        c|50\% of
        #|% note
        #|\begin{comment}
        #|text
        #|\end{comment}
    "
        .trim_end(),
    );
    check(
        "SQL",
        &[],
        "
        c|select 'it''s -- text'
        #|-- note
    "
        .trim_end(),
    );
    check(
        "Clojure",
        &[],
        r#"
        c|(def q \" ) ; tail
        #|; note
    "#
        .trim_end(),
    );
    check(
        "Elixir",
        &[],
        r##"
        c|a = ?"
        #|# note
        c|b = """
        c|# text
        c|"""
    "##
        .trim_end(),
    );
    check(
        "Dockerfile",
        &[],
        "
        c|RUN <<EOF
        c|# in the script
        c|EOF
        #|# note
    "
        .trim_end(),
    );
}

#[test]
fn what_never_closes_is_reported_where_it_opened() {
    use Issue::{UnterminatedComment, UnterminatedEmbed, UnterminatedString};
    let found = issues(
        "C",
        &[],
        "
        c|char *s = \"open;
        #|// note
        #|/* open
        #|int x;
    "
        .trim_end(),
    );
    assert_eq!(found, [UnterminatedString { line: 1 }, UnterminatedComment { line: 3 }]);
    let found = issues(
        "Go",
        &[],
        "
        c|a := `open
        c|// text
    "
        .trim_end(),
    );
    assert_eq!(found, [UnterminatedString { line: 1 }]);
    let found = issues(
        "Markdown",
        &["Rust"],
        "
        #|text
        #|```rust
        c0|let a = r#\"
        c0|text
    "
        .trim_end(),
    );
    assert_eq!(found, [UnterminatedString { line: 3 }, UnterminatedEmbed { line: 2 }]);
    let found = issues(
        "Rust",
        &[],
        "
        c|fn main( { let x = ; }
    "
        .trim_end(),
    );
    assert_eq!(found, [], "tokens, not grammar");
}

#[test]
fn quotes_with_delimiters_of_their_own() {
    check(
        "Perl",
        &[],
        r##"
        c|my @a = qw(it's # in); # out
        c|s{'}
        c| {# a part"}gx; tr/'/"/;
        c|print "a" if $s =~ /'/ && $x{s} // 1;
        c|$y = -s $f; %q = (y => 1, q => 2);
        #|# note
    "##
        .trim_end(),
    );
    check(
        "Ruby",
        &[],
        r##"
        c|a = %w[it's
        c|# in]
        c|b = c %w
        #|# note
    "##
        .trim_end(),
    );
}

#[test]
fn strings_with_code_inside() {
    check(
        "Bash",
        &[],
        r#"
        c|a="$(echo "it's" | sed 's/"/#/')" b="x)"
        #|# note
        c|b="$(
        #|  # inside
        c|)"
    "#
        .trim_end(),
    );
}

/// Each snippet hides a quote or a comment opener. All its lines are code, and `comment` after it
/// is still a comment, unless reading it went wrong.
#[track_caller]
fn contained(language: &str, comment: &str, snippets: &[&str]) {
    let of = Language::named(language).unwrap();
    for snippet in snippets {
        let mut kinds = Vec::new();
        let source = format!("{snippet}\n{comment}\n");
        let issues = Counter::new().scan(of, source.as_bytes(), |line| kinds.push(line.kind));
        assert_eq!(kinds.pop(), Some(Kind::Comment), "{language}: {snippet}");
        assert!(kinds.iter().all(|kind| *kind == Kind::Code), "{language}: {snippet}: {kinds:?}");
        assert_eq!(issues, [], "{language}: {snippet}");
    }
}

#[test]
fn heredocs_end_where_their_language_ends_them() {
    contained(
        "Bash",
        "# note",
        &[
            "cat <<A\n# '\nA",
            "cat << A\n# '\nA",
            "cat <<A\n A\n# '\nA",
            "cat <<A\nAB\n# '\nA",
            "cat <<-A\n# '\n\tA",
            "cat <<'A'\n# '\nA",
            "cat <<\"A\" '#'\n# '\nA",
            "cat <<\\A\n# '\nA",
            "cat <<A <<B\n# '\nA\n# '\nB",
            "cat <<A \"\nA\n\"",
            "cat <<<A",
            "x=$((1 << 2))",
            "x=$((1 <<y))",
        ],
    );
    contained(
        "Ruby",
        "# note",
        &[
            "a = <<A\n# '\nA",
            "a = <<_a\n# '\n_a",
            "a = <<~a\n# '\n  a",
            "a = <<-a\n# '\n  a",
            "a = <<'a'\n# '\na",
            "a = <<A\n# '\n  A\nA",
            "a <<b\nb",
            "a << A\nA",
            "a <<~1",
        ],
    );
    check(
        "Bash",
        &[],
        "
        c|cat <<\"A
        c|# '
        c|A
        #|# note
    "
        .trim_end(),
    );
    let body = "<?php\n$a = <<<'A'\n# '\nAB\n  A . '#';\n# note\n";
    let mut kinds = Vec::new();
    let php = Language::named("PHP").unwrap();
    Counter::new().scan(php, body.as_bytes(), |line| kinds.push(line.kind == Kind::Comment));
    assert_eq!(kinds, [false, false, false, false, false, true]);
}

#[test]
fn a_heredoc_that_never_ends_is_an_operator() {
    check(
        "Bash",
        &[],
        "
        c|cat <<A
        #|# note
    "
        .trim_end(),
    );
    check(
        "Ruby",
        &[],
        "
        c|a <<b
        #|# note
        c|b
    "
        .trim_end(),
    );
}

#[test]
fn characters_primes_and_lifetimes() {
    contained(
        "Rust",
        "// note",
        &[
            r#"a('"')"#,
            r#"a('\"')"#,
            r#"a('\'', '"')"#,
            r#"a('\\', '"')"#,
            r#"a::<'b>('"')"#,
            r#"a('é', '"')"#,
            r#"a('"', '\u{10ffff}', '"')"#,
            r#"a('😀', '"')"#,
            r#"let a: &'static str = "'";"#,
        ],
    );
    contained(
        "Haskell",
        "-- note",
        &[
            r#"f' '"'"#,
            r#"f'' = '"'"#,
            r#"(f)' "a" '"'"#,
            r#"a --> "b""#,
            r#"a |-- "b""#,
            r#"a = '\"'"#,
        ],
    );
    contained("C++", "// note", &[r#"a = 1'000 + '"';"#, r#"b = '\0' + '"';"#]);
}

#[test]
fn operators_with_delimiters() {
    contained(
        "Perl",
        "# note",
        &[
            r#"s/a/"/;"#,
            r#"s/"/b/ && y/'/"/;"#,
            r#"s {"} {'};"#,
            "s{a}\n{\"};",
            r#"q<a<">b>;"#,
            r#"qq{\}"};"#,
            r#"tr[a"][b'];"#,
            r#"m'a"';"#,
            r#"$x{q} = "a";"#,
            r#"%s = ("/");"#,
            r#"$a->s("/", "/");"#,
            r#"(s => "/", y => "/");"#,
            r#"as("/");"#,
            r#"$q("/");"#,
            r#"split /"/, $a;"#,
            r#"$a // "b";"#,
            "print <<___;\n# '\n___",
        ],
    );
    contained(
        "Ruby",
        "# note",
        &[r#"a = %w["]"#, r#"a = %q(a(")b)"#, r#"a =~ /"/"#, r#"a / b / "c""#],
    );
    contained("Elixir", "# note", &[r#"~r/"/"#, "~s\"\"\"\n# \"\n\"\"\"", r#"a = ?""#]);
}

#[test]
fn an_operator_without_its_parts_is_a_name() {
    check(
        "Perl",
        &[],
        "
        c|q(a
        #|# note
    "
        .trim_end(),
    );
    check(
        "Perl",
        &[],
        "
        c|s {a} b
        #|# note
    "
        .trim_end(),
    );
}

#[test]
fn slashes_divide_or_open_a_regex() {
    contained(
        "JavaScript",
        "// note",
        &[
            r#"/"/.test(a)"#,
            r#"return /"/"#,
            r#"a = /[/"]/"#,
            r#"a = /[\]/"]/"#,
            r#"a = /\/"/"#,
            r#"a => /"/"#,
            r#"(a) / 2 / "/""#,
            r#"a[0] / 2 / "/""#,
            r#"nothing / 2 / "/""#,
            r#"a = 1 / "/""#,
        ],
    );
}

#[test]
fn strings_with_rules_of_their_own() {
    contained(
        "C#",
        "// note",
        &[
            r#"a = @"\";"#,
            "a = @\"\"\"\n//\";",
            r#"a = $"{b["//"]}//{{";"#,
            r#"a = $@"\{b}""//";"#,
            "a = \"\"\"\"\n\"\"\"//\n\"\"\"\";",
        ],
    );
    contained("Kotlin", "// note", &[r#"a = """//"""""#, "a = \"\"\"\n//\\\"\"\""]);
    contained(
        "C++",
        "// note",
        &["a = R\"x(\n)\"//\n)x\";", "a = u8R\"(//)\";", "a = \"b \\\n//\";"],
    );
    contained(
        "Rust",
        "// note",
        &["a = r#\"\n\"//\"#;", "a = r\"\\\";", "a = br##\"\"#//\"##;", "r#fn();"],
    );
    contained("Lua", "-- note", &["a = [[\n--]=]\n]]", "a = [==[\n--]]\n]==]", "a = b[c[1]]"]);
    contained("JavaScript", "// note", &["a = `${`//${b({})}`}//`", "a = `\\`//`", "a = '\\'//'"]);
    contained("PowerShell", "# note", &["$a = @\"\n# \"@\n\"@", "$a = \"`\"#\"", "$a = 'b''#'"]);
    contained("Bash", "# note", &["a=b#c", "echo $#", "a=${b#'c'}", "echo \\'", "a='\\'"]);
}

#[test]
fn comments_with_rules_of_their_own() {
    check(
        "C",
        &[],
        r"
        #|// a \
        #|   b \
        .|
        c|int x;
        #|/* /* */
        c|int y;
    "
        .trim_end(),
    );
    check(
        "Perl",
        &[],
        "
        c|$a = 1;
        d|=pod
        d|not =cut
        d|=cut here
        c|$b = 2;
    "
        .trim_end(),
    );
    check(
        "MATLAB",
        &[],
        "
        #|%{ note
        c|a = b';
        #|%{
        #|a %}
        #|%{
        #|%}
        #|b
        #|%}
        c|c = 1;
    "
        .trim_end(),
    );
    check(
        "Lua",
        &[],
        "
        #|--[==[ a
        #|]] b
        #|]==]
        #|--[ c
        c|d = 1
    "
        .trim_end(),
    );
    check(
        "Vim Script",
        &[],
        r#"
        #|" note
        c|let a = "b"
        c|let b = 1 " note
    "#
        .trim_end(),
    );
}

#[test]
fn embedded_blocks_share_their_first_and_last_lines() {
    check(
        "ERB",
        &["Ruby"],
        r#"
        c|<% a %> <!-- <% b %>
        #|<% c %>
        #|-->
        c|<% if a
        #0|  # '
        c0|  b
        c|  c %>
        c|<%
        c|%>
    "#
        .trim_end(),
    );
    let kinds = |language: &str, source: &str| {
        let mut kinds = Vec::new();
        let language = Language::named(language).unwrap();
        Counter::new().scan(language, source.as_bytes(), |line| {
            kinds.push((line.kind, line.language.name()))
        });
        kinds
    };
    let code = |language| (Kind::Code, language);
    assert_eq!(kinds("PHP", "<?php ?>\n<b>\n<i>"), [code("PHP"), code("HTML"), code("HTML")]);
    assert_eq!(kinds("PHP", "<?xml ?>\n<?= 1 ?>"), [code("HTML"), code("PHP")]);
    assert_eq!(kinds("PHP", "a <?php"), [code("PHP")]);
    assert_eq!(kinds("HTML", "<script>a"), [code("HTML")]);
    assert_eq!(kinds("HTML", "<script>\na</script>"), [code("HTML"), code("HTML")]);
}

#[track_caller]
fn with_fact(language: &str, fact: Facts, lines: &[(&str, bool)]) {
    let source = lines.iter().map(|(line, _)| format!("{line}\n")).collect::<String>();
    let mut found = Vec::new();
    let of = Language::named(language).unwrap();
    Counter::new().scan(of, source.as_bytes(), |line| found.push(line.facts.has(fact)));
    let found = lines.iter().map(|line| line.0).zip(found).collect::<Vec<_>>();
    assert_eq!(found, lines, "{language}");
}

#[test]
fn markers_alone_are_bare() {
    with_fact(
        "Rust",
        Facts::BARE,
        &[
            ("//", true),
            ("  ///", true),
            ("//!", true),
            ("// é", false),
            ("// .", false),
            ("//-", false),
            ("a(); //", false),
            ("/**", false),
            (" *", true),
            (" * a", false),
            (" * a.", false),
            (" - ", false),
            ("", false),
            (" */", false),
            ("*a;", false),
            ("*", false),
        ],
    );
    with_fact("Python", Facts::BARE, &[("#", true), ("##", true), ("# a", false), ("*", false)]);
}

#[test]
fn whitespace_outside_ascii_is_blank() {
    with_fact(
        "Rust",
        Facts::BLANK,
        &[
            ("\u{3000}", true),
            (" \u{200b}\u{a0} ", true),
            ("\u{3000}é", false),
            ("é", false),
            ("a\u{3000}", false),
            ("/*", false),
            ("\u{3000}", true),
            ("é", false),
            ("*/", false),
        ],
    );
    check(
        "Rust",
        &[],
        "
        c|let a = \"
        .|\u{3000}
        c|\";
    "
        .trim_end(),
    );
}

#[test]
fn doc_comments_may_count_as_markdown() {
    let source = "/// a\n// b\n/** é */ fn c() {}\n/// é\nfn d() {}\n";
    let languages = |markup| {
        let mut found = Vec::new();
        let counter = Counter::new().doc_markup(markup);
        counter.scan(Language::named("Rust").unwrap(), source.as_bytes(), |line| {
            found.push(line.language.name());
        });
        found
    };
    assert_eq!(languages(false), ["Rust"; 5]);
    assert_eq!(languages(true), ["Markdown", "Rust", "Rust", "Markdown", "Rust"]);
}

/// Every line's language and kind, and the issues of the file.
fn told(language: &str, source: &str) -> (Vec<(&'static str, Kind)>, Vec<Issue>) {
    let mut lines = Vec::new();
    let of = Language::named(language).unwrap();
    let issues = Counter::new().scan(of, source.as_bytes(), |line| {
        lines.push((line.language.name(), line.kind));
    });
    (lines, issues)
}

#[test]
fn tags_over_several_lines_and_with_quotes() {
    let html = ("HTML", Kind::Code);
    let script = ("JavaScript", Kind::Comment);
    let one = |source: &str, expected: &[(&str, Kind)]| {
        assert_eq!(told("HTML", source), (expected.to_vec(), vec![]), "{source}");
    };
    one(
        "<script\n  a=\"x > y\"\n  b='>'\n>\n// a\n</script>\n",
        &[html, html, html, html, script, html],
    );
    one("<script a=\"\n>\">\n// a\n</script>\n", &[html, html, script, html]);
    one("<script/>\n// a\n", &[html, html]);
    one("<scripts>\n// a\n</scripts>\n", &[html, html, html]);
    one(
        "<script>\n// a\n</scripts>\n// b\n</script>\n",
        &[html, script, ("JavaScript", Kind::Code), script, html],
    );
    one("a < b\n<!-- c -->\n", &[html, ("HTML", Kind::Comment)]);
    one("<p\n", &[html]);
    one("<p", &[html]);
    one(
        "<script type=\"text/unheard-of\">\na\n\n// b\n</script>\n<!-- c -->\n",
        &[html, html, ("HTML", Kind::Blank), html, html, ("HTML", Kind::Comment)],
    );
}

#[test]
fn front_matter_and_fences() {
    let text = ("Markdown", Kind::Comment);
    let one = |source: &str, expected: &[(&str, Kind)], issues: &[Issue]| {
        assert_eq!(told("Markdown", source), (expected.to_vec(), issues.to_vec()), "{source}");
    };
    let (toml, yaml) = (("TOML", Kind::Code), ("YAML", Kind::Code));
    one("+++\na = 1\n+++\nb\n", &[text, toml, text, text], &[]);
    one("---\na: 1\n# b\n---", &[text, yaml, ("YAML", Kind::Comment), text], &[]);
    one("---\na: 1\n+++\n", &[text; 3], &[]);
    one("---\n---\n", &[text; 2], &[]);
    let rust = ("Rust", Kind::Code);
    one("```rust\na\n```\nb\n", &[text, rust, text, text], &[]);
    one("~~~~rust\na\n~~~\n~~~~", &[text, rust, rust, text], &[]);
    one("``rust\na\n``\n", &[text; 3], &[]);
    one("```a``` b\nc\n", &[text; 2], &[]);
    one("~~~rust `\na\n~~~\n", &[text, rust, text], &[]);
    one("a\n```rust\nb\n", &[text, text, rust], &[Issue::UnterminatedEmbed { line: 2 }]);
}

#[test]
fn notebook_cells_keep_their_lines_and_issues() {
    let source = r##"{
 "cells": [
  {
   "cell_type": "code",
   "outputs": [
    "# a"
   ],
   "source": [
    "# a\n",
    "\n",
    "\tb = \"c\n",
    "d"
   ]
  },
  {
   "cell_type": "raw",
   "source": [
    "# a"
   ]
  },
  {
   "cell_type": "code",
   "source": [
    "e = \"f"
   ]
  }
 ]
}
"##;
    let (lines, issues) = told("Jupyter Notebooks", source);
    let json = |line: &(&str, Kind)| *line == ("Jupyter Notebooks", Kind::Code);
    assert!(lines[..8].iter().chain(&lines[12..23]).chain(&lines[24..]).all(json), "{lines:?}");
    let python = [Kind::Comment, Kind::Blank, Kind::Code, Kind::Code];
    assert_eq!(lines[8..12], python.map(|kind| ("Python", kind)));
    assert_eq!(lines[23], ("Python", Kind::Code));
    assert_eq!(lines.len(), 28);
    assert_eq!(issues, [11, 24].map(|line| Issue::UnterminatedString { line }));
}

#[test]
fn issues_in_embedded_blocks_name_the_line_of_the_file() {
    let unterminated = |line| Issue::UnterminatedString { line };
    let html = "<p>\n<script>\na\nb = 'c\n</script>\n<script>\nd = 'e\n</script>\n";
    assert_eq!(told("HTML", html).1, [unterminated(4), unterminated(7)]);
    let markdown = "a\n```js\nb\nc = 'd\n```\n```js\ne = 'f\n```\n";
    assert_eq!(told("Markdown", markdown).1, [unterminated(4), unterminated(7)]);
}

#[test]
fn nesting_stops_somewhere() {
    let nested = |depth: usize| {
        let fence = |level: usize| "~".repeat(3 + depth - level);
        let open = (0..depth).map(|level| format!("{}md\n", fence(level))).collect::<String>();
        let close = (0..depth).rev().map(|level| format!("{}\n", fence(level))).collect::<String>();
        let (lines, _) = told("Markdown", &format!("{open}```rust\na\n```\n{close}"));
        assert_eq!(lines.len(), depth * 2 + 3);
        lines[depth + 1].0
    };
    assert_eq!(
        [nested(0), nested(7), nested(8), nested(60)],
        ["Rust", "Rust", "Markdown", "Markdown"]
    );
}

#[test]
fn a_string_documents_only_as_a_statement() {
    check(
        "Python",
        &[],
        r#"
        d|"Module."
        c|class A:
        d|    'Says "hi".'
        c|    x = "a"
        d|    """Of x."""
        c|    y = ("a"
        c|         "b" + [
        c|         """c
        c|         """])
        d|    r"Of y."
        c|    f"nothing"
        c|    b"nothing"
        c|    z = "a" \
        c|        "b"
        c|    "%s" % z
        c|    w = {"a": 1 if z else
        c|         "b"}
        c|    v = f"""{(1,
        c|    """
        d|    "Of v."
    "#
        .trim_end(),
    );
    check(
        "GraphQL",
        &[],
        r#"
        d|"""A type."""
        c|type A {
        d|  """
        d|  A field.
        d|  """
        c|  a(b: String = """c"""): Int
        c|}
    "#
        .trim_end(),
    );
}

#[test]
fn every_verified_language_keeps_its_strings() {
    contained(
        "C Header",
        "// note",
        &[r#"#define A "/*""#, r"#define B '\''", "#define C \\\n  \"//\""],
    );
    contained("C++ Header", "// note", &["auto a = R\"x(\n//)\" /*\n)x\";", r#"auto b = "/*";"#]);
    contained(
        "C3",
        "// note",
        &[r#"String a = "/*";"#, "String b = `\n// \"\n`;", "char c = '\"';"],
    );
    contained(
        "Dart",
        "// note",
        &[
            "a = '''\n// \"\n''';",
            r#"b = r'\';"#,
            r#"b = [r"\", r'/*']; bar'//';"#,
            "b = r'''\n\\''' + '//';",
            r#"c = "/*";"#,
            "d = \"\"\"\n/*\n\"\"\";",
        ],
    );
    contained("GNU Style Assembly", "/* note */", &[r#".ascii "/*""#, r#".string "\"/*""#]);
    contained(
        "Groovy",
        "// note",
        &["def a = '''\n/*\n'''", r#"def b = "/*""#, "def c = \"\"\"\n//\n\"\"\""],
    );
    contained(
        "Java",
        "// note",
        &["var a = \"\"\"\n  /* \"\n  \"\"\";", "char b = '\"';", r#"var c = "\"/*";"#],
    );
    contained("JSX", "// note", &["a = <b c=\"/*\" />;", "d = `\n//\n`;", r#"e = /["]/;"#]);
    contained("Odin", "// note", &["a := `\n/* \"\n`", "b := '\"'", r#"c := "/*""#]);
    contained(
        "Scala",
        "// note",
        &["val a = \"\"\"\n/* \\\"\"\"", "val b = '\"'", r#"val c = "/*""#],
    );
    contained(
        "Swift",
        "// note",
        &["let a = \"\"\"\n/*\n\"\"\"", r##"let b = #"\"/*"#"##, r#"let c = "/*""#],
    );
    contained("TSX", "// note", &["a = <b c=\"/*\" />;", "d = `\n//\n`;", "let e: F<\"/*\">;"]);
    contained("HCL", "# note", &["a = <<A\n# \"\n/*\nA", "b = <<-A\n/*\n  A", r#"c = "/*""#]);
    contained("FORTRAN Modern", "! note", &["a = '!'", "b = \"it's !\"", "c = 'it''s !'"]);
    contained(
        "CMake",
        "# note",
        &["set(a \"\n# b\n\")", "set(c [=[\n# ]]\n]=])", "set(d \"\\\"#\")"],
    );
    contained("Julia", "# note", &["a = \"\"\"\n# \"\n\"\"\"", "b = '\"'", "c = \"#=\"", "d = e'"]);
    contained("Shell", "# note", &["cat <<A\n# '\nA", "a='\n# b\n'", "echo $#"]);
    contained("Zsh", "# note", &["cat <<A\n# '\nA", "a='\n# b\n'", "echo $#"]);
    contained(
        "F#",
        "// note",
        &["let a = \"\"\"\n(* \"\n\"\"\"", "let b = @\"\\\"", "let c = '\"'", "let d' = 1"],
    );
    contained(
        "OCaml",
        "(* note *)",
        &[
            "let a = \"(*\"",
            "let b = '\"'",
            "let c = {|\n(* \"\n|}",
            "let d = {x|\n|}(*\n|x}",
            "let e = {f=(a||b)}",
        ],
    );
    contained("Pascal", "// note", &["a := '{';", "b := 'it''s (*';", "c := '//';"]);
    contained(
        "CSS",
        "/* note */",
        &["a { b: \"/*\" }", "a::after { content: '/*' }", "a { b: '\\'/*' }"],
    );
    check(
        "Swift",
        &[],
        "
        #|/* a /* b */
        #|c */
        c|let d = 1
    "
        .trim_end(),
    );
    check(
        "Julia",
        &[],
        "
        #|#= a #= b =#
        #|c =#
        c|d = 1
    "
        .trim_end(),
    );
    check(
        "CMake",
        &[],
        "
        #|#[[ a
        #|b ]]
        c|c()
    "
        .trim_end(),
    );
    check(
        "Pascal",
        &[],
        "
        #|{ a
        #|b }
        #|(* c
        #|*)
        c|d := 1;
    "
        .trim_end(),
    );
    check(
        "Svelte",
        &["JavaScript", "CSS"],
        "
        c|<script>
        #0|  // a
        c0|  b = '</p>';
        c|</script>
        c|<p>{b}</p>
        #|<!-- c -->
        c|<style>
        #1|  /* d */
        c|</style>
    "
        .trim_end(),
    );
    check(
        "MDX",
        &["JavaScript"],
        "
        #|# a
        #|```js
        c0|b = 1
        #0|// c
        #|```
    "
        .trim_end(),
    );
    check(
        "Ruby HTML",
        &["Ruby"],
        "
        c|<%
        #0|  # a
        c0|  b = '%'
        c|%>
        #|<!-- c -->
    "
        .trim_end(),
    );
}

#[test]
fn a_shebang_is_a_comment_in_any_language() {
    for language in ["Python", "JavaScript", "Haskell", "Lua", "Scala", "OCaml", "Gwion"] {
        check(language, &[], "\n#|#!/usr/bin/env run\nc|x");
    }
    check("Rust", &[], "\nc|#![allow(unused)]\nc|x");
    check("PHP", &["HTML"], "\n#|#!/usr/bin/env php\nc0|<p>\nc|<?php\n#|// a\nc|$a = 1;");
    check("PHP", &["HTML"], "\n#|#!/usr/bin/env php\nc|<?php\n#|# a");
    check("PHP", &["HTML"], "\n#|#!/usr/bin/env php");
}

#[test]
fn comments_as_their_own_readers_have_them() {
    for (language, fixture) in [
        ("Q", "\nc|a:1 / one\n#|/ two\n#|/\n#|a:2\n#|\\\nc|b:a%/c"),
        ("Phix", "\nc|a = 1\n#|#[ one\n#|#[ two #]\n#|#]\nc|b = 2"),
        ("Raku", "\n#|# a\nc|my $a = q{# b};\n#|#`{{ c\n#|} d\n#|}}\nc|my $b = 1;"),
        ("Raku", "\nd|=begin pod\nd|a\nd|=end pod\nd|=for b\nc|c();\n#|# d"),
        (
            "Raku",
            "\nd|=begin pod\nd|=begin code\nd|=end code\nd|=end pod\nd|#|{ a {\nd|} b\nd|}\nc|c();",
        ),
        ("CoffeeScript", "\n#|###\n#|a\n#|###\n#|#### b\nc|c = /#/ # d\nc|e = 1"),
        ("Isabelle", "\nc|text \\<open>\nc|(* a\nc|\\<close>\n#|(* b *)\nc|c"),
        ("Pony", "\n#|/* a /* b */\n#|c */\nc|d"),
        ("Idris", "\nd|||| a\n#|-- b\nc|c : Nat"),
        ("ColdFusion", "\n#|<!--- a <!--- b --->\n#|c --->\n#|<!-- d -->\nc|<cfset e = 1>"),
        ("Janet", "\nc|\"a\nc|# b\"\n#|# c"),
        ("Elvish", "\nc|echo 'a\nc|# b'\n#|# c"),
        ("Glimmer JS", "\n#|<!-- a -->\n#|// b\nc|<template>c</template>"),
        ("Bitbake", "\nc|A = \"b \\\nc|# c\"\n#|# d"),
        ("COBOL", "\n#|      * a\n#|      / b\nc|       DISPLAY 'c'."),
        ("Haml", "\n#|-# a\n#|/ b\nc|%p c"),
        ("FreeMarker", "\n#|<#-- a -->\n#|[#-- b --]\nc|c"),
        ("ASP", "\n#|<!-- a -->\n#|' b\nc|c"),
        ("The WenYan Programming Language", "\n#|批曰。「「甲\n#|乙」」。\nc|吾有一數"),
    ] {
        check(language, &[], fixture);
    }
}

#[test]
fn only_the_cells_of_a_notebook() {
    let counter = Counter::new().cells_only(true);
    let source = r##"{"worksheets": [], "cells": [
        {"cell_type": "markdown", "source": "# \u00e9\ud83d\ude00\n\ntext"},
        {"cell_type": "code", "outputs": [{"text": ["# no\n"]}], "source": ["# a\n", "b = '''\n", "# c\n", "'''\n"]},
        {"cell_type": "raw", "source": ["d"]}, {"cell_type": "code", "source": []}
    ], "metadata": {"language_info": {"name": "python", "version": 3.1e+4}, "x": [true, null, {}]}}"##;
    let mut lines = Vec::new();
    let one_line = source.replace('\n', " ");
    for source in [source, &one_line] {
        lines.clear();
        let report = counter
            .inspect("a.ipynb".as_ref(), source.as_bytes(), |line, text| {
                lines.push((line.number, line.language.name(), line.kind, text.to_vec()));
            })
            .unwrap();
        assert_eq!(report.issues, []);
        let kinds: Vec<_> = lines.iter().map(|(_, language, kind, _)| (*language, *kind)).collect();
        use Kind::{Blank, Code, Comment};
        assert_eq!(
            kinds,
            [
                ("Markdown", Comment),
                ("Markdown", Blank),
                ("Markdown", Comment),
                ("Python", Comment),
                ("Python", Code),
                ("Python", Code),
                ("Python", Code),
                ("Plain Text", Comment),
            ]
        );
        assert_eq!((lines[7].0, &*lines[5].3), (8, &b"# c"[..]));
    }
    let count = |text: &str| counter.count("a.ipynb".as_ref(), text.as_bytes()).unwrap();
    let old = r#"{"worksheets": [{"cells": [{"cell_type": "code", "input": "a\nb = \"c\""}]}]}"#;
    assert_eq!(count(old).counts().code, 2);
    let other = r#"{"metadata": {"kernelspec": {"language": "?"}}, "cells": [{"cell_type": "code", "source": "a\n\nb"}]}"#;
    assert_eq!((count(other).counts().code, count(other).counts().blanks), (2, 1));
    let unclosed = r#"{"cells": [{"cell_type": "code", "source": "a"}, {"cell_type": "code", "source": "b = '''"}]}"#;
    assert_eq!(count(unclosed).issues, [Issue::UnterminatedString { line: 2 }]);
    for broken in ["", "{", "{\"cells\": [\n}", "{} {}", &"[".repeat(9999), "{\"a\": \"\\"] {
        let report = count(broken);
        assert_eq!(report.issues, [Issue::MalformedNotebook], "{broken}");
        assert_eq!(report.counts().lines(), broken.lines().count() as u64);
    }
}
