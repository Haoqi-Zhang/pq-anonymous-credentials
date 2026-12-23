#!/usr/bin/env bash
# Run the Empty show and Expiry show benches from a built zkcreds-rs tree.
# Usage: ./run.sh <source tree> <result name> <default|N threads>
# Output: results/<result name>/{criterion/,proof_sizes.csv,log.txt,run_info.txt}
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
src=$(cd "$1" && pwd); name=$2; threads=$3
bin=$(ls -t "$src"/target/release/deps/bench-* | grep -v '\.' | head -1)
out="$here/results/$name"
[ -e "$out" ] && { echo "results/$name exists"; exit 1; }
mkdir -p "$out"; cd "$out"
filter='^(Empty|Expiry) show: '
[ "$threads" = default ] || export RAYON_NUM_THREADS=$threads
export CRITERION_HOME="$out/criterion"

"$bin" --bench "$filter" > log.txt 2>&1 &
pid=$!
last="criterion/Expiry show_ verifying linkage/report/index.html"
max=0
# Stop after the last selected bench.
while kill -0 $pid 2>/dev/null; do
    t=$(awk '/^Threads/{print $2}' /proc/$pid/status 2>/dev/null || true)
    [ "${t:-0}" -gt "$max" ] && max=$t
    if [ -e "$last" ]; then
        sleep 1
        kill $pid; break
    fi
    sleep 0.5
done
wait $pid || true
{
    echo "RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-unset}"
    echo "max OS threads=$max"
} > run_info.txt
[ -e "$last" ] || { echo "bench ended early, see results/$name/log.txt"; exit 1; }
cat run_info.txt
