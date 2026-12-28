# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1](https://github.com/getkono/hangshu/compare/v0.2.0...v0.2.1) - 2026-12-26

### Added

- colour the output on a terminal

## [0.2.0](https://github.com/getkono/hangshu/compare/v0.1.0...v0.2.0) - 2026-12-26

### Added

- count KDL
- recognise .c++m
- tell .C and .H from .c and .h
- [**breaking**] name the language of each file in CSV

### Faster

- size the read buffer to the file
- settle shared extensions with fewer comparisons
- dispatch simple tokens directly
- count runs of plain lines from the masks
- find Rust tests by their brackets

### Fixed

- count the line after a here-document's unclosed quote
- read container ignore files as ignore lists

## [0.1.0](https://github.com/getkono/hangshu/compare/v0.0.0...v0.1.0) - 2026-12-23

### Added

- let a flag stop a count
- count only the cells of a notebook, when asked
- publish tallies that add up across files, with generated as a role
- say which documentation is docstrings
- note what is misread in a language, and list the evidence for each
- mark minified files and files only tools write as generated
- recognise the names and extensions Linguist knows
- leave the public types room to grow
- inspect lines, split totals by role, count files from a root
- count whole trees in parallel
- count code, comments and blanks line by line
- add the hangshu command

### Faster

- read files in half the system calls
- allocate with mimalloc on musl

### Fixed

- read git attributes up to the repository's top, with macros and quoted patterns
- follow test modules through #[path], inline modules and src/bin
- read only regular files, so none can block or count twice
- read Raku's nested blocks and declarator comments as documentation
- end Raku's documentation where Raku does
- read comments and strings as independent readers do
- read Dart's raw strings and OCaml's tagged ones
- tell docstrings from other strings by bracket, not by the byte before
