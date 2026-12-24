// Island Taskbar TAP, GPL-3.0-only. Copyright (c) 2026 Island contributors.
// Independent implementation using Microsoft XAML diagnostics interfaces.
// Architecture reference: TranslucentTB (commit 62276f0d1b43be03ada0ae90063f2cb95a74c2f3, GPL-3.0).

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <commctrl.h>
#include <shellapi.h>
#include <shlwapi.h>
#include <tlhelp32.h>
#include <unknwn.h>
#include <ocidl.h>
#include <xamlom.h>
#include <windows.ui.xaml.hosting.desktopwindowxamlsource.h>
#undef GetCurrentTime

#include <winrt/base.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.System.h>
#include <winrt/Windows.UI.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>
#include <winrt/Windows.UI.Xaml.Hosting.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cstdint>
#include <cstring>
#include <cwctype>
#include <map>
#include <memory>
#include <mutex>
#include <set>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

using namespace winrt;
namespace xaml = Windows::UI::Xaml;
namespace media = xaml::Media;
namespace shapes = xaml::Shapes;
namespace hosting = xaml::Hosting;

static constexpr GUID TapClsid = {0xf41d5f12, 0x4de0, 0x4eba, {0x91, 0xd7, 0xc7, 0x9b, 0xa1, 0xc6, 0xa8, 0x30}};
static constexpr wchar_t HostClass[] = L"IslandTaskbarGlass.TapHost.v3";
static constexpr ULONG_PTR CopyTag = 0x49544247; // 'ITBG'
static constexpr UINT RestoreMessage = WM_APP + 517;
static constexpr UINT UnloadMessage = WM_APP + 518;
static constexpr UINT_PTR PaintSubclassId = 0x49544251; // 'ITBQ'

static constexpr uint32_t CONFIG_VERSION = 2;
static constexpr uint32_t MAX_MONITOR_RULES = 32;

static constexpr uint32_t FLAG_PAUSED = 1u << 0;
static constexpr uint32_t FLAG_HIDE_BORDER = 1u << 1;
static constexpr uint32_t FLAG_FORCE_RESTORE = 1u << 2;
static constexpr uint32_t FLAG_MAXIMIZED = 1u << 3;

static HMODULE g_module = nullptr;

#pragma pack(push, 4)
struct MonitorRule {
    RECT monitorRect;
    uint32_t mode;
    uint32_t color;
    uint32_t blurRadius;
    uint32_t flags;
};

struct Config {
    uint32_t size;
    uint32_t version;
    uint32_t owner;
    uint32_t defaultMode;
    uint32_t defaultColor;
    uint32_t defaultBlurRadius;
    uint32_t defaultFlags;
    uint32_t ruleCount;
    uint8_t authToken[32];
    MonitorRule rules[MAX_MONITOR_RULES];
};

struct Stats {
    uint32_t size;
    uint32_t hosts;
    uint32_t targets;
    uint32_t changed;
    uint32_t degraded;
    int32_t error;
};

struct Probe {
    uint32_t size;
    uint32_t explorerPid;
    uint32_t taskbars;
    uint32_t isClassic;
    uint32_t isMixed;
    uint32_t isXaml;
    uint32_t bitnessMatch;
    uint32_t systemUsesLightTheme;
    uint32_t autoHide;
    uint32_t transparency;
    uint32_t build;
    uint32_t ubr;
    uint32_t conflict;
    uint32_t probeIncomplete;
    int32_t error;
    uint32_t xamlIslandsCount;
    wchar_t conflictName[64];
};
#pragma pack(pop)

static_assert(sizeof(MonitorRule) == 32);
static_assert(sizeof(Config) == 1088);
static_assert(sizeof(Stats) == 24);
static_assert(sizeof(Probe) == 192);

static std::wstring Lower(std::wstring s) {
    std::transform(s.begin(), s.end(), s.begin(), [](wchar_t c) {
        return static_cast<wchar_t>(towlower(c));
    });
    return s;
}

static bool ConstantTimeEqual32(const uint8_t* a, const uint8_t* b) noexcept {
    volatile uint8_t diff = 0;
    for (size_t i = 0; i < 32; ++i) {
        diff = static_cast<uint8_t>(diff | static_cast<uint8_t>(a[i] ^ b[i]));
    }
    return diff == 0;
}

static int HexVal(wchar_t c) noexcept {
    if (c >= L'0' && c <= L'9') return c - L'0';
    if (c >= L'a' && c <= L'f') return c - L'a' + 10;
    if (c >= L'A' && c <= L'F') return c - L'A' + 10;
    return -1;
}

static bool DecodeHexToken(LPCWSTR hex, std::array<uint8_t, 32>& out) noexcept {
    if (!hex) return false;
    size_t len = wcsnlen(hex, 66);
    if (len != 64) return false;
    for (size_t i = 0; i < 32; ++i) {
        int hi = HexVal(hex[i * 2]);
        int lo = HexVal(hex[i * 2 + 1]);
        if (hi < 0 || lo < 0) return false;
        out[i] = static_cast<uint8_t>((hi << 4) | lo);
    }
    return true;
}

static bool IsValidDllPath(LPCWSTR dll) noexcept {
    if (!dll || !*dll) return false;
    size_t len = wcsnlen(dll, 32768);
    if (len < 4 || len >= 32768) return false;
    if (PathIsRelativeW(dll)) return false;

    std::wstring_view sv(dll, len);
    bool hasDrive = (sv.size() >= 3 && iswalpha(sv[0]) && sv[1] == L':' && (sv[2] == L'\\' || sv[2] == L'/'));
    if (!hasDrive) return false;

    size_t pos = 0;
    while (pos < sv.size()) {
        size_t next = sv.find_first_of(L"\\/", pos);
        std::wstring_view seg = (next == std::wstring_view::npos) ? sv.substr(pos) : sv.substr(pos, next - pos);
        if (seg == L"..") return false;
        if (next == std::wstring_view::npos) break;
        pos = next + 1;
    }

    DWORD attrs = GetFileAttributesW(dll);
    if (attrs == INVALID_FILE_ATTRIBUTES || (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0) {
        return false;
    }
    return true;
}

static bool IsTaskbar(HWND w) noexcept {
    if (!w) return false;
    wchar_t name[80]{};
    if (!GetClassNameW(w, name, 80)) return false;
    return wcscmp(name, L"Shell_TrayWnd") == 0 || wcscmp(name, L"Shell_SecondaryTrayWnd") == 0;
}

static HWND TaskbarParent(HWND w) noexcept {
    for (int i = 0; w && i < 24; ++i, w = GetAncestor(w, GA_PARENT)) {
        if (IsTaskbar(w)) return w;
    }
    return nullptr;
}

static bool IsExplorerPid(DWORD pid) noexcept {
    if (!pid) return false;
    HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!process) return false;
    std::wstring image(32768, L'\0');
    DWORD length = static_cast<DWORD>(image.size());
    BOOL ok = QueryFullProcessImageNameW(process, 0, image.data(), &length);
    CloseHandle(process);
    if (!ok || length == 0) return false;
    image.resize(length);

    wchar_t winDirBuf[MAX_PATH + 1]{};
    UINT winLen = GetWindowsDirectoryW(winDirBuf, MAX_PATH + 1);
    if (winLen == 0 || winLen > MAX_PATH) return false;
    std::wstring expected(winDirBuf, winLen);
    if (!expected.empty() && expected.back() != L'\\' && expected.back() != L'/') {
        expected.push_back(L'\\');
    }
    expected += L"explorer.exe";

    return Lower(std::move(image)) == Lower(std::move(expected));
}

static bool IsTransparencyEnabled() noexcept {
    DWORD enabled = 1;
    DWORD bytes = sizeof(enabled);
    LSTATUS st = RegGetValueW(
        HKEY_CURRENT_USER,
        L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        L"EnableTransparency",
        RRF_RT_REG_DWORD,
        nullptr,
        &enabled,
        &bytes);
    if (st != ERROR_SUCCESS) return true;
    return enabled != 0;
}

static void QueryWindowsVersion(uint32_t& build, uint32_t& ubr) noexcept {
    build = 0;
    ubr = 0;
    using RtlGetVersionFn = LONG(WINAPI*)(OSVERSIONINFOW*);
    if (HMODULE ntdll = GetModuleHandleW(L"ntdll.dll")) {
        auto fn = reinterpret_cast<RtlGetVersionFn>(GetProcAddress(ntdll, "RtlGetVersion"));
        if (fn) {
            OSVERSIONINFOW info{};
            info.dwOSVersionInfoSize = sizeof(info);
            if (fn(&info) == 0) {
                build = info.dwBuildNumber;
            }
        }
    }
    DWORD ubrVal = 0;
    DWORD bytes = sizeof(ubrVal);
    if (RegGetValueW(
            HKEY_LOCAL_MACHINE,
            L"SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            L"UBR",
            RRF_RT_REG_DWORD,
            nullptr,
            &ubrVal,
            &bytes) == ERROR_SUCCESS) {
        ubr = ubrVal;
    }
}

