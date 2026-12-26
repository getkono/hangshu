use super::{Detection, Language, Registry, shebang};

/// How much of a file is read for evidence.
const WINDOW: usize = 16 * 1024;

struct Contest {
    extension: &'static str,
    /// Whether no evidence at all is fine, because the default is a subset of the rest.
    quiet: bool,
    /// The candidates, most common first, each with what its lines start with.
    candidates: &'static [(&'static str, &'static [&'static str])],
}

const CPP: &[&str] = &[
    "class ",
    "namespace ",
    "using namespace ",
    "using std::",
    "template<",
    "template <",
    "public:",
    "private:",
    "protected:",
    "constexpr ",
    "std::",
    "inline constexpr ",
    "static constexpr ",
    "#include <string>",
    "#include <vector>",
    "#include <memory>",
];
const OBJC: &[&str] =
    &["@interface", "@implementation", "@protocol", "@class ", "@property", "@import", "#import"];
const VERILOG: &[&str] =
    &["module ", "endmodule", "`timescale", "`include", "`define", "always ", "always@", "assign "];

/// Lines that settle a contest alone.
const TELLING: &[(&str, &str)] = &[
    ("Raku", "use v6"),
    ("Mercury", ":- module"),
    ("Mercury", ":- interface"),
    ("Objective-C", "@interface"),
    ("Objective-C", "@implementation"),
    ("OpenEdge ABL", "USING Progress"),
    ("PHP", "<?php"),
];

const PERL: &[&str] =
    &["use strict", "use warnings", "use Test::", "my ", "sub ", "package ", "=head", "1;"];
const RAKU: &[&str] =
    &["use v6", "class ", "role ", "module ", "unit ", "grammar ", "multi ", "plan ", "method "];

