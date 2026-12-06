#!/usr/bin/env bash
# Install, use and uninstall the Windows installer the way a user would (Git Bash on Windows):
#   scripts/smoke_installer.sh SETUP.exe
# The installer downloads ffmpeg itself. The render and the window then run with a PATH that holds
# only the Windows folders, so they must find the ffmpeg the installer put beside the app.
# ffmpeg must be on the PATH of this script only to make the test clip.
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
    echo "usage: scripts/smoke_installer.sh SETUP.exe" >&2
    exit 2
fi
setup="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
temp="$(mktemp -d)"
cleanup() { rm -rf "$temp"; }
trap cleanup EXIT
app="$temp/app"
log="$temp/setup.log"

fail() {
    echo "$1" >&2
    [[ -f "$log" ]] && tail -n 40 "$log" >&2
    exit 1
}

# Git Bash would otherwise read the /SWITCHES as paths and rewrite them.
MSYS_NO_PATHCONV=1 "$setup" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER \
    "/DIR=$(cygpath -w "$app")" "/LOG=$(cygpath -w "$log")" || fail "install step failed"
for file in vhs-phys.exe vhsphys.exe ffmpeg.exe ffprobe.exe ffmpeg-LICENSE.txt unins000.exe; do
    [[ -f "$app/$file" ]] || fail "install step failed: $file missing"
done

command -v ffmpeg >/dev/null 2>&1 || fail "clip step failed: ffmpeg not found"
(cd "$temp" && ffmpeg -v error -f lavfi -i testsrc=size=320x240:rate=30 -f lavfi -i sine=frequency=440 -t 1 -shortest -y in.mp4) \
    || fail "clip step failed"

windows="$(cygpath -u "${SYSTEMROOT:-C:\\Windows}")"
bare="$windows/System32:$windows"
(cd "$temp" && env PATH="$bare" "$app/vhsphys.exe" run in.mp4 out.mp4 --preset good --frames 3) \
    || fail "render step failed (bare PATH)"
[[ -s "$temp/out.mp4" ]] || fail "render step failed: output missing"
(cd "$app" && env -u VHSPHYS_BIN PATH="$bare" QT_QPA_PLATFORM=offscreen "$app/vhs-phys.exe" \
    --screenshot "$(cygpath -w "$temp/shot.png")" "$(cygpath -w "$temp/in.mp4")") \
    || fail "window step failed (bare PATH, with a clip)"
[[ -f "$temp/shot.png" && $(wc -c < "$temp/shot.png") -gt 10000 ]] || fail "window step failed: screenshot missing or too small"

# The uninstaller hands over to a copy of itself and returns at once, so wait for the files to go.
MSYS_NO_PATHCONV=1 "$app/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART || fail "uninstall step failed"
for _ in $(seq 120); do
    [[ -e "$app/vhs-phys.exe" || -e "$app/ffmpeg.exe" || -e "$app/ffprobe.exe" ]] || break
    sleep 1
done
for file in vhs-phys.exe vhsphys.exe ffmpeg.exe ffprobe.exe _internal; do
    [[ ! -e "$app/$file" ]] || fail "uninstall step failed: $file left behind"
done
echo "installer smoke test passed: $setup"