static BOOL CALLBACK CollectMonitorRectsProc(HMONITOR, HDC, LPRECT rect, LPARAM lp) noexcept {
    if (rect && lp) {
        auto* rects = reinterpret_cast<std::vector<RECT>*>(lp);
        rects->push_back(*rect);
    }
    return TRUE;
}

static bool IsPrimaryTaskbar(HWND w) noexcept {
    if (!w) return false;
    wchar_t name[80]{};
    if (!GetClassNameW(w, name, 80)) return false;
    return wcscmp(name, L"Shell_TrayWnd") == 0;
}

static bool ResolveTaskbarMonitorRect(HWND bar, RECT& outRect) noexcept {
    std::vector<RECT> monitors;
    EnumDisplayMonitors(nullptr, nullptr, CollectMonitorRectsProc, reinterpret_cast<LPARAM>(&monitors));

    // Only Shell_TrayWnd participates in ABM_GETAUTOHIDEBAREX; querying it for
    // Shell_SecondaryTrayWnd burns 4*N synchronous cross-process calls and returns Shell_TrayWnd.
    if (IsPrimaryTaskbar(bar)) {
        constexpr UINT edges[4] = {ABE_BOTTOM, ABE_TOP, ABE_LEFT, ABE_RIGHT};
        for (const RECT& monRect : monitors) {
            for (UINT edge : edges) {
                APPBARDATA abd{};
                abd.cbSize = sizeof(abd);
                abd.uEdge = edge;
                abd.rc = monRect;
                HWND autoBar = reinterpret_cast<HWND>(SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &abd));
                if (autoBar && autoBar == bar) {
                    outRect = monRect;
                    return true;
                }
            }
        }
    }

    HMONITOR mon = MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST);
    if (mon) {
        MONITORINFO mi{};
        mi.cbSize = sizeof(mi);
        if (GetMonitorInfoW(mon, &mi)) {
            outRect = mi.rcMonitor;
            return true;
        }
    }

    RECT barRect{};
    if (GetWindowRect(bar, &barRect)) {
        POINT center{
            barRect.left + (barRect.right - barRect.left) / 2,
            barRect.top + (barRect.bottom - barRect.top) / 2
        };
        HMONITOR ptMon = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
        if (ptMon) {
            MONITORINFO mi{};
            mi.cbSize = sizeof(mi);
            if (GetMonitorInfoW(ptMon, &mi)) {
                outRect = mi.rcMonitor;
                return true;
            }
        }
    }

    return GetWindowRect(bar, &outRect) != 0;
}

static MonitorRule ResolveRuleForBar(HWND bar, const Config& cfg) noexcept {
    MonitorRule fallback{};
    fallback.mode = cfg.defaultMode;
    fallback.color = cfg.defaultColor;
    fallback.blurRadius = cfg.defaultBlurRadius;
    fallback.flags = cfg.defaultFlags;

    const uint32_t count = std::min<uint32_t>(cfg.ruleCount, MAX_MONITOR_RULES);
    if (count == 0) return fallback;

    RECT barMon{};
    if (!ResolveTaskbarMonitorRect(bar, barMon)) return fallback;

    for (uint32_t i = 0; i < count; ++i) {
        if (EqualRect(&barMon, &cfg.rules[i].monitorRect)) {
            return cfg.rules[i];
        }
    }

    int64_t bestArea = 0;
    const MonitorRule* best = nullptr;
    for (uint32_t i = 0; i < count; ++i) {
        RECT inter{};
        if (IntersectRect(&inter, &barMon, &cfg.rules[i].monitorRect)) {
            int64_t w = static_cast<int64_t>(inter.right - inter.left);
            int64_t h = static_cast<int64_t>(inter.bottom - inter.top);
            int64_t area = w * h;
            if (area > bestArea) {
                bestArea = area;
                best = &cfg.rules[i];
            }
        }
    }
    return best ? *best : fallback;
}

static bool ValidateConfigStruct(const Config& cfg) noexcept {
    if (cfg.size != sizeof(Config) || cfg.version != CONFIG_VERSION) return false;
    if (cfg.defaultMode > 3 || cfg.ruleCount > MAX_MONITOR_RULES) return false;
    for (uint32_t i = 0; i < cfg.ruleCount; ++i) {
        if (cfg.rules[i].mode > 3) return false;
    }
    return true;
}

static constexpr UINT_PTR kTaskbarReapplyTimerId = 1;

static void ScheduleHostReapply(HWND host) noexcept {
    if (!host || !IsWindow(host)) return;
    static thread_local ULONGLONG lastTick = 0;
    const ULONGLONG now = GetTickCount64();
    if (now - lastTick < 30) return;
    lastTick = now;
    SetTimer(host, kTaskbarReapplyTimerId, 16, nullptr);
}