const CONTESTS: &[Contest] = &[
    Contest {
        extension: "yy",
        quiet: true,
        candidates: &[("Yacc", &["%"]), ("JSON", &["{", "\""])],
    },
    Contest {
        extension: "y",
        quiet: true,
        candidates: &[
            ("Yacc", &["%{", "%union", "%start"]),
            ("Happy", &["%name", "%tokentype", "%monad", "%lexer", "{-#"]),
        ],
    },
    Contest {
        extension: "h",
        quiet: true,
        candidates: &[("C Header", &[]), ("C++ Header", CPP), ("Objective-C", OBJC)],
    },
    Contest {
        extension: "m",
        quiet: false,
        candidates: &[
            ("MATLAB", &["function ", "function[", "classdef ", "%", "end;", "clear", "clc"]),
            ("Objective-C", OBJC),
            ("Mercury", &[":- ", "%-"]),
            ("Wolfram", &["(*", "Begin[", "BeginPackage["]),
        ],
    },
    Contest {
        extension: "v",
        quiet: false,
        candidates: &[
            ("Verilog", VERILOG),
            ("Coq", &["Require ", "From ", "Theorem ", "Lemma ", "Proof", "Qed", "Definition "]),
            ("V", &["fn ", "pub fn ", "import ", "struct ", "module main"]),
        ],
    },
    Contest {
        extension: "d",
        quiet: true,
        candidates: &[
            ("D", &["import ", "module ", "class ", "struct ", "void ", "version(", "alias "]),
            ("Makefile", &["target/", "build/", "obj/", " /usr/", "./", "../"]),
        ],
    },
    Contest {
        extension: "pl",
        quiet: false,
        candidates: &[
            (
                "Perl",
                &["#!", "use ", "my ", "sub ", "package ", "our ", "=head", "require ", "print "],
            ),
            ("Prolog", &[":- ", "%", "?- "]),
        ],
    },
    Contest {
        extension: "pro",
        quiet: false,
        candidates: &[
            ("Prolog", &[":- ", "%"]),
            ("QMake", &["TEMPLATE", "QT ", "SOURCES", "HEADERS", "TARGET", "CONFIG", "include("]),
            ("ProGuard", &["-keep", "-dontwarn", "-dontobfuscate", "-dontoptimize", "-include"]),
            ("INI", &["["]),
            ("IDL", &["PRO ", "pro ", "function ", ";+", "compile_opt"]),
        ],
    },
    Contest {
        extension: "fs",
        quiet: false,
        candidates: &[
            ("F#", &["module ", "namespace ", "open ", "let ", "type ", "[<"]),
            ("GLSL", &["#version", "precision ", "uniform ", "varying ", "void main"]),
            ("Forth", &[": ", "\\ "]),
        ],
    },
    Contest {
        extension: "ts",
        quiet: true,
        candidates: &[("TypeScript", &["import ", "export "]), ("XML", &["<?xml", "<!DOCTYPE TS"])],
    },
    Contest {
        extension: "cls",
        quiet: false,
        candidates: &[
            ("VB6/VBA", &["VERSION ", "Attribute VB_", "Option Explicit", "Private Sub "]),
            ("TeX", &["\\", "%"]),
            ("OpenEdge ABL", &["CLASS ", "METHOD ", "USING ", "DEFINE "]),
            ("Apex", &["public ", "global ", "private ", "@isTest", "/**"]),
        ],
    },
    Contest {
        extension: "e",
        quiet: false,
        candidates: &[
            ("Eiffel", &["class", "note", "feature", "create", "inherit", "end"]),
            ("Specman e", &["<'", "'>", "extend ", "unit "]),
            ("Phix", &["procedure ", "global ", "include ", "constant ", "end procedure"]),
        ],
    },
    Contest {
        extension: "cl",
        quiet: false,
        candidates: &[
            ("OpenCL", &["__kernel", "kernel ", "#pragma OPENCL", "#define", "#include", "//"]),
            ("Common Lisp", &["(", ";"]),
        ],
    },
    Contest {
        extension: "inc",
        quiet: false,
        candidates: &[
            ("C Header", &["#include", "#define", "#ifndef", "#ifdef", "static ", "/*", "//"]),
            ("PHP", &["<?"]),
            ("Bitbake", &["SRC_URI", "SUMMARY", "DEPENDS", "LICENSE", "do_", "PV "]),
            ("C++ Header", CPP),
            ("Pascal", &["{$", "{", "procedure ", "function ", "unit ", "begin", "end;"]),
            ("SQL", &["CREATE ", "INSERT ", "SELECT ", "DROP "]),
            ("HTML", &["<!DOCTYPE", "<html", "<div", "<p", "</"]),
            ("Assembly", &["%macro", "%define", ";", ".macro"]),
        ],
    },
    Contest {
        extension: "p",
        quiet: false,
        candidates: &[
            ("Prolog", &[":- ", "%"]),
            ("Gnuplot", &["set ", "plot ", "splot ", "unset "]),
            ("OpenEdge ABL", &["DEFINE ", "DEF ", "define ", "FOR EACH", "&SCOPED"]),
        ],
    },
    Contest { extension: "t", quiet: true, candidates: &[("Perl", PERL), ("Raku", RAKU)] },
    Contest { extension: "pm", quiet: true, candidates: &[("Perl", PERL), ("Raku", RAKU)] },
    Contest {
        extension: "pp",
        quiet: true,
        candidates: &[
            ("Puppet", &["class ", "define ", "node ", "include ", "package ", "file "]),
            (
                "Pascal",
                &["{$", "unit ", "program ", "uses", "interface", "implementation", "begin"],
            ),
        ],
    },
    Contest {
        extension: "tmpl",
        quiet: true,
        candidates: &[
            ("Templ", &["templ ", "package ", "import ", "css "]),
            ("Go HTML", &["{{", "<"]),
        ],
    },
    Contest {
        extension: "l",
        quiet: true,
        candidates: &[("Lex", &["%"]), ("Common Lisp", &["(def", ";"])],
    },
    Contest {
        extension: "f",
        quiet: true,
        candidates: &[
            (
                "FORTRAN Legacy",
                &["c ", "C ", "* ", "subroutine ", "SUBROUTINE ", "program ", "integer "],
            ),
            ("Forth", &[": ", "\\ ", "( "]),
        ],
    },
    Contest {
        extension: "for",
        quiet: true,
        candidates: &[
            (
                "FORTRAN Legacy",
                &["c ", "C ", "* ", "subroutine ", "SUBROUTINE ", "program ", "integer "],
            ),
            ("Forth", &[": ", "\\ ", "( "]),
        ],
    },
    Contest {
        extension: "shader",
        quiet: true,
        candidates: &[
            ("ShaderLab", &["Shader ", "SubShader", "Properties", "Pass", "CGPROGRAM"]),
            ("GLSL", &["#version", "precision ", "uniform ", "varying ", "void main"]),
        ],
    },
    Contest {
        extension: "nb",
        quiet: true,
        candidates: &[("Wolfram", &["(*", "Notebook["]), ("Plain Text", &[])],
    },
    Contest {
        extension: "ml",
        quiet: true,
        candidates: &[
            ("OCaml", &["let ", "open ", "module ", "type "]),
            ("Standard ML (SML)", &["fun ", "structure ", "signature ", "val ", "datatype "]),
        ],
    },
    Contest {
        extension: "x",
        quiet: true,
        candidates: &[
            ("Alex", &["%wrapper", "$", "@", ":-", "tokens :-"]),
            ("LD Script", &["SECTIONS", "OUTPUT_", "ENTRY(", "MEMORY", "PROVIDE"]),
        ],
    },
    Contest {
        extension: "cs",
        quiet: true,
        candidates: &[
            ("C#", &["using ", "namespace ", "//", "public ", "class ", "{"]),
            ("Smalltalk", &["!", "\""]),
        ],
    },
    Contest {
        extension: "spec",
        quiet: true,
        candidates: &[
            ("RPM Specfile", &["Name:", "Version:", "%"]),
            ("Python", &["a = Analysis", "import ", "exe = EXE", "pyz = PYZ"]),
            ("Ruby", &["Gem::", "require ", "describe "]),
        ],
    },
    Contest {
        extension: "cfg",
        quiet: true,
        candidates: &[("Forge Config", &["B:", "I:", "S:", "D:"]), ("INI", &["["])],
    },
    Contest {
        extension: "rpy",
        quiet: true,
        candidates: &[
            ("Ren'Py", &["label ", "define ", "init ", "scene ", "show ", "screen ", "$ "]),
            ("Python", &["import ", "from ", "def ", "class "]),
        ],
    },
];

