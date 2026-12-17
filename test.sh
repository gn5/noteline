#!/bin/bash
# Every test of the workspace, the same as `cargo test --workspace`, but the test programs side by side (cargo runs them one
# after another): ~14 s instead of ~36. A program that fails is run again alone before it counts: one that measures time can
# fail on a busy Mac; one that then passes is named, not hidden.
#   ./test.sh            all of them, 4 programs at once (JOBS=10 ./test.sh: ten)
#   ./test.sh -p noteline-core        what comes after goes to cargo (a crate, --no-default-features …)
cd "$(dirname "$0")" || exit 1
root="$PWD"
# as .cargo/config.toml has it for what cargo runs: the tests never write into ~/Documents/Noteline
export NOTELINE_LIBRARY="$root/target/test-songs/default"

# one program (line $2 of the list in $3), in its crate's folder as cargo runs it; its output in $3/$2.log
if [ "$1" = --one ]; then
    IFS=$'\t' read -r manifest exe < <(sed -n "$2p" "$3/list")
    cd "$(dirname "$manifest")" || exit 1
    export CARGO_MANIFEST_DIR="$PWD"
    "$exe" > "$3/$2.log" 2>&1 || echo "$2" >> "$3/failed"
    exit 0
fi

out=$(mktemp -d) || exit 1
trap 'rm -rf "$out"' EXIT
what=("$@"); [ $# -eq 0 ] && what=(--workspace)
cargo test -q "${what[@]}" --no-run --message-format=json-render-diagnostics > "$out/json" || exit 1
# the test programs: where their crate is, the program
sed -nE '/"test":true/s/.*"manifest_path":"([^"]*)".*"executable":"([^"]*)".*/\1'$'\t''\2/p' "$out/json" > "$out/list"
n=$(wc -l < "$out/list" | tr -d ' ')
[ "$n" -gt 0 ] || { echo "no test programs found"; exit 1; }
seq "$n" | xargs -P "${JOBS:-4}" -n 1 -I{} "$root/test.sh" --one {} "$out" || { echo "stopped"; exit 1; }

bad=0
if [ -f "$out/failed" ]; then
    mv "$out/failed" "$out/again"
    for i in $(sort -n "$out/again"); do
        cp "$out/$i.log" "$out/$i.first"
        "$root/test.sh" --one "$i" "$out"
        name=$(sed -n "${i}p" "$out/list" | sed -E 's/.*\/([a-z0-9_]+)-[0-9a-f]+$/\1/')
        if [ -f "$out/failed" ]; then
            rm "$out/failed"; bad=$((bad + 1))
            echo "==== $name FAILED"; cat "$out/$i.log"
        else
            echo "==== $name failed beside the others, passed alone:"; grep -E "FAILED|panicked" -A2 "$out/$i.first"
        fi
    done
fi
# the examples in the doc comments (none so far): cargo's own run (a crate without a library has none, which cargo calls an error)
if ! cargo test -q "${what[@]}" --doc > "$out/doc" 2>&1 && ! grep -q "no library targets found" "$out/doc"; then
    bad=$((bad + 1)); echo "==== doc examples FAILED"; cat "$out/doc"
fi

passed=$(cat "$out"/[0-9]*.log | sed -nE 's/^test result: .* ([0-9]+) passed.*/\1/p' | paste -sd+ - | bc)
if [ "$bad" -gt 0 ]; then echo "$passed tests passed, $bad of $n test programs failed"; exit 1; fi
echo "all $passed tests passed ($n test programs)"