static LRESULT CALLBACK TaskbarPaintSubclassProc(
    HWND hwnd,
    UINT uMsg,
    WPARAM wParam,
    LPARAM lParam,
    UINT_PTR uIdSubclass,
    DWORD_PTR dwRefData) noexcept
{
    if (uMsg == WM_ERASEBKGND) {
        return 1;
    }
    if (uMsg == WM_PAINT) {
        PAINTSTRUCT ps{};
        HDC hdc = BeginPaint(hwnd, &ps);
        if (hdc) {
            FillRect(hdc, &ps.rcPaint, static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
            EndPaint(hwnd, &ps);
        }
        return 0;
    }
    if (uMsg == WM_SHOWWINDOW && wParam != FALSE) {
        ScheduleHostReapply(reinterpret_cast<HWND>(dwRefData));
    } else if (uMsg == WM_DWMCOMPOSITIONCHANGED) {
        ScheduleHostReapply(reinterpret_cast<HWND>(dwRefData));
    } else if (uMsg == WM_WINDOWPOSCHANGED && lParam != 0) {
        const auto* wp = reinterpret_cast<const WINDOWPOS*>(lParam);
        if ((wp->flags & SWP_SHOWWINDOW) != 0 || (wp->flags & SWP_NOSIZE) == 0 || (wp->flags & SWP_NOMOVE) == 0) {
            ScheduleHostReapply(reinterpret_cast<HWND>(dwRefData));
        }
    }
    if (uMsg == WM_NCDESTROY) {
        RemoveWindowSubclass(hwnd, TaskbarPaintSubclassProc, uIdSubclass);
    }
    return DefSubclassProc(hwnd, uMsg, wParam, lParam);
}

struct SharedState {
    std::mutex mutex;
    std::array<uint8_t, 32> authToken{};
    bool hasAuthToken{false};
    Config latestConfig{};
    bool hasLatestConfig{false};
    DWORD latestOwner{0};
    std::atomic<bool> shuttingDown{false};
};

struct Entry {
    shapes::Rectangle shape{nullptr};
    media::Brush original{nullptr};
    media::Brush applied{nullptr};
    HWND bar{};
    bool border{};
    int64_t token{};
    int64_t opacityToken{};
};

struct PendingShape {
    shapes::Rectangle shape{nullptr};
    bool border{};
};

struct ApplyStats {
    uint32_t targets{};
    uint32_t changed{};
    bool degraded{false};
};

struct Accent {
    int state;
    uint32_t flags;
    uint32_t color;
    uint32_t animation;
};

struct Composition {
    int attribute;
    void* data;
    SIZE_T size;
};

using SetCompositionFn = BOOL(WINAPI*)(HWND, Composition*);

static bool SetBarAccent(HWND bar, int state, uint32_t flags, uint32_t color) noexcept {
    if (!bar || !IsWindow(bar)) return false;
    auto fn = reinterpret_cast<SetCompositionFn>(
        GetProcAddress(GetModuleHandleW(L"user32.dll"), "SetWindowCompositionAttribute"));
    if (!fn) return false;
    Accent accent{state, flags, color, 0u};
    Composition attr{19, &accent, sizeof(accent)};
    return fn(bar, &attr) != FALSE;
}

struct Context {
    static constexpr UINT_PTR ReapplyTimerId = kTaskbarReapplyTimerId;
    HWND host{};
    Config config{};
    bool hasConfig{false};
    std::mutex watchdogMutex;
    DWORD owner{};
    std::atomic<DWORD> watchedOwner{0};
    HANDLE ownerProcess{nullptr};
    HANDLE ownerWait{nullptr};
    bool writing{false};
    std::atomic<bool> unloading{false};
    std::shared_ptr<SharedState> shared;
    std::map<InstanceHandle, Entry> entries;
    std::map<InstanceHandle, PendingShape> pendingShapes;
    std::map<InstanceHandle, hosting::DesktopWindowXamlSource> sources;
    std::set<HWND> subclassedBars;
    std::set<HWND> swcaBars;

    static VOID CALLBACK OwnerExitedCallback(PVOID param, BOOLEAN) noexcept {
        auto* self = static_cast<Context*>(param);
        if (self && self->host && IsWindow(self->host)) {
            DWORD watched = self->watchedOwner.load(std::memory_order_acquire);
            PostMessageW(self->host, RestoreMessage, static_cast<WPARAM>(watched), 0);
        }
    }

    void StopWatchdog(bool waitForCallbacks = true) noexcept {
        HANDLE waitHandle = nullptr;
        HANDLE procHandle = nullptr;
        {
            std::lock_guard lock(watchdogMutex);
            waitHandle = ownerWait;
            ownerWait = nullptr;
            procHandle = ownerProcess;
            ownerProcess = nullptr;
            watchedOwner.store(0, std::memory_order_release);
        }
        if (waitHandle) {
            UnregisterWaitEx(waitHandle, waitForCallbacks ? INVALID_HANDLE_VALUE : nullptr);
        }
        if (procHandle) {
            CloseHandle(procHandle);
        }
    }

    bool AttachOwnerWatchdog(DWORD pid) noexcept {
        StopWatchdog(true);
        if (!pid) return false;
        HANDLE proc = OpenProcess(SYNCHRONIZE, FALSE, pid);
        if (!proc) return false;
        if (WaitForSingleObject(proc, 0) != WAIT_TIMEOUT) {
            CloseHandle(proc);
            return false;
        }
        std::lock_guard lock(watchdogMutex);
        ownerProcess = proc;
        watchedOwner.store(pid, std::memory_order_release);
        HANDLE waitHandle = nullptr;
        if (!RegisterWaitForSingleObject(
                &waitHandle,
                proc,
                OwnerExitedCallback,
                this,
                INFINITE,
                WT_EXECUTEONLYONCE)) {
            ownerProcess = nullptr;
            watchedOwner.store(0, std::memory_order_release);
            CloseHandle(proc);
            return false;
        }
        ownerWait = waitHandle;
        owner = pid;
        return true;
    }

    void EnsureBarSubclassed(HWND bar, bool active) noexcept {
        if (!bar || !IsWindow(bar)) {
            subclassedBars.erase(bar);
            return;
        }
        const bool isSubclassed = subclassedBars.count(bar) != 0;
        if (active && !isSubclassed) {
            if (GetWindowThreadProcessId(bar, nullptr) == GetCurrentThreadId()) {
                if (SetWindowSubclass(bar, TaskbarPaintSubclassProc, PaintSubclassId, reinterpret_cast<DWORD_PTR>(host))) {
                    subclassedBars.insert(bar);
                    InvalidateRect(bar, nullptr, TRUE);
                }
            }
        } else if (!active && isSubclassed) {
            RemoveWindowSubclass(bar, TaskbarPaintSubclassProc, PaintSubclassId);
            subclassedBars.erase(bar);
            InvalidateRect(bar, nullptr, TRUE);
        }
    }

    void ClearBarAccent(HWND bar) noexcept {
        if (!swcaBars.count(bar)) return;
        if (bar && IsWindow(bar)) {
            SetBarAccent(bar, 0, 0, 0);
            DWORD_PTR result = 0;
            SendMessageTimeoutW(bar, WM_DWMCOMPOSITIONCHANGED, 1, 0, SMTO_ABORTIFHUNG, 250, &result);
        }
        swcaBars.erase(bar);
    }

    void ClearAllBarAccents() noexcept {
        std::vector<HWND> bars(swcaBars.begin(), swcaBars.end());
        for (HWND bar : bars) {
            ClearBarAccent(bar);
        }
        swcaBars.clear();
    }

    void RemoveAllSubclasses() noexcept {
        for (HWND bar : subclassedBars) {
            if (bar && IsWindow(bar)) {
                RemoveWindowSubclass(bar, TaskbarPaintSubclassProc, PaintSubclassId);
                InvalidateRect(bar, nullptr, TRUE);
            }
        }
        subclassedBars.clear();
    }

    bool HasEntriesForBar(HWND bar) const noexcept {
        for (const auto& [_, e] : entries) {
            if (e.bar == bar) return true;
        }
        return false;
    }

    HWND ResolveBarForShape(const shapes::Rectangle& shape) noexcept {
        try {
            auto xamlRoot = shape.XamlRoot();
            if (!xamlRoot) return nullptr;
            auto root = xamlRoot.Content();
            if (!root) return nullptr;
            for (auto& [_, source] : sources) {
                try {
                    if (source && source.Content() == root) {
                        HWND hwnd{};
                        if (SUCCEEDED(source.as<IDesktopWindowXamlSourceNative>()->get_WindowHandle(&hwnd)) && hwnd) {
                            HWND bar = TaskbarParent(hwnd);
                            if (bar) return bar;
                        }
                    }
                } catch (...) {}
            }
        } catch (...) {}
        return nullptr;
    }

    static bool IsInsideTaskbarFrame(const shapes::Rectangle& shape) noexcept {
        try {
            xaml::DependencyObject parent = shape;
            for (int depth = 0; parent && depth < 32; ++depth) {
                if (get_class_name(parent) == L"Taskbar.TaskbarFrame") {
                    return true;
                }
                parent = media::VisualTreeHelper::GetParent(parent);
            }
        } catch (...) {}
        return false;
    }

    bool IsRuleActiveForBar(HWND bar) const noexcept {
        if (!hasConfig) return false;
        MonitorRule rule = ResolveRuleForBar(bar, config);
        const uint32_t effFlags = rule.flags | config.defaultFlags;
        return rule.mode != 0 && (effFlags & FLAG_PAUSED) == 0;
    }

    HRESULT Apply(ApplyStats* outStats = nullptr) noexcept {
        if (writing || unloading.load(std::memory_order_acquire)) return S_OK;
        writing = true;
        HRESULT result = S_OK;

        const bool transparencyEnabled = IsTransparencyEnabled();
        std::map<HWND, bool> barActive;
        std::map<HWND, uint32_t> barSwcaWanted;
        uint32_t targets = 0;
        uint32_t changed = 0;
        bool degraded = false;

        for (auto& [_, e] : entries) {
            try {
                if (!IsWindow(e.bar) || !IsTaskbar(e.bar)) {
                    subclassedBars.erase(e.bar);
                    swcaBars.erase(e.bar);
                    continue;
                }
                if (!e.border) ++targets;

                MonitorRule rule = hasConfig ? ResolveRuleForBar(e.bar, config) : MonitorRule{};
                const uint32_t effFlags = rule.flags | config.defaultFlags;
                const bool paused = (effFlags & FLAG_PAUSED) != 0;
                const bool hideBorder = (effFlags & FLAG_HIDE_BORDER) != 0;
                const bool forceRestore = (effFlags & FLAG_FORCE_RESTORE) != 0;
                const bool active = hasConfig && (rule.mode != 0) && !paused;

                if (!e.border) {
                    barActive[e.bar] = barActive[e.bar] || active;
                } else if (barActive.find(e.bar) == barActive.end()) {
                    barActive[e.bar] = false;
                }

                if (!active) {
                    if (e.applied != nullptr || forceRestore) {
                        e.shape.Fill(e.original);
                        if (e.applied != nullptr && !e.border) ++changed;
                        e.applied = nullptr;
                    }
                    continue;
                }

                if (e.border) {
                    if (hideBorder) {
                        media::SolidColorBrush clearBrush{Windows::UI::Color{0, 0, 0, 0}};
                        e.shape.Fill(clearBrush);
                        e.applied = clearBrush;
                    } else if (rule.mode >= 2) {
                        const uint8_t rimA = (rule.mode == 2) ? 44 : 36;
                        media::SolidColorBrush glassEdge{Windows::UI::Color{rimA, 255, 255, 255}};
                        e.shape.Fill(glassEdge);
                        e.applied = glassEdge;
                    } else if (e.applied != nullptr) {
                        e.shape.Fill(e.original);
                        e.applied = nullptr;
                    }
                    continue;
                }

                const uint32_t raw = rule.color;
                const uint8_t a = static_cast<uint8_t>(raw >> 24);
                const uint8_t r = static_cast<uint8_t>(raw);
                const uint8_t g = static_cast<uint8_t>(raw >> 8);
                const uint8_t b = static_cast<uint8_t>(raw >> 16);

                if (rule.mode == 1) {
                    media::SolidColorBrush brush{Windows::UI::Color{a, r, g, b}};
                    e.shape.Fill(brush);
                    e.applied = brush;
                    ++changed;
                } else if (rule.mode == 2) {
                    if (transparencyEnabled) {
                        media::SolidColorBrush clearBrush{Windows::UI::Color{0, 0, 0, 0}};
                        e.shape.Fill(clearBrush);
                        e.applied = clearBrush;
                        const uint8_t effAlpha = std::clamp<uint8_t>(a, 1, 150);
                        barSwcaWanted[e.bar] = (static_cast<uint32_t>(effAlpha) << 24) | (raw & 0x00FFFFFFu);
                    } else {
                        degraded = true;
                        const uint8_t fbAlpha = (std::min)(a, static_cast<uint8_t>(160));
                        media::SolidColorBrush brush{Windows::UI::Color{fbAlpha, r, g, b}};
                        e.shape.Fill(brush);
                        e.applied = brush;
                    }
                    ++changed;
                } else {
                    if (transparencyEnabled) {
                        media::SolidColorBrush clearBrush{Windows::UI::Color{0, 0, 0, 0}};
                        e.shape.Fill(clearBrush);
                        e.applied = clearBrush;
                        const uint8_t effAlpha = std::clamp<uint8_t>(a, 42, 180);
                        barSwcaWanted[e.bar] = (static_cast<uint32_t>(effAlpha) << 24) | (raw & 0x00FFFFFFu);
                    } else {
                        degraded = true;
                        const uint8_t fbAlpha = (std::min)(a, static_cast<uint8_t>(185));
                        media::SolidColorBrush brush{Windows::UI::Color{fbAlpha, r, g, b}};
                        e.shape.Fill(brush);
                        e.applied = brush;
                    }
                    ++changed;
                }
            } catch (...) {
                result = to_hresult();
            }
        }

        for (const auto& [bar, isActive] : barActive) {
            EnsureBarSubclassed(bar, isActive);
        }

        for (const auto& [bar, wantedColor] : barSwcaWanted) {
            if (SetBarAccent(bar, 4 /* ACCENT_ENABLE_ACRYLICBLURBEHIND */, 0u, wantedColor)) {
                swcaBars.insert(bar);
            }
        }

        std::vector<HWND> removeSwca;
        for (HWND bar : swcaBars) {
            if (!barSwcaWanted.count(bar)) removeSwca.push_back(bar);
        }
        for (HWND bar : removeSwca) {
            ClearBarAccent(bar);
        }

        std::vector<HWND> orphanedBars;
        for (HWND bar : subclassedBars) {
            if (!barActive.count(bar)) orphanedBars.push_back(bar);
        }
        for (HWND bar : orphanedBars) {
            EnsureBarSubclassed(bar, false);
        }

        writing = false;
        if (outStats) {
            outStats->targets = targets;
            outStats->changed = changed;
            outStats->degraded = degraded;
        }
        return result;
    }

    void RestoreToDefault() noexcept {
        hasConfig = false;
        config.defaultMode = 0;
        config.defaultFlags = FLAG_FORCE_RESTORE;
        config.ruleCount = 0;
        Apply(nullptr);
        ClearAllBarAccents();
        RemoveAllSubclasses();
    }

    void CleanupOnUiThread() noexcept {
        if (unloading.exchange(true, std::memory_order_acq_rel)) return;
        writing = true;
        for (auto& [_, e] : entries) {
            try {
                if (e.shape && e.token) {
                    e.shape.UnregisterPropertyChangedCallback(shapes::Shape::FillProperty(), e.token);
                    e.token = 0;
                }
                if (e.shape && e.opacityToken) {
                    e.shape.UnregisterPropertyChangedCallback(xaml::UIElement::OpacityProperty(), e.opacityToken);
                    e.opacityToken = 0;
                }
            } catch (...) {}
            try {
                if (e.shape && e.applied != nullptr) {
                    e.shape.Fill(e.original);
                }
            } catch (...) {}
            e.applied = nullptr;
        }
        entries.clear();
        pendingShapes.clear();
        sources.clear();
        writing = false;

        ClearAllBarAccents();
        RemoveAllSubclasses();
        StopWatchdog();
        owner = 0;

        if (host) {
            HWND h = host;
            host = nullptr;
            KillTimer(h, ReapplyTimerId);
            DestroyWindow(h);
        }
    }

    ~Context() {
        StopWatchdog(false);
    }
};

static LRESULT CALLBACK HostProc(HWND w, UINT msg, WPARAM wp, LPARAM lp) noexcept {
    if (msg == WM_NCCREATE) {
        auto cs = reinterpret_cast<CREATESTRUCTW*>(lp);
        SetWindowLongPtrW(w, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
        return DefWindowProcW(w, msg, wp, lp);
    }

    auto ctx = reinterpret_cast<Context*>(GetWindowLongPtrW(w, GWLP_USERDATA));
    if (!ctx) return DefWindowProcW(w, msg, wp, lp);

    if (msg == WM_COPYDATA) {
        auto cd = reinterpret_cast<COPYDATASTRUCT*>(lp);
        if (!cd || cd->dwData != CopyTag || cd->cbData != sizeof(Config) || !cd->lpData) return -1;

        Config cfg{};
        memcpy(&cfg, cd->lpData, sizeof(cfg));
        if (!ValidateConfigStruct(cfg)) {
            SecureZeroMemory(&cfg, sizeof(cfg));
            return -1;
        }

        DWORD sender = 0;
        GetWindowThreadProcessId(reinterpret_cast<HWND>(wp), &sender);
        DWORD fromSession = 0, toSession = 0;
        if (!sender || cfg.owner != sender
            || !ProcessIdToSessionId(sender, &fromSession)
            || !ProcessIdToSessionId(GetCurrentProcessId(), &toSession)
            || fromSession != toSession) {
            SecureZeroMemory(&cfg, sizeof(cfg));
            return -1;
        }

        bool tokenValid = false;
        if (ctx->shared) {
            std::lock_guard lock(ctx->shared->mutex);
            if (ctx->shared->hasAuthToken && ConstantTimeEqual32(cfg.authToken, ctx->shared->authToken.data())) {
                tokenValid = true;
            }
        }
        SecureZeroMemory(cfg.authToken, sizeof(cfg.authToken));
        if (!tokenValid) return -2;

        if (ctx->owner && ctx->owner != sender) {
            HANDLE old = OpenProcess(SYNCHRONIZE, FALSE, ctx->owner);
            const bool alive = old && WaitForSingleObject(old, 0) == WAIT_TIMEOUT;
            if (old) CloseHandle(old);
            if (alive) return -1;
            ctx->StopWatchdog();
            ctx->owner = 0;
            ctx->RestoreToDefault();
        }

        if (ctx->owner != sender) {
            if (!ctx->AttachOwnerWatchdog(sender)) {
                return -1;
            }
        }

        ctx->config = cfg;
        ctx->hasConfig = true;
        if (ctx->shared) {
            std::lock_guard lock(ctx->shared->mutex);
            ctx->shared->latestConfig = cfg;
            ctx->shared->hasLatestConfig = true;
            ctx->shared->latestOwner = sender;
        }

        ApplyStats stats{};
        const HRESULT hr = ctx->Apply(&stats);
        if (FAILED(hr)) return -1;

        const uint64_t packed =
            (1ULL << 33)
            | (static_cast<uint64_t>(stats.degraded ? 1u : 0u) << 32)
            | (static_cast<uint64_t>(std::min<uint32_t>(stats.changed, 0xFFFFu)) << 16)
            | static_cast<uint64_t>(std::min<uint32_t>(stats.targets, 0xFFFFu));
        return static_cast<LRESULT>(packed);
    }

    if (msg == RestoreMessage) {
        if (ctx->owner == static_cast<DWORD>(wp)) {
            ctx->StopWatchdog();
            ctx->owner = 0;
            ctx->RestoreToDefault();
            if (ctx->shared) {
                std::lock_guard lock(ctx->shared->mutex);
                if (ctx->shared->latestOwner == static_cast<DWORD>(wp)) {
                    ctx->shared->latestOwner = 0;
                    ctx->shared->hasLatestConfig = false;
                }
            }
        }
        return 0;
    }

    if (msg == UnloadMessage) {
        ctx->CleanupOnUiThread();
        return 0;
    }

    if (msg == WM_TIMER && wp == Context::ReapplyTimerId) {
        KillTimer(w, Context::ReapplyTimerId);
        if (ctx->hasConfig && !ctx->unloading.load(std::memory_order_acquire)) {
            ctx->Apply();
        }
        return 0;
    }

    return DefWindowProcW(w, msg, wp, lp);
}

static void EnsureHost(Context& ctx) {
    if (ctx.host) return;
    WNDCLASSW wc{};
    wc.lpfnWndProc = HostProc;
    wc.hInstance = g_module;
    wc.lpszClassName = HostClass;
    RegisterClassW(&wc);
    ctx.host = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        HostClass,
        L"Island Taskbar TAP",
        WS_POPUP,
        0, 0, 0, 0,
        nullptr,
        nullptr,
        g_module,
        &ctx);
    if (!ctx.host) throw_last_error();
}

struct Watcher : implements<Watcher, IVisualTreeServiceCallback2, non_agile> {
    com_ptr<IXamlDiagnostics> diagnostics;
    std::shared_ptr<SharedState> shared;
    std::mutex mutex;
    std::map<DWORD, std::shared_ptr<Context>> contexts;
    std::atomic<bool> advised{false};

    Watcher(com_ptr<IXamlDiagnostics> d, std::shared_ptr<SharedState> s)
        : diagnostics(std::move(d)), shared(std::move(s)) {}

    template<class T>
    T FromHandle(InstanceHandle h) {
        Windows::Foundation::IInspectable v{nullptr};
        check_hresult(diagnostics->GetIInspectableFromHandle(h, reinterpret_cast<::IInspectable**>(put_abi(v))));
        return v.as<T>();
    }

    std::shared_ptr<Context> EnsureContextForCurrentThread() {
        const DWORD tid = GetCurrentThreadId();
        std::shared_ptr<Context> ctx;
        bool created = false;
        {
            std::lock_guard lock(mutex);
            auto& slot = contexts[tid];
            if (!slot) {
                slot = std::make_shared<Context>();
                slot->shared = shared;
                created = true;
            }
            ctx = slot;
        }
        if (created && shared) {
            std::lock_guard lock(shared->mutex);
            if (shared->hasLatestConfig) {
                if (shared->latestOwner == 0 || ctx->AttachOwnerWatchdog(shared->latestOwner)) {
                    ctx->config = shared->latestConfig;
                    ctx->hasConfig = true;
                }
            }
        }
        EnsureHost(*ctx);
        return ctx;
    }

    void RegisterShapeEntry(
        const std::shared_ptr<Context>& ctx,
        InstanceHandle handle,
        shapes::Rectangle shape,
        bool isBorder,
        HWND bar)
    {
        if (!ctx || !bar || ctx->entries.count(handle) || ctx->entries.size() >= 128) return;
        media::Brush orig{nullptr};
        try { orig = shape.Fill(); } catch (...) {}
        Entry entry{shape, std::move(orig), nullptr, bar, isBorder, 0, 0};
        std::weak_ptr<Context> weakCtx = ctx;
        auto onShapeMutated = [weakCtx, handle](bool trackOriginal) {
            auto locked = weakCtx.lock();
            if (!locked || locked->writing || locked->unloading.load(std::memory_order_acquire)) return;
            auto it = locked->entries.find(handle);
            if (it == locked->entries.end()) return;
            if (trackOriginal) {
                try {
                    auto current = it->second.shape.Fill();
                    if (current != it->second.applied) {
                        it->second.original = current;
                    }
                } catch (...) {}
            }
            if (locked->IsRuleActiveForBar(it->second.bar)) {
                locked->Apply();
                if (locked->host && IsWindow(locked->host)) {
                    SetTimer(locked->host, Context::ReapplyTimerId, 75, nullptr);
                }
            }
        };
        entry.token = shape.RegisterPropertyChangedCallback(
            shapes::Shape::FillProperty(),
            [onShapeMutated](const xaml::DependencyObject&, const xaml::DependencyProperty&) {
                onShapeMutated(true);
            });
        entry.opacityToken = shape.RegisterPropertyChangedCallback(
            xaml::UIElement::OpacityProperty(),
            [onShapeMutated](const xaml::DependencyObject&, const xaml::DependencyProperty&) {
                onShapeMutated(false);
            });
        ctx->entries.emplace(handle, std::move(entry));
    }

    void ResolvePendingShapes(const std::shared_ptr<Context>& ctx) {
        if (!ctx || ctx->pendingShapes.empty()) return;
        std::vector<InstanceHandle> resolved;
        for (auto& [handle, pending] : ctx->pendingShapes) {
            HWND bar = ctx->ResolveBarForShape(pending.shape);
            if (bar) {
                RegisterShapeEntry(ctx, handle, pending.shape, pending.border, bar);
                resolved.push_back(handle);
            }
        }
        for (InstanceHandle h : resolved) {
            ctx->pendingShapes.erase(h);
        }
    }

    void ScheduleHostInitOnUiThread() {
        try {
            Windows::Foundation::IInspectable dispInspectable{nullptr};
            if (FAILED(diagnostics->GetDispatcher(reinterpret_cast<::IInspectable**>(put_abi(dispInspectable)))) || !dispInspectable) {
                return;
            }
            com_ptr<Watcher> selfRef;
            selfRef.copy_from(this);
            if (auto coreDisp = dispInspectable.try_as<Windows::UI::Core::CoreDispatcher>()) {
                coreDisp.RunAsync(Windows::UI::Core::CoreDispatcherPriority::Normal, [selfRef]() {
                    if (selfRef->shared && selfRef->shared->shuttingDown.load()) return;
                    try {
                        selfRef->EnsureContextForCurrentThread();
                    } catch (...) {}
                });
            } else if (auto dq = dispInspectable.try_as<Windows::System::DispatcherQueue>()) {
                dq.TryEnqueue([selfRef]() {
                    if (selfRef->shared && selfRef->shared->shuttingDown.load()) return;
                    try {
                        selfRef->EnsureContextForCurrentThread();
                    } catch (...) {}
                });
            }
        } catch (...) {}
    }

    void Shutdown() noexcept {
        if (shared) shared->shuttingDown.store(true);
        if (advised.exchange(false) && diagnostics) {
            try {
                if (auto svc = diagnostics.try_as<IVisualTreeService3>()) {
                    svc->UnadviseVisualTreeChange(this);
                }
            } catch (...) {}
        }

        std::vector<std::shared_ptr<Context>> list;
        {
            std::lock_guard lock(mutex);
            for (auto& [_, ctx] : contexts) {
                if (ctx) list.push_back(ctx);
            }
            contexts.clear();
        }

        for (auto& ctx : list) {
            if (ctx->host && IsWindow(ctx->host)) {
                if (GetWindowThreadProcessId(ctx->host, nullptr) == GetCurrentThreadId()) {
                    ctx->CleanupOnUiThread();
                } else {
                    DWORD_PTR res = 0;
                    if (!SendMessageTimeoutW(ctx->host, UnloadMessage, 0, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 1500, &res)) {
                        ctx->unloading.store(true, std::memory_order_release);
                        ctx->StopWatchdog(false);
                    }
                }
            } else {
                ctx->unloading.store(true, std::memory_order_release);
                ctx->StopWatchdog(false);
            }
        }
    }

    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(ParentChildRelation, VisualElement e, VisualMutationType mutation) noexcept override {
        // XAML diagnostics transfers ownership of these BSTR fields to the callback on Add.
        struct Strings {
            VisualElement& e;
            bool added;
            ~Strings() {
                if (added) {
                    SysFreeString(e.SrcInfo.FileName);
                    SysFreeString(e.SrcInfo.Hash);
                    SysFreeString(e.Name);
                    SysFreeString(e.Type);
                }
            }
        } strings{e, mutation == Add};

        if (shared && shared->shuttingDown.load()) return S_OK;

        try {
            auto ctx = EnsureContextForCurrentThread();
            if (ctx->unloading.load(std::memory_order_acquire)) return S_OK;

            if (mutation == Remove) {
                ctx->pendingShapes.erase(e.Handle);
                if (auto it = ctx->entries.find(e.Handle); it != ctx->entries.end()) {
                    HWND removedBar = it->second.bar;
                    try {
                        if (it->second.shape && it->second.token) {
                            it->second.shape.UnregisterPropertyChangedCallback(shapes::Shape::FillProperty(), it->second.token);
                        }
                        if (it->second.shape && it->second.opacityToken) {
                            it->second.shape.UnregisterPropertyChangedCallback(xaml::UIElement::OpacityProperty(), it->second.opacityToken);
                        }
                    } catch (...) {}
                    ctx->entries.erase(it);
                    if (removedBar && !ctx->HasEntriesForBar(removedBar)) {
                        ctx->EnsureBarSubclassed(removedBar, false);
                    }
                }
                ctx->sources.erase(e.Handle);
                return S_OK;
            }
            if (mutation != Add) return S_OK;

            const std::wstring_view type{e.Type ? e.Type : L"", SysStringLen(e.Type)};
            const std::wstring_view name{e.Name ? e.Name : L"", SysStringLen(e.Name)};

            if (type == L"Windows.UI.Xaml.Hosting.DesktopWindowXamlSource") {
                ctx->sources.insert_or_assign(e.Handle, FromHandle<hosting::DesktopWindowXamlSource>(e.Handle));
                ResolvePendingShapes(ctx);
                if (!ctx->entries.empty()) ctx->Apply();
            } else if (type == L"Windows.UI.Xaml.Shapes.Rectangle"
                       && (name == L"BackgroundFill" || name == L"BackgroundStroke")
                       && !ctx->entries.count(e.Handle)) {
                auto shape = FromHandle<shapes::Rectangle>(e.Handle);
                if (!Context::IsInsideTaskbarFrame(shape)) return S_OK;

                const bool isBorder = (name == L"BackgroundStroke");
                HWND bar = ctx->ResolveBarForShape(shape);
                if (bar) {
                    RegisterShapeEntry(ctx, e.Handle, shape, isBorder, bar);
                    ctx->Apply();
                } else if (ctx->pendingShapes.size() < 128) {
                    ctx->pendingShapes.insert_or_assign(e.Handle, PendingShape{std::move(shape), isBorder});
                }
            } else if (!ctx->pendingShapes.empty()) {
                const size_t before = ctx->pendingShapes.size();
                ResolvePendingShapes(ctx);
                if (ctx->pendingShapes.size() < before) {
                    ctx->Apply();
                }
            }

            return S_OK;
        } catch (...) {
            return to_hresult();
        }
    }

    HRESULT STDMETHODCALLTYPE OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override {
        return S_OK;
    }
};

static std::atomic<bool> g_processDetaching{false};
static std::mutex g_activeWatcherMutex;
static com_ptr<Watcher> g_activeWatcher;

struct Site : implements<Site, IObjectWithSite> {
    com_ptr<IUnknown> site;
    com_ptr<Watcher> watcher;

    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* p) noexcept override {
        try {
            if (!p) {
                com_ptr<Watcher> localWatcher = std::move(watcher);
                site.copy_from(nullptr);
                if (localWatcher) {
                    if (!g_processDetaching.load(std::memory_order_acquire)) {
                        std::lock_guard lock(g_activeWatcherMutex);
                        if (g_activeWatcher.get() == localWatcher.get()) {
                            g_activeWatcher = nullptr;
                        }
                    }
                    localWatcher->Shutdown();
                }
                return S_OK;
            }
            if (g_processDetaching.load(std::memory_order_acquire)) {
                site.copy_from(nullptr);
                return E_FAIL;
            }

            site.copy_from(p);
            auto diag = site.as<IXamlDiagnostics>();

            BSTR initData = nullptr;
            if (FAILED(diag->GetInitializationData(&initData))) {
                site.copy_from(nullptr);
                return E_ACCESSDENIED;
            }
            std::array<uint8_t, 32> token{};
            const bool validToken = DecodeHexToken(initData, token);
            if (initData) {
                SecureZeroMemory(initData, SysStringByteLen(initData));
                SysFreeString(initData);
            }
            if (!validToken) {
                site.copy_from(nullptr);
                return E_ACCESSDENIED;
            }

            com_ptr<Watcher> prevWatcher;
            {
                std::lock_guard lock(g_activeWatcherMutex);
                if (g_activeWatcher) {
                    DWORD activeOwner = 0;
                    if (g_activeWatcher->shared) {
                        std::lock_guard sLock(g_activeWatcher->shared->mutex);
                        activeOwner = g_activeWatcher->shared->latestOwner;
                    }
                    if (activeOwner != 0) {
                        HANDLE ownerProc = OpenProcess(SYNCHRONIZE, FALSE, activeOwner);
                        const bool alive = ownerProc && WaitForSingleObject(ownerProc, 0) == WAIT_TIMEOUT;
                        if (ownerProc) CloseHandle(ownerProc);
                        if (alive) {
                            SecureZeroMemory(token.data(), token.size());
                            site.copy_from(nullptr);
                            return E_ACCESSDENIED;
                        }
                    }
                    prevWatcher = std::move(g_activeWatcher);
                }

                auto shared = std::make_shared<SharedState>();
                shared->authToken = token;
                shared->hasAuthToken = true;
                SecureZeroMemory(token.data(), token.size());

                watcher = make_self<Watcher>(diag, std::move(shared));
                g_activeWatcher = watcher;
            }

            if (prevWatcher) {
                prevWatcher->Shutdown();
            }

            watcher->ScheduleHostInitOnUiThread();

            com_ptr<Watcher> w = watcher;
            std::thread([w]() {
                try {
                    init_apartment(apartment_type::multi_threaded);
                    if (w->shared && w->shared->shuttingDown.load()) return;
                    auto svc = w->diagnostics.as<IVisualTreeService3>();
                    w->advised.store(true);
                    HRESULT hr = svc->AdviseVisualTreeChange(w.get());
                    if (FAILED(hr) || (w->shared && w->shared->shuttingDown.load())) {
                        if (w->advised.exchange(false)) {
                            try { svc->UnadviseVisualTreeChange(w.get()); } catch (...) {}
                        }
                    }
                } catch (...) {
                    w->advised.store(false);
                }
            }).detach();

            return S_OK;
        } catch (...) {
            return to_hresult();
        }
    }

    HRESULT STDMETHODCALLTYPE GetSite(REFIID iid, void** pp) noexcept override {
        return site ? site->QueryInterface(iid, pp) : E_FAIL;
    }
};

