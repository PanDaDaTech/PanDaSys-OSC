// PanDaSys-OSC deployment background (native C++ refactor of Wall.wcs).
// Features: MiSans Medium subset font, WinUI3 light-blur backdrop, CPU/RAM usage with
//         vector chip icons, expandable animated about bar (WTDR-style), and a
//         pixel-alpha layered mini toast that never gets covered by the taskbar.
// Targets Windows XP (x86: 5.1 / x64: 5.2) through Windows 11 via YY-Thunks + VC-LTL.

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0501
#endif
#ifndef WINVER
#define WINVER _WIN32_WINNT
#endif

#include <windows.h>
#include <shellapi.h>
#include <tlhelp32.h>
#include <ole2.h>
#include <gdiplus.h>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cwchar>
#include <map>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "resource.h"
#include "font_ranges.h"

using namespace Gdiplus;

#ifndef WM_DPICHANGED
#define WM_DPICHANGED 0x02E0
#endif
#ifndef WM_MOUSELEAVE
#define WM_MOUSELEAVE 0x02A3
#endif
#ifndef MONITOR_DEFAULTTOPRIMARY
#define MONITOR_DEFAULTTOPRIMARY 1
#endif
#ifndef KEY_WOW64_64KEY
#define KEY_WOW64_64KEY 0x0100
#endif
#ifndef SC_MINIMIZE
#define SC_MINIMIZE 0xF020
#endif

namespace ui {
// All spacing follows an 8px rhythm; radii follow one concentric ladder:
// card 16 -> chip / button 10 -> pill (full round on the 40px collapsed about bar).
const float kPadOuter = 24.0f;      // card inner padding (all four sides) & screen outer margin
const float kGapSection = 24.0f;    // vertical gap between major blocks (CPU / RAM)
const float kGapInline = 16.0f;     // icon chip <-> text column, about icon <-> text

const float kTitleTop = 48.0f;      // heading INK top inset from screen top (DIP)
const float kHeadingBoxH = 40.0f;   // layout box height carrying heading center
const float kTitleSubGap = 8.0f;    // heading ink bottom -> subtitle ink top gap
const float kSubBoxH = 24.0f;       // subtitle layout box height
const float kBlurSigma = 42.0f;     // Gaussian blur sigma in DIP (3-pass box blur)

const float kBtnSize = 40.0f;
const float kBtnRadius = 10.0f;
const float kBtnGap = 8.0f;         // gap between caption buttons

const float kCardW = 540.0f;        // sysinfo card width
const float kCardRadius = 16.0f;
const float kChipSize = 40.0f;      // icon chip square (radius 10)
const float kChipRadius = 10.0f;
const float kLabelH = 20.0f;        // label slot height (label INK centered)
const float kLabelValueGap = 8.0f;  // label ink bottom -> value ink top gap
const float kValueH = 24.0f;        // value slot height (value INK centered)
const float kValueBarGap = 8.0f;    // value ink bottom -> progress bar top gap
const float kBarH = 6.0f;           // progress bar thickness

const float kAboutBottomMargin = 24.0f;
const float kAboutCollapsedH = 40.0f;
const float kAboutExpandedW = 560.0f;
const float kAboutPadX = 20.0f;
const float kAboutHeadH = 40.0f;    // header stays fixed while expanding (equals collapsed height)
const float kAboutBodyGap = 16.0f;  // header -> detail rows
const float kAboutRowH = 24.0f;
const float kAboutRowGap = 8.0f;
const float kAboutBottomPad = 16.0f;
const float kAboutIcon = 20.0f;
const float kAboutChevron = 14.0f;

const float kMiniW = 336.0f;
const float kMiniH = 64.0f;
const float kMiniPadX = 20.0f;
const float kMiniScreenGap = 16.0f; // gap above real taskbar top
}  // namespace ui

namespace {

const wchar_t kMainClassName[] = L"PanDaSysOSC.Wall.MainWnd.v1";
const wchar_t kMiniClassName[] = L"PanDaSysOSC.Wall.MiniWnd.v2";
const wchar_t kMutexName[] = L"Local\\PanDaSysOSC.Wall.Singleton.v1";
const UINT_PTR kTimerId = 1;
const UINT kTimerIntervalMs = 300;
const UINT_PTR kAnimTimerId = 2;
const UINT kAnimTimerMs = 16;
const UINT kCopyDataCmd = 0x57414C4C;

enum CopyDataAction {
    CD_ShowWall = 1,
    CD_HideWall = 2,
    CD_ExitWall = 3,
};

const wchar_t kDefaultTitle[] = L"系统正在安装/部署/优化中，请勿操作电脑";
const wchar_t kDefaultStatus[] = L"正在安装系统与驱动程序，请稍候";

typedef LONG(WINAPI* PFN_RtlGetVersion)(OSVERSIONINFOW*);
typedef BOOL(WINAPI* PFN_SetProcessDpiAwarenessContext)(HANDLE);
typedef HRESULT(WINAPI* PFN_SetProcessDpiAwareness)(int);
typedef BOOL(WINAPI* PFN_SetProcessDPIAware)(void);

float ClampF(float v, float lo, float hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

int ClampI(int v, int lo, int hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

float LerpF(float a, float b, float t) {
    return a + (b - a) * t;
}

float EaseInOutCubic(float t) {
    t = ClampF(t, 0.f, 1.f);
    return t < 0.5f ? 4.f * t * t * t : 1.f - powf(-2.f * t + 2.f, 3.f) * 0.5f;
}

bool IsSubsetChar(wchar_t ch) {
    unsigned short c = (unsigned short)ch;
    int lo = 0, hi = kSubsetCodepointRangeCount - 1;
    while (lo <= hi) {
        int mid = (lo + hi) / 2;
        if (c < kSubsetCodepointRanges[mid].lo) hi = mid - 1;
        else if (c > kSubsetCodepointRanges[mid].hi) lo = mid + 1;
        else return true;
    }
    return false;
}

bool IsTextInSubset(const std::wstring& s) {
    for (size_t i = 0; i < s.size(); ++i) {
        if (!IsSubsetChar(s[i])) return false;
    }
    return true;
}

bool FileExists(const std::wstring& path) {
    DWORD attr = GetFileAttributesW(path.c_str());
    return attr != INVALID_FILE_ATTRIBUTES && !(attr & FILE_ATTRIBUTE_DIRECTORY);
}

bool DirExists(const std::wstring& path) {
    std::wstring p = path;
    while (p.size() > 3 && (p.back() == L'\\' || p.back() == L'/')) p.pop_back();
    DWORD attr = GetFileAttributesW(p.c_str());
    return attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY);
}

std::wstring Trim(const std::wstring& s) {
    size_t a = 0, b = s.size();
    while (a < b && (s[a] == L' ' || s[a] == L'\t' || s[a] == L'\r' || s[a] == L'\n' || s[a] == 0xFEFF || s[a] == 0x3000)) ++a;
    while (b > a && (s[b - 1] == L' ' || s[b - 1] == L'\t' || s[b - 1] == L'\r' || s[b - 1] == L'\n' || s[b - 1] == 0xFEFF || s[b - 1] == 0x3000)) --b;
    return s.substr(a, b - a);
}

std::wstring ToLower(const std::wstring& s) {
    std::wstring r = s;
    std::transform(r.begin(), r.end(), r.begin(), [](wchar_t c) { return (wchar_t)towlower(c); });
    return r;
}

bool EqualsNoCase(const std::wstring& a, const wchar_t* b) {
    return _wcsicmp(a.c_str(), b) == 0;
}

std::wstring GetExeDir() {
    std::vector<wchar_t> buf(512);
    for (;;) {
        DWORD n = GetModuleFileNameW(NULL, &buf[0], (DWORD)buf.size());
        if (n == 0) return L".";
        if (n < buf.size()) {
            std::wstring full(&buf[0], n);
            size_t pos = full.find_last_of(L"\\/");
            return pos == std::wstring::npos ? L"." : full.substr(0, pos);
        }
        if (buf.size() > 32768) return L".";
        buf.resize(buf.size() * 2);
    }
}

std::wstring GetWindowsDirPath() {
    wchar_t buf[MAX_PATH + 1] = {};
    DWORD n = GetWindowsDirectoryW(buf, MAX_PATH);
    if (n > 0 && n <= MAX_PATH) return std::wstring(buf, n);
    return L"C:\\Windows";
}

std::wstring GetSystemDriveStr() {
    wchar_t buf[64] = {};
    DWORD n = GetEnvironmentVariableW(L"SystemDrive", buf, 64);
    if (n > 0 && n < 64) return std::wstring(buf, n);
    std::wstring win = GetWindowsDirPath();
    if (win.size() >= 2 && win[1] == L':') return win.substr(0, 2);
    return L"C:";
}

bool ReadWholeFileBytes(const std::wstring& path, std::vector<BYTE>& out, DWORD maxBytes) {
    HANDLE h = CreateFileW(path.c_str(), GENERIC_READ,
                           FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                           NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) return false;
    DWORD hi = 0;
    DWORD lo = GetFileSize(h, &hi);
    if (lo == INVALID_FILE_SIZE || hi != 0 || lo == 0 || lo > maxBytes) {
        CloseHandle(h);
        return false;
    }
    out.resize(lo);
    DWORD read = 0;
    bool ok = ReadFile(h, &out[0], lo, &read, NULL) && read == lo;
    CloseHandle(h);
    if (!ok) out.clear();
    return ok;
}

bool DecodeText(const std::vector<BYTE>& raw, std::wstring& out) {
    if (raw.empty()) {
        out.clear();
        return true;
    }
    const size_t n = raw.size();
    if (n >= 2 && raw[0] == 0xFF && raw[1] == 0xFE) {
        const wchar_t* w = reinterpret_cast<const wchar_t*>(&raw[2]);
        out.assign(w, (n - 2) / 2);
        return true;
    }
    if (n >= 2 && raw[0] == 0xFE && raw[1] == 0xFF) {
        std::vector<BYTE> tmp(raw.begin() + 2, raw.end());
        for (size_t i = 0; i + 1 < tmp.size(); i += 2) std::swap(tmp[i], tmp[i + 1]);
        out.assign(reinterpret_cast<const wchar_t*>(&tmp[0]), tmp.size() / 2);
        return true;
    }
    const BYTE* p = raw.data();
    size_t len = n;
    if (n >= 3 && raw[0] == 0xEF && raw[1] == 0xBB && raw[2] == 0xBF) {
        p += 3;
        len -= 3;
    }
    // Try strict UTF-8 first (modern PowerShell / UTF-8 batch writes).
    int cnt = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS,
                                  reinterpret_cast<const char*>(p), (int)len, NULL, 0);
    if (cnt > 0) {
        out.assign((size_t)cnt, L'\0');
        if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS,
                                reinterpret_cast<const char*>(p), (int)len, &out[0], cnt) == cnt) {
            return true;
        }
    }
    // Fallback to ANSI code page (GB936 on Chinese XP/Win7 batch echo output).
    cnt = MultiByteToWideChar(CP_ACP, 0, reinterpret_cast<const char*>(p), (int)len, NULL, 0);
    if (cnt > 0) {
        out.assign((size_t)cnt, L'\0');
        if (MultiByteToWideChar(CP_ACP, 0, reinterpret_cast<const char*>(p), (int)len, &out[0], cnt) == cnt) {
            return true;
        }
    }
    out.clear();
    return false;
}

// Reads first non-empty line. Returns false only when file cannot be read/decoded.
bool ReadFirstLine(const std::wstring& path, std::wstring& line) {
    std::vector<BYTE> raw;
    if (!ReadWholeFileBytes(path, raw, 128 * 1024)) return false;
    std::wstring all;
    if (!DecodeText(raw, all)) return false;
    size_t pos = 0;
    while (pos < all.size()) {
        size_t eol = all.find_first_of(L"\r\n", pos);
        std::wstring one = Trim(all.substr(pos, eol == std::wstring::npos ? std::wstring::npos : eol - pos));
        if (!one.empty()) {
            line = one;
            return true;
        }
        if (eol == std::wstring::npos) break;
        pos = eol + 1;
    }
    line.clear();
    return true;
}

std::wstring ReadRegString(HKEY root, const wchar_t* subKey, const wchar_t* valueName, REGSAM samFlags) {
    HKEY hKey = NULL;
    if (RegOpenKeyExW(root, subKey, 0, KEY_READ | samFlags, &hKey) != ERROR_SUCCESS) return L"";
    wchar_t buf[512] = {};
    DWORD cb = sizeof(buf) - sizeof(wchar_t);
    DWORD type = 0;
    LONG rc = RegQueryValueExW(hKey, valueName, NULL, &type, reinterpret_cast<LPBYTE>(buf), &cb);
    RegCloseKey(hKey);
    if (rc != ERROR_SUCCESS || (type != REG_SZ && type != REG_EXPAND_SZ)) return L"";
    size_t chars = cb / sizeof(wchar_t);
    if (chars > 0 && buf[chars - 1] == L'\0') --chars;
    return Trim(std::wstring(buf, chars));
}

DWORD ReadRegDword(HKEY root, const wchar_t* subKey, const wchar_t* valueName, REGSAM samFlags) {
    HKEY hKey = NULL;
    DWORD value = 0;
    if (RegOpenKeyExW(root, subKey, 0, KEY_READ | samFlags, &hKey) != ERROR_SUCCESS) return 0;
    DWORD cb = sizeof(value), type = 0;
    if (RegQueryValueExW(hKey, valueName, NULL, &type, reinterpret_cast<LPBYTE>(&value), &cb) != ERROR_SUCCESS || type != REG_DWORD) {
        value = 0;
    }
    RegCloseKey(hKey);
    return value;
}

