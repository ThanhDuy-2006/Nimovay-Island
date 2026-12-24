# Island Taskbar Glass — Third-Party Notices & License Compliance

## 1. License Classification

The Island Taskbar Glass subsystem (`src-tauri/src/island_taskbar_glass.rs` and `src-tauri/native/taskbar_glass/{tap.cpp, tap.def, build.ps1}`) is licensed under the **GNU General Public License v3.0 only (`GPL-3.0-only`)**, matching the Island project license (`LICENSE`, `src-tauri/Cargo.toml`).

---

## 2. Clean-Room & Architecture References

1. **Independent Implementation:**
   - The native helper (`src-tauri/native/taskbar_glass/tap.cpp`) and Rust controller (`src-tauri/src/island_taskbar_glass.rs`) are independent implementations written specifically for Island.
   - No third-party source files or prebuilt binaries are vendored or redistributed inside `src-tauri/native/taskbar_glass/`.

2. **Architecture Reference — `TranslucentTB/TranslucentTB` (GPL-3.0):**
   - Upstream repository: `https://github.com/TranslucentTB/TranslucentTB`
   - Reference revision inspected for architectural design: `62276f0d1b43be03ada0ae90063f2cb95a74c2f3` (`release`, `2026-11-24`), licensed under the **GNU General Public License v3.0 (GPL-3.0)**.
   - Architectural concepts referenced include:
     - Detecting taskbar architecture modes (`Classic`, `Mixed`, `XAML`) via `Taskbar.dll` module presence and `DesktopWindowContentBridge` / `DesktopWindowXamlSource` child window enumeration.
     - Using Microsoft XAML Diagnostics (`InitializeXamlDiagnosticsEx`, `IVisualTreeService3`, `IXamlDiagnostics`) to inspect `Taskbar.TaskbarFrame` and style `BackgroundFill` / `BackgroundStroke` elements on Windows 11 `22621+` unified XAML taskbars.
     - Resolving auto-hide taskbars via `SHAppBarMessage(ABM_GETAUTOHIDEBAREX)` across the four monitor edges (`ABE_BOTTOM`, `ABE_TOP`, `ABE_LEFT`, `ABE_RIGHT`) in addition to `MonitorFromWindow`.
     - Applying `WM_PAINT` `BLACK_BRUSH` window subclassing on `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` while non-default XAML brushes are active and removing it on restoration.
     - Using an Explorer crash-loop guard (30-second restart threshold), process-exit watchdog restoration (`RegisterWaitForSingleObject`), and `SetWindowCompositionAttribute` fallback on `Classic` / `Mixed` taskbars.
   - This architectural reference is GPL-3.0 compatible with Island's `GPL-3.0-only` license.

3. **Microsoft Windows SDK & C++/WinRT:**
   - Built against standard Microsoft Windows SDK (`10.0.26100.0`) headers (`windows.h`, `xamlom.h`, `windows.ui.xaml.hosting.desktopwindowxamlsource.h`, `commctrl.h`, `shellapi.h`, `shlwapi.h`, `tlhelp32.h`) and C++/WinRT projection headers (`winrt/Windows.*`), linked against standard Windows system import libraries (`user32.lib`, `gdi32.lib`, `shell32.lib`, `ole32.lib`, `oleaut32.lib`, `runtimeobject.lib`, `advapi32.lib`, `comctl32.lib`, `shlwapi.lib`).

4. **Explicit Non-Inclusion Declaration (`GPL-2.0` / Proprietary):**
   - **Zero code, headers, definitions, or binaries** from `valinet/ExplorerPatcher` (**GPL-2.0**, incompatible with `GPL-3.0-only`) were copied, adapted, or reused.
   - **Zero code, reverse-engineered assets, or binaries** from `StartAllBack` (**Proprietary**) were copied, adapted, or reused.
   - Conflict detection in `IslandTaskbarProbe` exclusively inspects running process names and loaded Explorer module filenames in read-only memory snapshots so Island yields safely when another taskbar customization utility is active.

---

## 3. Corresponding Source & Distribution Obligations (`GPL-3.0-only`)

When distributing compiled Island binaries, installers (`.exe` / NSIS), or standalone `island-taskbar-tap.dll` artifacts under `GPL-3.0-only`:

1. **Corresponding Source Completeness:**
   - Every binary distribution or source archive MUST include the complete corresponding source for the Taskbar Glass subsystem, specifically:
     - `src-tauri/src/island_taskbar_glass.rs`
     - `src-tauri/native/taskbar_glass/tap.cpp`
     - `src-tauri/native/taskbar_glass/tap.def`
     - `src-tauri/native/taskbar_glass/build.ps1`
     - `THIRD_PARTY_NOTICES_TASKBAR.md`
     - `LICENSE` (full GPL-3.0 license text)
   - Build scripts (`build.ps1`) and module definition files (`.def`) required to reproduce `island-taskbar-tap.dll` from source using MSVC (`vcvars64.bat`) and the Windows SDK are part of the Corresponding Source under GPL-3.0 Section 1.

2. **License Preservation:**
   - Retain all copyright headers, `GPL-3.0-only` notices, and this `THIRD_PARTY_NOTICES_TASKBAR.md` file in source distributions and corresponding source archives.
   - Do not add further restrictions beyond the terms of GPL-3.0.
