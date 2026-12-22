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