struct Factory : implements<Factory, IClassFactory> {
    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* outer, REFIID iid, void** pp) noexcept override {
        if (outer) return CLASS_E_NOAGGREGATION;
        try {
            return make_self<Site>()->QueryInterface(iid, pp);
        } catch (...) {
            return to_hresult();
        }
    }

    HRESULT STDMETHODCALLTYPE LockServer(BOOL) noexcept override {
        return S_OK;
    }
};

STDAPI DllGetClassObject(REFCLSID clsid, REFIID iid, void** pp) {
    if (clsid != TapClsid) return CLASS_E_CLASSNOTAVAILABLE;
    try {
        return make_self<Factory>()->QueryInterface(iid, pp);
    } catch (...) {
        return to_hresult();
    }
}

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID lpReserved) {
    if (reason == DLL_PROCESS_ATTACH) {
        g_module = instance;
        g_processDetaching.store(false, std::memory_order_release);
    } else if (reason == DLL_PROCESS_DETACH) {
        // Never acquire C++ mutexes, invoke COM, SendMessageTimeoutW, or blocking UnregisterWaitEx under the OS Loader Lock.
        g_processDetaching.store(true, std::memory_order_release);
        if (!lpReserved) {
            UnregisterClassW(HostClass, g_module);
        }
    }
    return TRUE;
}

