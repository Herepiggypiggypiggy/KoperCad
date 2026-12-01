#!/usr/bin/env bash
# Fails when a Windows .exe imports a DLL that neither Windows ships nor sits
# next to it. Catches the GNU-target problem where WebView2Loader.dll is linked
# dynamically and a zip with only kopercad.exe stops at start.
#
#   scripts/check-windows-imports.sh DIR|ZIP [...]
#
# Needs objdump (binutils) and, for a zip, unzip. Reads the import table only;
# it never runs the exe.
set -euo pipefail
[ $# -ge 1 ] || { echo "usage: $0 DIR|ZIP [...]" >&2; exit 2; }
command -v objdump > /dev/null || { echo "objdump (binutils) is required" >&2; exit 1; }

# DLLs every supported Windows has (matched case-insensitively, without .dll). The C++
# runtime (vcruntime140, msvcp140) is NOT here: the build links the CRT statically and
# promises no machine-wide runtime (INS-009), so an import of it must fail.
system='^(api-ms-win-.*|ext-ms-win-.*|kernel32|kernelbase|user32|gdi32|gdi32full|advapi32|shell32|shlwapi|ole32|oleaut32|ntdll|msvcrt|ucrtbase|comctl32|comdlg32|crypt32|bcrypt|bcryptprimitives|ws2_32|wsock32|mswsock|secur32|sspicli|userenv|version|winmm|imm32|setupapi|cfgmgr32|dwmapi|uxtheme|d3d11|d3d12|d3d9|d3dcompiler_47|dxgi|dxcore|opengl32|dbghelp|iphlpapi|netapi32|rpcrt4|wintrust|propsys|shcore|windowscodecs|ncrypt|normaliz|wldap32|dnsapi|psapi|powrprof|hid|winspool\.drv|msimg32|dcomp|combase|credui)$'

fail=0
check_dir() {
  local dir=$1 shown=$2 exe dll lower n=0
  while IFS= read -r exe; do
    n=$((n + 1))
    while IFS= read -r dll; do
      lower=$(printf '%s' "$dll" | tr 'A-Z' 'a-z')
      lower=${lower%.dll}
      if printf '%s' "$lower" | grep -Eq "$system"; then continue; fi
      if [ -z "$(find "$dir" -maxdepth 1 -iname "$dll" -print -quit)" ]; then
        echo "FAIL: $shown/$(basename "$exe") imports $dll, which is neither a Windows system DLL nor next to it" >&2
        fail=1
      fi
    done < <(objdump -p "$exe" | sed -n 's/^[[:space:]]*DLL Name: //p' | sort -u)
  done < <(find "$dir" -maxdepth 1 \( -iname '*.exe' \) -print)
  # A zip with the exe in a subfolder, or an empty folder, must not pass by checking nothing.
  if [ "$n" -eq 0 ]; then
    echo "FAIL: no .exe at the top of $shown, nothing was checked" >&2
    fail=1
  fi
}

for item in "$@"; do
  if [ -d "$item" ]; then
    check_dir "$item" "$item"
  elif [ -f "$item" ]; then
    tmp=$(mktemp -d)
    unzip -q "$item" -d "$tmp" || { echo "not a readable zip: $item" >&2; rm -rf "$tmp"; exit 2; }
    check_dir "$tmp" "$(basename "$item")"
    rm -rf "$tmp"
  else
    echo "not found: $item" >&2; exit 2
  fi
done
[ "$fail" = 0 ] && echo "ok: every imported DLL is a Windows system DLL or ships beside the exe"
exit "$fail"