bool Is64BitOS() {
#ifdef _WIN64
    return true;
#else
    typedef BOOL(WINAPI* PFN_IsWow64Process)(HANDLE, PBOOL);
    static int cached = -1;
    if (cached >= 0) return cached != 0;
    PFN_IsWow64Process fn = reinterpret_cast<PFN_IsWow64Process>(
        GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "IsWow64Process"));
    BOOL wow = FALSE;
    bool is64 = (fn && fn(GetCurrentProcess(), &wow) && wow);
    cached = is64 ? 1 : 0;
    return is64;
#endif
}

REGSAM Wow64ViewFlag() {
    return Is64BitOS() ? KEY_WOW64_64KEY : 0;
}

bool IsExplorerRunning() {
    bool found = false;
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snap != INVALID_HANDLE_VALUE) {
        PROCESSENTRY32W pe = {};
        pe.dwSize = sizeof(pe);
        if (Process32FirstW(snap, &pe)) {
            do {
                if (_wcsicmp(pe.szExeFile, L"explorer.exe") == 0) {
                    found = true;
                    break;
                }
            } while (Process32NextW(snap, &pe));
        }
        CloseHandle(snap);
    }
    return found;
}

BOOL CALLBACK CollectTaskbarWnds(HWND hwnd, LPARAM lParam) {
    wchar_t cls[128] = {};
    GetClassNameW(hwnd, cls, 127);
    if (wcscmp(cls, L"Shell_TrayWnd") == 0 || wcscmp(cls, L"FirstUXWndClass") == 0 ||
        wcscmp(cls, L"Shell_SecondaryTrayWnd") == 0) {
        reinterpret_cast<std::vector<HWND>*>(lParam)->push_back(hwnd);
    }
    return TRUE;
}

void SetTaskbarVisibleAll(bool visible) {
    std::vector<HWND> wnds;
    EnumWindows(CollectTaskbarWnds, reinterpret_cast<LPARAM>(&wnds));
    for (size_t i = 0; i < wnds.size(); ++i) {
        ShowWindow(wnds[i], visible ? SW_SHOW : SW_HIDE);
    }
}

LONG WINAPI CrashRestoreTaskbar(EXCEPTION_POINTERS*) {
    SetTaskbarVisibleAll(true);
    ExitProcess(1);
    return EXCEPTION_EXECUTE_HANDLER;
}

void EnableDpiAwareness() {
    HMODULE hUser32 = GetModuleHandleW(L"user32.dll");
    if (hUser32) {
        PFN_SetProcessDpiAwarenessContext fnCtx =
            reinterpret_cast<PFN_SetProcessDpiAwarenessContext>(
                GetProcAddress(hUser32, "SetProcessDpiAwarenessContext"));
        if (fnCtx) {
            // -4 = DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
            // (legacy script used -5 which is UNAWARE_GDISCALED, not V2!)
            if (fnCtx(reinterpret_cast<HANDLE>(static_cast<LONG_PTR>(-4)))) return;
            if (fnCtx(reinterpret_cast<HANDLE>(static_cast<LONG_PTR>(-3)))) return;
        }
        PFN_SetProcessDPIAware fnOld =
            reinterpret_cast<PFN_SetProcessDPIAware>(GetProcAddress(hUser32, "SetProcessDPIAware"));
        HMODULE hShcore = LoadLibraryW(L"shcore.dll");
        if (hShcore) {
            PFN_SetProcessDpiAwareness fnAw =
                reinterpret_cast<PFN_SetProcessDpiAwareness>(
                    GetProcAddress(hShcore, "SetProcessDpiAwareness"));
            if (fnAw) {
                if (SUCCEEDED(fnAw(2))) {
                    FreeLibrary(hShcore);
                    return;
                }
            }
            FreeLibrary(hShcore);
        }
        if (fnOld) fnOld();
    }
}

RECT GetPrimaryMonitorRect() {
    RECT rc = {0, 0, 1024, 768};
    POINT pt = {0, 0};
    HMONITOR hMon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
    MONITORINFO mi = {};
    mi.cbSize = sizeof(mi);
    if (hMon && GetMonitorInfoW(hMon, &mi)) rc = mi.rcMonitor;
    return rc;
}

int GetWindowDpiSafe(HWND hwnd) {
    HDC hdc = GetDC(hwnd);
    int dpi = 96;
    if (hdc) {
        dpi = GetDeviceCaps(hdc, LOGPIXELSX);
        ReleaseDC(hwnd, hdc);
    }
    if (dpi < 48 || dpi > 960) dpi = 96;
    return dpi;
}

void BuildRoundRect(GraphicsPath& path, const RectF& rc, REAL radius) {
    REAL r = radius;
    if (r * 2.f > rc.Width) r = rc.Width * 0.5f;
    if (r * 2.f > rc.Height) r = rc.Height * 0.5f;
    const REAL d = r * 2.f;
    path.AddArc(rc.X, rc.Y, d, d, 180.f, 90.f);
    path.AddArc(rc.X + rc.Width - d, rc.Y, d, d, 270.f, 90.f);
    path.AddArc(rc.X + rc.Width - d, rc.Y + rc.Height - d, d, d, 0.f, 90.f);
    path.AddArc(rc.X, rc.Y + rc.Height - d, d, d, 90.f, 90.f);
    path.CloseFigure();
}

// 32bpp top-down DIB surface for flicker-free GDI+ double buffering.
struct MemSurface {
    HDC hdc = nullptr;
    HBITMAP bmp = nullptr;
    HBITMAP oldBmp = nullptr;
    void* bits = nullptr;
    int w = 0;
    int h = 0;

    bool Create(int width, int height) {
        Destroy();
        if (width <= 0 || height <= 0) return false;
        HDC screen = GetDC(NULL);
        if (!screen) return false;
        hdc = CreateCompatibleDC(screen);
        BITMAPINFO bmi = {};
        bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        void* rawBits = NULL;
        bmp = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &rawBits, NULL, 0);
        ReleaseDC(NULL, screen);
        if (!hdc || !bmp) {
            Destroy();
            return false;
        }
        oldBmp = static_cast<HBITMAP>(SelectObject(hdc, bmp));
        bits = rawBits;
        w = width;
        h = height;
        return true;
    }

    void Destroy() {
        if (hdc && oldBmp) {
            SelectObject(hdc, oldBmp);
            oldBmp = NULL;
        }
        if (bmp) {
            DeleteObject(bmp);
            bmp = NULL;
        }
        if (hdc) {
            DeleteDC(hdc);
            hdc = NULL;
        }
        bits = NULL;
        w = h = 0;
    }
};

// True Gaussian blur approximation: 3 passes of separable box blur with sliding
// windows (O(1) per pixel per pass, clamped edges, fixed-point reciprocal so no
// division instructions in the inner loop). Operates directly on 32bpp BGRA pixels,
// producing a smooth continuous gradient with zero pixelation/mosaic blocks.
void BoxBlurPassH(const DWORD* src, DWORD* dst, int w, int h, int r) {
    const int win = 2 * r + 1;
    const unsigned long long recip = (1ULL << 24) / (unsigned long long)win;
    for (int y = 0; y < h; ++y) {
        const DWORD* srow = src + (size_t)y * (size_t)w;
        DWORD* drow = dst + (size_t)y * (size_t)w;
        unsigned int sb = 0, sg = 0, sr = 0;
        for (int k = -r; k <= r; ++k) {
            int cx = k < 0 ? 0 : (k >= w ? w - 1 : k);
            DWORD p = srow[cx];
            sb += (p & 0xFFu);
            sg += ((p >> 8) & 0xFFu);
            sr += ((p >> 16) & 0xFFu);
        }
        for (int x = 0; x < w; ++x) {
            unsigned int ob = (unsigned int)((sb * recip + (1ULL << 23)) >> 24);
            unsigned int og = (unsigned int)((sg * recip + (1ULL << 23)) >> 24);
            unsigned int orr = (unsigned int)((sr * recip + (1ULL << 23)) >> 24);
            drow[x] = 0xFF000000u | (orr << 16) | (og << 8) | ob;
            int outX = x - r;
            int inX = x + r + 1;
            if (outX < 0) outX = 0;
            if (inX >= w) inX = w - 1;
            DWORD pOut = srow[outX];
            DWORD pIn = srow[inX];
            sb = sb - (pOut & 0xFFu) + (pIn & 0xFFu);
            sg = sg - ((pOut >> 8) & 0xFFu) + ((pIn >> 8) & 0xFFu);
            sr = sr - ((pOut >> 16) & 0xFFu) + ((pIn >> 16) & 0xFFu);
        }
    }
}

void BoxBlurPassV(const DWORD* src, DWORD* dst, int w, int h, int r) {
    const int win = 2 * r + 1;
    const unsigned long long recip = (1ULL << 24) / (unsigned long long)win;
    for (int x = 0; x < w; ++x) {
        unsigned int sb = 0, sg = 0, sr = 0;
        for (int k = -r; k <= r; ++k) {
            int cy = k < 0 ? 0 : (k >= h ? h - 1 : k);
            DWORD p = src[(size_t)cy * (size_t)w + (size_t)x];
            sb += (p & 0xFFu);
            sg += ((p >> 8) & 0xFFu);
            sr += ((p >> 16) & 0xFFu);
        }
        for (int y = 0; y < h; ++y) {
            unsigned int ob = (unsigned int)((sb * recip + (1ULL << 23)) >> 24);
            unsigned int og = (unsigned int)((sg * recip + (1ULL << 23)) >> 24);
            unsigned int orr = (unsigned int)((sr * recip + (1ULL << 23)) >> 24);
            dst[(size_t)y * (size_t)w + (size_t)x] = 0xFF000000u | (orr << 16) | (og << 8) | ob;
            int outY = y - r;
            int inY = y + r + 1;
            if (outY < 0) outY = 0;
            if (inY >= h) inY = h - 1;
            DWORD pOut = src[(size_t)outY * (size_t)w + (size_t)x];
            DWORD pIn = src[(size_t)inY * (size_t)w + (size_t)x];
            sb = sb - (pOut & 0xFFu) + (pIn & 0xFFu);
            sg = sg - ((pOut >> 8) & 0xFFu) + ((pIn >> 8) & 0xFFu);
            sr = sr - ((pOut >> 16) & 0xFFu) + ((pIn >> 16) & 0xFFu);
        }
    }
}

void ApplyGaussianBlurSurface(BYTE* bits, int w, int h, float sigmaPx) {
    if (!bits || w <= 1 || h <= 1) return;
    int r = (int)std::lround((std::sqrt(4.0 * (double)sigmaPx * (double)sigmaPx + 1.0) - 1.0) * 0.5);
    if (r < 2) r = 2;
    std::vector<DWORD> a((size_t)w * (size_t)h);
    std::vector<DWORD> b((size_t)w * (size_t)h);
    memcpy(&a[0], bits, a.size() * sizeof(DWORD));
    for (int pass = 0; pass < 3; ++pass) {
        BoxBlurPassH(&a[0], &b[0], w, h, r);
        BoxBlurPassV(&b[0], &a[0], w, h, r);
    }
    memcpy(bits, &a[0], a.size() * sizeof(DWORD));
}


// ---------------------------------------------------------------------------
// PanDa OKLCH tokens (light mode, hue=300) -> sRGB Color. UI code only uses
// these token fields, never raw color literals.
// ---------------------------------------------------------------------------
BYTE LinearToSrgb8(double v) {
    if (v < 0.0) v = 0.0;
    if (v > 1.0) v = 1.0;
    double s = (v <= 0.0031308) ? (12.92 * v) : (1.055 * pow(v, 1.0 / 2.4) - 0.055);
    int n = (int)std::floor(s * 255.0 + 0.5);
    return (BYTE)ClampI(n, 0, 255);
}

Color OklchToken(float L, float C, float hueDeg, BYTE alpha = 255) {
    double rad = hueDeg * 3.14159265358979323846 / 180.0;
    double a = C * cos(rad), b = C * sin(rad);
    double lp = L + 0.3963377774 * a + 0.2158037573 * b;
    double mp = L - 0.1055613458 * a - 0.0638541728 * b;
    double sp = L - 0.0894841775 * a - 1.2914855480 * b;
    double l = lp * lp * lp, m = mp * mp * mp, s = sp * sp * sp;
    double r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
    double g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
    double bl = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
    return Color(alpha, LinearToSrgb8(r), LinearToSrgb8(g), LinearToSrgb8(bl));
}

struct Palette {
    Color primary;        // the ONE product accent (progress fills, status dot only)
    Color primarySoft;    // accent at low alpha (status dot halo)
    Color chipBg;         // neutral icon tile
    Color chipFg;         // neutral icon glyph
    Color title;          // primary text
    Color detail;         // secondary text
    Color pageBg;         // neutral canvas when no wallpaper is present
    Color cardBg;         // frosted card surface
    Color cardBgHover;    // hovered / pinned card surface
    Color border;         // neutral hairline (<= 8% black)
    Color borderHover;    // neutral hairline on hover
    Color barTrack;       // neutral progress track
    Color micaOverlay;    // uniform neutral scrim over the blurred wallpaper
    Color danger;         // close button hover (muted red)
    Color dangerPressed;  // close button pressed
    Color onAccent;       // glyph on filled accent / danger surface
};