static std::vector<HWND> Hosts(DWORD explorer) noexcept {
    std::vector<HWND> hosts;
    HWND w = nullptr;
    for (int guard = 0; guard < 1024 && (w = FindWindowExW(nullptr, w, HostClass, nullptr)); ++guard) {
        DWORD pid = 0;
        GetWindowThreadProcessId(w, &pid);
        if (pid == explorer) hosts.push_back(w);
    }
    return hosts;
}

static std::mutex g_connectMutex;
static DWORD g_connectedPid = 0;
static std::array<uint8_t, 32> g_connectedToken{};

extern "C" __declspec(dllexport) HRESULT WINAPI IslandTaskbarConnect(
    HWND bar,
    LPCWSTR dll,
    LPCWSTR authHex) noexcept
{
    try {
        if (!IsWindow(bar) || !IsTaskbar(bar) || !IsValidDllPath(dll)) return E_INVALIDARG;
        std::array<uint8_t, 32> token{};
        if (!DecodeHexToken(authHex, token)) return E_INVALIDARG;

        DWORD pid = 0;
        GetWindowThreadProcessId(bar, &pid);
        if (!IsExplorerPid(pid)) {
            SecureZeroMemory(token.data(), token.size());
            return E_ACCESSDENIED;
        }

        const auto existingHosts = Hosts(pid);
        {
            std::lock_guard lock(g_connectMutex);
            if (!existingHosts.empty()
                && g_connectedPid == pid
                && ConstantTimeEqual32(g_connectedToken.data(), token.data())) {
                SecureZeroMemory(token.data(), token.size());
                return S_OK;
            }
        }

        HMODULE xaml = LoadLibraryExW(L"Windows.UI.Xaml.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        if (!xaml) {
            SecureZeroMemory(token.data(), token.size());
            return HRESULT_FROM_WIN32(GetLastError());
        }
        using InitializeFn = HRESULT(WINAPI*)(LPCWSTR, DWORD, LPCWSTR, LPCWSTR, CLSID, LPCWSTR);
        auto fn = reinterpret_cast<InitializeFn>(GetProcAddress(xaml, "InitializeXamlDiagnosticsEx"));
        if (!fn) {
            FreeLibrary(xaml);
            SecureZeroMemory(token.data(), token.size());
            return E_NOINTERFACE;
        }

        HRESULT result = E_FAIL;
        for (unsigned i = 1; i <= 32; ++i) {
            std::wstring endpoint = L"VisualDiagConnection" + std::to_wstring(i);
            result = fn(endpoint.c_str(), pid, nullptr, dll, TapClsid, authHex);
            if (SUCCEEDED(result)) break;
        }
        FreeLibrary(xaml);
        if (FAILED(result)) {
            SecureZeroMemory(token.data(), token.size());
            return result;
        }

        for (unsigned i = 0; i < 100; ++i) {
            auto currentHosts = Hosts(pid);
            if (!currentHosts.empty()) {
                if (existingHosts.empty()) {
                    std::lock_guard lock(g_connectMutex);
                    g_connectedPid = pid;
                    g_connectedToken = token;
                    SecureZeroMemory(token.data(), token.size());
                    return S_OK;
                }
                for (HWND h : currentHosts) {
                    if (std::find(existingHosts.begin(), existingHosts.end(), h) == existingHosts.end()) {
                        std::lock_guard lock(g_connectMutex);
                        g_connectedPid = pid;
                        g_connectedToken = token;
                        SecureZeroMemory(token.data(), token.size());
                        return S_OK;
                    }
                }
            }
            Sleep(25);
        }

        SecureZeroMemory(token.data(), token.size());
        return HRESULT_FROM_WIN32(WAIT_TIMEOUT);
    } catch (...) {
        return to_hresult();
    }
}

