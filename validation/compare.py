"""Compares hangshu with other readers of the same files, and writes what differs to results/."""

import collections
import json
import os
import pathlib
import re
import signal
import subprocess
import sys
import tomllib
from concurrent.futures import ProcessPoolExecutor

import yaml
from pygments.lexers import get_all_lexers, get_lexer_by_name
from pygments.token import Token

HERE = pathlib.Path(__file__).resolve().parent
RESULTS = HERE / "results"
READER = [HERE.parent / "target/release/validation"]
NAMES = tomllib.loads((HERE / "names.toml").read_text())
WORKERS = 6
SECONDS = 60  # That one file may take a lexer.


def run(command, text=""):
    return subprocess.run(command, input=text.encode(), stdout=subprocess.PIPE, check=True).stdout.decode()


def norm(name):
    return re.sub(r"[^a-z0-9+#*]", "", name.lower())


OURS = run(READER + ["languages"]).splitlines()
BY_NORM = {norm(name): name for name in OURS}
LINGUIST = yaml.safe_load(open("linguist/lib/linguist/languages.yml"))
LEXERS = {}
for full, short, _, _ in get_all_lexers():
    for alias in [full, *short]:
        LEXERS.setdefault(norm(alias), short[0] if short else None)


def ours(name, aliases=()):
    """hangshu's name for a language that Linguist or Pygments calls `name`."""
    if name in NAMES["linguist"]:
        return NAMES["linguist"][name] or None
    return next((BY_NORM[norm(each)] for each in [name, *aliases] if norm(each) in BY_NORM), None)


def lexer(language):
    return NAMES["pygments"].get(language, LEXERS.get(norm(language))) or None


def corpus():
    """Every file as (path, the language it is labelled as, hangshu's name for that, its grammar)."""
    scopes = {}
    for name, info in LINGUIST.items():
        language, scope = ours(name, info.get("aliases", [])), info["tm_scope"]
        if language and scope != "none" and (language not in scopes or norm(language) == norm(name)):
            scopes[language] = scope
    scopes |= NAMES["scopes"]
    for label in sorted(os.listdir("linguist/samples")):
        info = LINGUIST.get(label, {})
        language, scope = ours(label, info.get("aliases", [])), info.get("tm_scope", "none")
        for path in files(f"linguist/samples/{label}"):
            yield path, label, language, scope if scope != "none" else scopes.get(language)
    by_lexer = {lexer(language): language for language in reversed(OURS)}
    for label in sorted(next(os.walk("pygments/tests/examplefiles"))[1]):
        language = ours(label) or by_lexer.get(label)
        for path in files(f"pygments/tests/examplefiles/{label}"):
            if not path.endswith(".output"):
                yield path, label, language, scopes.get(language)
    for path in files("tokei/tests/data"):
        yield path, None, "?", None


def files(root):
    return sorted(os.path.join(at, name) for at, _, names in os.walk(root) for name in names)


def read_with_pygments(job):
    """A mark for every line, or nothing where the lexer cannot be held to the lines of the file."""
    path, name = job
    raw = pathlib.Path(path).read_bytes()
    try:
        text = raw.decode()
    except UnicodeDecodeError:
        text = raw.decode("latin1")
    text = text.replace("\r\n", "\n")
    signal.signal(signal.SIGALRM, lambda *_: (_ for _ in ()).throw(TimeoutError()))
    signal.alarm(SECONDS)
    try:
        tokens = list(get_lexer_by_name(name, stripnl=False, ensurenl=False).get_tokens(text))
    except Exception:
        return ""
    finally:
        signal.alarm(0)
    if "\r" in text or "".join(value for _, value in tokens) != text:
        return ""
    lines = [set()]
    for token, value in tokens:
        if token in Token.Error:
            mark = "?"
        elif token in Token.Comment and token not in Token.Comment.Preproc and token not in Token.Comment.PreprocFile:
            mark = "#"
        else:
            mark = "d" if token in Token.String.Doc else "c"
        for at, part in enumerate(value.split("\n")):
            if at:
                lines.append(set())
            if part.strip():
                lines[-1].add(mark)
    if text.endswith("\n") or not text:
        lines.pop()
    return "".join("." if not marks else next(mark for mark in "?cd#" if mark in marks) for marks in lines)


def read_with_grammars(jobs):
    rows = "".join(f"{path}\t{scope}\n" for path, scope in jobs)
    return dict(row.split("\t") for row in run(["node", HERE / "grammar.js", "grammars"], rows).splitlines())


def read_with_tokei():
    """The code, comments and blanks of each file, as its totals are all tokei gives."""

    def total(stats):
        counts = [stats["code"], stats["comments"], stats["blanks"]]
        for blob in stats["blobs"].values():
            counts = [a + b for a, b in zip(counts, total(blob))]
        return counts

    roots = ["linguist/samples", "pygments/tests/examplefiles", "tokei/tests/data"]
    found = json.loads(run(["bin/tokei", "-f", "-o", "json", "--no-ignore", "--hidden", *roots]))
    reports = [report for name, of in found.items() if name != "Total" for report in of["reports"]]
    return {report["name"].removeprefix("./"): total(report["stats"]) for report in reports}


