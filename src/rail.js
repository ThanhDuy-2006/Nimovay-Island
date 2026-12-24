const T = window.__TAURI__ || {};
const invoke = T.core?.invoke || (async () => null);
const listen = T.event?.listen || (async () => () => {});

const railBar = document.getElementById("railBar");
const leftPill = document.getElementById("railLeftPill");
const rightPill = document.getElementById("railRightPill");
const railDrop = document.getElementById("railDrop");

const RAIL_ICONS = {
  island: `<rect x="3" y="7" width="18" height="10" rx="5" fill="currentColor" fill-opacity="0.14"/><circle cx="8.5" cy="12" r="1.5" fill="currentColor" stroke="none"/><path d="M13 12h4"/>`,
  wifi: `<path d="M2 8.82a15 15 0 0 1 20 0L12 19.5Z" fill="currentColor" fill-opacity="0.14" stroke="none"/><path d="M2 8.82a15 15 0 0 1 20 0M5.5 12.5a10 10 0 0 1 13 0M8.8 16a5.5 5.5 0 0 1 6.4 0"/><circle cx="12" cy="19.5" r="1" fill="currentColor"/>`,
  battery: `<rect x="2.5" y="7" width="16.5" height="10" rx="2.2" fill="currentColor" fill-opacity="0.14"/><rect x="5" y="9.5" width="9" height="5" rx="0.8" fill="currentColor" stroke="none"/><path d="M21.5 10.5v3"/>`,
  battery_charging: `<rect x="2.5" y="7" width="16.5" height="10" rx="2.2" fill="currentColor" fill-opacity="0.14"/><path d="M21.5 10.5v3"/><path d="M11.5 9l-2.5 3h3l-1.5 3"/>`,
  search: `<circle cx="11" cy="11" r="6.5" fill="currentColor" fill-opacity="0.14"/><path d="M20 20l-4.2-4.2"/>`,
  panel: `<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="9" cy="6" r="2" fill="currentColor" fill-opacity="0.14"/><circle cx="15" cy="12" r="2" fill="currentColor" fill-opacity="0.14"/><circle cx="10" cy="18" r="2" fill="currentColor" fill-opacity="0.14"/>`,
  check: `<path d="M5 13l4 4L19 7"/>`
};