extern "C" __declspec(dllexport) HRESULT WINAPI IslandTaskbarSend(
    DWORD explorer,
    const Config* config,
    Stats* stats) noexcept
{
    if (!stats) return E_INVALIDARG;
    *stats = {sizeof(Stats), 0, 0, 0, 0, S_OK};
    if (!config || !ValidateConfigStruct(*config)) return E_INVALIDARG;

    struct ScopedHwnd {
        HWND hwnd{nullptr};
        ~ScopedHwnd() {
            if (hwnd) DestroyWindow(hwnd);
        }
    } sender{CreateWindowExW(0, L"STATIC", L"IslandTaskbarController", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, g_module, nullptr)};

    if (!sender.hwnd) return HRESULT_FROM_WIN32(GetLastError());

    Config payload = *config;
    payload.owner = GetCurrentProcessId();
    payload.version = CONFIG_VERSION;
    COPYDATASTRUCT cd{CopyTag, sizeof(payload), &payload};

    for (HWND host : Hosts(explorer)) {
        DWORD_PTR result = 0;
        const LRESULT ok = SendMessageTimeoutW(
            host,
            WM_COPYDATA,
            reinterpret_cast<WPARAM>(sender.hwnd),
            reinterpret_cast<LPARAM>(&cd),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            1200,
            &result);
        const LRESULT lres = static_cast<LRESULT>(result);
        if (ok && lres == -2) {
            // Host belongs to another session/stale DLL auth token; ignore cleanly.
            continue;
        }
        if (!ok || lres < 0) {
            stats->error = E_FAIL;
            continue;
        }
        ++stats->hosts;
        const uint64_t packed = static_cast<uint64_t>(result);
        stats->targets += static_cast<uint32_t>(packed & 0xFFFFu);
        stats->changed += static_cast<uint32_t>((packed >> 16) & 0xFFFFu);
        if ((packed >> 32) & 1ULL) stats->degraded = 1;
    }

    SecureZeroMemory(payload.authToken, sizeof(payload.authToken));
    if (stats->hosts > 0) {
        stats->error = S_OK;
    } else if (FAILED(stats->error)) {
        return stats->error;
    }
    return stats->targets ? S_OK : HRESULT_FROM_WIN32(ERROR_NOT_FOUND);
}

