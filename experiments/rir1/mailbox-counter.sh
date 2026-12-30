#!/bin/sh
set -eu
js=$1
llvm=$2
forge=$3
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
ccflags="-std=c11 -Wall -Wextra -Werror -O2"
gcc $ccflags check-rir2-llvm.c -o "$d/check"
gcc $ccflags compile-rir2.c -lLLVM-19 -o "$d/compile"
g++ -std=c++17 -Wall -Wextra -Werror -O2 "$llvm/experiments/rir2.cpp" -o "$d/emit"
printf 'RIR2 64 02\na0001\nx0001\n' > "$d/expected"
node --jitless --input-type=module - "$js" > "$d/actor.rir" <<'JS'
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const root=process.argv[2];
const {compile_reversible_counter}=await import(pathToFileURL(resolve(root,'src/transpile-worker.mjs')));
process.stdout.write(compile_reversible_counter(readFileSync(resolve(root,'tests/reversible-counter.atto'),'utf8')).rir);
JS
cmp "$d/actor.rir" "$d/expected"
"$d/emit" < "$d/actor.rir" > "$d/step.ll"
"$d/check" "$d/expected" "$d/step.ll"
"$d/compile" "$d/step.ll" "$d/step.o"
flags="-O1 -g -no-pie -pthread -Wall -Wextra -Werror -fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all"
g++ -std=c++17 $flags -I "$llvm/src/main/cpp" mailbox-counter.cpp "$d/step.o" -o "$d/llvm"
g++ -std=c++20 $flags -DFORGE_MAILBOX -I "$forge" -I "$forge/include" mailbox-counter.cpp "$forge/runtime/actor.cpp" "$d/step.o" -o "$d/forge"
node --jitless mailbox-trace.mjs "$js" "$d/js.trace"
for target in llvm forge; do
  echo "$target mailbox"
  "$d/$target" "$d/$target.trace"
  cmp "$d/js.trace" "$d/$target.trace"
done
echo "PASS JS/LLVM/Forge identical states=2000000 per mailbox"
