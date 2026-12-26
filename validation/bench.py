"""Times hangshu against tokei and mezura on pinned trees; arguments are other builds of hangshu to add."""

import ctypes
import json
import os
import pathlib
import re
import shutil
import statistics
import struct
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
CORPUS = HERE / "corpus/bench"
HANGSHU = str(HERE.parent / "target/release/hangshu")
RUNS = 15
TREES = {  # Repository, commit, and the directories wanted if not all.
    "tree-tui": ("getkono/tree-tui", "9b4a620b0ddbb4a20d76a4188d3589aec32d81f4", []),
    "tokio": ("tokio-rs/tokio", "556820ff84030b37e74e11b86b7733f5795770ea", []),
    "cpython": ("python/cpython", "ebf955df7a89ed0c7968f79faec1de49f61ed7cb", []),
    "linux": ("torvalds/linux", "e5f0a698b34ed76002dc5cff3804a61c80233a7a", ["fs", "net", "sound", "kernel"]),
}
RIVALS = {"tokei": "15.0.0", "mezura": "3.5.0"}
# mezura leaves these out unless told.
EVERYTHING = ["--count-generated", "--count-minified", "--count-not-code"]
CONSTRUCTS = {
    "blank": ("c", "\n"),
    "plain": ("c", "    value = other + 1;\n"),
    "comment": ("c", "    // a line of words\n"),
    "block comment": ("c", "/*\n * words\n * and more words\n */\n"),
    "string": ("c", '    call("a string", 1);\n'),
    "plain, Python": ("py", "    value = other(a, b[1]) + 1\n"),
    "strings, Python": ("py", "    x = 'a' + 'b'\n"),
    "test, Rust": ("rs", "#[test]\nfn a() {\n    assert(b(c));\n}\n"),
    "prose": ("rst", "words in a paragraph\n"),
    "tag": ("xml", '<a href="b">c</a>\n'),
}


def git(tree, *command):
    subprocess.run(["git", "-C", tree, *command], check=True)


def fetch():
    CORPUS.mkdir(parents=True, exist_ok=True)
    for name, (repository, commit, directories) in TREES.items():
        tree = CORPUS / name
        if (tree / ".git/fetched").exists():
            continue
        shutil.rmtree(tree, ignore_errors=True)
        subprocess.run(["git", "init", "-q", tree], check=True)
        if directories:
            git(tree, "sparse-checkout", "set", *directories)
        url = f"https://github.com/{repository}"
        git(tree, "remote", "add", "origin", url)
        git(tree, "fetch", "-q", "--depth=1", "--filter=blob:none", "origin", commit)
        git(tree, "-c", "advice.detachedHead=false", "checkout", "-q", "FETCH_HEAD")
        (tree / ".git/fetched").touch()
    same = CORPUS / "same work"  # Only what all three count.
    if not (same / ".git").exists():
        for path in (CORPUS / "cpython").rglob("*"):
            if path.suffix in {".py", ".c", ".h"} and path.is_file():
                to = same / path.relative_to(CORPUS / "cpython")
                to.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(path, to)
        subprocess.run(["git", "init", "-q", same], check=True)
    for name, version in RIVALS.items():
        if not (CORPUS / "bin" / name).exists():
            subprocess.run(["cargo", "install", "-q", "--locked", "--root", CORPUS, f"{name}@{version}"], check=True)


def instruction_counter():
    """Counts what children run in user space, or None where the system does not allow it."""
    number = {"x86_64": 298, "aarch64": 241}.get(os.uname().machine)
    if sys.platform != "linux" or number is None:
        return None
    disabled, inherit, no_kernel, no_hypervisor, on_exec = 1, 1 << 1, 1 << 5, 1 << 6, 1 << 12
    flags = disabled | inherit | no_kernel | no_hypervisor | on_exec
    attributes = struct.pack("IIQQQQQ", 0, 128, 1, 0, 0, 0, flags).ljust(128, b"\0")
    counter = ctypes.CDLL(None, use_errno=True).syscall(number, attributes, 0, -1, -1, 0)
    return counter if counter >= 0 else None


