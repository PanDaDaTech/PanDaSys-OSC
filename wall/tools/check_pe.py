#!/usr/bin/env python3
"""Audit a PE binary built for Windows XP compatibility.

Checks (pure Python, no third-party modules):
  1. Machine type and subsystem version (x86 -> 5.1, x64 -> 5.2).
  2. ImageBase/OS version fields are not above 5.x.
  3. Imported DLL set contains only base XP DLLs (no api-ms-win-* / UCRT / MSVC DLLs).
  4. Known post-XP function names are not imported directly (YY-Thunks shims them,
     so their original symbol names should not remain in the IAT import descriptors).

Usage:
    python wall/tools/check_pe.py path/to/Wall.exe --expect-machine x86
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

ALLOWED_DLLS = {
    "kernel32.dll",
    "user32.dll",
    "gdi32.dll",
    "advapi32.dll",
    "shell32.dll",
    "ole32.dll",
    "oleaut32.dll",
    "comctl32.dll",
    "comdlg32.dll",
    "shlwapi.dll",
    "gdiplus.dll",
    "msvcrt.dll",
    "imm32.dll",
    "winmm.dll",
    "uxtheme.dll",
    "version.dll",
    "rpcrt4.dll",
    "ws2_32.dll",
    "ntdll.dll",
    "crypt32.dll",
    "secur32.dll",
    "msimg32.dll",
    "userenv.dll",
}

# Functions introduced after Windows XP that must come via YY-Thunks (or GetProcAddress),
# never as a direct import in the final image.
POST_XP_IMPORTS = {
    # synchronization / threading (Vista+)
    "InitializeCriticalSectionEx",
    "InitializeConditionVariable",
    "WakeConditionVariable",
    "SleepConditionVariableCS",
    "InitializeSRWLock",
    "AcquireSRWLockExclusive",
    "ReleaseSRWLockExclusive",
    "TryAcquireSRWLockExclusive",
    "AcquireSRWLockShared",
    "ReleaseSRWLockShared",
    "TryAcquireSRWLockShared",
    "InitOnceExecuteOnce",
    "InitOnceBeginInitialize",
    "InitOnceComplete",
    "CreateThreadpool",
    "CloseThreadpool",
    "FlsAlloc",
    "FlsFree",
    "FlsGetValue",
    "FlsSetValue",
    "SetThreadStackGuarantee",
    "WaitOnAddress",
    "WakeByAddressAll",
    "WakeByAddressSingle",
    "ProcessPrng",
    # time / info
    "GetTickCount64",
    "GetSystemTimePreciseAsFileTime",
    "K32GetModuleFileNameExW",
    "GetProcessIdOfThread",
    "GetLogicalProcessorInformation",
    "GetLogicalProcessorInformationEx",
    "GetActiveProcessorCount",
    "GetMaximumProcessorCount",
    "SetThreadGroupAffinity",
    "GetThreadGroupAffinity",
    # registry / shell (Vista+)
    "RegGetValueW",
    "RegGetValueA",
    "RegDeleteKeyExW",
    "SHCreateItemFromParsingName",
    "SHGetKnownFolderPath",
    "SHCreateStreamOnFileW",
    "SHCreateStreamOnFileEx",
    "PathCombineW",
    "StrCpyW",
    "SHCreateDataObject",
    # DPI (Win8.1+/Win10+)
    "SetProcessDPIAware",
    "SetProcessDpiAwareness",
    "SetProcessDpiAwarenessContext",
    "GetDpiForWindow",
    "GetDpiForSystem",
    "GetDpiScaleFactor",
    "GetAwarenessFromDpiAwarenessContext",
    "AreDpiAwarenessContextsEqual",
    "AdjustWindowRectExForDpi",
    "GetSystemMetricsForDpi",
    "EnableNonClientDpiScaling",
    "SetThreadDpiAwarenessContext",
    # pointer / touch (Win8+)
    "GetPointerType",
    "GetPointerInfo",
    "GetPointerInfoHistory",
    "GetPointerPenInfo",
    "GetPointerTouchInfo",
    "GetPointerFrameTouchInfo",
    "GetPointerFrameTouchInfoHistory",
    "SkipPointerFrameMessages",
    "RegisterPointerDeviceNotifications",
    "InitializeTouchInjection",
    "InjectTouchInput",
    # DWM (Vista+; absent on XP)
    "DwmFlush",
    "DwmSetWindowAttribute",
    "DwmEnableBlurBehindWindow",
    "DwmExtendFrameIntoClientArea",
    # file / misc (Vista+)
    "SetFileInformationByHandle",
    "GetFileInformationByHandleEx",
    "GetFinalPathNameByHandleW",
    "AddFontMemResourceEx",
}


def read_imports(data: bytes, pe_off: int) -> list[tuple[str, list[str]]]:
    coff_off = pe_off + 4
    num_sections = struct.unpack_from("<H", data, coff_off + 2)[0]
    size_opt_hdr = struct.unpack_from("<H", data, coff_off + 16)[0]
    opt_off = coff_off + 20
    magic = struct.unpack_from("<H", data, opt_off)[0]
    is64 = magic == 0x20B
    if not is64 and magic != 0x10B:
        raise ValueError(f"unexpected PE optional header magic 0x{magic:x}")
    dd_base = opt_off + (112 if is64 else 96)
    imp_rva, imp_size = struct.unpack_from("<II", data, dd_base + 8)

    sec_off = opt_off + size_opt_hdr
    sections = []
    for i in range(num_sections):
        s_off = sec_off + i * 40
        vsize, vaddr, rawsize, rawptr = struct.unpack_from("<IIII", data, s_off + 8)
        sections.append((vaddr, max(vsize, rawsize), rawptr))

    def rva_to_off(rva: int) -> int:
        for vaddr, span, rawptr in sections:
            if vaddr <= rva < vaddr + span:
                off = rawptr + (rva - vaddr)
                if 0 <= off < len(data):
                    return off
        raise ValueError(f"RVA 0x{rva:x} outside sections")

    def cstr_at(off: int) -> str:
        end = data.index(b"\x00", off)
        return data[off:end].decode("ascii", "replace")

    result: list[tuple[str, list[str]]] = []
    if not imp_rva:
        return result

    pos = rva_to_off(imp_rva)
    thunk_ptr_sz = 8 if is64 else 4
    ord_flag = 0x8000000000000000 if is64 else 0x80000000
    for _desc in range(512):
        if pos + 20 > len(data):
            raise ValueError("import descriptor out of range")
        oft, _ts, _fwd, name_rva, first_thunk = struct.unpack_from("<IIIII", data, pos)
        pos += 20
        if oft == 0 and name_rva == 0 and first_thunk == 0:
            break
        dll = cstr_at(rva_to_off(name_rva)).lower()
        funcs: list[str] = []
        thunk_off = rva_to_off(oft if oft else first_thunk)
        for _thunk in range(65536):
            val = struct.unpack_from("<Q" if is64 else "<I", data, thunk_off)[0]
            thunk_off += thunk_ptr_sz
            if val == 0:
                break
            if val & ord_flag:
                funcs.append(f"#{val & 0xFFFF}")
            else:
                noff = rva_to_off(int(val))
                funcs.append(cstr_at(noff + 2))
        result.append((dll, funcs))
    _ = imp_size
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--expect-machine", choices=["x86", "x64"], required=True)
    args = parser.parse_args()

    data = args.exe.read_bytes()
    if data[:2] != b"MZ":
        print(f"FAIL: {args.exe} is not MZ", file=sys.stderr)
        return 1
    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe_off : pe_off + 4] != b"PE\x00\x00":
        print(f"FAIL: {args.exe} missing PE signature", file=sys.stderr)
        return 1

    coff_off = pe_off + 4
    machine = struct.unpack_from("<H", data, coff_off)[0]
    size_opt_hdr = struct.unpack_from("<H", data, coff_off + 16)[0]
    opt_off = coff_off + 20
    magic = struct.unpack_from("<H", data, opt_off)[0]
    is64 = magic == 0x20B
    major_os, minor_os = struct.unpack_from("<HH", data, opt_off + 40)
    major_sub, minor_sub = struct.unpack_from("<HH", data, opt_off + 48)
    _ = size_opt_hdr

    expected_machine = 0x14C if args.expect_machine == "x86" else 0x8664
    expected_sub = (5, 1) if args.expect_machine == "x86" else (5, 2)

    ok = True

    def fail(msg: str) -> None:
        nonlocal ok
        ok = False
        print(f"FAIL: {msg}")

    if machine != expected_machine:
        fail(f"machine 0x{machine:x} != expected 0x{expected_machine:x}")
    if (major_sub, minor_sub) != expected_sub:
        fail(f"subsystem version {major_sub}.{minor_sub} != {expected_sub[0]}.{expected_sub[1]}")
    if major_os > 5:
        fail(f"OS version {major_os}.{minor_os} > 5.x")

    imports = read_imports(data, pe_off)
    for dll, funcs in imports:
        if dll not in ALLOWED_DLLS:
            fail(f"disallowed DLL import: {dll} ({len(funcs)} functions)")
        bad = [f for f in funcs if f in POST_XP_IMPORTS]
        if bad:
            fail(f"post-XP direct imports from {dll}: {', '.join(bad)}")
        print(f"  {dll}: {len(funcs)} imports -> {', '.join(funcs)}")

    if not ok:
        return 1
    print(
        f"OK: {args.exe.name} machine=0x{machine:x} subsystem={major_sub}.{minor_sub} "
        f"os={major_os}.{minor_os} DLLs={[d for d, _ in imports]}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
