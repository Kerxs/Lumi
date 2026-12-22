#!/bin/sh
# CI (Linux and macOS jobs): `lumi --cli` runs a whole course against the mock 超星 (debug build: the test
# origin works only there).
#   sh packaging/linux/ci_cli_mock.sh <debug xxt-desktop> <mock_server> <work folder>
set -eu
LUMI=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
MOCK=$2
W=$3
rm -rf "$W"
mkdir -p "$W"
export XXTPLUS_TELEMETRY_URL=off XXTPLUS_HOTFIX=off XXTPLUS_NO_KEYRING=1
fifo="$W/mock.in"
mkfifo "$fifo"
"$MOCK" < "$fifo" > "$W/mock.txt" &
exec 3> "$fifo"
i=0
until grep -q PORT "$W/mock.txt" || [ "$i" -gt 50 ]; do sleep 0.2; i=$((i + 1)); done
export XXTPLUS_TEST_ORIGIN="http://127.0.0.1:$(sed -n 's/PORT //p' "$W/mock.txt")"
D="$W/data"
"$LUMI" --cli --data "$D" set common.use_cookies true
printf '_uid=42;fid=1024;UID=42' > "$D/cookies.txt"
"$LUMI" --cli --data "$D" set common.auto_homework false
"$LUMI" --cli --data "$D" set common.watch_activities false
"$LUMI" --cli --data "$D" courses | tee "$W/courses.txt"
grep -q "测试课程" "$W/courses.txt"
code=0
perl -e 'alarm 300; exec @ARGV' "$LUMI" --cli --data "$D" run --yes > "$W/run.txt" 2>&1 || code=$?
exec 3>&-
cat "$W/run.txt"
[ "$code" = 0 ] || { echo "FAILED: run exit code $code" >&2; exit 1; }
grep -q "完成情况：测试课程 2/2 章（共 100%）" "$W/run.txt"
echo "cli run ok"