Palette MakeLightPalette() {
    Palette p;
    // Single brand hue (matches the PanDaTech site). Kept to small accents so
    // roughly 90% of the screen stays neutral surface + neutral text.
    const float hue = 295.0f;
    p.primary = OklchToken(0.56f, 0.12f, hue);
    p.primarySoft = OklchToken(0.56f, 0.12f, hue, 44);
    // Strictly achromatic neutrals: hierarchy comes from lightness steps, not tint.
    p.chipBg = OklchToken(0.955f, 0.0f, hue);
    p.chipFg = OklchToken(0.38f, 0.0f, hue);
    p.title = OklchToken(0.22f, 0.0f, hue);
    p.detail = OklchToken(0.50f, 0.0f, hue);
    p.pageBg = OklchToken(0.96f, 0.0f, hue);
    p.cardBg = Color(242, 255, 255, 255);
    p.cardBgHover = Color(255, 255, 255, 255);
    p.border = Color(16, 0, 0, 0);
    p.borderHover = Color(30, 0, 0, 0);
    p.barTrack = OklchToken(0.92f, 0.0f, hue);
    // ~75% opaque neutral white scrim over the blurred wallpaper: light Mica look.
    p.micaOverlay = Color(190, 250, 250, 250);
    p.danger = Color(255, 196, 43, 28);
    p.dangerPressed = Color(255, 170, 34, 22);
    p.onAccent = Color(255, 255, 255, 255);
    return p;
}

class App {
public:
    App() = default;

    int Run(HINSTANCE hInst, const std::vector<std::wstring>& args) {
        m_hInst = hInst;
        ParseArgs(args);
        m_pal = MakeLightPalette();

        m_hMutex = CreateMutexW(NULL, TRUE, kMutexName);
        bool alreadyExists = (m_hMutex != NULL && GetLastError() == ERROR_ALREADY_EXISTS);
        if (alreadyExists) {
            HWND target = NULL;
            for (int i = 0; i < 12 && !target; ++i) {
                target = FindWindowW(kMainClassName, NULL);
                if (!target) Sleep(50);
            }
            if (target) {
                int action = CD_ShowWall;
                if (m_startCmd == 2) action = CD_HideWall;
                if (m_startCmd == 3) action = CD_ExitWall;
                COPYDATASTRUCT cds = {};
                cds.dwData = kCopyDataCmd;
                cds.cbData = sizeof(int);
                cds.lpData = &action;
                DWORD_PTR ignored = 0;
                SendMessageTimeoutW(target, WM_COPYDATA, 0, reinterpret_cast<LPARAM>(&cds),
                                    SMTO_ABORTIFHUNG, 2000, &ignored);
            }
            if (m_hMutex) {
                CloseHandle(m_hMutex);
                m_hMutex = NULL;
            }
            return 0;
        }

        if (m_startCmd == 3) {
            if (m_hMutex) CloseHandle(m_hMutex);
            return 0;
        }

        SetUnhandledExceptionFilter(CrashRestoreTaskbar);
        EnableDpiAwareness();
        CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);

        GdiplusStartupInput ginput;
        ginput.GdiplusVersion = 1;
        if (GdiplusStartup(&m_gdiplusToken, &ginput, NULL) != Ok) return 1;

        RegisterClasses();
        InitFontResources();
        CollectStaticInfo();
        RebuildAboutRows();

        RECT mon = GetPrimaryMonitorRect();
        m_monitorRect = mon;
        m_dpi = GetWindowDpiSafe(NULL);
        UpdateScale();

        m_wallnamePath = m_wallDir + L"\\wallname.txt";
        m_headingVersionPath = ParentDir(m_wallDir) + L"\\Version.txt";
        m_oscVersionPath = m_exeDir + L"\\Version.txt";

        m_heading = kDefaultTitle;
        m_status = kDefaultStatus;
        RefreshHeadingFromDisk();
        RefreshStatusFromDisk();
        RefreshOscVer();
        RefreshMemory();
        InitCpuUsageBaseline();
        RefreshWallpaperSource(true);

        DWORD exStyle = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        m_hwnd = CreateWindowExW(exStyle, kMainClassName, L"PanDaSys 部署背景", WS_POPUP,
                                 mon.left, mon.top, mon.right - mon.left, mon.bottom - mon.top,
                                 NULL, NULL, m_hInst, this);
        if (!m_hwnd) {
            CleanupGdiObjects();
            GdiplusShutdown(m_gdiplusToken);
            m_gdiplusToken = 0;
            if (m_hMutex) CloseHandle(m_hMutex);
            return 1;
        }

        m_dpi = GetWindowDpiSafe(m_hwnd);
        UpdateScale();
        RecreateFonts();
        EnsureSurfaces();
        RebuildWallpaperCache();
        RefreshButtonVisibility();

        if (m_startCmd == 2) {
            HideWallInternal();
        } else {
            m_wallVisible = true;
            ShowWindow(m_hwnd, SW_SHOWNOACTIVATE);
            ApplyTaskbarPolicy();
        }
        SetTimer(m_hwnd, kTimerId, kTimerIntervalMs, NULL);

        MSG msg = {};
        while (GetMessageW(&msg, NULL, 0, 0) > 0) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if (m_hwnd) {
            KillTimer(m_hwnd, kTimerId);
            KillTimer(m_hwnd, kAnimTimerId);
            m_hwnd = NULL;
        }
        if (m_hwndMini) {
            DestroyWindow(m_hwndMini);
            m_hwndMini = NULL;
        }
        CleanupGdiObjects();
        GdiplusShutdown(m_gdiplusToken);
        m_gdiplusToken = 0;
        CoUninitialize();
        if (m_hMutex) {
            CloseHandle(m_hMutex);
            m_hMutex = NULL;
        }
        return (int)msg.wParam;
    }