function railIcon(name, cls = "rl-svg") {
  const body = RAIL_ICONS[name] || "";
  return `<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

function safeAssign(target, src) {
  if (!target || typeof target !== "object" || !src || typeof src !== "object") return target;
  for (const k of Object.keys(src)) {
    if (k === "__proto__" || k === "constructor" || k === "prototype") continue;
    target[k] = src[k];
  }
  return target;
}

let railSettings = {
  colorMode: "dark",
  accentColor: "auto",
  enableIsland: true,
  railBehavior: "overlay",
  railShowAppMenu: true,
  railShowWifi: true,
  railShowBattery: true,
  railShowClock: true
};

let edgeVisible = false;
let mouseInside = false;
let openDropKind = "";
let fgAppMenu = null;
let rectsRaf = null;
let fullscreenHidden = false;
const RAIL_MENU_FALLBACK_MS = 5000;
let railClockTimer = null;
let railMenuTimer = null;
let railBootDone = false;
let lastBattSig = "";
let railFgInFlight = false;
let railFgPending = false;
let railFgDebounceTimer = null;
let lastFgMenuSig = "";
const animatedHideTimers = new WeakMap();

function isReducedMotionPreferred() {
  return Boolean(
    window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches ||
    document.documentElement.classList.contains("reduce-fx")
  );
}

function setAnimatedHidden(el, hide, onHidden = null) {
  if (!el) return;
  const prevTimer = animatedHideTimers.get(el);
  if (prevTimer) {
    clearTimeout(prevTimer);
    animatedHideTimers.delete(el);
  }
  if (hide) {
    if (el.hidden && !el.hasAttribute("data-closing")) {
      onHidden?.();
      return;
    }
    const closeMs = isReducedMotionPreferred() ? 0 : 240;
    if (closeMs <= 0) {
      el.removeAttribute("data-closing");
      el.hidden = true;
      scheduleSyncRects();
      onHidden?.();
      return;
    }
    el.setAttribute("data-closing", "");
    const tid = setTimeout(() => {
      animatedHideTimers.delete(el);
      if (el.hasAttribute("data-closing")) {
        el.removeAttribute("data-closing");
        el.hidden = true;
      }
      scheduleSyncRects();
      onHidden?.();
    }, closeMs);
    animatedHideTimers.set(el, tid);
  } else {
    el.removeAttribute("data-closing");
    el.hidden = false;
  }
}

function applyThemeAndPrefs() {
  const prefDark = window.matchMedia?.("(prefers-color-scheme: dark)").matches;
  const mode = railSettings.colorMode === "auto" ? (prefDark ? "dark" : "light") : (railSettings.colorMode || "dark");
  document.documentElement.dataset.themeMode = mode;
  document.documentElement.dataset.accent = railSettings.accentColor || "auto";
  document.documentElement.classList.toggle("reduce-fx", !!railSettings.reduceEffects);

  railBar?.classList.toggle("full-strip", railSettings.enableIsland === false);
  const menusEl = document.getElementById("railAppMenus");
  const wifiBtn = document.getElementById("btnRailWifi");
  const battEl = document.getElementById("railBattery");
  const clkEl = document.getElementById("railClock");
  if (menusEl) menusEl.hidden = railSettings.railShowAppMenu === false;
  if (wifiBtn) wifiBtn.hidden = railSettings.railShowWifi === false;
  if (battEl) battEl.hidden = railSettings.railShowBattery === false;
  if (clkEl) clkEl.hidden = railSettings.railShowClock === false;

  updateVisibility();
}

function isRailPaused() {
  return document.hidden || fullscreenHidden || Boolean(railBar?.classList.contains("auto-hidden"));
}

function syncRailTimers(skipInitialRefresh = false) {
  if (!railBootDone) return;
  if (isRailPaused()) {
    if (railClockTimer) {
      clearInterval(railClockTimer);
      railClockTimer = null;
    }
    if (railMenuTimer) {
      clearInterval(railMenuTimer);
      railMenuTimer = null;
    }
    return;
  }
  const resuming = !railClockTimer && !railMenuTimer;
  if (resuming && !skipInitialRefresh) {
    updateClock();
    refreshForegroundMenu();
  }
  if (!railClockTimer) railClockTimer = setInterval(updateClock, 10000);
  if (!railMenuTimer) railMenuTimer = setInterval(refreshForegroundMenu, RAIL_MENU_FALLBACK_MS);
}

function scheduleRefreshForegroundMenu(delayMs = 40) {
  if (railFgDebounceTimer) clearTimeout(railFgDebounceTimer);
  railFgDebounceTimer = setTimeout(() => {
    railFgDebounceTimer = null;
    refreshForegroundMenu();
  }, delayMs);
}

function updateVisibility() {
  const beh = railSettings.railBehavior || "overlay";
  const show = beh !== "smart" || edgeVisible || mouseInside || !railDrop.hidden;
  railBar?.classList.toggle("auto-hidden", !show);
  syncRailTimers();
  scheduleSyncRects();
}

function scheduleSyncRects() {
  if (rectsRaf) return;
  rectsRaf = requestAnimationFrame(() => {
    rectsRaf = null;
    const rects = [];
    const addRect = (el) => {
      if (!el || el.hidden) return;
      const r = el.getBoundingClientRect();
      if (r.width > 2 && r.height > 2) {
        rects.push([r.left, r.top, r.right, r.bottom]);
      }
    };
    if (!railBar.classList.contains("auto-hidden")) {
      if (railBar.classList.contains("full-strip")) {
        addRect(railBar);
      } else {
        addRect(leftPill);
        addRect(rightPill);
      }
    }
    addRect(railDrop);
    invoke("set_shell_interactive_rects", { label: "rail", rects, topmost: true }).catch(() => {});
  });
}

function updateClock() {
  const el = document.getElementById("railClock");
  if (!el) return;
  const d = new Date();
  el.textContent = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

async function refreshForegroundMenu() {
  if (railSettings.railShowAppMenu === false) return;
  if (railFgInFlight) {
    railFgPending = true;
    return;
  }
  railFgInFlight = true;
  let info = null;
  try {
    info = await invoke("get_foreground_app_menu").catch(() => null);
  } finally {
    railFgInFlight = false;
    if (railFgPending) {
      railFgPending = false;
      scheduleRefreshForegroundMenu(20);
    }
  }
  if (!info) return;
  const groups = Array.isArray(info.groups) ? info.groups : [];
  const nextSig = `${info.hwnd}|${info.app_name || ""}|${info.path || ""}|${groups
    .map((g) => `${g.title}:${(g.items || []).map((i) => i.label || "").join(",")}`)
    .join(";")}`;
  const same = fgAppMenu && nextSig === lastFgMenuSig;
  fgAppMenu = info;
  if (same) return;
  lastFgMenuSig = nextSig;

  const appEl = document.getElementById("railAppName");
  const menusEl = document.getElementById("railAppMenus");
  if (appEl) appEl.textContent = info.app_name || "Desktop";
  if (!menusEl) return;
  menusEl.innerHTML = "";
  (info.groups || []).forEach((grp, idx) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "rail-btn";
    btn.textContent = grp.title;
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const key = `menu:${idx}`;
      if (openDropKind === key && !railDrop.hidden) {
        closeDrop();
        return;
      }
      openDropKind = key;
      railDrop.innerHTML = "";
      (grp.items || []).forEach((item) => {
        if (item.sep) {
          const sep = document.createElement("div");
          sep.className = "rail-drop-sep";
          railDrop.appendChild(sep);
          return;
        }
        const row = document.createElement("button");
        row.type = "button";
        row.className = "rail-drop-item";
        const lbl = document.createElement("span");
        lbl.textContent = item.label || "";
        const acc = document.createElement("span");
        acc.className = "accel";
        acc.textContent = item.accel || "";
        row.append(lbl, acc);
        row.addEventListener("click", async () => {
          closeDrop();
          await invoke("exec_app_menu_shortcut", {
            targetHwnd: info.hwnd,
            vks: item.vks || []
          }).catch(() => {});
        });
        railDrop.appendChild(row);
      });
      positionDropUnder(btn);
    });
    menusEl.appendChild(btn);
  });
  scheduleSyncRects();
}

function positionDropUnder(anchorEl, alignRight = false) {
  const r = anchorEl.getBoundingClientRect();
  setAnimatedHidden(railDrop, false);
  const dr = railDrop.getBoundingClientRect();
  const left = alignRight
    ? Math.max(8, Math.min(window.innerWidth - dr.width - 8, r.right - dr.width))
    : Math.max(8, Math.min(window.innerWidth - dr.width - 8, r.left));
  railDrop.style.left = `${left}px`;
  railDrop.style.top = `${Math.max(32, r.bottom + 4)}px`;
  scheduleSyncRects();
}

function closeDrop() {
  if (!railDrop.hidden && !railDrop.hasAttribute("data-closing")) {
    openDropKind = "";
    setAnimatedHidden(railDrop, true, () => updateVisibility());
  }
}

document.getElementById("btnRailBrand")?.addEventListener("click", (e) => {
  e.stopPropagation();
  if (openDropKind === "brand" && !railDrop.hidden) {
    closeDrop();
    return;
  }
  openDropKind = "brand";
  railDrop.innerHTML = "";
  const items = [
    { label: "Về Nimovay", fn: () => invoke("open_settings_window") },
    { label: "Cài đặt hệ thống...", fn: () => invoke("open_settings_window") },
    { sep: true },
    { label: "Tìm kiếm nhanh", accel: "Ctrl+Space", fn: () => invoke("toggle_overlay_window", { kind: "quick_search" }) },
    { label: "Bảng điều khiển nhanh", fn: () => invoke("toggle_overlay_window", { kind: "quick_panel" }) },
    { label: "Tổng quan cửa sổ", fn: () => invoke("toggle_overlay_window", { kind: "overview" }) },
    { sep: true },
    { label: "Khóa màn hình", fn: () => invoke("run_system_action", { action: "lock" }) },
    { label: "Ngủ (Sleep)", fn: () => invoke("run_system_action", { action: "sleep" }) },
    { label: "Khởi động lại", fn: () => invoke("run_system_action", { action: "restart" }) },
    { label: "Tắt máy", fn: () => invoke("run_system_action", { action: "shutdown" }) }
  ];
  items.forEach((it) => {
    if (it.sep) {
      const s = document.createElement("div");
      s.className = "rail-drop-sep";
      railDrop.appendChild(s);
      return;
    }
    const row = document.createElement("button");
    row.type = "button";
    row.className = "rail-drop-item";
    const lbl = document.createElement("span");
    lbl.textContent = it.label;
    const acc = document.createElement("span");
    acc.className = "accel";
    acc.textContent = it.accel || "";
    row.append(lbl, acc);
    row.addEventListener("click", () => {
      closeDrop();
      it.fn?.();
    });
    railDrop.appendChild(row);
  });
  positionDropUnder(e.currentTarget);
});

document.getElementById("btnRailWifi")?.addEventListener("click", async (e) => {
  e.stopPropagation();
  if (openDropKind === "wifi" && !railDrop.hidden) {
    closeDrop();
    return;
  }
  openDropKind = "wifi";
  railDrop.innerHTML = `<div class="rail-stat" style="padding:8px">Đang quét mạng Wi-Fi...</div>`;
  positionDropUnder(e.currentTarget, true);
  const res = await invoke("scan_wifi_networks", { rescan: false }).catch(() => null);
  railDrop.innerHTML = "";
  const nets = res?.networks || [];
  if (nets.length === 0) {
    const empty = document.createElement("div");
    empty.className = "rail-stat";
    empty.style.padding = "8px";
    empty.textContent = "Không có mạng Wi-Fi khả dụng.";
    railDrop.appendChild(empty);
  } else {
    nets.slice(0, 10).forEach((n) => {
      const row = document.createElement("button");
      row.type = "button";
      row.className = "rail-drop-item";
      const lbl = document.createElement("span");
      lbl.className = "rail-wifi-lbl";
      if (n.connected) {
        lbl.innerHTML = `${railIcon("check")}<span></span>`;
        lbl.lastChild.textContent = n.ssid || "(Ẩn)";
      } else {
        lbl.textContent = n.ssid || "(Ẩn)";
      }
      const sig = document.createElement("span");
      sig.className = "accel";
      sig.textContent = `${n.signal}%`;
      row.append(lbl, sig);
      row.addEventListener("click", async () => {
        closeDrop();
        if (!n.connected) {
          await invoke("connect_wifi_network", { ssid: n.ssid, profile: n.profile || "" }).catch(() => {});
        }
      });
      railDrop.appendChild(row);
    });
  }
  scheduleSyncRects();
});

document.getElementById("btnRailSearch")?.addEventListener("click", () => {
  closeDrop();
  invoke("toggle_overlay_window", { kind: "quick_search" }).catch(() => {});
});
document.getElementById("btnRailPanel")?.addEventListener("click", () => {
  closeDrop();
  invoke("toggle_overlay_window", { kind: "quick_panel" }).catch(() => {});
});

[leftPill, rightPill].forEach((p) => {
  p?.addEventListener("mouseenter", () => {
    mouseInside = true;
    updateVisibility();
    if (p === leftPill && !isRailPaused()) refreshForegroundMenu();
  });
  p?.addEventListener("mouseleave", () => {
    mouseInside = false;
    setTimeout(updateVisibility, 120);
  });
});

document.addEventListener("pointerdown", (e) => {
  if (!e.target.closest("#railDrop") && !e.target.closest(".rail-btn")) {
    closeDrop();
  }
});

listen("island-rail-edge", (e) => {
  edgeVisible = !!e?.payload;
  updateVisibility();
}).catch(() => {});

listen("island-fg-changed", () => {
  if (!isRailPaused()) scheduleRefreshForegroundMenu(40);
}).catch(() => {});

listen("island-hw", (e) => {
  const hw = e?.payload;
  if (!hw) return;
  const nextFs = Boolean(hw.fullscreen_hidden);
  if (nextFs !== fullscreenHidden) {
    fullscreenHidden = nextFs;
    syncRailTimers();
  }
  if (document.hidden || fullscreenHidden) return;
  const wifiTxt = document.getElementById("railWifiTxt");
  const nextWifi = hw.wifi_ssid || (hw.wifi_bars > 0 ? "Wi-Fi" : "Offline");
  if (wifiTxt && wifiTxt.textContent !== nextWifi) wifiTxt.textContent = nextWifi;
  const battEl = document.getElementById("railBattery");
  if (battEl && typeof hw.battery_pct === "number") {
    const pct = hw.battery_pct <= 100 ? hw.battery_pct : 100;
    const charging = hw.is_charging ? 1 : 0;
    const battSig = `${pct}|${charging}`;
    if (battSig !== lastBattSig) {
      lastBattSig = battSig;
      battEl.innerHTML = `${railIcon(hw.is_charging ? "battery_charging" : "battery")}<span>${pct}%</span>`;
    }
  }
}).catch(() => {});

listen("island-settings", (e) => {
  if (e?.payload?.settings) {
    safeAssign(railSettings, e.payload.settings);
    applyThemeAndPrefs();
  }
}).catch(() => {});

listen("island-file-changed", async (e) => {
  if (e?.payload?.filename !== "settings.txt") return;
  try {
    const raw = await invoke("load_data_file", { filename: "settings.txt" });
    if (raw) {
      safeAssign(railSettings, JSON.parse(raw));
      applyThemeAndPrefs();
    }
  } catch (_) {}
}).catch(() => {});

document.addEventListener("visibilitychange", () => syncRailTimers());
new ResizeObserver(scheduleSyncRects).observe(railBar);
window.addEventListener("resize", scheduleSyncRects);

(async () => {
  try {
    const raw = await invoke("load_data_file", { filename: "settings.txt" });
    if (raw) safeAssign(railSettings, JSON.parse(raw));
  } catch (_) {}
  applyThemeAndPrefs();
  updateClock();
  refreshForegroundMenu();
  railBootDone = true;
  syncRailTimers(true);
})();
