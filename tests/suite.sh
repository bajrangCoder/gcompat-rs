#!/bin/sh
# Runs in a test container: every test binary of one directory, eight at a time.
# Prints "name PASS", "name SKIP why" or "name FAIL why".
dir=$1 want=${2:-}
logs=$(mktemp -d)
one() {
	timeout 20 "$1" >"$logs/$2.log" 2>&1 </dev/null
	r=$?
	why=$(grep -v '^$' "$logs/$2.log" | head -1 | sed 's|^Error relocating [^:]*: |missing |' | cut -c1-110)
	case $r in
	0) echo PASS ;;
	77) echo "SKIP $why" ;;
	124) echo "FAIL timeout $why" ;;
	*) echo "FAIL $r $why" ;;
	esac >"$logs/$2"
}
n=0
for t in "$dir"/*; do
	name=${t##*/}
	[ -z "$want" ] || [ "$want" = "$name" ] || continue
	one "$t" "$name" &
	n=$((n + 1))
	[ $((n % 8)) -eq 0 ] && wait
done
wait
for t in "$dir"/*; do
	[ -f "$logs/${t##*/}" ] && echo "${t##*/} $(cat "$logs/${t##*/}")"
done
rm -rf "$logs"