private:
    HINSTANCE m_hInst = NULL;
    HANDLE m_hMutex = NULL;
    HWND m_hwnd = NULL;
    HWND m_hwndMini = NULL;
    ULONG_PTR m_gdiplusToken = 0;
    Palette m_pal;

    std::wstring m_exeDir;
    std::wstring m_wallDir;
    std::wstring m_wallnamePath;
    std::wstring m_headingVersionPath;
    std::wstring m_oscVersionPath;
    std::wstring m_cpuName;
    std::wstring m_productShort;
    std::wstring m_buildFull;
    std::wstring m_archText;
    std::wstring m_mirrorVer;
    std::wstring m_oscVer;
    std::wstring m_heading;
    std::wstring m_status = kDefaultStatus;
    std::wstring m_wallPaperPath;
    FILETIME m_wallPaperMtime = {};
    DWORD m_wallPaperSize = 0;
    FILETIME m_imgVerMtime = {};
    DWORD m_imgVerSize = 0;
    FILETIME m_oscVerMtime = {};
    DWORD m_oscVerSize = 0;

    std::vector<std::pair<std::wstring, std::wstring>> m_aboutRows;

    bool m_noTaskbarHide = false;
    bool m_hideTaskbarState = true;
    bool m_wallVisible = true;
    bool m_exiting = false;
    int m_startCmd = 0;
    float m_uiScaleFactor = 1.0f;
    bool m_clearWallpaper = false;  // optional --clear-wallpaper (still gets light scrim)

    bool m_showMinBtn = false;
    bool m_showCloseBtn = false;

    double m_memTotalGB = 0.0;
    double m_memUsedGB = 0.0;
    int m_memPercent = 0;
    int m_cpuPercent = 0;
    bool m_cpuValid = false;
    ULONGLONG m_cpuIdle = 0, m_cpuKernel = 0, m_cpuUser = 0;

    int m_dpi = 96;
    float m_scale = 1.0f;
    RECT m_monitorRect = {};
    int m_clientW = 0;
    int m_clientH = 0;
    ULONGLONG m_tick = 0;

    int m_hoverBtn = 0;
    int m_downBtn = 0;
    bool m_hoverAbout = false;
    bool m_downAbout = false;
    bool m_aboutPinned = false;
    bool m_hoverMiniRestore = false;

    float m_aboutProgress = 0.0f;  // 0 = collapsed pill, 1 = expanded card
    float m_aboutTarget = 0.0f;
    bool m_animTimerOn = false;
    ULONGLONG m_animLastMs = 0;
    RECT m_aboutHitRect = {0, 0, 0, 0};
    float m_collapsedWCachePx = 0.0f;

    std::unique_ptr<PrivateFontCollection> m_fontCollection;
    std::unique_ptr<FontFamily> m_fontFamily;       // MiSans embedded Medium
    std::unique_ptr<FontFamily> m_fallbackFamily;   // System CJK for out-of-subset glyphs
    std::unique_ptr<Font> m_fontHeading;
    std::unique_ptr<Font> m_fontSub;
    std::unique_ptr<Font> m_fontCardLabel;
    std::unique_ptr<Font> m_fontCardValue;
    std::unique_ptr<Font> m_fontCardPercent;
    std::unique_ptr<Font> m_fontAbout;
    std::unique_ptr<Font> m_fontMiniTitle;
    std::unique_ptr<Font> m_fontMiniSub;
    std::map<float, std::unique_ptr<Font>> m_fallbackFonts;
    std::map<const Font*, std::pair<float, float>> m_inkCache;  // font -> (centerOffsetFromRectY, inkHeightPx)

    std::unique_ptr<Image> m_wallImg;
    IStream* m_wallStream = NULL;
    MemSurface m_bgSurface;
    MemSurface m_frameSurface;

    void ParseArgs(const std::vector<std::wstring>& args) {
        m_exeDir = GetExeDir();
        m_wallDir = GetSystemDriveStr() + L"\\Windows\\Setup";
        for (size_t i = 0; i < args.size(); ++i) {
            const std::wstring& a = args[i];
            std::wstring low = ToLower(a);
            if (low == L"/hide" || low == L"--hide") m_startCmd = 2;
            else if (low == L"/exit" || low == L"--exit") m_startCmd = 3;
            else if (low == L"/show" || low == L"--show") m_startCmd = 1;
            else if (low == L"--no-taskbar-hide") m_noTaskbarHide = true;
            else if (low == L"--clear-wallpaper") m_clearWallpaper = true;
            else if (low == L"--setup-dir" && i + 1 < args.size()) m_wallDir = args[++i];
            else if (low.compare(0, 13, L"--setup-dir=") == 0) m_wallDir = a.substr(13);
            else if (low.compare(0, 12, L"--ui-scale=") == 0) {
                double v = _wtof(low.substr(12).c_str());
                if (v >= 0.5 && v <= 4.0) m_uiScaleFactor = (float)v;
            }
        }
        m_wallDir = Trim(m_wallDir);
        while (m_wallDir.size() > 3 && (m_wallDir.back() == L'\\' || m_wallDir.back() == L'/')) m_wallDir.pop_back();
        if (m_noTaskbarHide) m_hideTaskbarState = false;
    }

    static std::wstring ParentDir(const std::wstring& p) {
        size_t pos = p.find_last_of(L"\\/");
        if (pos == std::wstring::npos) return p;
        if (pos == 2) return p.substr(0, 3);
        return p.substr(0, pos);
    }

    void UpdateScale() {
        m_scale = ((float)m_dpi / 96.0f) * m_uiScaleFactor;
    }

    int S(float dip) const {
        return (int)std::lround(dip * m_scale);
    }

    void RegisterClasses() {
        WNDCLASSEXW wc = {};
        wc.cbSize = sizeof(wc);
        wc.lpfnWndProc = &App::MainWndProc;
        wc.hInstance = m_hInst;
        wc.hIcon = LoadIconW(m_hInst, MAKEINTRESOURCEW(IDI_APP_ICON));
        wc.hCursor = LoadCursorW(NULL, MAKEINTRESOURCEW(32512));
        wc.hbrBackground = NULL;
        wc.lpszClassName = kMainClassName;
        RegisterClassExW(&wc);

        WNDCLASSEXW wcMini = {};
        wcMini.cbSize = sizeof(wcMini);
        wcMini.lpfnWndProc = &App::MiniWndProc;
        wcMini.hInstance = m_hInst;
        wcMini.hCursor = LoadCursorW(NULL, MAKEINTRESOURCEW(32649));
        wcMini.hbrBackground = NULL;
        wcMini.lpszClassName = kMiniClassName;
        RegisterClassExW(&wcMini);
    }

    void InitFontResources() {
        m_fontCollection.reset(new PrivateFontCollection());
        bool ok = false;
        HRSRC hRes = FindResourceW(m_hInst, MAKEINTRESOURCEW(IDR_FONT_SUBSET), MAKEINTRESOURCEW(10));
        if (hRes) {
            HGLOBAL hData = LoadResource(m_hInst, hRes);
            if (hData) {
                void* pData = LockResource(hData);
                DWORD sz = SizeofResource(m_hInst, hRes);
                if (pData && sz > 0) ok = (m_fontCollection->AddMemoryFont(pData, (INT)sz) == Ok);
            }
        }
        if (ok) {
            m_fontFamily.reset(new FontFamily(L"MiSans", m_fontCollection.get()));
            if (!m_fontFamily->IsAvailable()) m_fontFamily.reset();
        }

        // Fallback system font for characters outside the MiSans subset.
        const wchar_t* fbNames[] = {L"Microsoft YaHei", L"SimSun", L"Arial"};
        for (int i = 0; i < 3; ++i) {
            m_fallbackFamily.reset(new FontFamily(fbNames[i], NULL));
            if (m_fallbackFamily->IsAvailable()) break;
            m_fallbackFamily.reset();
        }
        if (!m_fontFamily) {
            if (m_fallbackFamily) m_fontFamily.reset(m_fallbackFamily->Clone());
            else m_fontFamily.reset(FontFamily::GenericSansSerif()->Clone());
        }
        RecreateFonts();
    }

    void RecreateFonts() {
        m_fontHeading.reset(new Font(m_fontFamily.get(), (REAL)(28.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontSub.reset(new Font(m_fontFamily.get(), (REAL)(15.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontCardLabel.reset(new Font(m_fontFamily.get(), (REAL)(13.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontCardValue.reset(new Font(m_fontFamily.get(), (REAL)(15.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontCardPercent.reset(new Font(m_fontFamily.get(), (REAL)(14.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontAbout.reset(new Font(m_fontFamily.get(), (REAL)(13.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontMiniTitle.reset(new Font(m_fontFamily.get(), (REAL)(13.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fontMiniSub.reset(new Font(m_fontFamily.get(), (REAL)(12.0f * m_scale), FontStyleRegular, UnitPixel));
        m_fallbackFonts.clear();
        m_inkCache.clear();
    }

    const Font* PickFont(const std::wstring& text, const Font* primaryFont) const {
        if (!primaryFont) return nullptr;
        if (IsTextInSubset(text) || !m_fallbackFamily) return primaryFont;
        float sz = primaryFont->GetSize();
        std::map<float, std::unique_ptr<Font>>::const_iterator it = m_fallbackFonts.find(sz);
        if (it != m_fallbackFonts.end()) return it->second.get();
        std::unique_ptr<Font> f(new Font(m_fallbackFamily.get(), sz, FontStyleRegular, UnitPixel));
        const Font* ret = f.get();
        const_cast<std::map<float, std::unique_ptr<Font>>&>(m_fallbackFonts)[sz] = std::move(f);
        return ret;
    }

    void CleanupGdiObjects() {
        m_frameSurface.Destroy();
        m_bgSurface.Destroy();
        m_wallImg.reset();
        if (m_wallStream) {
            m_wallStream->Release();
            m_wallStream = NULL;
        }
        m_fontHeading.reset();
        m_fontSub.reset();
        m_fontCardLabel.reset();
        m_fontCardValue.reset();
        m_fontCardPercent.reset();
        m_fontAbout.reset();
        m_fontMiniTitle.reset();
        m_fontMiniSub.reset();
        m_fallbackFonts.clear();
        m_inkCache.clear();
        m_fontFamily.reset();
        m_fallbackFamily.reset();
        m_fontCollection.reset();
    }

    static std::wstring CollapseSpaces(const std::wstring& s) {
        std::wstring out;
        out.reserve(s.size());
        bool lastSpace = false;
        for (size_t i = 0; i < s.size(); ++i) {
            wchar_t c = s[i];
            if (c == L'\t') c = L' ';
            if (c == L' ') {
                if (lastSpace) continue;
                lastSpace = true;
            } else {
                lastSpace = false;
            }
            out.push_back(c);
        }
        return Trim(out);
    }

    void CollectStaticInfo() {
        m_cpuName = ReadRegString(HKEY_LOCAL_MACHINE,
                                 L"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
                                 L"ProcessorNameString", Wow64ViewFlag());
        if (m_cpuName.empty()) {
            wchar_t buf[256] = {};
            DWORD n = GetEnvironmentVariableW(L"PROCESSOR_IDENTIFIER", buf, 256);
            if (n > 0 && n <= 256) m_cpuName.assign(buf, n);
        }
        m_cpuName = CollapseSpaces(m_cpuName);
        if (m_cpuName.empty()) m_cpuName = L"CPU";

        DWORD major = 0, minor = 0, build = 0;
        HMODULE hNtdll = GetModuleHandleW(L"ntdll.dll");
        if (hNtdll) {
            PFN_RtlGetVersion fn = reinterpret_cast<PFN_RtlGetVersion>(
                GetProcAddress(hNtdll, "RtlGetVersion"));
            if (fn) {
                OSVERSIONINFOW vi = {};
                vi.dwOSVersionInfoSize = sizeof(vi);
                if (fn(&vi) == 0) {
                    major = vi.dwMajorVersion;
                    minor = vi.dwMinorVersion;
                    build = vi.dwBuildNumber;
                }
            }
        }
        if (major == 0) {
#if _MSC_VER
#pragma warning(push)
#pragma warning(disable : 4996)
#endif
            DWORD v = GetVersion();
#if _MSC_VER
#pragma warning(pop)
#endif
            major = (DWORD)(v & 0xFF);
            minor = (DWORD)((v >> 8) & 0xFF);
        }

        const wchar_t* cvKey = L"SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
        REGSAM sam = Wow64ViewFlag();
        std::wstring product = ReadRegString(HKEY_LOCAL_MACHINE, cvKey, L"ProductName", sam);
        if (product.empty()) product = L"Windows";
        if (build >= 22000 && product.compare(0, 10, L"Windows 10") == 0) {
            product = L"Windows 11" + product.substr(10);
        }
        std::wstring disp = ReadRegString(HKEY_LOCAL_MACHINE, cvKey, L"DisplayVersion", sam);
        if (disp.empty()) disp = ReadRegString(HKEY_LOCAL_MACHINE, cvKey, L"ReleaseId", sam);
        if (disp.empty()) disp = ReadRegString(HKEY_LOCAL_MACHINE, cvKey, L"CSDVersion", sam);

        DWORD ubr = ReadRegDword(HKEY_LOCAL_MACHINE, cvKey, L"UBR", sam);
        wchar_t verNum[96] = {};
        if (ubr > 0) swprintf(verNum, 96, L"%lu.%lu.%lu.%lu", (unsigned long)major, (unsigned long)minor, (unsigned long)build, (unsigned long)ubr);
        else swprintf(verNum, 96, L"%lu.%lu.%lu", (unsigned long)major, (unsigned long)minor, (unsigned long)build);
        m_archText = Is64BitOS() ? L"x64" : L"x86";
        m_buildFull = std::wstring(verNum) + L" " + m_archText;

        m_productShort = product;
        if (!disp.empty()) m_productShort += L" " + disp;
    }

    void RebuildAboutRows() {
        m_aboutRows.clear();
        m_aboutRows.push_back(std::make_pair(L"系统版本", m_productShort));
        m_aboutRows.push_back(std::make_pair(L"内部版本", m_buildFull));
        if (!m_mirrorVer.empty()) m_aboutRows.push_back(std::make_pair(L"镜像版本", m_mirrorVer));
        if (!m_oscVer.empty()) m_aboutRows.push_back(std::make_pair(L"OSC 版本", m_oscVer));
    }

    void RefreshOscVer() {
        std::wstring v;
        if (ReadFirstLine(m_oscVersionPath, v) && !v.empty()) {
            if (m_oscVer != v) {
                m_oscVer = v;
                RebuildAboutRows();
                if (m_hwnd) InvalidateRect(m_hwnd, NULL, FALSE);
            }
            GetFileTimesSimple(m_oscVersionPath, m_oscVerMtime, m_oscVerSize);
        }
    }

    void RefreshMemory() {
        MEMORYSTATUSEX ms = {};
        ms.dwLength = sizeof(ms);
        if (GlobalMemoryStatusEx(&ms) && ms.ullTotalPhys > 0) {
            const double kGiB = 1024.0 * 1024.0 * 1024.0;
            m_memTotalGB = (double)ms.ullTotalPhys / kGiB;
            unsigned long long used = ms.ullTotalPhys > ms.ullAvailPhys ? (ms.ullTotalPhys - ms.ullAvailPhys) : 0;
            m_memUsedGB = (double)used / kGiB;
            m_memPercent = ClampI((int)(100.0 - (double)ms.ullAvailPhys * 100.0 / (double)ms.ullTotalPhys + 0.5), 0, 100);
        }
    }

    static bool FileTimeDiffU64(const FILETIME& a, const FILETIME& b, ULONGLONG& diff) {
        ULONGLONG ua = ((ULONGLONG)a.dwHighDateTime << 32) | a.dwLowDateTime;
        ULONGLONG ub = ((ULONGLONG)b.dwHighDateTime << 32) | b.dwLowDateTime;
        if (ua < ub) return false;
        diff = ua - ub;
        return true;
    }

    void InitCpuUsageBaseline() {
        FILETIME idle = {}, kernel = {}, user = {};
        if (GetSystemTimes(&idle, &kernel, &user)) {
            m_cpuIdle = ((ULONGLONG)idle.dwHighDateTime << 32) | idle.dwLowDateTime;
            m_cpuKernel = ((ULONGLONG)kernel.dwHighDateTime << 32) | kernel.dwLowDateTime;
            m_cpuUser = ((ULONGLONG)user.dwHighDateTime << 32) | user.dwLowDateTime;
        }
    }

    void RefreshCpuUsage() {
        FILETIME idleFt = {}, kernelFt = {}, userFt = {};
        if (!GetSystemTimes(&idleFt, &kernelFt, &userFt)) return;
        ULONGLONG idle = ((ULONGLONG)idleFt.dwHighDateTime << 32) | idleFt.dwLowDateTime;
        ULONGLONG kernel = ((ULONGLONG)kernelFt.dwHighDateTime << 32) | kernelFt.dwLowDateTime;
        ULONGLONG user = ((ULONGLONG)userFt.dwHighDateTime << 32) | userFt.dwLowDateTime;
        if (idle > m_cpuIdle && kernel >= m_cpuKernel && user >= m_cpuUser) {
            ULONGLONG dIdle = idle - m_cpuIdle;
            ULONGLONG dKernel = kernel - m_cpuKernel;
            ULONGLONG dUser = user - m_cpuUser;
            ULONGLONG total = dKernel + dUser;  // kernel time already includes idle time
            if (total > 0 && total >= dIdle) {
                ULONGLONG busy = total - dIdle;
                m_cpuPercent = ClampI((int)((busy * 100 + total / 2) / total), 0, 100);
                m_cpuValid = true;
            }
        }
        m_cpuIdle = idle;
        m_cpuKernel = kernel;
        m_cpuUser = user;
    }

    static void GetFileTimesSimple(const std::wstring& path, FILETIME& mtime, DWORD& sizeLow) {
        WIN32_FILE_ATTRIBUTE_DATA ad = {};
        if (GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &ad)) {
            mtime = ad.ftLastWriteTime;
            sizeLow = ad.nFileSizeLow;
        } else {
            mtime.dwLowDateTime = mtime.dwHighDateTime = 0;
            sizeLow = 0;
        }
    }

    void RefreshHeadingFromDisk() {
        std::wstring v;
        if (ReadFirstLine(m_headingVersionPath, v) && !v.empty()) {
            m_heading = v;
            m_mirrorVer = v;
        } else {
            m_heading = kDefaultTitle;
            m_mirrorVer.clear();
        }
        RebuildAboutRows();
        GetFileTimesSimple(m_headingVersionPath, m_imgVerMtime, m_imgVerSize);
    }

    void RefreshStatusFromDisk() {
        std::wstring v;
        if (!ReadFirstLine(m_wallnamePath, v)) return;
        if (EqualsNoCase(v, L"exit")) {
            BeginShutdown(true);
            return;
        }
        std::wstring next = v.empty() ? kDefaultStatus : v;
        if (next != m_status) {
            m_status = next;
            if (m_hwnd) InvalidateRect(m_hwnd, NULL, FALSE);
            if (m_hwndMini && !m_wallVisible) RenderMiniLayered();
        }
    }

    void RefreshButtonVisibility() {
        bool showBtns = false;
        std::wstring imageState = ReadRegString(
            HKEY_LOCAL_MACHINE,
            L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Setup\\State",
            L"ImageState", Wow64ViewFlag());
        if (_wcsicmp(imageState.c_str(), L"IMAGE_STATE_COMPLETE") == 0) showBtns = true;
        if (!showBtns && IsExplorerRunning()) showBtns = true;
        if (!showBtns && FileExists(L"X://Windows//PanDaPE//Icon//X.ico")) showBtns = true;

        bool showClose = showBtns && !DirExists(m_wallDir + L"\\Set");
        if (showBtns != m_showMinBtn || showClose != m_showCloseBtn) {
            m_showMinBtn = showBtns;
            m_showCloseBtn = showClose;
            if (m_hoverBtn != 0) {
                bool still = (m_hoverBtn == 1 && m_showCloseBtn) || (m_hoverBtn == 2 && m_showMinBtn);
                if (!still) m_hoverBtn = 0;
            }
            if (m_hwnd) InvalidateRect(m_hwnd, NULL, FALSE);
        }
    }

    std::wstring PickWallpaperPath() const {
        std::wstring custom = m_wallDir + L"\\Set\\BG.jpg";
        if (FileExists(custom)) return custom;
        std::wstring bundled = m_exeDir + L"\\bg.jpg";
        if (FileExists(bundled)) return bundled;
        // Also try PNG / BMP external overrides in case user supplies them.
        std::wstring customPng = m_wallDir + L"\\Set\\BG.png";
        if (FileExists(customPng)) return customPng;
        std::wstring sysWall = ReadRegString(HKEY_CURRENT_USER, L"Control Panel\\Desktop", L"WallPaper", 0);
        if (!sysWall.empty() && FileExists(sysWall)) return sysWall;
        std::wstring win = GetWindowsDirPath();
        std::wstring img0 = win + L"\\Web\\Wallpaper\\Windows\\img0.jpg";
        if (FileExists(img0)) return img0;
        std::wstring bliss = win + L"\\Web\\Wallpaper\\Bliss.bmp";
        if (FileExists(bliss)) return bliss;
        return L"";
    }

    void RefreshWallpaperSource(bool force) {
        std::wstring path = PickWallpaperPath();
        FILETIME mtime = {};
        DWORD sizeLow = 0;
        GetFileTimesSimple(path, mtime, sizeLow);
        bool changed = force || (path != m_wallPaperPath) ||
                       (CompareFileTime(&mtime, &m_wallPaperMtime) != 0) || (sizeLow != m_wallPaperSize);
        if (!changed) return;
        m_wallPaperPath = path;
        m_wallPaperMtime = mtime;
        m_wallPaperSize = sizeLow;
        bool loaded = !path.empty() && LoadWallpaperFromFile(path);
        if (!loaded) {
            m_wallImg.reset();
            if (m_wallStream) {
                m_wallStream->Release();
                m_wallStream = NULL;
            }
        }
        RebuildWallpaperCache();
        if (m_hwnd) InvalidateRect(m_hwnd, NULL, FALSE);
    }

    bool LoadWallpaperFromFile(const std::wstring& path) {
        std::vector<BYTE> data;
        if (!ReadWholeFileBytes(path, data, 64 * 1024 * 1024)) return false;
        HGLOBAL hMem = GlobalAlloc(GMEM_MOVEABLE, (SIZE_T)data.size());
        if (!hMem) return false;
        void* dst = GlobalLock(hMem);
        if (!dst) {
            GlobalFree(hMem);
            return false;
        }
        memcpy(dst, &data[0], data.size());
        GlobalUnlock(hMem);

        IStream* stream = NULL;
        if (FAILED(CreateStreamOnHGlobal(hMem, TRUE, &stream)) || !stream) {
            GlobalFree(hMem);
            return false;
        }
        Image* img = Image::FromStream(stream, FALSE);
        if (!img || img->GetLastStatus() != Ok || img->GetWidth() == 0 || img->GetHeight() == 0) {
            delete img;
            stream->Release();
            return false;
        }
        m_wallImg.reset();
        if (m_wallStream) {
            m_wallStream->Release();
            m_wallStream = NULL;
        }
        m_wallStream = stream;
        m_wallImg.reset(img);
        return true;
    }

    void EnsureSurfaces() {
        if (m_clientW <= 0 || m_clientH <= 0) {
            RECT cr = {};
            if (m_hwnd && GetClientRect(m_hwnd, &cr)) {
                m_clientW = cr.right - cr.left;
                m_clientH = cr.bottom - cr.top;
            }
            if (m_clientW <= 0 || m_clientH <= 0) {
                m_clientW = m_monitorRect.right - m_monitorRect.left;
                m_clientH = m_monitorRect.bottom - m_monitorRect.top;
            }
        }
        if (!m_bgSurface.hdc || m_bgSurface.w != m_clientW || m_bgSurface.h != m_clientH) {
            m_bgSurface.Create(m_clientW, m_clientH);
            RebuildWallpaperCache();
        }
        if (!m_frameSurface.hdc || m_frameSurface.w != m_clientW || m_frameSurface.h != m_clientH) {
            m_frameSurface.Create(m_clientW, m_clientH);
        }
    }

    // Light blurred wallpaper backdrop: multi-pass down/up scaling (HALFTONE)
    // plus ONE uniform light scrim over the whole screen (zero gradient bands).
    void RebuildWallpaperCache() {
        if (!m_bgSurface.hdc || m_bgSurface.w <= 0 || m_bgSurface.h <= 0) return;
        const int w = m_clientW;
        const int h = m_clientH;

        {
            Graphics g(m_bgSurface.hdc);
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
            SolidBrush pageBrush(m_pal.pageBg);
            g.FillRectangle(&pageBrush, 0, 0, w, h);
            if (m_wallImg) {
                UINT iw = m_wallImg->GetWidth();
                UINT ih = m_wallImg->GetHeight();
                if (iw > 0 && ih > 0) {
                    double scaleX = (double)w / (double)iw;
                    double scaleY = (double)h / (double)ih;
                    double sc = scaleX > scaleY ? scaleX : scaleY;
                    double srcW = (double)w / sc;
                    double srcH = (double)h / sc;
                    int srcX = ClampI((int)((iw - srcW) * 0.5), 0, (int)iw - 1);
                    int srcY = ClampI((int)((ih - srcH) * 0.5), 0, (int)ih - 1);
                    if ((UINT)(srcX + srcW) > iw) srcW = iw - srcX;
                    if ((UINT)(srcY + srcH) > ih) srcH = ih - srcY;
                    g.DrawImage(m_wallImg.get(), Rect(0, 0, w, h), srcX, srcY, (int)srcW, (int)srcH, UnitPixel, NULL, NULL, NULL);
                }
            }
        }

        if (m_wallImg && !m_clearWallpaper && m_bgSurface.bits) {
            GdiFlush();  // flush wallpaper draw before touching raw DIB pixels
            float sigmaPx = (float)ui::kBlurSigma * m_scale;
            ApplyGaussianBlurSurface((BYTE*)m_bgSurface.bits, w, h, sigmaPx);
            GdiFlush();
        }

        {
            Graphics g(m_bgSurface.hdc);
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            Color scrimColor = m_clearWallpaper ? Color(162, 250, 250, 250) : m_pal.micaOverlay;
            SolidBrush scrim(scrimColor);
            g.FillRectangle(&scrim, 0, 0, w, h);
        }
    }

    void ApplyTaskbarPolicy() {
        if (m_noTaskbarHide) return;
        if (m_wallVisible && m_hideTaskbarState) {
            SetTaskbarVisibleAll(false);
        }
    }

    void ShowMainWall() {
        if (m_exiting || !m_hwnd) return;
        m_wallVisible = true;
        m_hideTaskbarState = !m_noTaskbarHide;
        if (IsIconic(m_hwnd)) ShowWindow(m_hwnd, SW_RESTORE);
        ShowWindow(m_hwnd, SW_SHOWNOACTIVATE);
        SyncMonitorBounds(false);
        SetWindowPos(m_hwnd, HWND_TOP, 0, 0, 0, 0,
                     SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        if (m_hwndMini) ShowWindow(m_hwndMini, SW_HIDE);
        ApplyTaskbarPolicy();
        InvalidateRect(m_hwnd, NULL, FALSE);
    }

    void HideWallInternal() {
        if (m_exiting || !m_hwnd) return;
        m_wallVisible = false;
        m_hideTaskbarState = false;
        SetTaskbarVisibleAll(true);
        ShowWindow(m_hwnd, SW_HIDE);
        if (!m_hwndMini) {
            RECT r = m_monitorRect;
            DWORD exMini = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
            m_hwndMini = CreateWindowExW(exMini, kMiniClassName, L"PanDaSys 部署中", WS_POPUP,
                                         r.right - S(ui::kMiniW) - S(ui::kMiniScreenGap),
                                         r.bottom - S(ui::kMiniH) - S(ui::kMiniScreenGap),
                                         S(ui::kMiniW), S(ui::kMiniH),
                                         NULL, NULL, m_hInst, this);
        }
        if (m_hwndMini) {
            UpdateMiniWindowPlacement();
            ShowWindow(m_hwndMini, SW_SHOWNOACTIVATE);
            RenderMiniLayered();
        }
    }

    void BeginShutdown(bool deleteWallname) {
        if (m_exiting) return;
        m_exiting = true;
        m_wallVisible = false;
        m_hideTaskbarState = false;
        SetTaskbarVisibleAll(true);
        if (deleteWallname) {
            DeleteFileW(m_wallnamePath.c_str());
        }
        if (m_hwndMini) {
            DestroyWindow(m_hwndMini);
            m_hwndMini = NULL;
        }
        if (m_hwnd) {
            KillTimer(m_hwnd, kTimerId);
            KillTimer(m_hwnd, kAnimTimerId);
            DestroyWindow(m_hwnd);
            m_hwnd = NULL;
        }
    }

    void SyncMonitorBounds(bool bringAboveDesktop) {
        if (!m_hwnd || m_exiting) return;
        RECT target = GetPrimaryMonitorRect();
        m_monitorRect = target;
        UINT flags = SWP_NOZORDER | SWP_NOACTIVATE | (m_wallVisible ? SWP_SHOWWINDOW : 0);
        SetWindowPos(m_hwnd, NULL, target.left, target.top,
                     target.right - target.left, target.bottom - target.top, flags);
        if (m_wallVisible && !IsWindowVisible(m_hwnd)) {
            ShowWindow(m_hwnd, SW_SHOWNOACTIVATE);
        }
        if (m_wallVisible && bringAboveDesktop) {
            SetWindowPos(m_hwnd, HWND_TOP, 0, 0, 0, 0,
                         SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        RECT cr = {};
        GetClientRect(m_hwnd, &cr);
        int nw = cr.right - cr.left;
        int nh = cr.bottom - cr.top;
        if (nw != m_clientW || nh != m_clientH) {
            m_clientW = nw;
            m_clientH = nh;
            EnsureSurfaces();
            RebuildWallpaperCache();
        }
        ApplyTaskbarPolicy();
        UpdateMiniWindowPlacement();
        InvalidateRect(m_hwnd, NULL, FALSE);
    }

    // Position mini toast relative to the REAL taskbar window rectangle so the
    // shell never overlaps/clips it (SPI_GETWORKAREA alone proved unreliable).
    void UpdateMiniWindowPlacement() {
        if (!m_hwndMini) return;
        RECT mon = GetPrimaryMonitorRect();
        m_monitorRect = mon;
        int mw = S(ui::kMiniW);
        int mh = S(ui::kMiniH);
        int bottomLimit = mon.bottom;
        HWND tray = FindWindowW(L"Shell_TrayWnd", NULL);
        if (tray && IsWindowVisible(tray)) {
            RECT trc = {};
            if (GetWindowRect(tray, &trc)) {
                // Only treat as bottom taskbar if it spans horizontally and sits near bottom.
                int monH = mon.bottom - mon.top;
                if (trc.top >= mon.top + monH * 2 / 3 && trc.right > trc.left &&
                    (trc.right - trc.left) >= (mon.right - mon.left) / 2) {
                    bottomLimit = trc.top;
                }
            }
        }
        int x = mon.right - mw - S(ui::kMiniScreenGap);
        int y = bottomLimit - mh - S(ui::kMiniScreenGap);
        if (y < mon.top + S(ui::kMiniScreenGap)) y = mon.top + S(ui::kMiniScreenGap);
        SetWindowPos(m_hwndMini, HWND_TOPMOST, x, y, mw, mh,
                     SWP_NOACTIVATE | (m_wallVisible ? 0 : SWP_SHOWWINDOW));
    }

    struct ButtonRects {
        bool closeVisible;
        bool minVisible;
        RECT closeRc;
        RECT minRc;
    };

    ButtonRects GetButtonRects(int clientW) const {
        ButtonRects br = {};
        br.closeVisible = m_showCloseBtn;
        br.minVisible = m_showMinBtn;
        int sz = S(ui::kBtnSize);
        int gap = S(ui::kBtnGap);
        int right = clientW - S(ui::kPadOuter);
        int top = S(ui::kPadOuter);
        if (br.minVisible) {
            br.minRc.left = right - sz;
            br.minRc.top = top;
            br.minRc.right = right;
            br.minRc.bottom = top + sz;
        }
        int nextRight = br.minVisible ? (br.minRc.left - gap) : right;
        if (br.closeVisible) {
            br.closeRc.left = nextRight - sz;
            br.closeRc.top = top;
            br.closeRc.right = nextRight;
            br.closeRc.bottom = top + sz;
        }
        return br;
    }

    static bool PtInRect(const RECT& r, int x, int y) {
        return r.right > r.left && x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    }

    int HitTestMainBtn(int x, int y) const {
        ButtonRects br = GetButtonRects(m_clientW);
        if (br.closeVisible && PtInRect(br.closeRc, x, y)) return 1;
        if (br.minVisible && PtInRect(br.minRc, x, y)) return 2;
        return 0;
    }

    bool HitTestAbout(int x, int y) const {
        return PtInRect(m_aboutHitRect, x, y);
    }

    static void MakeFormat(StringFormat& sf, StringAlignment hAlign, StringAlignment vAlign) {
        sf.SetFormatFlags(StringFormatFlagsNoWrap);
        sf.SetHotkeyPrefix(HotkeyPrefixNone);
        sf.SetTrimming(StringTrimmingNone);
        sf.SetAlignment(hAlign);
        sf.SetLineAlignment(vAlign);
    }

    float MeasureText(Graphics& g, const std::wstring& text, const Font* font) {
        const Font* f = PickFont(text, font);
        if (text.empty() || !f) return 0.f;
        StringFormat sf(StringFormatFlagsNoWrap);
        MakeFormat(sf, StringAlignmentNear, StringAlignmentCenter);
        RectF box(0.f, 0.f, 0.f, 0.f);
        g.MeasureString(text.c_str(), (INT)text.size(), f,
                        RectF(0.f, 0.f, 32767.f, 1000.f), &sf, &box);
        return box.Width;
    }

    std::wstring FitText(Graphics& g, const std::wstring& text, const Font* font, float maxW) {
        if (text.empty()) return L"";
        if (maxW <= 0.f) return L"";
        if (MeasureText(g, text, font) <= maxW) return text;
        const std::wstring ell = L"…";
        if (MeasureText(g, ell, font) > maxW) return L"";
        size_t lo = 0, hi = text.size() - 1;
        while (lo < hi) {
            size_t mid = (lo + hi + 1) / 2;
            std::wstring cand = text.substr(0, mid) + ell;
            if (MeasureText(g, cand, font) <= maxW) lo = mid;
            else hi = mid - 1;
        }
        return text.substr(0, lo) + ell;
    }

    // Measure actual rendered ink bounds once per Font object so vertical alignment
    // never depends on GDI+ line-spacing/leading padding.
    void GetInkMetrics(const Font* f, float& outCenterOffset, float& outInkH) {
        std::map<const Font*, std::pair<float, float>>::iterator it = m_inkCache.find(f);
        if (it != m_inkCache.end()) {
            outCenterOffset = it->second.first;
            outInkH = it->second.second;
            return;
        }
        outInkH = f->GetSize() * 0.88f;
        outCenterOffset = f->GetSize() * 0.80f;
        const REAL rcY = 8.0f;
        Bitmap bmp(256, 128, PixelFormat32bppPARGB);
        {
            Graphics g(&bmp);
            g.Clear(Color(0, 0, 0, 0));
            g.SetTextRenderingHint(TextRenderingHintAntiAlias);
            SolidBrush b(Color(255, 255, 255, 255));
            StringFormat sf(StringFormatFlagsNoWrap);
            MakeFormat(sf, StringAlignmentNear, StringAlignmentNear);
            RectF rc(4.0f, rcY, 248.0f, 116.0f);
            g.DrawString(L"国Hg", 3, f, rc, &sf, &b);
        }
        BitmapData bd = {};
        Rect lockRc(0, 0, 256, 128);
        if (bmp.LockBits(&lockRc, ImageLockModeRead, PixelFormat32bppPARGB, &bd) == Ok) {
            int minY = 128, maxY = -1;
            for (int y = 0; y < 128; ++y) {
                const BYTE* row = (const BYTE*)bd.Scan0 + (size_t)y * (size_t)bd.Stride;
                for (int x = 0; x < 256; ++x) {
                    if (row[x * 4 + 3] > 24) {
                        if (y < minY) minY = y;
                        if (y > maxY) maxY = y;
                        break;
                    }
                }
            }
            bmp.UnlockBits(&bd);
            if (maxY >= minY) {
                outInkH = (float)(maxY - minY + 1);
                float inkTopFromRectY = (float)minY - rcY;
                outCenterOffset = inkTopFromRectY + outInkH * 0.5f;
            }
        }
        m_inkCache[f] = std::make_pair(outCenterOffset, outInkH);
    }

    float GetInkHeight(const Font* font) {
        if (!font) return (float)S(12);
        float co = 0.f, ih = 0.f;
        GetInkMetrics(font, co, ih);
        return ih;
    }

    // Draws text such that its VISUAL INK center lands exactly on rc's vertical center.
    void DrawTextLine(Graphics& g, const std::wstring& text, const Font* font,
                      const RectF& rc, StringAlignment hAlign, const Color& fg) {
        if (text.empty()) return;
        const Font* f = PickFont(text, font);
        if (!f) return;
        float centerOffset = 0.f, inkH = 0.f;
        GetInkMetrics(f, centerOffset, inkH);
        float cy = rc.Y + rc.Height * 0.5f;
        float drawY = cy - centerOffset;
        float drawH = std::max(rc.Height, f->GetSize() * 3.5f);
        StringFormat sf(StringFormatFlagsNoWrap);
        MakeFormat(sf, hAlign, StringAlignmentNear);
        SolidBrush brush(fg);
        g.DrawString(text.c_str(), (INT)text.size(), f, RectF(rc.X, drawY, rc.Width, drawH), &sf, &brush);
    }

    void DrawWindowButton(Graphics& g, const RECT& rc, bool hover, bool pressed, bool closeStyle) {
        if (rc.right <= rc.left) return;
        float x = (float)rc.left, y = (float)rc.top;
        float w = (float)(rc.right - rc.left), h = (float)(rc.bottom - rc.top);
        // Ghost caption button: transparent at rest, neutral wash on hover; only the
        // close button turns muted red. No permanent tile and no outline.
        Color bg(0, 0, 0, 0);
        Color iconColor = m_pal.detail;
        if (closeStyle) {
            if (pressed) {
                bg = m_pal.dangerPressed;
                iconColor = m_pal.onAccent;
            } else if (hover) {
                bg = m_pal.danger;
                iconColor = m_pal.onAccent;
            }
        } else {
            if (pressed) {
                bg = Color(30, 0, 0, 0);
                iconColor = m_pal.title;
            } else if (hover) {
                bg = Color(18, 0, 0, 0);
                iconColor = m_pal.title;
            }
        }
        if (bg.GetA() > 0) {
            GraphicsPath path;
            BuildRoundRect(path, RectF(x, y, w, h), (REAL)S(ui::kBtnRadius));
            SolidBrush b(bg);
            g.FillPath(&b, &path);
        }

        float cx = x + w * 0.5f, cy = y + h * 0.5f;
        Pen iconPen(iconColor, std::max(1.5f, m_scale * 1.6f));
        iconPen.SetStartCap(LineCapRound);
        iconPen.SetEndCap(LineCapRound);
        if (closeStyle) {
            float d = w * 0.14f;
            g.DrawLine(&iconPen, cx - d, cy - d, cx + d, cy + d);
            g.DrawLine(&iconPen, cx + d, cy - d, cx - d, cy + d);
        } else {
            float d = w * 0.14f;
            g.DrawLine(&iconPen, cx - d, cy, cx + d, cy);
        }
    }

    // Vector chip icon (ported from HSpec DrawGlyph geometry, 24-unit box).
    void DrawHwGlyph(Graphics& g, int kind, float x, float y, float sz, const Color& col) {
        Pen pen(col, std::max(1.5f, sz * 0.072f));
        pen.SetStartCap(LineCapRound);
        pen.SetEndCap(LineCapRound);
        REAL u = sz / 24.0f;
        if (kind == 0) {
            GraphicsPath p;
            BuildRoundRect(p, RectF(x + 5.f * u, y + 5.f * u, 14.f * u, 14.f * u), 2.f * u);
            g.DrawPath(&pen, &p);
            Pen inner(col, std::max(1.3f, sz * 0.06f));
            g.DrawRectangle(&inner, x + 9.5f * u, y + 9.5f * u, 5.f * u, 5.f * u);
            for (int i = 0; i < 3; i++) {
                float t = x + (8.0f + i * 4.0f) * u;
                g.DrawLine(&pen, t, y + 2.f * u, t, y + 5.f * u);
                g.DrawLine(&pen, t, y + 19.f * u, t, y + 22.f * u);
                float v = y + (8.0f + i * 4.0f) * u;
                g.DrawLine(&pen, x + 2.f * u, v, x + 5.f * u, v);
                g.DrawLine(&pen, x + 19.f * u, v, x + 22.f * u, v);
            }
        } else {
            GraphicsPath p;
            BuildRoundRect(p, RectF(x + 2.f * u, y + 7.f * u, 20.f * u, 10.f * u), 1.5f * u);
            g.DrawPath(&pen, &p);
            Pen slot(col, std::max(1.2f, sz * 0.055f));
            g.DrawLine(&slot, x + 8.5f * u, y + 12.f * u, x + 8.5f * u, y + 17.f * u);
            g.DrawLine(&slot, x + 14.5f * u, y + 12.f * u, x + 14.5f * u, y + 17.f * u);
            for (int i = 0; i < 5; i++) {
                float t = x + (4.0f + i * 4.0f) * u;
                g.DrawLine(&slot, t, y + 17.f * u, t, y + 19.f * u);
            }
        }
    }

    void DrawInfoGlyph(Graphics& g, float cx, float cy, float d, const Color& col) {
        REAL r = d * 0.5f;
        Pen ring(col, std::max(1.4f, d * 0.09f));
        g.DrawEllipse(&ring, cx - r, cy - r, d, d);
        Pen bar(col, std::max(1.6f, d * 0.11f));
        bar.SetStartCap(LineCapRound);
        bar.SetEndCap(LineCapRound);
        g.DrawLine(&bar, cx, cy - d * 0.08f, cx, cy + d * 0.28f);
        SolidBrush dot(col);
        float dr = std::max(1.2f, d * 0.075f);
        g.FillEllipse(&dot, cx - dr, cy - d * 0.30f - dr, dr * 2.f, dr * 2.f);
    }

    void DrawChevron(Graphics& g, float cx, float cy, float sz, float angleDeg, const Color& col) {
        Pen p(col, std::max(1.4f, m_scale * 1.5f));
        p.SetStartCap(LineCapRound);
        p.SetEndCap(LineCapRound);
        float h = sz * 0.24f;
        // Down-pointing v at 0 deg; rotates to an up-pointing chevron as the card expands.
        GraphicsState st = g.Save();
        g.TranslateTransform(cx, cy);
        g.RotateTransform(angleDeg);
        g.DrawLine(&p, -sz * 0.36f, -h, 0.f, h);
        g.DrawLine(&p, 0.f, h, sz * 0.36f, -h);
        g.Restore(st);
    }

    void DrawProgressBar(Graphics& g, float x, float y, float w, float h, int percent) {
        if (w <= 0.5f || h <= 0.5f) return;
        float rad = h * 0.5f;
        GraphicsPath track;
        BuildRoundRect(track, RectF(x, y, w, h), rad);
        SolidBrush tb(m_pal.barTrack);
        g.FillPath(&tb, &track);
        if (percent <= 0) return;
        float fillW = w * ((float)ClampI(percent, 0, 100) / 100.0f);
        if (fillW < h) fillW = h;
        if (fillW > w) fillW = w;
        GraphicsPath fill;
        BuildRoundRect(fill, RectF(x, y, fillW, h), rad);
        SolidBrush fb(m_pal.primary);
        g.FillPath(&fb, &fill);
    }

    // Shared block layout for CPU and RAM: chip on left, text column on right,
    // identical vertical metrics so top/bottom gaps are symmetric.
    void DrawHwBlock(Graphics& g, float cardX, float cardY, float cardW, float blockY,
                     int iconKind, const std::wstring& label, const std::wstring& value,
                     int percent, bool percentReady) {
        (void)cardY;
        float innerX = cardX + S(ui::kPadOuter);
        float innerW = cardW - 2.0f * S(ui::kPadOuter);
        float textX = innerX + S(ui::kChipSize) + S(ui::kGapInline);
        float textW = innerW - S(ui::kChipSize) - S(ui::kGapInline);

        float labelInkH = GetInkHeight(m_fontCardLabel.get());
        float valInkH = GetInkHeight(m_fontCardValue.get());
        float labelCenterY = blockY + labelInkH * 0.5f;  // blockY = label ink top
        float valInkTop = blockY + labelInkH + S(ui::kLabelValueGap);
        float valCenterY = valInkTop + valInkH * 0.5f;
        float textGroupBottom = valInkTop + valInkH;

        float chipSize = (float)S(ui::kChipSize);
        float chipY = (blockY + textGroupBottom - chipSize) * 0.5f;
        GraphicsPath chipPath;
        BuildRoundRect(chipPath, RectF(innerX, chipY, chipSize, chipSize), (REAL)S(ui::kChipRadius));
        SolidBrush chipBrush(m_pal.chipBg);
        g.FillPath(&chipBrush, &chipPath);
        float iconSz = chipSize * (22.0f / 36.0f);
        DrawHwGlyph(g, iconKind, innerX + (chipSize - iconSz) * 0.5f, chipY + (chipSize - iconSz) * 0.5f, iconSz, m_pal.chipFg);

        // Row 1: label (left) + usage percent (right), sharing exact visual center Y.
        wchar_t pctBuf[32] = {};
        if (percentReady) swprintf(pctBuf, 32, L"%d%%", ClampI(percent, 0, 100));
        else swprintf(pctBuf, 32, L"--%%");
        DrawTextLine(g, label, m_fontCardLabel.get(),
                     RectF(textX, labelCenterY - S(ui::kLabelH) * 0.5f, textW, (REAL)S(ui::kLabelH)),
                     StringAlignmentNear, m_pal.detail);
        DrawTextLine(g, pctBuf, m_fontCardPercent.get(),
                     RectF(textX, labelCenterY - S(ui::kLabelH) * 0.5f, textW, (REAL)S(ui::kLabelH)),
                     StringAlignmentFar, m_pal.title);

        // Row 2: hardware model / memory capacity.
        DrawTextLine(g, FitText(g, value, m_fontCardValue.get(), textW), m_fontCardValue.get(),
                     RectF(textX, valCenterY - S(ui::kValueH) * 0.5f, textW, (REAL)S(ui::kValueH)),
                     StringAlignmentNear, m_pal.title);

        // Row 3: uniform thin progress bar at exact gap below value ink bottom.
        float barY = textGroupBottom + S(ui::kValueBarGap);
        DrawProgressBar(g, textX, barY, textW, (REAL)S(ui::kBarH), percentReady ? percent : 0);
    }

    float ComputeHwBlockH() {
        float lh = GetInkHeight(m_fontCardLabel.get());
        float vh = GetInkHeight(m_fontCardValue.get());
        return lh + S(ui::kLabelValueGap) + vh + S(ui::kValueBarGap) + S(ui::kBarH);
    }

    float ComputeCardH() {
        return 2.0f * S(ui::kPadOuter) + 2.0f * ComputeHwBlockH() + S(ui::kGapSection);
    }

    float ComputeAboutExpandedH() const {
        int n = (int)m_aboutRows.size();
        if (n <= 0) n = 1;
        float dip = ui::kAboutHeadH + ui::kAboutBodyGap +
                    n * ui::kAboutRowH + (n - 1) * ui::kAboutRowGap + ui::kAboutBottomPad;
        return (float)S(dip);
    }

    void AboutTargetRects(RECT& collapsedRc, RECT& expandedRc) const {
        float collapsedH = (float)S(ui::kAboutCollapsedH);
        float expandedH = ComputeAboutExpandedH();
        // Right-bottom anchored; keep expanded card clear of the bottom-left sysinfo card.
        float cardW = (float)std::min(m_clientW - 2 * S(ui::kPadOuter), S(ui::kCardW));
        float maxW = (float)m_clientW - cardW - 3.0f * (float)S(ui::kPadOuter);
        if (maxW < (float)S(280)) maxW = (float)(m_clientW - 2 * S(ui::kPadOuter));
        float expandedW = std::min((float)S(ui::kAboutExpandedW), maxW);
        float bottom = (float)(m_clientH - S(ui::kAboutBottomMargin));
        float rightEdge = (float)(m_clientW - S(ui::kPadOuter));
        float collapsedW = m_collapsedWCachePx;
        if (collapsedW <= 0.f) collapsedW = (float)S(230);

        collapsedRc.right = (LONG)std::lround(rightEdge);
        collapsedRc.left = (LONG)std::lround(rightEdge - collapsedW);
        collapsedRc.bottom = (LONG)std::lround(bottom);
        collapsedRc.top = (LONG)std::lround(bottom - collapsedH);

        expandedRc.right = (LONG)std::lround(rightEdge);
        expandedRc.left = (LONG)std::lround(rightEdge - expandedW);
        expandedRc.bottom = (LONG)std::lround(bottom);
        expandedRc.top = (LONG)std::lround(bottom - expandedH);
    }

    void DrawAbout(Graphics& g, RECT& outCardRect) {
        RECT cr = {}, er = {};
        AboutTargetRects(cr, er);
        const std::wstring headName = L"PanDaSys-OSC";
        const std::wstring headVer = m_oscVer.empty() ? std::wstring() : (L" " + m_oscVer);
        const float nameVerGap = m_oscVer.empty() ? 0.f : (float)S(8.0f);
        float nameW = MeasureText(g, headName, m_fontAbout.get());
        float verW = headVer.empty() ? 0.f : MeasureText(g, headVer, m_fontAbout.get());
        // Measure real collapsed width once per paint so text width stays exact.
        {
            float wantW = S(ui::kAboutPadX) * 2.0f + S(ui::kAboutIcon) + S(ui::kGapInline) +
                          nameW + nameVerGap + verW + S(ui::kGapInline) + S(ui::kAboutChevron);
            m_collapsedWCachePx = wantW;
            LONG rightEdge = cr.right;
            cr.left = (LONG)std::lround((float)rightEdge - wantW);
        }

        float t = EaseInOutCubic(m_aboutProgress);
        float l = LerpF((float)cr.left, (float)er.left, t);
        float r = LerpF((float)cr.right, (float)er.right, t);
        float b = LerpF((float)cr.bottom, (float)er.bottom, t);
        float tp = LerpF((float)cr.top, (float)er.top, t);
        float w = r - l, h = b - tp;
        float rad = LerpF((float)S(ui::kAboutCollapsedH) * 0.5f, (REAL)S(ui::kCardRadius), t);
        float collapsedH = (float)S(ui::kAboutCollapsedH);

        outCardRect.left = (LONG)std::lround(l);
        outCardRect.top = (LONG)std::lround(tp);
        outCardRect.right = (LONG)std::lround(r);
        outCardRect.bottom = (LONG)std::lround(b);
        m_aboutHitRect = outCardRect;

        GraphicsState state = g.Save();
        GraphicsPath clipPath;
        BuildRoundRect(clipPath, RectF(l, tp, w, h), rad);
        g.SetClip(&clipPath);

        bool active = m_hoverAbout || m_aboutPinned;
        SolidBrush bg(active ? m_pal.cardBgHover : m_pal.cardBg);
        g.FillPath(&bg, &clipPath);
        Pen borderPen(active ? m_pal.borderHover : m_pal.border, 1.0f);
        g.DrawPath(&borderPen, &clipPath);

        // Header geometry is identical in both states: fixed padding, fixed height.
        float padX = (REAL)S(ui::kAboutPadX);
        float iconD = (float)S(ui::kAboutIcon);
        float headCenterY = tp + collapsedH * 0.5f;
        float iconCx = l + padX + iconD * 0.5f;
        DrawInfoGlyph(g, iconCx, headCenterY, iconD * 0.86f, m_pal.chipFg);

        float textX = iconCx + iconD * 0.5f + S(ui::kGapInline);
        float chevronW = (float)S(ui::kAboutChevron);
        float chevronCx = r - padX - chevronW * 0.5f;
        float availTextW = std::max(0.f, (chevronCx - chevronW * 0.5f - S(ui::kGapInline)) - textX);
        if (!headVer.empty() && nameW + nameVerGap + verW <= availTextW + 1.f) {
            DrawTextLine(g, headName, m_fontAbout.get(),
                         RectF(textX, tp, nameW, collapsedH), StringAlignmentNear, m_pal.title);
            DrawTextLine(g, headVer, m_fontAbout.get(),
                         RectF(textX + nameW + nameVerGap, tp, verW, collapsedH), StringAlignmentNear, m_pal.detail);
        } else {
            DrawTextLine(g, FitText(g, headName + headVer, m_fontAbout.get(), availTextW), m_fontAbout.get(),
                         RectF(textX, tp, availTextW, collapsedH), StringAlignmentNear, m_pal.title);
        }

        // Chevron rotates smoothly between down (collapsed) and up (expanded).
        DrawChevron(g, chevronCx, headCenterY, chevronW, t * 180.0f, m_pal.detail);

        // Detail rows fade + rise as the card expands; clipped to rounded card bounds.
        float alphaFactor = ClampF((m_aboutProgress - 0.30f) / 0.70f, 0.f, 1.f);
        if (alphaFactor > 0.01f) {
            float rise = (1.0f - alphaFactor) * (float)S(8.0f);
            float bodyTop = tp + S(ui::kAboutHeadH) + S(ui::kAboutBodyGap) + rise;
            float rowH = (float)S(ui::kAboutRowH);
            float rowGap = (float)S(ui::kAboutRowGap);
            float keyW = (float)S(72.0f);
            float bodyPadX = (REAL)S(ui::kAboutPadX);
            for (size_t i = 0; i < m_aboutRows.size(); ++i) {
                float ry = bodyTop + i * (rowH + rowGap);
                if (ry + rowH > tp + h - S(ui::kAboutBottomPad) + rowGap) break;
                Color keyCol((BYTE)(m_pal.detail.GetA() * alphaFactor), m_pal.detail.GetR(), m_pal.detail.GetG(), m_pal.detail.GetB());
                Color valCol((BYTE)(m_pal.title.GetA() * alphaFactor), m_pal.title.GetR(), m_pal.title.GetG(), m_pal.title.GetB());
                DrawTextLine(g, m_aboutRows[i].first, m_fontAbout.get(),
                             RectF(l + bodyPadX, ry, keyW, rowH), StringAlignmentNear, keyCol);
                float vx = l + bodyPadX + keyW + S(ui::kGapInline);
                float vw = std::max(0.f, w - bodyPadX - (vx - l));
                DrawTextLine(g, FitText(g, m_aboutRows[i].second, m_fontAbout.get(), vw), m_fontAbout.get(),
                             RectF(vx, ry, vw, rowH), StringAlignmentNear, valCol);
            }
        }
        g.Restore(state);
    }

    void PaintMain(HWND hWnd) {
        PAINTSTRUCT ps = {};
        HDC hdcPaint = BeginPaint(hWnd, &ps);
        EnsureSurfaces();
        if (m_frameSurface.hdc && m_bgSurface.hdc) {
            BitBlt(m_frameSurface.hdc, 0, 0, m_clientW, m_clientH, m_bgSurface.hdc, 0, 0, SRCCOPY);
            {
                Graphics g(m_frameSurface.hdc);
                g.SetSmoothingMode(SmoothingModeAntiAlias);
                g.SetTextRenderingHint(TextRenderingHintAntiAlias);

                // Top-left heading + subtitle positioned by TRUE ink edges (not font line boxes).
                float centerW = (float)(m_clientW - 2 * S(ui::kPadOuter));
                if (centerW < S(120)) centerW = (float)m_clientW;
                float leftX = (float)S(ui::kPadOuter);
                float headingInkH = GetInkHeight(m_fontHeading.get());
                float headingInkTop = (float)S(ui::kTitleTop);
                float headingCenterY = headingInkTop + headingInkH * 0.5f;
                DrawTextLine(g, FitText(g, m_heading, m_fontHeading.get(), centerW),
                             m_fontHeading.get(), RectF(leftX, headingCenterY - S(ui::kHeadingBoxH) * 0.5f, centerW, (REAL)S(ui::kHeadingBoxH)),
                             StringAlignmentNear, m_pal.title);

                bool showSub = !m_status.empty() && m_status != m_heading;
                float subBottomInk = headingInkTop + headingInkH;
                if (showSub) {
                    float subInkH = GetInkHeight(m_fontSub.get());
                    float subInkTop = subBottomInk + S(ui::kTitleSubGap);
                    float subCenterY = subInkTop + subInkH * 0.5f;
                    DrawTextLine(g, FitText(g, m_status, m_fontSub.get(), centerW),
                                 m_fontSub.get(), RectF(leftX, subCenterY - S(ui::kSubBoxH) * 0.5f, centerW, (REAL)S(ui::kSubBoxH)),
                                 StringAlignmentNear, m_pal.detail);
                    subBottomInk = subInkTop + subInkH;
                }

                // Bottom about pill / expandable card (bottom edge anchored).
                RECT aboutRect = {};
                DrawAbout(g, aboutRect);

                // Bottom-left sysinfo card: height derived from real ink metrics so
                // top and bottom inner padding are BOTH exactly kPadOuter.
                float cardW = (float)std::min(m_clientW - 2 * S(ui::kPadOuter), S(ui::kCardW));
                if (cardW < S(200)) cardW = (float)m_clientW;
                float cardH = ComputeCardH();
                float cardX = (float)S(ui::kPadOuter);
                float cardY = (float)(m_clientH - S(ui::kAboutBottomMargin)) - cardH;
                float minCardY = subBottomInk + (float)S(ui::kGapSection);
                if (cardY < minCardY) cardY = minCardY;

                GraphicsPath cardPath;
                BuildRoundRect(cardPath, RectF(cardX, cardY, cardW, cardH), (REAL)S(ui::kCardRadius));
                SolidBrush cardBg(m_pal.cardBg);
                g.FillPath(&cardBg, &cardPath);
                Pen cardBorder(m_pal.border, 1.0f);
                g.DrawPath(&cardBorder, &cardPath);

                wchar_t memBuf[128] = {};
                swprintf(memBuf, 128, L"已用 %.2f / %.2f GB", m_memUsedGB, m_memTotalGB);
                float block1Y = cardY + S(ui::kPadOuter);
                DrawHwBlock(g, cardX, cardY, cardW, block1Y, 0, L"处理器", m_cpuName, m_cpuPercent, m_cpuValid);
                float block2Y = block1Y + ComputeHwBlockH() + S(ui::kGapSection);
                DrawHwBlock(g, cardX, cardY, cardW, block2Y, 1, L"内存", memBuf, m_memPercent, true);

                // Top-right window controls.
                ButtonRects br = GetButtonRects(m_clientW);
                if (br.closeVisible) {
                    DrawWindowButton(g, br.closeRc, m_hoverBtn == 1, m_downBtn == 1, true);
                }
                if (br.minVisible) {
                    DrawWindowButton(g, br.minRc, m_hoverBtn == 2, m_downBtn == 2, false);
                }
            }
            BitBlt(hdcPaint, 0, 0, m_clientW, m_clientH, m_frameSurface.hdc, 0, 0, SRCCOPY);
        }
        EndPaint(hWnd, &ps);
    }

    // Render mini toast into a 32bpp PARGB GDI+ bitmap, copy pixels to a DIB and
    // push with UpdateLayeredWindow: pixel-smooth rounded corners, no region jaggies.
    void RenderMiniLayered() {
        if (!m_hwndMini) return;
        RECT cr = {};
        GetClientRect(m_hwndMini, &cr);
        int w = cr.right - cr.left;
        int h = cr.bottom - cr.top;
        if (w <= 0 || h <= 0) {
            w = S(ui::kMiniW);
            h = S(ui::kMiniH);
        }

        Bitmap bmp(w, h, PixelFormat32bppPARGB);
        {
            Graphics g(&bmp);
            g.SetSmoothingMode(SmoothingModeAntiAlias);
            g.SetTextRenderingHint(TextRenderingHintAntiAlias);
            g.Clear(Color(0, 0, 0, 0));

            // Drop shadow baked into pixels (layered window does not need system shadow).
            GraphicsPath shP;
            BuildRoundRect(shP, RectF(1.f, 3.f, (REAL)w - 2.f, (REAL)h - 5.f), (REAL)S(15));
            SolidBrush shB(Color(24, 0, 0, 0));
            g.FillPath(&shB, &shP);

            GraphicsPath card;
            float inset = (REAL)S(2);
            BuildRoundRect(card, RectF(inset, inset, w - 2.f * inset, h - inset - S(3)), (REAL)S(14));
            SolidBrush bg(m_pal.cardBgHover);
            g.FillPath(&bg, &card);
            Pen border(m_hoverMiniRestore ? m_pal.borderHover : m_pal.border, 1.0f);
            g.DrawPath(&border, &card);

            // Ink-centered two-line stack: title + status, vertically centered in card.
            float cardH = (REAL)(h - inset - S(3));
            float titleInk = GetInkHeight(m_fontMiniTitle.get());
            float subInk = GetInkHeight(m_fontMiniSub.get());
            float lineGap = (float)S(4);
            float contentTop = inset + (cardH - (titleInk + lineGap + subInk)) * 0.5f;
            float titleCy = contentTop + titleInk * 0.5f;

            float leftPad = (float)S(ui::kMiniPadX);
            float dotSize = (float)S(8);
            float haloSize = (float)S(14);
            SolidBrush halo(m_pal.primarySoft);
            g.FillEllipse(&halo, leftPad, titleCy - haloSize * 0.5f, haloSize, haloSize);
            SolidBrush dotBg(m_pal.primary);
            g.FillEllipse(&dotBg, leftPad + (haloSize - dotSize) * 0.5f, titleCy - dotSize * 0.5f, dotSize, dotSize);

            float textX = leftPad + haloSize + S(ui::kGapInline);
            float textW = (float)w - textX - leftPad - S(8);
            DrawTextLine(g, L"部署进行中 · 点击恢复背景", m_fontMiniTitle.get(),
                         RectF(textX, contentTop, textW, titleInk), StringAlignmentNear, m_pal.title);
            DrawTextLine(g, FitText(g, m_status, m_fontMiniSub.get(), textW), m_fontMiniSub.get(),
                         RectF(textX, contentTop + titleInk + lineGap, textW, subInk), StringAlignmentNear, m_pal.detail);
        }

        BitmapData bd = {};
        Rect lockRc(0, 0, w, h);
        if (bmp.LockBits(&lockRc, ImageLockModeRead, PixelFormat32bppPARGB, &bd) != Ok) return;

        HDC screen = GetDC(NULL);
        HDC mem = CreateCompatibleDC(screen);
        BITMAPINFO bmi = {};
        bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        void* bits = NULL;
        HBITMAP dib = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &bits, NULL, 0);
        HBITMAP oldBmp = NULL;
        if (dib) oldBmp = (HBITMAP)SelectObject(mem, dib);

        if (dib && bits) {
            for (int y = 0; y < h; ++y) {
                const BYTE* srcRow = (const BYTE*)bd.Scan0 + (size_t)y * (size_t)bd.Stride;
                BYTE* dstRow = (BYTE*)bits + (size_t)y * (size_t)(w * 4);
                memcpy(dstRow, srcRow, (size_t)(w * 4));
            }
            RECT wr = {};
            GetWindowRect(m_hwndMini, &wr);
            POINT ptDst = {wr.left, wr.top};
            POINT ptSrc = {0, 0};
            SIZE sz = {w, h};
            BLENDFUNCTION bf = {};
            bf.BlendOp = AC_SRC_OVER;
            bf.SourceConstantAlpha = 255;
            bf.AlphaFormat = AC_SRC_ALPHA;
            UpdateLayeredWindow(m_hwndMini, screen, &ptDst, &sz, mem, &ptSrc, 0, &bf, ULW_ALPHA);
        }

        if (oldBmp && mem) SelectObject(mem, oldBmp);
        if (dib) DeleteObject(dib);
        if (mem) DeleteDC(mem);
        ReleaseDC(NULL, screen);
        bmp.UnlockBits(&bd);
    }

    static void TrackLeaveFor(HWND hwnd) {
        TRACKMOUSEEVENT tme = {};
        tme.cbSize = sizeof(tme);
        tme.dwFlags = TME_LEAVE;
        tme.hwndTrack = hwnd;
        TrackMouseEvent(&tme);
    }

    void EnsureAnimTimer() {
        if (!m_hwnd || m_exiting) return;
        if (!m_animTimerOn) {
            SetTimer(m_hwnd, kAnimTimerId, kAnimTimerMs, NULL);
            m_animTimerOn = true;
            m_animLastMs = GetTickCount();
        }
    }

    void UpdateAboutTargetFromHover() {
        float want = (m_hoverAbout || m_aboutPinned) ? 1.0f : 0.0f;
        if (want != m_aboutTarget) {
            m_aboutTarget = want;
            EnsureAnimTimer();
        } else if (m_aboutProgress != m_aboutTarget) {
            EnsureAnimTimer();
        }
    }

    void OnAnimTimer() {
        if (!m_hwnd || m_exiting) return;
        ULONGLONG now = GetTickCount();
        DWORD dt = (DWORD)(now - m_animLastMs);
        m_animLastMs = now;
        if (dt > 64) dt = 64;
        if (dt == 0) dt = 1;
        float step = (float)dt / 220.0f;
        if (m_aboutProgress < m_aboutTarget) {
            m_aboutProgress = (m_aboutProgress + step < m_aboutTarget) ? (m_aboutProgress + step) : m_aboutTarget;
        } else if (m_aboutProgress > m_aboutTarget) {
            m_aboutProgress = (m_aboutProgress - step > m_aboutTarget) ? (m_aboutProgress - step) : m_aboutTarget;
        }
        InvalidateRect(m_hwnd, NULL, FALSE);
        if (m_aboutProgress == m_aboutTarget) {
            KillTimer(m_hwnd, kAnimTimerId);
            m_animTimerOn = false;
        }
    }

    void OnTimerTick() {
        if (m_exiting) return;
        ++m_tick;
        RefreshStatusFromDisk();
        if (m_exiting) return;

        if (m_tick % 3 == 0) {
            RefreshMemory();
            RefreshCpuUsage();
            RECT mon = GetPrimaryMonitorRect();
            m_monitorRect = mon;
            RECT cur = {};
            if (m_hwnd && GetWindowRect(m_hwnd, &cur)) {
                bool diff = (cur.left != mon.left || cur.top != mon.top ||
                             cur.right - cur.left != mon.right - mon.left ||
                             cur.bottom - cur.top != mon.bottom - mon.top);
                if (diff) {
                    int newDpi = GetWindowDpiSafe(m_hwnd);
                    if (newDpi != m_dpi) {
                        m_dpi = newDpi;
                        UpdateScale();
                        RecreateFonts();
                    }
                    SyncMonitorBounds(true);
                } else if (m_wallVisible && m_hideTaskbarState && !m_noTaskbarHide) {
                    ApplyTaskbarPolicy();
                }
            }
            if (m_hwndMini && !m_wallVisible) {
                UpdateMiniWindowPlacement();
                RenderMiniLayered();
            }
            if (m_wallVisible) InvalidateRect(m_hwnd, NULL, FALSE);
        }

        if (m_tick % 10 == 0) {
            RefreshButtonVisibility();
            FILETIME mt = {};
            DWORD sz = 0;
            GetFileTimesSimple(m_headingVersionPath, mt, sz);
            if (CompareFileTime(&mt, &m_imgVerMtime) != 0 || sz != m_imgVerSize) {
                RefreshHeadingFromDisk();
                if (m_hwnd) InvalidateRect(m_hwnd, NULL, FALSE);
            }
            GetFileTimesSimple(m_oscVersionPath, mt, sz);
            if (CompareFileTime(&mt, &m_oscVerMtime) != 0 || sz != m_oscVerSize) {
                RefreshOscVer();
            }
            RefreshWallpaperSource(false);
        }
    }

public:
    LRESULT HandleMain(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam) {
        switch (msg) {
        case WM_ERASEBKGND:
            return 1;
        case WM_PAINT:
            PaintMain(hWnd);
            return 0;
        case WM_MOUSEACTIVATE:
            return MA_NOACTIVATE;
        case WM_TIMER:
            if (wParam == kTimerId) {
                OnTimerTick();
                return 0;
            }
            if (wParam == kAnimTimerId) {
                OnAnimTimer();
                return 0;
            }
            break;
        case WM_SYSCOMMAND:
            if ((wParam & 0xFFF0) == SC_MINIMIZE) {
                // Unified minimize path: full wall hides, toast shows above taskbar.
                HideWallInternal();
                return 0;
            }
            break;
        case WM_COPYDATA: {
            COPYDATASTRUCT* cds = reinterpret_cast<COPYDATASTRUCT*>(lParam);
            if (cds && cds->dwData == kCopyDataCmd && cds->cbData >= (DWORD)sizeof(int) && cds->lpData) {
                int action = *reinterpret_cast<const int*>(cds->lpData);
                if (action == CD_ShowWall) ShowMainWall();
                else if (action == CD_HideWall) HideWallInternal();
                else if (action == CD_ExitWall) BeginShutdown(false);
                return 1;
            }
            break;
        }
        case WM_DISPLAYCHANGE:
            SyncMonitorBounds(true);
            return 0;
        case WM_SETTINGCHANGE:
            RefreshWallpaperSource(false);
            SyncMonitorBounds(false);
            return 0;
        case WM_DEVICECHANGE:
            return TRUE;
        case WM_DPICHANGED: {
            int newDpi = (int)LOWORD(wParam);
            if (newDpi >= 48 && newDpi <= 960) {
                m_dpi = newDpi;
                UpdateScale();
                RecreateFonts();
            }
            SyncMonitorBounds(false);
            return 0;
        }
        case WM_SIZE:
            if (wParam != SIZE_MINIMIZED) {
                m_clientW = (int)LOWORD(lParam);
                m_clientH = (int)HIWORD(lParam);
                EnsureSurfaces();
                RebuildWallpaperCache();
                UpdateMiniWindowPlacement();
            } else {
                HideWallInternal();
            }
            return 0;
        case WM_MOUSEMOVE: {
            int x = (int)(short)LOWORD(lParam);
            int y = (int)(short)HIWORD(lParam);
            int hit = HitTestMainBtn(x, y);
            bool hovAbout = (hit == 0) && HitTestAbout(x, y);
            if (hit != m_hoverBtn || hovAbout != m_hoverAbout) {
                m_hoverBtn = hit;
                m_hoverAbout = hovAbout;
                UpdateAboutTargetFromHover();
                InvalidateRect(hWnd, NULL, FALSE);
            }
            if (hit != 0 || hovAbout) SetCursor(LoadCursorW(NULL, MAKEINTRESOURCEW(32649)));
            TrackLeaveFor(hWnd);
            return 0;
        }
        case WM_MOUSELEAVE:
            m_hoverBtn = 0;
            m_hoverAbout = false;
            m_downBtn = 0;
            UpdateAboutTargetFromHover();
            InvalidateRect(hWnd, NULL, FALSE);
            return 0;
        case WM_LBUTTONDOWN: {
            int x = (int)(short)LOWORD(lParam);
            int y = (int)(short)HIWORD(lParam);
            m_downBtn = HitTestMainBtn(x, y);
            m_downAbout = false;
            if (m_downBtn != 0) {
                SetCapture(hWnd);
                InvalidateRect(hWnd, NULL, FALSE);
            } else if (HitTestAbout(x, y)) {
                m_downAbout = true;
                SetCapture(hWnd);
            }
            return 0;
        }
        case WM_LBUTTONUP: {
            int x = (int)(short)LOWORD(lParam);
            int y = (int)(short)HIWORD(lParam);
            int down = m_downBtn;
            bool downAbout = m_downAbout;
            m_downBtn = 0;
            m_downAbout = false;
            if (GetCapture() == hWnd) ReleaseCapture();
            int hit = HitTestMainBtn(x, y);
            if (down != 0 && down == hit) {
                if (hit == 1) BeginShutdown(false);
                else if (hit == 2) HideWallInternal();
            } else if (downAbout && HitTestAbout(x, y)) {
                // Click pins/unpins the expanded details (WinUI3 TeachingTip behavior).
                m_aboutPinned = !m_aboutPinned;
                UpdateAboutTargetFromHover();
            }
            InvalidateRect(hWnd, NULL, FALSE);
            return 0;
        }
        case WM_SETCURSOR:
            if (LOWORD(lParam) == HTCLIENT && (m_hoverBtn != 0 || m_hoverAbout)) {
                SetCursor(LoadCursorW(NULL, MAKEINTRESOURCEW(32649)));
                return TRUE;
            }
            break;
        case WM_QUERYENDSESSION:
            SetTaskbarVisibleAll(true);
            return TRUE;
        case WM_ENDSESSION:
            if (wParam) BeginShutdown(false);
            return 0;
        case WM_CLOSE:
            BeginShutdown(false);
            return 0;
        case WM_DESTROY:
            KillTimer(hWnd, kTimerId);
            KillTimer(hWnd, kAnimTimerId);
            SetTaskbarVisibleAll(true);
            PostQuitMessage(0);
            return 0;
        default:
            break;
        }
        return DefWindowProcW(hWnd, msg, wParam, lParam);
    }

    LRESULT HandleMini(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam) {
        switch (msg) {
        case WM_ERASEBKGND:
            return 1;
        case WM_PAINT: {
            PAINTSTRUCT ps = {};
            BeginPaint(hWnd, &ps);
            EndPaint(hWnd, &ps);
            RenderMiniLayered();
            return 0;
        }
        case WM_MOUSEACTIVATE:
            return MA_NOACTIVATE;
        case WM_MOUSEMOVE:
            SetCursor(LoadCursorW(NULL, MAKEINTRESOURCEW(32649)));
            if (!m_hoverMiniRestore) {
                m_hoverMiniRestore = true;
                RenderMiniLayered();
            }
            TrackLeaveFor(hWnd);
            return 0;
        case WM_MOUSELEAVE:
            if (m_hoverMiniRestore) {
                m_hoverMiniRestore = false;
                RenderMiniLayered();
            }
            return 0;
        case WM_LBUTTONUP:
            ShowMainWall();
            return 0;
        case WM_CLOSE:
            ShowMainWall();
            return 0;
        case WM_DESTROY:
            m_hwndMini = NULL;
            return 0;
        default:
            break;
        }
        return DefWindowProcW(hWnd, msg, wParam, lParam);
    }

    static LRESULT CALLBACK MainWndProc(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam) {
        App* app = NULL;
        if (msg == WM_NCCREATE) {
            CREATESTRUCTW* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
            app = reinterpret_cast<App*>(cs->lpCreateParams);
            SetWindowLongPtrW(hWnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(app));
            if (app) app->m_hwnd = hWnd;
        } else {
            app = reinterpret_cast<App*>(GetWindowLongPtrW(hWnd, GWLP_USERDATA));
        }
        if (app) return app->HandleMain(hWnd, msg, wParam, lParam);
        return DefWindowProcW(hWnd, msg, wParam, lParam);
    }

    static LRESULT CALLBACK MiniWndProc(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam) {
        App* app = NULL;
        if (msg == WM_NCCREATE) {
            CREATESTRUCTW* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
            app = reinterpret_cast<App*>(cs->lpCreateParams);
            SetWindowLongPtrW(hWnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(app));
            if (app) app->m_hwndMini = hWnd;
        } else {
            app = reinterpret_cast<App*>(GetWindowLongPtrW(hWnd, GWLP_USERDATA));
        }
        if (app) return app->HandleMini(hWnd, msg, wParam, lParam);
        return DefWindowProcW(hWnd, msg, wParam, lParam);
    }
};

}  // namespace

int WINAPI WinMain(HINSTANCE hInst, HINSTANCE, LPSTR, int) {
    int argc = 0;
    LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    std::vector<std::wstring> args;
    for (int i = 1; i < argc && argv; ++i) args.push_back(argv[i]);
    if (argv) LocalFree(argv);
    App app;
    return app.Run(hInst, args);
}
