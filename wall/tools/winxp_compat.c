// Windows XP compatibility shims, compiled to an .obj and placed ahead of every import
// library by link_wrapper.py (same slot as YY-Thunks, which does not cover these).
//
// The implementations carry private `wall_*` names; winxp_iats_*.asm publishes the
// import-slot data symbols (`__imp_*`) pointing at them, mirroring how YY-Thunks overrides
// the IAT slots without colliding with the import-library thunks.
//
// Covers what Rust std / winit / CPUI import that XP (and for combase, even Windows 7)
// does not ship:
//   * kernel32: Fls* -> TLS, SetThreadStackGuarantee -> TRUE
//   * advapi32: RegGetValueW -> RegOpenKeyExW + RegQueryValueExW
//   * combase:  CoTaskMemAlloc / CoTaskMemFree / CoCreateFreeThreadedMarshaler -> ole32
//   * shell32:  SHCreateDataObject -> E_NOTIMPL (drag-out only; never used on XP)
//
// Written with no headers and no CRT calls so /Zl leaves the object free of CRT
// references; only kernel32 and advapi32 are imported.

#ifdef _WIN64
typedef unsigned __int64 SIZE_T;
#else
typedef unsigned int SIZE_T;
#endif

typedef unsigned long DWORD;
typedef long LONG;
typedef int BOOL;
typedef unsigned int UINT;
typedef void *PVOID;
typedef void *LPVOID;
typedef void *HANDLE;
typedef void *HMODULE;
typedef void *HKEY;
typedef void *FARPROC;
typedef const unsigned short *LPCWSTR;
typedef unsigned char BYTE;

#define WINAPI __stdcall

typedef void (__stdcall *PFLS_CALLBACK_FUNCTION)(PVOID);

#define TRUE 1
#define ERROR_SUCCESS 0L
#define ERROR_FILE_NOT_FOUND 2L
#define ERROR_MORE_DATA 234L
#define ERROR_INVALID_PARAMETER 87L
#define KEY_QUERY_VALUE 0x0001u
#define E_NOTIMPL ((LONG)0x80004001L)
#define E_FAIL ((LONG)0x80004005L)

extern DWORD WINAPI TlsAlloc(void);
extern BOOL WINAPI TlsFree(DWORD);
extern BOOL WINAPI TlsSetValue(DWORD, LPVOID);
extern LPVOID WINAPI TlsGetValue(DWORD);
extern HMODULE WINAPI LoadLibraryA(const char *);
extern FARPROC WINAPI GetProcAddress(HMODULE, const char *);
extern LONG WINAPI RegOpenKeyExW(HKEY, LPCWSTR, DWORD, DWORD, HKEY *);
extern LONG WINAPI RegQueryValueExW(HKEY, LPCWSTR, DWORD *, DWORD *, BYTE *, DWORD *);
extern LONG WINAPI RegCloseKey(HKEY);

#pragma comment(lib, "kernel32.lib")
#pragma comment(lib, "advapi32.lib")

// --- FLS -> TLS -----------------------------------------------------------
DWORD WINAPI wall_FlsAlloc(PFLS_CALLBACK_FUNCTION callback) {
    (void)callback;
    return TlsAlloc();
}

BOOL WINAPI wall_FlsFree(DWORD index) {
    return TlsFree(index);
}

BOOL WINAPI wall_FlsSetValue(DWORD index, PVOID value) {
    return TlsSetValue(index, value);
}

PVOID WINAPI wall_FlsGetValue(DWORD index) {
    return TlsGetValue(index);
}

BOOL WINAPI wall_SetThreadStackGuarantee(DWORD *stack_size) {
    (void)stack_size;
    return TRUE;
}

// --- RegGetValueW ---------------------------------------------------------
LONG WINAPI wall_RegGetValueW(HKEY key, LPCWSTR subkey, LPCWSTR value, DWORD flags, DWORD *type,
                         PVOID data, DWORD *cbdata) {
    (void)flags;
    HKEY opened = key;
    BOOL owned = 0;
    if (subkey && subkey[0]) {
        if (RegOpenKeyExW(key, subkey, 0, KEY_QUERY_VALUE, &opened) != ERROR_SUCCESS) {
            return ERROR_FILE_NOT_FOUND;
        }
        owned = 1;
    }
    DWORD kind = 0;
    DWORD size = 0;
    LONG rc = RegQueryValueExW(opened, value, 0, &kind, 0, &size);
    if (rc == ERROR_SUCCESS) {
        if (type) {
            *type = kind;
        }
        if (data && cbdata) {
            DWORD cap = *cbdata;
            if (size > cap) {
                rc = ERROR_MORE_DATA;
            } else {
                DWORD got = cap;
                rc = RegQueryValueExW(opened, value, 0, &kind, (BYTE *)data, &got);
                *cbdata = got;
            }
        } else if (cbdata) {
            *cbdata = size;
        } else if (data) {
            rc = ERROR_INVALID_PARAMETER;
        }
    }
    if (owned) {
        RegCloseKey(opened);
    }
    return rc;
}

// --- combase -> ole32 -----------------------------------------------------
typedef LPVOID(WINAPI *PFN_ALLOC)(SIZE_T);
typedef void(WINAPI *PFN_FREE)(LPVOID);
typedef LONG(WINAPI *PFN_CFTM)(PVOID, PVOID *);

static PFN_ALLOC g_alloc;
static PFN_FREE g_free;
static PFN_CFTM g_cftm;

static FARPROC resolve_ole32(const char *name) {
    HMODULE m = LoadLibraryA("ole32.dll");
    return m ? GetProcAddress(m, name) : 0;
}

LPVOID WINAPI wall_CoTaskMemAlloc(SIZE_T cb) {
    if (!g_alloc) {
        g_alloc = (PFN_ALLOC)resolve_ole32("CoTaskMemAlloc");
    }
    return g_alloc ? g_alloc(cb) : 0;
}

void WINAPI wall_CoTaskMemFree(LPVOID p) {
    if (!g_free) {
        g_free = (PFN_FREE)resolve_ole32("CoTaskMemFree");
    }
    if (g_free) {
        g_free(p);
    }
}

LONG WINAPI wall_CoCreateFreeThreadedMarshaler(PVOID outer, PVOID *marshaler) {
    if (!g_cftm) {
        g_cftm = (PFN_CFTM)resolve_ole32("CoCreateFreeThreadedMarshaler");
    }
    if (!g_cftm) {
        if (marshaler) {
            *marshaler = 0;
        }
        return E_FAIL;
    }
    return g_cftm(outer, marshaler);
}

// --- shell32: SHCreateDataObject ------------------------------------------
LONG WINAPI wall_SHCreateDataObject(PVOID folder, UINT cidl, const PVOID *pidl, PVOID inner,
                               const PVOID *riid, PVOID *out) {
    (void)folder;
    (void)cidl;
    (void)pidl;
    (void)inner;
    (void)riid;
    if (out) {
        *out = 0;
    }
    return E_NOTIMPL;
}
