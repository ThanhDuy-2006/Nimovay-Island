(() => {
  "use strict";

  const EN = {
    "nav.features": "Features",
    "nav.themes": "Themes",
    "nav.performance": "Performance",
    "nav.privacy": "Privacy",
    "nav.download": "Download",
    "nav.cta": "Get Nimovay",

    "hero.kicker": "Nimovay v1.0.3 · Windows 10 / 11 x64 · Open-Source GPL-3.0",
    "hero.titleA": "Living Desktop.",
    "hero.titleB": "Built for Windows.",
    "hero.lede": "Dynamic Island with 11 smart modes, 49+ Liquid Glass desktop widgets, Vietnamese Lunar & 2-way Google Calendar/Tasks sync, native Music Studio, hardware D3D11 video wallpapers, and real Taskbar Glass in one lightweight Win32/Tauri app.",
    "hero.dlSetupSub": "Recommended · NSIS Installer",
    "hero.dlSetupMain": "Download Setup (.exe)",
    "hero.dlPortSub": "Zero install · Single binary",
    "hero.dlPortMain": "Portable (.exe)",
    "hero.dlSrc": "GitHub Source",
    "hero.metaOs": "Windows 10 (1809+) & Windows 11 x64",
    "hero.metaSize": "Setup ~8 MB · Portable ~25.3 MB",
    "hero.metaCount": "Releases & source public on GitHub",
    "hero.stageCapLeft": "Nimovay Desktop — Dynamic Island, Liquid Glass Widgets, Floating Dock & Live Wallpaper",
    "hero.stageCapRight": "Click any screenshot to inspect full resolution",
    "ui.zoom": "Zoom",

    "feat.kicker": "Complete Feature Tour",
    "feat.title": "Every single feature, right on screen.",
    "feat.sub": "Nothing hidden behind marketing slogans. Filter by area or click any real Nimovay screenshot to view details.",
    "filter.all": "All Features (9)",
    "filter.island": "Dynamic Island",
    "filter.widgets": "Widgets & Calendar",
    "filter.media": "Music Studio",
    "filter.shell": "Dock, Search & Taskbar",
    "filter.system": "Wallpapers & Settings",

    "c1.tag": "Dynamic Island · 11 Modes",
    "c1.title": "11 Interactive Notch Modes, 5-Tier Pet & Smart Page Sleep",
    "c1.desc": "Hovers cleanly at the top edge as an S-curve SVG notch or 999px pill (55%–150% scale), automatically collapsing to zero background CPU when pages are disabled.",
    "c1.l1": "11 built-in pages: Music + Live Lyrics, Today & Notifications, GPS Weather (13 sky effects), Dual Widgets, Pomodoro, Water Reminder, File Shelf & Clipboard, To-Do & Google Tasks, Prayer Times, and AI Assistant.",
    "c1.l2": "Compact Capsule Idle mode, 5-tier animated mascot reactions synchronized across monitors, Camera/Mic active indicator dots, and auto-hide in fullscreen apps.",
    "c1.l3": "Multi-monitor notch support (notch_2..4) and adaptive width collapsing when music bars are disabled.",
    "c1.tab1": "Music & GPS Weather",
    "c1.tab2": "AI, Tasks, Pomo & Shelf",

    "c2.tag": "AI & Productivity",
    "c2.title": "AI Assistant, Screen Capture Q&A, Focus Timers & Wi-Fi QR File Drop",
    "c2.desc": "Ask, translate, or summarize selected windows right from the top notch, drop files to generate instant local Wi-Fi QR links, and manage rich clipboard items.",
    "c2.l1": "AI Assistant supports custom endpoints / user Gemini API keys with window screenshot capture (Alt+S) and quick actions.",
    "c2.l2": "Pomodoro timer (Work / Study / Read / Custom presets) plus Water Intake tracker synced with desktop widgets.",
    "c2.l3": "File Shelf drag-and-drop, one-click image resize/JPG/PNG conversion, ZIP bundle, and LAN Wi-Fi QR file sharing with time-limited tokens.",
    "c2.l4": "Clipboard Manager stores text, HEX color swatches (#RRGGBB), pinned screenshots (12 MiB thumbnail budget), and QR code export.",

    "c3.tag": "Desktop Widgets · 49+ Types",
    "c3.title": "49+ Desktop Widgets, 16 Liquid Glass Cards & Multi-Monitor Bulk Edit",
    "c3.desc": "Pin frameless Mond/Bento cards or frosted Liquid Glass widgets locked underneath app windows (HWND_BOTTOM) with per-card 0%–100% transparency.",
    "c3.l1": "16 Liquid Glass widgets (4-in-1 glass_strip, weather_hero, prayer_times offline astronomy, notes_glass, vinyl_media, water_ring, calendar_agenda) + 3 curated presets.",
    "c3.l2": "33 classic/frameless widgets (flip clocks, stopwatch, calculator, volume/brightness sliders, sun cycle, moon phase, folders, CPU/RAM, photo frame, visualizer).",
    "c3.l3": "12 four-layer color palettes, bulk multi-select resize (S/M/L), shared monitor placement, undo stack, and instant fullscreen auto-pause.",

    "c4.tag": "Calendar & Sync",
    "c4.title": "Vietnamese Lunar/Solar Calendar (UTC+7) & Two-Way Google Calendar / Tasks",
    "c4.desc": "Pure astronomical Vietnamese Lunar calendar with leap months and solar terms paired with real-time 2-way Google Calendar & Google Tasks synchronization.",
    "c4.l1": "Smart Calendar displays Solar + Lunar dates together, creates/edits/deletes events directly on desktop without stealing Win32 focus.",
    "c4.l2": "Two-way Google Calendar sync on startup, display wake, every 90s, and after edits — with rolling time window and duplicate/conflict resolution.",
    "c4.l3": "Create, edit, check off, and set due dates on Google Tasks directly from the notch or Tasks desktop widget using PKCE OAuth 2.0.",

    "c5.tag": "Control Center & Dock",
    "c5.title": "24-Tile Liquid Glass Control Center, Per-App WASAPI Mixer & Floating Dock",
    "c5.desc": "One hotkey (Ctrl+Alt+C) opens real Windows system toggles, per-app volume sliders, WMI/DDC brightness, Quiet Mode, and optional Windows 11 Acrylic.",
    "c5.l1": "24 real controls: Wi-Fi network picker, Bluetooth audio connect/disconnect, Hotspot, Display projection, System Dark Mode, Eyedropper, Screenshots, and custom shortcuts.",
    "c5.l2": "Per-application WASAPI Audio Mixer lists running apps so you can mute or adjust each app independently.",
    "c5.l3": "Floating Dock (24px pill) mirrors Windows Taskbar pins, open windows, Downloads folder stack, Trash counter, Wi-Fi/Volume/Battery/Search/CPU status.",

    "c6.tag": "Audio Workbench",
    "c6.title": "Nimovay Music Studio, 10-Band Equalizer & Interactive Timestamped Lyrics",
    "c6.desc": "Native Rust audio player with offline library, SoundCloud discovery, 10-band parametric EQ, synced clickable lyrics, and auto source switching.",
    "c6.l1": "Auto mode seamlessly switches notch controls between Nimovay Music and browser/Spotify/YouTube SMTC media.",
    "c6.l2": "10-band Equalizer (32 Hz – 16 kHz) with presets, auto headroom clipping protection, per-track resume positions persisted across restarts, and 128 MB disk cache.",
    "c6.l3": "Timestamped lyrics search with sub-second line transitions and click-to-seek directly on the notch or Music Studio.",
    "c6.tab1": "Library & Discovery",
    "c6.tab2": "10-Band EQ & Player",

    "c7.tag": "Launchers & Multi-Desktop",
    "c7.title": "Quick Search (Ctrl+1..5), Instant Math, App Grid, Overview & Hot Corners",
    "c7.desc": "Press Ctrl+Space to launch installed apps, search local files, compute safe CSP math (= 2+2*8), switch clipboard history, or manage Virtual Desktops.",
    "c7.l1": "Quick Search 5 tabs (Ctrl+1 Apps · Ctrl+2 Files · Ctrl+3 Actions & Calculator · Ctrl+4 Clipboard · Ctrl+5 Tasks).",
    "c7.l2": "Full-screen App Grid Launchpad with live category filtering and Window Overview (Ctrl+Up) with Virtual Desktop switching.",
    "c7.l3": "Scene clean-desktop mode and 4 configurable Hot Corners for instant screen actions.",

    "c8.tag": "Windows Shell & Taskbar",
    "c8.title": "Side Rail Menu Bar, Native Taskbar Glass (TapHost.v3) & Multi-Monitor Safe Hide",
    "c8.desc": "Add a translucent top utility rail with foreground app menus and apply true Acrylic / Blur glass to Windows 11 Taskbar or hide it safely on multi-monitor setups.",
    "c8.l1": "TapHost.v3 injects real Windows 11 Acrylic/Blur onto Shell_TrayWnd and Shell_SecondaryTrayWnd with 4 styles and automatic sleep/wake recovery.",
    "c8.l2": "3 Taskbar Hide modes including Complete No-Autohide (multi-monitor safe) preventing Windows 11 AppBar auto-hide conflict dialogs on DisplayPort wake.",
    "c8.l3": "Customizable top Rail with foreground app menu inspection, browser launcher per link, Wi-Fi/Battery/Clock status, and emergency restore button.",

    "c9.tag": "Wallpapers & Core",
    "c9.title": "Hardware D3D11 Shared Video Wallpapers, 8-Group Settings & Signed Updates",
    "c9.desc": "Play local 1080p/60fps video or static wallpapers across multiple displays using one shared hardware decoder, managed in a friendly 8-group Settings dashboard.",
    "c9.l1": "Shared Media Foundation + D3D11 video pipeline saves ~52% CPU on dual monitors, automatically pausing on display off, battery saver, or fullscreen apps.",
    "c9.l2": "Use built-in 4 theme packs, 9 widget-only collections, custom static images (IDesktopWallpaper), or your own MP4/WEBM videos per monitor.",
    "c9.l3": "Built-in updater verifies Ed25519 signatures + SHA-256 checksums before applying NSIS or Portable updates, plus 1-file JSON backup/restore.",

    "thm.kicker": "Themes & Collections",
    "thm.title": "4 Built-In Theme Packs & 9 Widget Collections",
    "thm.sub": "Switch entire desktop personalities in one click, or apply 9 widget-only collections across single/multi-monitor setups while keeping your own wallpaper.",
    "thm.t1": "Rừng Xanh (Misty Forest)",
    "thm.t1s": "Layered clouds, WindSong typography & frameless visualizer.",
    "thm.t2": "Saiya Aura",
    "thm.t2s": "High-contrast warm glow paired with clock, quote & media cards.",
    "thm.t3": "Cyber Robot",
    "thm.t3s": "Bold vertical date block & compact minimal desktop layout.",
    "thm.t4": "Pastel Bloom",
    "thm.t4s": "Soft gradient aura with curved audio wave visualizer & cards.",
    "thm.colLabel": "Widget-Only Collections:",

    "perf.kicker": "Real Measurements",
    "perf.title": "Engineered to stay whisper-quiet.",
    "perf.sub": "Full process-tree measurements on Windows 11 Build 26300 (Intel Core i5-12450HX · 20 GB RAM · Intel UHD + RTX 3050 6GB), including WebView2 processes.",
    "perf.k1": "Idle / Static Desktop",
    "perf.k2": "Fullscreen Game Auto-Pause",
    "perf.k3": "Shared Video CPU Savings",
    "perf.k4": "Max 2-Monitor Live Tree",
    "perf.th1": "Workload Mode",
    "perf.th2": "System CPU",
    "perf.th3": "RAM (PrivBytes / WS)",
    "perf.th4": "VRAM & GPU Engine",
    "perf.r1m": "Idle / Static Wallpaper (Island + Widgets)",
    "perf.r2m": "Music Playback (Native Nimovay Music)",
    "perf.r3m": "Single-Monitor 1080p 30fps Video Wallpaper",
    "perf.r4m": "Dual-Monitor 1080p Video (Shared Decoder)",
    "perf.r4g": "Shared D3D11 texture · Hardware Decode",
    "perf.r5m": "Full Dual-Screen Live (Notch + Widgets + Video · 9 procs)",
    "perf.r6m": "Fullscreen Game / App Auto-Pause",
    "perf.r6c": "Video & WASAPI suspended",

    "kbd.kicker": "Keyboard Shortcuts",
    "kbd.title": "Instant access from anywhere in Windows.",
    "kbd.s1": "Open Quick Search (Apps, Files, Math, Clipboard, Tasks)",
    "kbd.s2": "Open Liquid Glass Control Center (24 controls & Mixer)",
    "kbd.s3": "Open Full-Screen App Grid Launchpad",
    "kbd.s4": "Open Window Overview & Virtual Desktop Switcher",
    "kbd.s5": "Screen Color Picker (copies HEX / RGB) · Capture Active Window to AI",
    "kbd.s6": "Quick Add To-Do · Open AI Assistant directly in Notch",

    "priv.kicker": "Privacy & Security",
    "priv.title": "Local-first. Audited. Open Source.",
    "priv.sub": "Nimovay runs directly on your Windows PC without developer tracking servers, telemetry, or forced accounts.",
    "priv.p1t": "Windows DPAPI Storage",
    "priv.p1d": "OAuth tokens and custom client secrets are encrypted at rest via Windows DPAPI on your local disk.",
    "priv.p2t": "Strict Tauri CSP & IPC ACL",
    "priv.p2d": "Zero dynamic eval, per-window command allowlists, SSRF DNS checks, and LOLBin shortcut blocking.",
    "priv.p3t": "PKCE S256 & Loopback",
    "priv.p3d": "Google login uses OAuth 2.0 + PKCE over 127.0.0.1 loopback only when you explicitly click Sign In.",
    "priv.p4t": "GPL-3.0-only Open Source",
    "priv.p4d": "Full source code, build scripts, and third-party notices (MotlySCL & TapHost) are publicly verifiable.",
    "priv.gTitle": "Transparency: How Nimovay Uses Optional Google User Data",
    "priv.gIntro": "Signing into Google is 100% optional. When you click Sign in with Google in Settings -> Tasks & Calendar:",
    "priv.gL1": "is requested solely to sync your own tasks between your Windows desktop and Google Tasks.",
    "priv.gL2": "is requested only when enabling 2-way Google Calendar sync.",
    "priv.gL3": "is used solely to show your linked email address in Settings.",
    "priv.gL4": "Tokens stay encrypted on your device via DPAPI and can be revoked anytime via Disconnect or Google Account permissions. Optional YouTube Music sign-in uses an isolated WebView2 window (or Cookie import) stored with DPAPI; SoundCloud login uses MotlySCL browser OAuth (motlysuana.org).",
    "priv.btnPriv": "Read Privacy Policy",
    "priv.btnTerms": "Terms of Service",

    "dl.title": "Ready for Windows 10 & 11.",
    "dl.sub": "Download the NSIS Windows installer for Start Menu integration & Taskbar Glass DLL, or grab the single-file Portable executable.",
    "dl.note": "Open-source unsigned build: if Windows SmartScreen shows a warning on first launch, choose More info -> Run anyway. You can also compile directly from GitHub source.",

    "foot.desc": "Nimovay — Open-Source Windows Desktop Companion (GPL-3.0-only). Built with Tauri v2, Rust & Win32.",
    "foot.credit": "Music backend & karaoke inspired by MotlySCL (Motlysuana) & ytm-rs (grapedjuice)."
  };

  const ORIGINALS = new Map();
  let currentLang = "vi";

  const i18nNodes = Array.from(document.querySelectorAll("[data-i18n]"));
  i18nNodes.forEach((el) => {
    ORIGINALS.set(el.dataset.i18n, el.textContent);
  });

  function applyLanguage(lang) {
    currentLang = lang === "en" ? "en" : "vi";
    document.documentElement.lang = currentLang;
    document.querySelectorAll(".lang-pill button[data-lang]").forEach((btn) => {
      btn.setAttribute("aria-pressed", btn.dataset.lang === currentLang ? "true" : "false");
    });
    i18nNodes.forEach((el) => {
      const key = el.dataset.i18n;
      if (currentLang === "en" && Object.prototype.hasOwnProperty.call(EN, key)) {
        el.textContent = EN[key];
      } else if (ORIGINALS.has(key)) {
        el.textContent = ORIGINALS.get(key);
      }
    });
    try {
      localStorage.setItem("nimovay_docs_lang", currentLang);
    } catch (_) {}
  }

  document.querySelectorAll(".lang-pill button[data-lang]").forEach((btn) => {
    btn.addEventListener("click", () => applyLanguage(btn.dataset.lang));
  });

  // Mobile menu drawer
  const menuBtn = document.getElementById("btnMenu");
  const drawer = document.getElementById("mobileDrawer");
  if (menuBtn && drawer) {
    menuBtn.addEventListener("click", () => {
      const next = !drawer.classList.contains("open");
      drawer.classList.toggle("open", next);
      menuBtn.setAttribute("aria-expanded", next ? "true" : "false");
    });
    drawer.querySelectorAll("a").forEach((a) => {
      a.addEventListener("click", () => {
        drawer.classList.remove("open");
        menuBtn.setAttribute("aria-expanded", "false");
      });
    });
  }

  // Category filter pills
  const filterBtns = Array.from(document.querySelectorAll(".filter-btn[data-cat]"));
  const featureCards = Array.from(document.querySelectorAll(".fcard[data-cats]"));
  filterBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const cat = btn.dataset.cat;
      filterBtns.forEach((b) => b.setAttribute("aria-pressed", b === btn ? "true" : "false"));
      featureCards.forEach((card) => {
        const list = (card.dataset.cats || "").split(/\s+/);
        card.hidden = cat !== "all" && !list.includes(cat);
      });
    });
  });

  // Multi-screenshot tabs inside feature cards
  document.querySelectorAll(".fcard-tabs").forEach((tabs) => {
    const card = tabs.closest(".fcard");
    const img = card ? card.querySelector(".fcard-media img") : null;
    if (!img) return;
    tabs.querySelectorAll(".shot-tab").forEach((tab) => {
      tab.addEventListener("click", () => {
        tabs.querySelectorAll(".shot-tab").forEach((t) => t.setAttribute("aria-selected", t === tab ? "true" : "false"));
        if (tab.dataset.src) img.setAttribute("src", tab.dataset.src);
        if (tab.dataset.alt) {
          img.setAttribute("alt", tab.dataset.alt);
          img.setAttribute("data-lb-title", tab.dataset.alt);
        }
      });
    });
  });

  // Lightbox gallery
  const lb = document.getElementById("lightbox");
  const lbImg = document.getElementById("lbImg");
  const lbTitle = document.getElementById("lbTitle");
  const lbClose = document.getElementById("lbClose");
  const lbPrev = document.getElementById("lbPrev");
  const lbNext = document.getElementById("lbNext");
  const galleryImgs = Array.from(document.querySelectorAll("img[data-zoom]"));
  let lbIndex = 0;

  function showLightboxAt(idx) {
    if (!lb || !lbImg || galleryImgs.length === 0) return;
    lbIndex = ((idx % galleryImgs.length) + galleryImgs.length) % galleryImgs.length;
    const target = galleryImgs[lbIndex];
    lbImg.setAttribute("src", target.getAttribute("src") || "");
    lbImg.setAttribute("alt", target.getAttribute("alt") || "");
    if (lbTitle) {
      lbTitle.textContent = target.getAttribute("data-lb-title") || target.getAttribute("alt") || "Nimovay";
    }
    lb.hidden = false;
  }

  function closeLightbox() {
    if (lb) lb.hidden = true;
  }

  galleryImgs.forEach((img, idx) => {
    img.addEventListener("click", () => showLightboxAt(idx));
  });
  lbClose?.addEventListener("click", closeLightbox);
  lbPrev?.addEventListener("click", () => showLightboxAt(lbIndex - 1));
  lbNext?.addEventListener("click", () => showLightboxAt(lbIndex + 1));
  lb?.addEventListener("click", (e) => {
    if (e.target === lb) closeLightbox();
  });
  window.addEventListener("keydown", (e) => {
    if (!lb || lb.hidden) return;
    if (e.key === "Escape") closeLightbox();
    else if (e.key === "ArrowLeft") showLightboxAt(lbIndex - 1);
    else if (e.key === "ArrowRight") showLightboxAt(lbIndex + 1);
  });

  // Scroll reveal
  const reveals = Array.from(document.querySelectorAll(".reveal"));
  if ("IntersectionObserver" in window) {
    const io = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (entry.isIntersecting) {
          entry.target.classList.add("in");
          io.unobserve(entry.target);
        }
      });
    }, { rootMargin: "0px 0px -40px 0px", threshold: 0.06 });
    reveals.forEach((el) => io.observe(el));
  } else {
    reveals.forEach((el) => el.classList.add("in"));
  }

  // Optional non-blocking GitHub Release download count lookup
  const dlCountEl = document.getElementById("jsDlCount");
  fetch("https://api.github.com/repos/ThanhDuy-Dev2006/Nimovay-Island/releases")
    .then((r) => (r.ok ? r.json() : null))
    .then((list) => {
      if (!Array.isArray(list) || !dlCountEl) return;
      let total = 0;
      list.forEach((rel) => {
        if (Array.isArray(rel?.assets)) {
          rel.assets.forEach((a) => { total += Number(a?.download_count) || 0; });
        }
      });
      if (total > 0) {
        dlCountEl.textContent = `${total.toLocaleString()} lượt tải GitHub Releases`;
      }
    })
    .catch(() => {});

  // Restore saved language preference (default Vietnamese)
  try {
    const saved = localStorage.getItem("nimovay_docs_lang");
    if (saved === "en") applyLanguage("en");
  } catch (_) {}
})();