/// Decides between the languages that share `extension`; `claimed` holds it by default.
pub(super) fn settle(
    registry: &Registry,
    extension: &str,
    claimed: Language,
    text: &[u8],
) -> Detection {
    let is_xml = text.starts_with(b"<?xml");
    if is_xml && !claimed.definition().syntax.iter().any(|token| token.open.starts_with('<')) {
        return registry.named("XML").unwrap_or(claimed).into();
    }
    let Some(contest) = CONTESTS.iter().find(|contest| contest.extension == extension) else {
        return claimed.into();
    };
    // A definition of the caller's own took the extension over.
    if !contest.candidates.iter().any(|(name, _)| *name == claimed.name()) {
        return claimed.into();
    }
    let interpreter = shebang::interpreter(text);
    let run_by = interpreter.and_then(|name| registry.interpreters.get(name)).copied();
    let is_candidate =
        |of: &Language| contest.candidates.iter().any(|(name, _)| *name == of.name());
    if let Some(language) = run_by.filter(is_candidate) {
        return language.into();
    }
    // What each candidate's lines start with, and how much that says.
    let telling = |name| TELLING.iter().filter(move |(of, _)| *of == name).map(|(_, s)| (*s, 1000));
    let starts = contest.candidates.iter().map(|(name, starts)| {
        telling(*name).chain(starts.iter().map(|start| (*start, 1))).collect::<Vec<_>>()
    });
    let starts: Vec<_> = starts.collect();
    let mut first = [false; 256];
    for (start, _) in starts.iter().flatten() {
        first[usize::from(start.as_bytes()[0])] = true;
    }
    let mut scores = vec![0u32; starts.len()];
    let text = &text[..text.len().min(WINDOW)];
    let newlines = memchr::memchr_iter(b'\n', text).map(|at| at + 1);
    for from in std::iter::once(0).chain(newlines) {
        let line = text[from..].trim_ascii_start();
        let Some(&byte) = line.first().filter(|&&byte| first[usize::from(byte)]) else { continue };
        for (starts, score) in starts.iter().zip(&mut scores) {
            let mut starts = starts.iter().filter(|(start, _)| start.as_bytes()[0] == byte);
            *score +=
                starts.find(|(s, _)| line.starts_with(s.as_bytes())).map_or(0, |found| found.1);
        }
    }
    let best = scores.iter().copied().max().unwrap_or(0);
    if let (0, Some(language)) = (best, run_by) {
        return language.into();
    }
    let named = |at: usize| registry.named(contest.candidates[at].0);
    let leaders = (0..scores.len()).filter(|&at| scores[at] == best);
    let leaders: Vec<_> = leaders.filter_map(named).collect();
    let language = leaders.first().copied().unwrap_or(claimed);
    let settled = leaders.len() < 2 || (contest.quiet && best == 0);
    Detection { language, candidates: if settled { Vec::new() } else { leaders } }
}

#[cfg(test)]
pub(super) fn candidates() -> impl Iterator<Item = &'static str> {
    CONTESTS.iter().flat_map(|contest| contest.candidates).map(|(name, _)| *name)
}
