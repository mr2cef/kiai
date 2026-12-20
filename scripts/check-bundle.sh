#!/usr/bin/env bash
# Runs `katago version` for every KataGo inside a Linux bundle, so a
# binary broken by bundling (e.g. linuxdeploy rewriting the ELF header of
# the KataGo AppImages under usr/bin and usr/lib) fails the build.
#
# Usage: scripts/check-bundle.sh <Kiai.AppImage | kiai.deb> ...
# Checks the copies the app runs: usr/share/kiai/katago (GPU) and
# usr/share/kiai/katago-cpu/katago (CPU) in an AppImage, usr/bin/katago and
# usr/lib/Kiai/katago-cpu/katago in a .deb.
set -euo pipefail

# KataGo's Linux builds are AppImages; run them without FUSE.
export APPIMAGE_EXTRACT_AND_RUN=1

fail=0
check() {
  local bin="$1" label="$2"
  if [[ ! -f "$bin" ]]; then
    echo "MISSING $label"
    fail=1
  elif out=$("$bin" version 2>&1); then
    echo "ok      $label: ${out%%$'\n'*}"
  else
    echo "BROKEN  $label (exit $?)"
    echo "$out" | tail -5 | sed 's/^/        /'
    fail=1
  fi
}

for pkg in "$@"; do
  pkg=$(realpath "$pkg")
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  echo "== $pkg"
  case "$pkg" in
    *.AppImage)
      (cd "$work" && "$pkg" --appimage-extract >/dev/null)
      root="$work/squashfs-root"
      check "$root/usr/share/kiai/katago" "GPU usr/share/kiai/katago"
      check "$root/usr/share/kiai/katago-cpu/katago" "CPU usr/share/kiai/katago-cpu/katago"
      ;;
    *.deb)
      if command -v dpkg-deb >/dev/null; then
        dpkg-deb -x "$pkg" "$work"
      else # e.g. Arch: unpack the ar archive by hand
        data=$(cd "$work" && ar t "$pkg" | grep '^data\.tar')
        (cd "$work" && ar x "$pkg" "$data" && tar -xf "$data")
      fi
      check "$work/usr/bin/katago" "GPU usr/bin/katago"
      check "$work/usr/lib/Kiai/katago-cpu/katago" "CPU usr/lib/Kiai/katago-cpu/katago"
      ;;
    *) echo "unknown package type: $pkg"; fail=1 ;;
  esac
  rm -rf "$work"
  trap - EXIT
done
exit $fail