def measure(command):
    """Milliseconds elapsed and of CPU, millions of instructions, and page faults that read the disk."""
    counter = instruction_counter()
    start = time.perf_counter()
    child = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    _, _, usage = os.wait4(child.pid, 0)
    elapsed = time.perf_counter() - start
    ran = 0
    if counter is not None:
        ran = struct.unpack("Q", os.read(counter, 8))[0] / 1e6
        os.close(counter)
    return elapsed * 1e3, (usage.ru_utime + usage.ru_stime) * 1e3, ran, usage.ru_majflt


def memory(command):
    """Megabytes at most. A child starts at the size of its parent, so that is a smaller Python than this."""
    parent = "import os, sys; c = sys.argv[1:]; o = os.open(os.devnull, 1); p = os.fork()\nif not p: os.dup2(o, 1); os.dup2(o, 2); os.execvp(c[0], c)\nprint(os.wait4(p, 0)[2].ru_maxrss)"
    run = [sys.executable, "-I", "-S", "-c", parent, *command]
    sizes = [int(subprocess.run(run, capture_output=True, check=True).stdout) for _ in range(5)]
    return statistics.median(sizes) / (1 << 20 if sys.platform == "darwin" else 1 << 10)


def counted(command):
    if "mezura" in command[0]:
        text = subprocess.run([*command, "--output", "json"], capture_output=True, check=True).stdout
        total = json.loads(text)["total"]
        return total["files"], total["lines"]
    text = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    files, lines = re.search(r"^ *Total +(\d+) +(\d+)", text, re.MULTILINE).groups()
    return int(files), int(lines)


def compare(builds):
    tools = {"hangshu": [HANGSHU], **{build: [build] for build in builds}}
    tools["tokei"] = [str(CORPUS / "bin/tokei"), "-C"]
    tools["mezura"] = [str(CORPUS / "bin/mezura"), *EVERYTHING]
    floor = memory(["true"]) + 1
    for tree in [*TREES, "same work"]:
        commands = {name: [tool[0], str(CORPUS / tree), *tool[1:]] for name, tool in tools.items()}
        results = {name: [] for name in commands}
        for turn in range(RUNS + 1):
            order = list(commands)
            for name in order[turn % len(order) :] + order[: turn % len(order)]:
                results[name].append(measure(commands[name]))
        print(f"\n| {tree} | Files | Lines | Elapsed, ms | median | CPU, ms | Memory, MB | Instructions, M |")
        print("| --- " + "| ---: " * 7 + "|")
        for name, runs in results.items():
            elapsed, cpu, ran, faults = zip(*runs[1:])
            files, lines = counted(commands[name])
            size = memory(commands[name])
            size = f"{size:.1f}" if size > floor else f"< {floor:.0f}"
            cold = " (read from disk)" if statistics.median(faults) > 0 else ""
            print(
                f"| {name}{cold} | {files:,} | {lines:,} | {min(elapsed):.1f} | {statistics.median(elapsed):.1f} "
                f"| {min(cpu):.0f} | {size} | {min(ran):,.0f} |"
            )


def price(builds):
    tools = [HANGSHU, *builds]
    print("\n| Instructions per line | " + " | ".join(["hangshu", *builds]) + " |")
    print("| --- " + "| ---: " * len(tools) + "|")
    with tempfile.TemporaryDirectory() as directory:
        for name, (extension, text) in CONSTRUCTS.items():
            costs = []
            lines = 40_000
            for tool in tools:
                ran = []
                for size in [0, lines]:
                    file = pathlib.Path(directory, f"a.{extension}")
                    file.write_text(text * (size // text.count("\n")))
                    ran.append(min(measure([tool, str(file)])[2] for _ in range(3)))
                costs.append(f"{(ran[1] - ran[0]) * 1e6 / lines:.0f}")
            print(f"| {name} | " + " | ".join(costs) + " |")


fetch()
compare(sys.argv[1:])
if measure(["true"])[2] == 0:
    print("\nNo instructions: this system does not let them be counted.")
else:
    price(sys.argv[1:])
