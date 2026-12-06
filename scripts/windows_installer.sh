#!/usr/bin/env bash
# Build the Windows installer from the folder scripts/package.sh made (Git Bash on Windows):
#   scripts/windows_installer.sh
# Inno Setup 6.5 or later is needed; ISCC is taken from $ISCC, the PATH or its default folder.
# Prints the path of the installer.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) ;;
    *) echo "the Windows installer is built on Windows" >&2; exit 1 ;;
esac

PYTHON="${PYTHON:-python}"
version="$("$PYTHON" -c 'import pathlib,tomllib; d=tomllib.loads(pathlib.Path("Cargo.toml").read_text()); print(d["workspace"]["package"]["version"])')"
package="dist/vhs-phys-$version-windows-x86_64"
[[ -d "$package" ]] || { echo "package folder not found: $package (run scripts/package.sh first)" >&2; exit 1; }

iscc="${ISCC:-$(command -v iscc || true)}"
[[ -n "$iscc" ]] || iscc="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
[[ -f "$iscc" ]] || { echo "Inno Setup compiler not found: $iscc (set ISCC)" >&2; exit 1; }

name="vhs-phys-$version-windows-x86_64-setup"
# Git Bash would otherwise read the /D switches as paths and rewrite them.
MSYS_NO_PATHCONV=1 "$iscc" /Qp \
    "/DAppVersion=$version" \
    "/DPackageDir=$(cygpath -w "$ROOT/$package")" \
    "/DOutputDir=$(cygpath -w "$ROOT/dist")" \
    "/DOutputBaseFilename=$name" \
    "$(cygpath -w "$ROOT/packaging/windows/vhs-phys.iss")" >&2
echo "dist/$name.exe"