// Environment probing is read-only. No registry or system-setting writes.
static void CopyConflictName(Probe* p, std::wstring_view name) noexcept {
    if (!p || p->conflictName[0] != L'\0') return;
    size_t n = std::min<size_t>(name.size(), std::size(p->conflictName) - 1);
    for (size_t i = 0; i < n; ++i) p->conflictName[i] = name[i];
    p->conflictName[n] = L'\0';
}

static BOOL CALLBACK CountTaskbars(HWND w, LPARAM lp) noexcept {
    if (IsTaskbar(w)) {
        ++reinterpret_cast<Probe*>(lp)->taskbars;
    }
    return TRUE;
}

struct IslandCount {
    uint32_t bridges{};
    uint32_t xamlSources{};
};

static BOOL CALLBACK CountXamlIslands(HWND w, LPARAM lp) noexcept {
    wchar_t name[128]{};
    if (!GetClassNameW(w, name, 128)) return TRUE;
    auto* counts = reinterpret_cast<IslandCount*>(lp);
    if (wcscmp(name, L"Windows.UI.Composition.DesktopWindowContentBridge") == 0) {
        ++counts->bridges;
    } else if (wcsstr(name, L"DesktopWindowXamlSource") != nullptr) {
        ++counts->xamlSources;
    }
    return TRUE;
}

static uint16_t SelfMachineArch() noexcept {
#if defined(_M_AMD64)
    return IMAGE_FILE_MACHINE_AMD64;
#elif defined(_M_ARM64)
    return IMAGE_FILE_MACHINE_ARM64;
#elif defined(_M_IX86)
    return IMAGE_FILE_MACHINE_I386;
#else
    return IMAGE_FILE_MACHINE_UNKNOWN;
#endif
}

static bool CheckBitnessMatch(HANDLE targetProc) noexcept {
    using IsWow64Process2Fn = BOOL(WINAPI*)(HANDLE, USHORT*, USHORT*);
    if (HMODULE k32 = GetModuleHandleW(L"kernel32.dll")) {
        if (auto fn = reinterpret_cast<IsWow64Process2Fn>(GetProcAddress(k32, "IsWow64Process2"))) {
            USHORT procMachine = 0, nativeMachine = 0;
            if (fn(targetProc, &procMachine, &nativeMachine)) {
                USHORT targetArch = (procMachine == IMAGE_FILE_MACHINE_UNKNOWN) ? nativeMachine : procMachine;
                return targetArch == SelfMachineArch();
            }
        }
    }
    BOOL selfWow = FALSE, targetWow = FALSE;
    if (IsWow64Process(GetCurrentProcess(), &selfWow) && IsWow64Process(targetProc, &targetWow)) {
        return selfWow == targetWow;
    }
    return true;
}

