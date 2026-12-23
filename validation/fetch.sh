#!/usr/bin/env bash
# Fetches what hangshu is compared with, at fixed versions, into target/validation.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
to=$here/../target/validation
mkdir -p "$to" && cd "$to"

clone() { # name, repository, commit
  [ "$(git -C "$1" rev-parse HEAD 2>/dev/null)" = "$3" ] && return
  git init -q "$1"
  git -C "$1" fetch -q --depth 1 "https://github.com/$2" "$3"
  git -C "$1" checkout -q FETCH_HEAD
}
clone linguist github-linguist/linguist ebda35ed17a8c60935e25f0a9845507b1417e479
clone pygments pygments/pygments 64507438bea2cfa7407900a05c14b18310549f2e
clone tokei XAMPPRocky/tokei c14f744716272fadeb27a74443cdffa0af35f82f

if [ ! -d grammars ]; then
  curl -fsSLo grammars.tar.gz \
    https://github.com/github-linguist/linguist/releases/download/v9.8.2/linguist-grammars.tar.gz
  echo "e02d7fef480ae06538b6403958697305620aadf379cb180d0e290fddb9bf3f4c  grammars.tar.gz" | sha256sum -c --quiet
  mkdir grammars.new
  tar xzf grammars.tar.gz -C grammars.new --strip-components=1
  mv grammars.new grammars
fi

[ -x venv/bin/python ] || python3 -m venv venv
venv/bin/pip install -q --disable-pip-version-check -r "$here/requirements.txt"
npm ci --prefix "$here" --ignore-scripts --no-audit --no-fund --silent
[ -x bin/tokei ] || cargo install -q --locked --features json --root . tokei@15.0.0
