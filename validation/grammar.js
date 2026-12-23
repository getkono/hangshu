// Reads `path<TAB>scope` lines, and prints each path with a mark for every line, as TextMate grammars
// have it: `c`ode, `#` comment, `d`ocstring, `.` blank, `?` unknown.
const fs = require("fs");
const path = require("path");
const { Worker, isMainThread, workerData, parentPort } = require("worker_threads");
const { Registry, INITIAL, parseRawGrammar } = require("vscode-textmate");
const oniguruma = require("vscode-oniguruma");

const WORKERS = 6;

function mark(grammar, line, stack) {
  const { tokens, ruleStack, stoppedEarly } = grammar.tokenizeLine(line, stack, 2000);
  if (!line.trim()) return [".", ruleStack];
  if (stoppedEarly) return ["?", ruleStack];
  const marks = new Set();
  for (const { startIndex, endIndex, scopes } of tokens) {
    if (!line.slice(startIndex, endIndex).trim()) continue;
    const has = (pattern) => scopes.some((scope) => pattern.test(scope) && !/preprocessor|directive/.test(scope));
    marks.add(has(/^comment(\.|$)/) ? "#" : has(/docstring|string.*documentation/) ? "d" : "c");
  }
  return [["c", "d"].find((kind) => marks.has(kind)) ?? "#", ruleStack];
}

function read(grammar, file) {
  const bytes = fs.readFileSync(file);
  let text = bytes.toString("utf8");
  if (text.includes("\ufffd")) text = bytes.toString("latin1");
  if (/\r(?!\n)/.test(text)) return "";
  const lines = text.split(/\r?\n/);
  if (lines.at(-1) === "") lines.pop();
  let stack = INITIAL;
  return lines.map((line) => {
    let kind;
    [kind, stack] = mark(grammar, line, stack);
    return kind;
  }).join("");
}

async function work({ rows, grammars }) {
  const wasm = fs.readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm"));
  await oniguruma.loadWASM(wasm.buffer);
  const registry = new Registry({
    onigLib: Promise.resolve({
      createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
      createOnigString: (text) => new oniguruma.OnigString(text),
    }),
    loadGrammar: async (scope) => {
      const file = path.join(grammars, scope + ".json");
      return fs.existsSync(file) ? parseRawGrammar(fs.readFileSync(file, "utf8"), file) : null;
    },
  });
  for (const row of rows) {
    const [file, scope] = row.split("\t");
    let kinds = "";
    try {
      const grammar = await registry.loadGrammar(scope);
      if (grammar) kinds = read(grammar, file);
    } catch {} // A grammar oniguruma rejects reads nothing.
    parentPort.postMessage(`${file}\t${kinds}\n`);
  }
}

if (isMainThread) {
  const rows = fs.readFileSync(0, "utf8").split("\n").filter(Boolean);
  for (let at = 0; at < WORKERS; at++) {
    const mine = rows.filter((_, index) => index % WORKERS === at);
    const worker = new Worker(__filename, { workerData: { rows: mine, grammars: process.argv[2] } });
    worker.on("message", (line) => process.stdout.write(line));
  }
} else {
  work(workerData);
}
