#!/usr/bin/env bash
# Bundle libmpv and its transitive non-system dylibs into a macOS .app bundle,
# rewrite Mach-O load commands to @rpath, and re-sign the bundle.
#
# Usage: scripts/bundle-macos-mpv.sh <path/to/App.app> [sign-identity]
#   sign-identity defaults to "-" (ad-hoc).
set -euo pipefail

APP_PATH="${1:-}"
SIGN_IDENTITY="${2:--}"
BUNDLE_ID="dev.lhagfoss.videoplayer"

if [ -z "$APP_PATH" ] || [ ! -d "$APP_PATH" ]; then
    echo "Usage: $0 <path/to/App.app> [sign-identity]" >&2
    exit 1
fi

if [ "$(uname -s)" != "Darwin" ]; then
    echo "scripts/bundle-macos-mpv.sh only runs on macOS." >&2
    exit 1
fi

APP_PATH="$(cd "$APP_PATH" && pwd)"
MACOS_DIR="$APP_PATH/Contents/MacOS"
FRAMEWORKS_DIR="$APP_PATH/Contents/Frameworks"

if [ ! -d "$MACOS_DIR" ]; then
    echo "Missing $MACOS_DIR" >&2
    exit 1
fi

# Find the main Mach-O executable in Contents/MacOS.
MAIN_BIN=""
for candidate in "$MACOS_DIR"/*; do
    if [ -f "$candidate" ] && [ -x "$candidate" ]; then
        MAIN_BIN="$candidate"
        break
    fi
done
if [ -z "$MAIN_BIN" ]; then
    echo "No executable found in $MACOS_DIR" >&2
    exit 1
fi

mkdir -p "$FRAMEWORKS_DIR"

# Use Python 3 (built into macOS CLT / GitHub macOS runners) for clean
# recursive Mach-O graph traversal and install_name_tool rewriting.
python3 - "$MAIN_BIN" "$FRAMEWORKS_DIR" <<'PY'
import os
import shutil
import subprocess
import sys
from collections import deque

main_bin = sys.argv[1]
frameworks_dir = sys.argv[2]

SYSTEM_PREFIXES = (
    "/System/Library/",
    "/usr/lib/",
)


def is_system_dep(dep: str) -> bool:
    return dep.startswith(SYSTEM_PREFIXES)


def otool_deps(path: str) -> list[str]:
    out = subprocess.check_output(["otool", "-L", path], text=True)
    deps = []
    for line in out.splitlines()[1:]:
        line = line.strip()
        if not line:
            continue
        dep = line.split(" (", 1)[0]
        deps.append(dep)
    return deps


def otool_rpaths(path: str) -> list[str]:
    out = subprocess.check_output(["otool", "-l", path], text=True)
    rpaths = []
    lines = out.splitlines()
    for i, line in enumerate(lines):
        if "cmd LC_RPATH" in line:
            for j in range(i + 1, min(i + 6, len(lines))):
                s = lines[j].strip()
                if s.startswith("path "):
                    rpaths.append(s[5:].split(" (offset", 1)[0])
                    break
    return rpaths


def resolve_dep(dep: str, source_real_path: str) -> str:
    src_dir = os.path.dirname(source_real_path)
    if dep.startswith("@loader_path/"):
        rel = dep[len("@loader_path/"):]
        cand = os.path.normpath(os.path.join(src_dir, rel))
        if os.path.exists(cand):
            return os.path.realpath(cand)
    elif dep.startswith("@rpath/"):
        rel = dep[len("@rpath/"):]
        for rp in otool_rpaths(source_real_path):
            if rp.startswith("@loader_path"):
                rp = os.path.normpath(os.path.join(src_dir, rp[len("@loader_path"):].lstrip("/")))
            cand = os.path.normpath(os.path.join(rp, rel))
            if os.path.exists(cand):
                return os.path.realpath(cand)
        for fallback in ("/opt/homebrew/lib", "/usr/local/lib", src_dir):
            cand = os.path.join(fallback, rel)
            if os.path.exists(cand):
                return os.path.realpath(cand)
    elif dep.startswith("/"):
        if os.path.exists(dep):
            return os.path.realpath(dep)
    raise RuntimeError(f"Could not resolve dylib {dep!r} referenced by {source_real_path}")


# Map: target basename -> (original_real_path, bundled_path)
bundled: dict[str, tuple[str, str]] = {}
# Queue items: (bundled_or_main_path, original_real_path, is_main)
queue: deque[tuple[str, str, bool]] = deque()
queue.append((main_bin, os.path.realpath(main_bin), True))

# Ensure main binary has @executable_path/../Frameworks in LC_RPATH.
existing_rpaths = otool_rpaths(main_bin)
if "@executable_path/../Frameworks" not in existing_rpaths:
    subprocess.check_call(
        ["install_name_tool", "-add_rpath", "@executable_path/../Frameworks", main_bin]
    )

visited_targets: set[str] = set()

while queue:
    target_path, orig_real_path, is_main = queue.popleft()
    if target_path in visited_targets:
        continue
    visited_targets.add(target_path)

    deps = otool_deps(target_path)
    # First entry for a dylib is its own install name; skip self.
    self_basename = os.path.basename(target_path)

    for dep in deps:
        if is_system_dep(dep):
            continue
        if not is_main and (dep == f"@rpath/{self_basename}" or os.path.basename(dep) == self_basename):
            continue
        if dep.startswith("@executable_path/"):
            continue

        dep_real = resolve_dep(dep, orig_real_path)
        dep_base = os.path.basename(dep)
        dest = os.path.join(frameworks_dir, dep_base)

        if dep_base not in bundled:
            shutil.copy2(dep_real, dest)
            os.chmod(dest, 0o644)
            subprocess.check_call(["install_name_tool", "-id", f"@rpath/{dep_base}", dest])
            bundled[dep_base] = (dep_real, dest)
            queue.append((dest, dep_real, False))

        new_ref = f"@rpath/{dep_base}"
        if dep != new_ref:
            subprocess.check_call(["install_name_tool", "-change", dep, new_ref, target_path])

# Verify no external non-system dependencies remain.
bad = []
for check_path in [main_bin] + [v[1] for v in bundled.values()]:
    for dep in otool_deps(check_path):
        if is_system_dep(dep) or dep.startswith("@rpath/") or dep.startswith("@executable_path/"):
            continue
        bad.append((check_path, dep))

if bad:
    for p, d in bad:
        print(f"Unresolved external dependency in {p}: {d}", file=sys.stderr)
    sys.exit(1)

print(f"Bundled {len(bundled)} dylibs into {frameworks_dir}")
PY

echo "Re-signing dylibs and app bundle with identity: $SIGN_IDENTITY"
while IFS= read -r -d '' dylib; do
    codesign --force --sign "$SIGN_IDENTITY" "$dylib"
done < <(find "$FRAMEWORKS_DIR" -maxdepth 1 -type f -name '*.dylib' -print0)

codesign --force --sign "$SIGN_IDENTITY" --identifier "$BUNDLE_ID" "$MAIN_BIN"
codesign --force --sign "$SIGN_IDENTITY" --identifier "$BUNDLE_ID" "$APP_PATH"
codesign --verify --deep --strict "$APP_PATH"
echo "Verified self-contained bundle: $APP_PATH"
