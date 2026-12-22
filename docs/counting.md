# Counting

A line of only whitespace is blank, wherever it is. Otherwise a line holding any code is code, and a
line holding only comments is a comment. So the three always add up to the lines in the file.

- Strings are code, docstrings are comments. A docstring is a string that is a whole statement.
- Rust's doc comments are comments, as is the prose of Markdown.
- Blanks inside comments and strings are also counted apart.
- Lines of an embedded language count for that language. Its opening and closing lines, such as
  `<script>`, count for the host.

In the library a `Rule` changes how lines count, without reading the files again.

## Files it cannot fully read

hangshu splits text into tokens and does not parse, so source that does not compile counts as usual.
What it cannot be sure of is counted anyway, and reported:

| Problem | Counted as |
| --- | --- |
| A string that never closes | A string to the end of the line, or of the file if it may span lines |
| A comment that never closes | A comment to the end of the file |
| An embedded block that never closes | A fence runs to the end of the file; any other is text |
| Bytes that are not UTF-8 or UTF-16 | Lines, from the bytes as they are |
| An extension several languages share, and no sign of which | The most common of them |

Binary files, unknown languages and unreadable files are listed as skipped, never counted as zero.

## Coming from tokei

| tokei | hangshu |
| --- | --- |
| `--sort KEY`, `--rsort KEY` | `--sort KEY`, and `--reverse` |
| `--output json` | `--format table`, `json`, `jsonl` or `csv` |
| `--streaming json` | `--format jsonl` |
| `--input FILE` | `jq` |
| `--verbose` | `--issues` |
| `--num-format`, `--columns` | plain digits, as wide as they need |