def differ(kinds, other):
    # Whether a docstring is a comment is a choice, not a fact.
    lines = enumerate(zip(kinds, other))
    return {(at, b) for at, (a, b) in lines if a != b and b != "?" and not (b == "d" and a in "c#")}


def compare_lines(rows, pygments, grammars, tokei):
    """Two readers must agree against hangshu to contest a line; where there is one, it is enough."""
    languages = {name: collections.Counter() for name in OURS}
    contested = []
    for path, _, _, language, kinds, region, _ in rows:
        if not kinds:
            continue
        tally = languages[language]
        lines = {"pygments": pygments.get(path, ""), "grammar": grammars.get(path, "")}
        lines = {name: marks for name, marks in lines.items() if len(marks) == len(kinds)}
        against = [differ(kinds, marks) for marks in lines.values()]
        found = sorted(at + 1 for at, _ in set.intersection(*against)) if against else []
        tally["files"] += 1
        tally["lines"] += len(kinds) if lines else 0
        tally["contested"] += len(found)
        for name in lines:
            tally[name] += 1
        if path in tokei:
            tally["tokei"] += 1
            tally["tokei differs"] += [region.count(kind) for kind in "c#."] != tokei[path]
        if found:
            contested.append((language, path, found[0], len(found), NAMES["reviewed"].get(language, "")))
    columns = ["files", "lines", "contested", "pygments", "grammar", "tokei", "tokei differs"]
    write("languages", ["language", *columns], [(name, *(of[key] for key in columns)) for name, of in languages.items()])
    write("contested", ["language", "file", "first line", "lines", "why"], contested)
    return contested


def compare_detection(rows):
    found, tally = [], collections.Counter()
    for path, label, language, *_, in rows:
        detected = DETECTED[path]
        if not label:
            continue
        corpus = path.split("/")[0]
        if not language:
            kind = "unknown, taken for another" if detected else "unknown, left alone"
        elif detected == language or detected in NAMES["within"].get(language, []):
            kind = "right"
        else:
            kind = "wrong" if detected else "missed"
        tally[corpus, kind] += 1
        if kind not in ("right", "unknown, left alone"):
            found.append((kind, label, detected, path))
    write("detection", ["result", "label", "detected", "file"], sorted(found))
    return tally


def compare_generated():
    """Linguist's own tests of which files are generated."""
    source = pathlib.Path("linguist/test/test_generated.rb").read_text()
    call = r'generated_(fixture|sample)_(?:without_)?loading_data\("([^"]+)"(, true)?\)'
    roots = {"fixture": "linguist/test/fixtures/", "sample": "linguist/samples/"}
    wanted = {roots[kind] + name: not negated for kind, name, negated in re.findall(call, source)}
    wanted = {path: is_generated for path, is_generated in wanted.items() if os.path.isfile(path)}
    rows = [row.split("\t") for row in run(READER, "".join(f"{path}\t?\n" for path in wanted)).splitlines()]
    wrong = [("missed" if wanted[row[0]] else "wrong", row[0]) for row in rows if (row[5] == "true") != wanted[row[0]]]
    write("generated", ["result", "file"], sorted(wrong))
    return len(wanted), len(wrong)


def write(name, header, rows):
    lines = ["\t".join(map(str, row)) for row in [header, *rows]]
    (RESULTS / f"{name}.tsv").write_text("\n".join(lines) + "\n")


DETECTED = {}


def main():
    entries = list(corpus())
    asked = "".join(f"{path}\t{language or '?'}\n" for path, _, language, _ in entries)
    rows, jobs, scoped = [], [], []
    for (path, label, wanted, scope), row in zip(entries, run(READER, asked).splitlines(), strict=True):
        _, DETECTED[path], language, kinds, region, generated = row.split("\t")
        if not wanted:
            language, kinds = "", ""
        rows.append((path, label, wanted, language, kinds, region, generated))
        if language and lexer(language):
            jobs.append((path, lexer(language)))
        if language and scope:
            scoped.append((path, scope))
    with ProcessPoolExecutor(WORKERS) as pool:
        others = [pool.submit(read_with_grammars, scoped), pool.submit(read_with_tokei)]
        pygments = dict(zip([path for path, _ in jobs], pool.map(read_with_pygments, jobs, chunksize=8)))
        grammars, tokei = (other.result() for other in others)
    contested = compare_lines(rows, pygments, grammars, tokei)
    detection = compare_detection(rows)
    summary = [(corpus, kind, count) for (corpus, kind), count in sorted(detection.items())]
    files, wrong = compare_generated()
    summary += [("linguist", "generated, right", files - wrong), ("linguist", "generated, wrong", wrong)]
    write("summary", ["corpus", "result", "files"], summary)
    unreviewed = sorted({language for language, *_, why in contested if not why})
    if unreviewed:
        sys.exit(f"No reason in names.toml for what differs in: {', '.join(unreviewed)}")


if __name__ == "__main__":
    main()
