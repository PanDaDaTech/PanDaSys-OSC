#!/usr/bin/env python3
"""MSVC link.exe wrapper that puts YY-Thunks ahead of every import library.

MSVC link.exe binds `__imp_*` slots to the first library that resolves them. Cargo emits
`rustc-link-arg` objects after dependency import libraries (user32.lib, API-set libraries,
bcryptprimitives), so YY-Thunks' `__imp_GetPointerType`, `__imp_WaitOnAddress` and
`__imp_ProcessPrng` would lose to system IAT entries. The shim object named by
YY_THUNKS_OBJ is moved to the very front of the link command line (never duplicated).

Usage (via CARGO_TARGET_<TRIPLE>_LINKER pointing at a .cmd shim):
    python link_wrapper.py <path-to-real-link.exe> <rustc link args...>
"""

import os
import subprocess
import sys


def norm(path: str) -> str:
    return os.path.normcase(os.path.normpath(path.replace("/", "\\")))


def main() -> int:
    if len(sys.argv) < 2:
        sys.stderr.write("link_wrapper.py: missing real link.exe argument\n")
        return 2

    real_link = sys.argv[1]
    args = sys.argv[2:]
    extras = []
    for key in ("YY_THUNKS_OBJ", "WALL_COMPAT_OBJ", "WALL_IAT_OBJ"):
        path = os.environ.get(key, "").strip()
        if path:
            extras.append(path)

    cmd = [real_link]
    if extras:
        wanted = {norm(p) for p in extras}
        rest = [a for a in args if norm(a.strip('"')) not in wanted]
        cmd.extend(extras)
        cmd.extend(rest)
    else:
        cmd.extend(args)

    log_path = os.environ.get("WALL_LINK_ARGV_LOG", "").strip()
    if log_path:
        try:
            with open(log_path, "w", encoding="utf-8") as handle:
                handle.write("\n".join(cmd) + "\n")
        except OSError as exc:
            sys.stderr.write(f"link_wrapper.py: could not write argv log: {exc}\n")

    return subprocess.run(cmd).returncode


if __name__ == "__main__":
    sys.exit(main())
