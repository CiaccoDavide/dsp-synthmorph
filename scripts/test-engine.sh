#!/usr/bin/env bash
# Run the tests a new engine can affect, or the whole suite if the change reaches
# shared code.
#
#   scripts/test-engine.sh <engine id> [log dir]
#
# A new engine can't change what another engine's own tests measure. So if every
# changed or new file (against HEAD) is one of the engine's own files, or one of the
# usual registration, preset, skin, demo and doc files, it runs:
#   - the engine's tests;
#   - the tests that loop over every engine (synth-core's lib, scope and modulation);
#   - the plugin, live and demos crates (ids, presets on every phrase, UI, README);
#   - both no_alloc tests.
# Anything else (part.rs, engine.rs, dsp/, another engine…) runs the full suite. Logs go
# to the log dir (default: a temp dir); it exits non-zero if any step fails.
set -o pipefail

id="${1:?usage: scripts/test-engine.sh <engine id> [log dir]}"
logs="${2:-$(mktemp -d)}"
mkdir -p "$logs"
cd "$(dirname "$0")/.."

allowed() {
  case "$1" in
    "crates/synth-core/src/engines/$id.rs" | "crates/synth-core/src/engines/${id}_"*.rs) return 0 ;;
    crates/synth-core/src/engines/mod.rs) return 0 ;;
    "crates/synth-core/tests/$id.rs" | crates/synth-core/tests/scope.rs | crates/synth-core/tests/perf.rs) return 0 ;;
    crates/plugin/src/presets.rs | crates/plugin/src/demo.rs | crates/plugin/src/ui/skins.rs | crates/plugin/src/ui/live.rs) return 0 ;;
    crates/demos/src/main.rs | scripts/manual_modules.py | scripts/test-engine.sh) return 0 ;;
    README.md | CHANGELOG.md | CLAUDE.md | docs/* | .claude/*) return 0 ;;
  esac
  return 1
}

shared=()
while IFS= read -r f; do
  [ -n "$f" ] && ! allowed "$f" && shared+=("$f")
done < <( (git diff --name-only HEAD; git ls-files --others --exclude-standard) | sort -u)

failed=0
step() {
  local name="$1"
  shift
  echo "== $name: $*"
  if "$@" >"$logs/$name.log" 2>&1; then
    echo "   ok ($(grep -c '^test result: ok' "$logs/$name.log") test binaries)"
  else
    echo "   FAILED, see $logs/$name.log"
    grep -E '^test .* FAILED|panicked at' "$logs/$name.log" | head -20
    failed=1
  fi
}

if [ ${#shared[@]} -eq 0 ]; then
  echo "Only $id's own and the usual files changed: running the tests it can affect."
  step core cargo test --release --no-fail-fast -p synth-core --lib --test "$id" --test scope --test modulation
  step crates cargo test --release --no-fail-fast -p synthmorph -p synthmorph_live -p synthmorph_demos
else
  echo "Shared code changed (${shared[*]}): running the full suite."
  step workspace cargo test --workspace --release --no-fail-fast
fi
# debug builds; an abort prints no "test result", so the exit code is what counts
step noalloc_core cargo test -p synth-core --test no_alloc
step noalloc_plugin cargo test -p synthmorph --test no_alloc
echo "logs: $logs"
exit $failed