extern "C" __declspec(dllexport) HRESULT WINAPI IslandTaskbarProbe(Probe* p) noexcept {
    if (!p) return E_INVALIDARG;
    *p = {};
    p->size = sizeof(Probe);
    p->transparency = 1;
    p->bitnessMatch = 1;
    p->error = S_OK;

    p->transparency = IsTransparencyEnabled() ? 1u : 0u;

    DWORD lightTheme = 0;
    DWORD lightBytes = sizeof(lightTheme);
    if (RegGetValueW(
            HKEY_CURRENT_USER,
            L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            L"SystemUsesLightTheme",
            RRF_RT_REG_DWORD,
            nullptr,
            &lightTheme,
            &lightBytes) == ERROR_SUCCESS) {
        p->systemUsesLightTheme = (lightTheme != 0) ? 1u : 0u;
    }

    QueryWindowsVersion(p->build, p->ubr);

    HANDLE procSnap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (procSnap != INVALID_HANDLE_VALUE) {
        PROCESSENTRY32W entry{};
        entry.dwSize = sizeof(entry);
        if (Process32FirstW(procSnap, &entry)) {
            do {
                const auto name = Lower(entry.szExeFile);
                if (name == L"translucenttb.exe"
                    || name == L"windhawk.exe"
                    || name == L"roundedtb.exe"
                    || name == L"taskbarx.exe"
                    || name == L"mydockfinder.exe") {
                    p->conflict = 1;
                    CopyConflictName(p, entry.szExeFile);
                }
            } while (Process32NextW(procSnap, &entry));
        }
        CloseHandle(procSnap);
    } else {
        p->probeIncomplete = 1;
    }

    HWND bar = FindWindowW(L"Shell_TrayWnd", nullptr);
    if (!bar) {
        p->error = HRESULT_FROM_WIN32(ERROR_NOT_FOUND);
        return p->error;
    }

    DWORD pid = 0;
    GetWindowThreadProcessId(bar, &pid);
    p->explorerPid = pid;
    if (!pid) {
        p->error = E_ACCESSDENIED;
        return p->error;
    }

    HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!process) {
        p->error = HRESULT_FROM_WIN32(GetLastError());
        return p->error;
    }

    std::wstring image(32768, L'\0');
    DWORD length = static_cast<DWORD>(image.size());
    bool isExplorer = false;
    if (QueryFullProcessImageNameW(process, 0, image.data(), &length) && length > 0) {
        image.resize(length);
        isExplorer = Lower(std::move(image)).ends_with(L"\\explorer.exe");
    }
    p->bitnessMatch = CheckBitnessMatch(process) ? 1u : 0u;
    CloseHandle(process);

    if (!isExplorer) {
        p->error = E_ACCESSDENIED;
        return p->error;
    }

    EnumWindows(CountTaskbars, reinterpret_cast<LPARAM>(p));

    IslandCount islands{};
    EnumChildWindows(bar, CountXamlIslands, reinterpret_cast<LPARAM>(&islands));
    const uint32_t islandTotal = islands.bridges > 0 ? islands.bridges : islands.xamlSources;
    p->xamlIslandsCount = islandTotal;

    APPBARDATA abd{};
    abd.cbSize = sizeof(abd);
    abd.hWnd = bar;
    const UINT_PTR abState = SHAppBarMessage(ABM_GETSTATE, &abd);
    p->autoHide = (abState & ABS_AUTOHIDE) ? 1u : 0u;

    bool hasTaskbarDll = false;
    HANDLE modSnap = INVALID_HANDLE_VALUE;
    DWORD lastErr = 0;
    for (int attempt = 0; attempt < 5; ++attempt) {
        modSnap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
        if (modSnap != INVALID_HANDLE_VALUE) break;
        lastErr = GetLastError();
        if (lastErr != ERROR_BAD_LENGTH) break;
        Sleep(10);
    }

    if (modSnap == INVALID_HANDLE_VALUE) {
        p->probeIncomplete = 1;
        if (lastErr != ERROR_ACCESS_DENIED && lastErr != 0) {
            p->error = HRESULT_FROM_WIN32(lastErr);
        }
    } else {
        MODULEENTRY32W module{};
        module.dwSize = sizeof(module);
        if (Module32FirstW(modSnap, &module)) {
            do {
                const auto name = Lower(module.szModule);
                if (name == L"taskbar.dll") {
                    hasTaskbarDll = true;
                }
                if (name == L"explorertap.dll"
                    || name == L"explorerhooks.dll"
                    || name.starts_with(L"startallback")
                    || name.starts_with(L"startisback")
                    || name.starts_with(L"ep_taskbar")
                    || name.starts_with(L"explorerpatcher")
                    || name.starts_with(L"ep_dwm")
                    || name.starts_with(L"windhawk")
                    || name.starts_with(L"windows-11-taskbar-styler")) {
                    p->conflict = 1;
                    CopyConflictName(p, module.szModule);
                }
            } while (Module32NextW(modSnap, &module));
        }
        CloseHandle(modSnap);
    }

    if (!p->probeIncomplete) {
        if (!hasTaskbarDll && islandTotal == 0) {
            p->isClassic = 1;
        } else if (hasTaskbarDll && islandTotal >= 1 && p->build >= 22621) {
            p->isXaml = 1;
        } else if (hasTaskbarDll && islandTotal >= 2) {
            p->isMixed = 1;
        } else if (hasTaskbarDll && islandTotal == 1) {
            p->isXaml = 1;
        }
    } else {
        if (islandTotal >= 1 && p->build >= 22621) {
            p->isXaml = 1;
        } else if (islandTotal >= 2) {
            p->isMixed = 1;
        } else if (islandTotal == 0 && p->build > 0 && p->build < 22000) {
            p->isClassic = 1;
        }
    }

    return S_OK;
}

static std::mutex g_classicMutex;
static std::map<HWND, DWORD> g_classicOwned;

struct ClassicCtx {
    const Config* cfg;
    Stats* stats;
    uint32_t build;
    uint32_t ubr;
    bool transparencyEnabled;
    SetCompositionFn setComposition;
};

static BOOL CALLBACK ApplyClassicProc(HWND bar, LPARAM ptr) noexcept {
    if (!IsTaskbar(bar)) return TRUE;
    auto* cctx = reinterpret_cast<ClassicCtx*>(ptr);
    DWORD pid = 0;
    GetWindowThreadProcessId(bar, &pid);
    if (!IsExplorerPid(pid)) return TRUE;

    ++cctx->stats->targets;
    MonitorRule rule = ResolveRuleForBar(bar, *cctx->cfg);
    const uint32_t effFlags = rule.flags | cctx->cfg->defaultFlags;
    const bool paused = (effFlags & FLAG_PAUSED) != 0;
    const bool forceRestore = (effFlags & FLAG_FORCE_RESTORE) != 0;

    if (rule.mode == 0 || paused) {
        auto it = g_classicOwned.find(bar);
        const bool owned = (it != g_classicOwned.end() && it->second == pid);
        if (owned || forceRestore) {
            if (cctx->setComposition) {
                Accent off{0, 0, 0, 0};
                Composition attr{19, &off, sizeof(off)};
                cctx->setComposition(bar, &attr);
            }
            DWORD_PTR result = 0;
            SendMessageTimeoutW(bar, WM_DWMCOMPOSITIONCHANGED, 1, 0, SMTO_ABORTIFHUNG, 500, &result);
            if (owned) g_classicOwned.erase(it);
            ++cctx->stats->changed;
        }
        return TRUE;
    }

    if (!cctx->setComposition) return TRUE;

    Accent accent{};
    if (rule.mode == 1) {
        accent.state = 2; // ACCENT_ENABLE_TRANSPARENTGRADIENT
        accent.flags = 2u;
        accent.color = rule.color;
    } else if (rule.mode == 2) {
        const uint32_t cappedColor =
            (((std::min)(rule.color >> 24, 184u)) << 24) | (rule.color & 0x00FFFFFFu);
        const bool canUseBlurBehind =
            (cctx->build > 0 && cctx->build < 22000) || (cctx->build == 22000 && cctx->ubr >= 282);
        if (canUseBlurBehind && (cctx->build < 17134 || rule.blurRadius <= 12)) {
            accent.state = 3; // ACCENT_ENABLE_BLURBEHIND
            accent.flags = 0u;
            accent.color = cappedColor;
        } else {
            accent.state = 4; // ACCENT_ENABLE_ACRYLICBLURBEHIND
            accent.flags = 0u;
            accent.color = cappedColor;
            if ((accent.color >> 24) == 0) accent.color |= 0x01000000u;
        }
        if (!cctx->transparencyEnabled) cctx->stats->degraded = 1;
    } else {
        const uint32_t cappedColor =
            (((std::min)(rule.color >> 24, 192u)) << 24) | (rule.color & 0x00FFFFFFu);
        accent.state = 4; // ACCENT_ENABLE_ACRYLICBLURBEHIND
        accent.flags = 0u;
        accent.color = cappedColor;
        if ((accent.color >> 24) == 0) accent.color |= 0x01000000u;
        if (!cctx->transparencyEnabled) cctx->stats->degraded = 1;
    }

    Composition attr{19, &accent, sizeof(accent)};
    if (cctx->setComposition(bar, &attr)) {
        g_classicOwned[bar] = pid;
        ++cctx->stats->changed;
    }
    return TRUE;
}

extern "C" __declspec(dllexport) HRESULT WINAPI IslandTaskbarClassic(
    const Config* cfg,
    Stats* stats) noexcept
{
    if (!stats) return E_INVALIDARG;
    *stats = {sizeof(Stats), 0, 0, 0, 0, S_OK};
    if (!cfg || !ValidateConfigStruct(*cfg)) return E_INVALIDARG;

    std::lock_guard lock(g_classicMutex);

    for (auto it = g_classicOwned.begin(); it != g_classicOwned.end();) {
        if (!IsWindow(it->first) || !IsTaskbar(it->first)) {
            it = g_classicOwned.erase(it);
        } else {
            ++it;
        }
    }

    uint32_t build = 0, ubr = 0;
    QueryWindowsVersion(build, ubr);

    auto fn = reinterpret_cast<SetCompositionFn>(
        GetProcAddress(GetModuleHandleW(L"user32.dll"), "SetWindowCompositionAttribute"));

    ClassicCtx cctx{cfg, stats, build, ubr, IsTransparencyEnabled(), fn};
    EnumWindows(ApplyClassicProc, reinterpret_cast<LPARAM>(&cctx));

    if (stats->targets > 0) {
        stats->hosts = 1;
    }

    if (stats->targets == 0) {
        stats->error = HRESULT_FROM_WIN32(ERROR_NOT_FOUND);
        return stats->error;
    }

    if (cfg->defaultMode != 0 && stats->changed == 0 && !g_classicOwned.empty()) {
        return S_OK;
    }
    return S_OK;
}
