#!/usr/bin/env bash
# Repository hygiene, run by the "Repo checks" job of the PR checks (and
# runnable locally from anywhere in the repo):
#
#   .github/scripts/repo-checks.sh
#
# Fails when a commit carries something that should never be in git:
#   - a file .gitignore excludes but that was added anyway (git add -f):
#     a campaign from saves/, your homebrew/, exports/, dist/, build outputs
#   - a build output or binary (APK, .so, .exe, .dll, screenshots .bmp, archives)
#   - a file over 2 MB
#   - Windows line endings (CRLF) in a committed text file
#   - a build script that lost its executable bit
#   - leftover merge conflict markers
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

fail=0
problem() { printf '::error::%s\n' "$1"; fail=1; }
list() { sed 's/^/    /'; }

ignored="$(git ls-files -ci --exclude-standard)"
if [ -n "$ignored" ]; then
    problem "files that .gitignore excludes are committed (saves, homebrew, exports and build outputs stay on your machine):"
    printf '%s\n' "$ignored" | list
fi

binaries="$(git ls-files | grep -iE '\.(apk|aab|so|dll|exe|dylib|a|lib|jar|class|dex|bmp|zip|tar|gz|7z)$' || true)"
if [ -n "$binaries" ]; then
    problem "build outputs or binaries are committed:"
    printf '%s\n' "$binaries" | list
fi

big="$(git ls-files -z | xargs -0 -r stat -c '%s %n' -- 2>/dev/null | awk '$1 > 2*1024*1024 { printf "%.1f MB  %s\n", $1/1048576, substr($0, index($0, " ") + 1) }')"
if [ -n "$big" ]; then
    problem "files over 2 MB are committed (shrink pictures before adding them):"
    printf '%s\n' "$big" | list
fi

crlf="$(git ls-files --eol | awk '$1 == "i/crlf" { print $NF }')"
if [ -n "$crlf" ]; then
    problem "files committed with Windows line endings (CRLF); on Windows set 'git config core.autocrlf true' and re-add them:"
    printf '%s\n' "$crlf" | list
fi

not_exec="$(git ls-files -s -- '*.sh' | awk '$1 != "100755" { print $4 }')"
if [ -n "$not_exec" ]; then
    problem "shell scripts that lost their executable bit (git update-index --chmod=+x <file>):"
    printf '%s\n' "$not_exec" | list
fi

markers="$(git grep -nE '^(<<<<<<<|>>>>>>>)( |$)' -- . ':!*.png' ':!*.ttf' || true)"
if [ -n "$markers" ]; then
    problem "merge conflict markers left in:"
    printf '%s\n' "$markers" | list
fi

if [ "$fail" = 0 ]; then
    echo "repo checks: ok ($(git ls-files | wc -l) files)"
fi
exit "$fail"
