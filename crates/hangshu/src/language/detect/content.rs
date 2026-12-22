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

const CONTESTS: &[Contest] = &[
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
            ("Mercury", &[":- "]),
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
            ("Pascal", &["{$", "procedure ", "unit "]),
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
];

/// Decides between the languages that share `extension`; `claimed` holds it by default.
pub(super) fn settle(
    registry: &Registry,
    extension: &str,
    claimed: Language,
    text: &[u8],
) -> Detection {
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
    let mut first = [false; 256];
    for start in contest.candidates.iter().flat_map(|(_, starts)| *starts) {
        first[usize::from(start.as_bytes()[0])] = true;
    }
    let mut scores = vec![0u32; contest.candidates.len()];
    let text = &text[..text.len().min(WINDOW)];
    let newlines = memchr::memchr_iter(b'\n', text).map(|at| at + 1);
    for from in std::iter::once(0).chain(newlines) {
        let line = text[from..].trim_ascii_start();
        if !line.first().is_some_and(|&byte| first[usize::from(byte)]) {
            continue;
        }
        // Compared in place, as few match past the first byte or two.
        let starts_line = |start: &&str| {
            start.len() <= line.len() && start.bytes().zip(line).all(|(a, &b)| a == b)
        };
        for ((_, starts), score) in contest.candidates.iter().zip(&mut scores) {
            *score += u32::from(starts.iter().any(starts_line));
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
