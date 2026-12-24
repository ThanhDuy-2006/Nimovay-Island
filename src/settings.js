// ============================================================
// CỬA SỔ CÀI ĐẶT NIMOVAY v1.0.3 (GỌN RÀNG · TRỰC QUAN)
// ============================================================
const T = window.__TAURI__ || {};
const invoke = T.core?.invoke || (async () => null);
const emit = T.event?.emit || (async () => {});
const listen = T.event?.listen || (async () => () => {});
const curWin = T.window?.getCurrentWindow ? T.window.getCurrentWindow() : null;

const DEFAULTS = {
  // Hệ thống & Hiệu năng
  autostart: false,
  hideFullscreen: true,
  keepAwakeMode: "display",
  keepAwakeDuration: 0,
  keepAwakePauseLowBattery: true,
  perfMode: "balanced",
  reduceEffects: false,
  autoTrimMemory: true,
  fastAnim: false,
  islandMotionPreset: "soft",
  globalHotkeys: true,
  liveActivity: true,
  sounds: true,
  alarmStyle: "alarm",
  alarmDuration: 10,
  // Bật / Ẩn 10 trang trên Đảo nổi
  musicPage: true,
  todayPage: true,
  weatherPage: true,
  widgetsPage: true,
  pomoPage: true,
  waterPage: true,
  shelfPage: true,
  todoPage: true,
  prayerPage: false,
  aiPage: true,
  // Giao diện, Tai thỏ & Màn hình
  notchStyle: "classic",
  themePreset: "auto",
  glass: false,
  glassTint: 78,
  scale: "auto",
  minimal: false,
  openMode: "hover",
  hoverCloseDelay: 240,
  statusRing: "auto",
  pageIcons: true,
  monitorMode: "single",
  monitor: null,
  // Thú cưng & Biểu cảm
  mascot: true,
  restStyle: "pet",
  petType: "aura",
  lastClassicPet: "island",
  petMinimalFace: false,
  petGlowColor: "island",
  petEyeSize: "normal",
  petEyeColor: "auto",
  petAutoSleep: false,
  petMotionLevel: "normal",
  petContextMode: "auto",
  _v121PageTogglesMigrated: true,
  _v122VnClockMigrated: true,
  _v123ClassicNotchDefault: true,
  _v125AutoWeatherThemeMigrated: true,
  _v126AuraPetDefault: true,
  _v127AutoGpsAndAiMigrated: true,
  // Thời tiết & Định vị GPS
  weatherHeaderBadge: true,
  weatherCity: "Auto",
  weatherUnit: "C",
  weatherForecastMode: "hourly",
  weatherTheme: "auto",
  weatherAlert: true,
  // Trợ lý AI Copilot
  aiProvider: "gateway",
  aiEndpoint: "",
  geminiApiKey: "",
  aiModel: "ag/gemini-3.8-flash",
  aiThinkingLevel: "high",
  aiStream: true,
  aiSaveHistory: true,
  aiSystemPrompt: "Bạn là Nimovay AI Assistant - một trợ lý thông minh trên Desktop Windows. Hãy trả lời ngắn gọn, chuẩn xác, súc tích bằng tiếng Việt.",
  aiWidth: 520,
  aiHeight: 220,
  // Lịch, Việc cần làm, Pomodoro & Uống nước
  todoOrdered: true,
  todoStart: true,
  todoEnd: true,
  snoozeMin: 10,
  googleClientId: "",
  googleClientSecret: "",
  weekMonday: true,
  calendarView: "month",
  pomoFocus: 25,
  pomoShort: 5,
  pomoLong: 15,
  pomoAutoLong: true,
  waterRemind: true,
  waterGoal: 2000,
  waterBottle: 250,
  waterFrom: 8,
  waterTo: 22,
  waterInterval: 0,
  // Nhạc, Tiện ích Đôi, Khay tệp, Thông báo, HUD & Cầu nguyện
  albumGlow: true,
  audioVisualizer: true,
  showCollapsedMusicBars: true,
  lyrics: true,
  miniLyricsBar: true,
  showRemaining: false,
  widgetLeft: "this_week",
  widgetRight: "battery",
  widgetCity1: "Hà Nội",
  widgetCity2: "TP.HCM",
  widgetEvent: "new_year",
  shelfClear: false,
  shelfDragMode: "copy",
  quickLookEnabled: true,
  internalScreenshot: true,
  clipboard: true,
  clipboardMax: 50,
  clipboardKeep: true,
  notifications: true,
  notificationPreview: true,
  quietMode: false,
  quickPanelNativeAcrylic: false,
  prayerCity: "Hà Nội",
  prayerReminder: false,
  prayerEarly: true,
  prayerSound: true,
  prayerPauseMedia: false,
  prayerAdjSubuh: 0,
  prayerAdjDzuhur: 0,
  prayerAdjAshar: 0,
  prayerAdjMaghrib: 0,
  prayerAdjIsya: 0,
  hudVolume: true,
  hudBrightness: true,
  hudCaps: true,
  hudLanguage: true,
  popupBattery: true,
  popupWifi: true,
  popupBluetooth: true,
  // Tính năng mở rộng
  visualizerStyle: "bars",
  musicAurora: true,
  uiFont: "default",
  hoverOpenSensitivity: "quick",
  floatingTopGap: 6,
  pomoAutoBreak: true,
  privacyIndicator: true,
  popupDownloads: true,
  // Giao diện tổng thể & Chủ đề
  colorMode: "dark",
  accentColor: "auto",
  // Viên thuốc (Capsule Idle) & Lịch họp Windows
  capsuleLeft: "clock",
  capsuleRight: "weather",
  capsuleEdgeGlow: true,
  calendarCompanion: true,
  suppressNativeOsd: false,
  // Hệ sinh thái Desktop Shell (mặc định an toàn)
  enableIsland: true,
  enableDeck: false,
  deckBehavior: "overlay",
  deckSize: 48,
  deckMaxWidth: 92,
  deckBottomOffset: 10,
  deckOpacity: 85,
  deckShowStatus: true,
  deckShowPerf: true,
  deckLauncherAction: "app_grid",
  deckMonitorScope: "primary",
  deckMagnify: true,
  deckShowRecents: true,
  deckShowDownloads: true,
  deckShowTrash: true,
  hideTaskbar: false,
  hideTaskbarMode: "autohide",
  taskbarGlassEnabled: false,
  taskbarGlassMode: "dark_glass",
  taskbarGlassColor: "#0b101a",
  taskbarGlassAlpha: 155,
  taskbarGlassColorSource: "theme",
  taskbarGlassApplyAll: true,
  taskbarGlassMonitors: [],
  taskbarGlassSmartMax: false,
  taskbarGlassMaxAlpha: 168,
  taskbarGlassPauseFs: true,
  taskbarGlassPerfMode: false,
  taskbarGlassHideBorder: false,
  enableRail: false,
  railBehavior: "overlay",
  railShowAppMenu: true,
  railShowWifi: true,
  railShowBattery: true,
  railShowClock: true,
  enableWidgets: false,
  widgetsStyle: "original",
  widgetsTopmost: false,
  wallpaperPauseOnFullApp: true,
  wallpaperPauseScope: "all",
  enableScene: false,
  // Phím tắt & Góc nóng (Hot Corners)
  macShortcuts: false,
  hotCornerTL: "none",
  hotCornerTR: "none",
  hotCornerBL: "none",
  hotCornerBR: "none",
  // Hướng dẫn & Ghim trang (UX mới)
  onboardingDismissed: false,
  islandGuideSeen: false,
  pinnedNotchPages: null
};

let S = { ...DEFAULTS };
let waterToday = { intakeMl: 0, goalMl: 2000 };
let weatherInfo = { city: "", fullAddress: "", locSource: "", lat: null, lon: null, tempC: null, updatedAt: 0 };
let googleTasksStatus = { connected: false, email: "", last_sync: "", has_default_creds: false, has_custom_secret: false, client_id: "" };
let googleCalendarStatus = { connected: false, email: "", sync_status: "idle", last_sync: "", last_error: "", calendars: [], selected_calendar_ids: [], writable_calendar_id: "", conflicts: 0, has_default_creds: false, has_custom_secret: false };
let calendarStoreState = { calendars: [], events: [], sync_status: "idle", last_sync: "", last_error: "", pending_count: 0 };
let isGoogleAuthBusy = false;
let isGoogleCalAuthBusy = false;
let currentPage = "start";
let activeSubTab = {};
let startGoalActive = null;

// ------------------------------------------------------------
// Biểu tượng thanh bên (SVG trắng gọn sắc nét)
// ------------------------------------------------------------
const IC = {
  start: '<path d="M8 1.6 9.8 5.6 14.2 6.2 11 9.3 11.8 13.7 8 11.6 4.2 13.7 5 9.3 1.8 6.2 6.2 5.6z"/>',
  gear: '<path d="M8 5.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6zm6.3 3.7-1.4.4-.4 1 .7 1.3-1.2 1.2-1.3-.7-1 .4-.4 1.4H7.6l-.4-1.4-1-.4-1.3.7-1.2-1.2.7-1.3-.4-1-1.4-.4V7.1l1.4-.4.4-1-.7-1.3 1.2-1.2 1.3.7 1-.4.4-1.4h1.7l.4 1.4 1 .4 1.3-.7 1.2 1.2-.7 1.3.4 1 1.4.4z"/>',
  appearance: '<path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zm0 1.6v9.8a4.9 4.9 0 0 1 0-9.8z"/>',
  deck: '<path d="M2 10.5h12a1 1 0 0 1 1 1v1.2a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 1 12.7v-1.2a1 1 0 0 1 1-1zm1.2-6h2.4v4H3.2zm3.6 0h2.4v4H6.8zm3.6 0h2.4v4h-2.4z"/>',
  rail: '<path d="M1.5 2.5h13A1 1 0 0 1 15.5 3.5v2a1 1 0 0 1-1 1h-13a1 1 0 0 1-1-1v-2a1 1 0 0 1 1-1zM2 8.5h12v1.2H2zm0 3h8v1.2H2z"/>',
  desktop: '<path d="M2 2.5h5v5H2zm7 0h5v5H9zm-7 6h5v5H2zm7 0h5v5H9z"/>',
  shortcuts: '<path d="M2 4a1.5 1.5 0 0 0-1.5 1.5v5A1.5 1.5 0 0 0 2 12h12a1.5 1.5 0 0 0 1.5-1.5v-5A1.5 1.5 0 0 0 14 4H2zm1.5 2h2v1.5h-2V6zm3 0h3v1.5h-3V6zm4 0h2v1.5h-2V6zm-6.5 3h8v1.5H4V9z"/>',
  pet: '<path d="M4.2 5.8a1.4 1.4 0 1 1 0-2.8 1.4 1.4 0 0 1 0 2.8zm3.8-1a1.4 1.4 0 1 1 0-2.8 1.4 1.4 0 0 1 0 2.8zm3.8 1a1.4 1.4 0 1 1 0-2.8 1.4 1.4 0 0 1 0 2.8zM8 6.8c2.6 0 4.6 2.1 4.6 4.4 0 1.5-1.1 2.4-2.4 2.4-.8 0-1.4-.3-2.2-.3s-1.4.3-2.2.3c-1.3 0-2.4-.9-2.4-2.4C3.4 8.9 5.4 6.8 8 6.8z"/>',
  music: '<path d="M6 12.2V3.8l7-1.4v8.2"/><circle cx="4.3" cy="12.2" r="2.1"/><circle cx="11.3" cy="10.8" r="2.1"/>',
  weather: '<path d="M6.5 2a3.5 3.5 0 0 1 3.4 2.7A3 3 0 1 1 11 10.5H4.8a2.8 2.8 0 1 1 .4-5.5A3.5 3.5 0 0 1 6.5 2zm-2 10h1.4l-.8 2H3.7zm3.2 0h1.4l-.8 2H6.9zm3.2 0h1.4l-.8 2h-1.4z"/>',
  ai: '<path d="M8 1.5 9.5 5l3.5 1.5L9.5 8 8 11.5 6.5 8 3 6.5 6.5 5zm4.5 7.5 1 2.5 2.5 1-2.5 1-1 2.5-1-2.5-2.5-1 2.5-1z"/>',
  todo: '<path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zm-1 9.6L4.2 8.3l1.1-1.1L7 8.9l3.7-3.7 1.1 1.1z"/>',
  widgets: '<path d="M2 2h5.2v5.2H2zm6.8 0H14v5.2H8.8zM2 8.8h5.2V14H2zm6.8 0H14V14H8.8z"/>',
  about: '<path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zm.8 10.3H7.2V7h1.6zM8 5.9a1 1 0 1 1 0-2 1 1 0 0 1 0 2z"/>'
};

// 8 nhóm điều hướng rõ ràng + Giới thiệu
const PAGES = [
  { id: "start", label: "Tổng quan", sub: "Mọi chức năng ở một nơi. Chọn điều bạn muốn thay đổi để đi thẳng đến cài đặt.", icon: "start", color: "#f98a69" },
  { id: "island_pet", label: "Tai thỏ & Thú cưng", sub: "Linh vật, kiểu dáng tai thỏ, Tai thỏ khi nghỉ & ghim trang thường dùng", icon: "pet", color: "#ec4899" },
  { id: "music", label: "Âm nhạc", sub: "Trình phát Nimovay, tai thỏ điều khiển, sóng nhạc & lời bài hát", icon: "music", color: "#32ade6" },
  { id: "productivity", label: "Công việc & Nhắc nhở", sub: "Lịch Âm/Dương, Google Calendar, Việc cần làm, Pomodoro & uống nước", icon: "todo", color: "#30d158" },
  { id: "desktop", label: "Màn hình nền", sub: "Chủ đề, hình nền động/ảnh tĩnh, widget màn hình nền & xem nhanh cửa sổ", icon: "desktop", color: "#f97316" },
  { id: "windows_tools", label: "Thanh công cụ Windows", sub: "Tự ẩn/ẩn hoàn toàn Taskbar, kính taskbar, Thanh ứng dụng & phím tắt", icon: "deck", color: "#0a84ff" },
  { id: "ai", label: "Trợ lý AI", sub: "Tác vụ hỏi, dịch, tóm tắt & thiết lập chuyên sâu theo nhu cầu", icon: "ai", color: "#a855f7" },
  { id: "general", label: "Cài đặt chung", sub: "Khởi động, vị trí & thời tiết, thông báo nổi, khay tệp, sao lưu & khôi phục", icon: "gear", color: "#636366" }
];

const BOTTOM_PAGES = [
  { id: "about", label: "Giới thiệu", sub: "Thông tin phiên bản Nimovay 1.0.3, cập nhật & khôi phục an toàn", icon: "about", color: "#636366" }
];

const PAGE_ALIAS = {
  start: { page: "start" },
  island_pet: { page: "island_pet" },
  pet: { page: "island_pet", tab: "pet" },
  appearance: { page: "island_pet", tab: "appearance" },
  pages: { page: "island_pet", tab: "pages" },
  music: { page: "music" },
  utilities: { page: "music" },
  productivity: { page: "productivity" },
  calendar: { page: "productivity", tab: "calendar" },
  tasks: { page: "productivity", tab: "tasks" },
  focus: { page: "productivity", tab: "focus" },
  desktop: { page: "desktop" },
  windows_tools: { page: "windows_tools" },
  deck: { page: "windows_tools", tab: "taskbar" },
  taskbar: { page: "windows_tools", tab: "taskbar" },
  rail: { page: "windows_tools", tab: "rail" },
  shortcuts: { page: "windows_tools", tab: "shortcuts" },
  ai: { page: "ai" },
  general: { page: "general" },
  weather: { page: "general", tab: "weather" },
  data: { page: "general", tab: "notifications" },
  about: { page: "about" }
};

// ------------------------------------------------------------
// Tiện ích & Lưu cấu hình (IPC tức thì 0ms, Debounce ghi đĩa 120ms)
// ------------------------------------------------------------
// ------------------------------------------------------------
// Hệ thống Icon SVG đơn sắc chuẩn Lucian & Tiện ích UI
// ------------------------------------------------------------
const UX_SVG = {
  sync: '<path d="M21 12a9 9 0 0 1-15.4 6.4M3 12a9 9 0 0 1 15.4-6.4"/><path d="M21 3v5h-5M3 21v-5h5"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  cloud: '<path d="M17.5 19H7a4.5 4.5 0 0 1-.4-9A5.5 5.5 0 0 1 17.4 8.5 4 4 0 0 1 17.5 19z"/>',
  shield: '<path d="M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6z"/>',
  check: '<path d="m5.5 12.5 4 4 9-9.5"/>',
  x: '<path d="M6 6l12 12M18 6 6 18"/>',
  alert: '<circle cx="12" cy="12" r="9"/><path d="M12 8v5M12 16.5v.5"/>',
  calendar: '<rect x="3" y="4" width="18" height="17" rx="2"/><path d="M16 2v4M8 2v4M3 10h18"/>',
  spark: '<path d="M12 3c.7 4.4 4.1 7.8 8.5 8.5-4.4.7-7.8 4.1-8.5 8.5-.7-4.4-4.1-7.8-8.5-8.5 4.4-.7 7.8-4.1 8.5-8.5z"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z"/>',
  cloudSun: '<path d="M12 3v1.5M5.6 5.6l1.1 1.1M18.4 5.6l-1.1 1.1M10 9.5a3.5 3.5 0 0 1 6.2 2A3.5 3.5 0 0 1 17 18H8.5a3.5 3.5 0 0 1-.3-7"/>',
  rain: '<path d="M17.5 15H7a4 4 0 0 1-.4-8A5 5 0 0 1 16.4 6 3.5 3.5 0 0 1 17.5 15z"/><path d="m9 18-1.2 3M13 18l-1.2 3M17 18l-1.2 3"/>',
  storm: '<path d="M17.5 14H7a4 4 0 0 1-.4-8A5 5 0 0 1 16.4 5 3.5 3.5 0 0 1 17.5 14z"/><path d="m13 14-2.5 4h3L11.5 22"/>',
  snow: '<path d="M12 3v18M4.5 7.5l15 9M19.5 7.5l-15 9"/>',
  bolt: '<path d="M13 2 5 13h6l-1 9 8-11h-6z"/>',
  leaf: '<path d="M19 4C11 4 5 9 5 17c4 0 10-2 14-13z"/><path d="M5 20c3-4 6-7 10-10"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.2 2"/>',
  water: '<path d="M12 3s6 6.5 6 11a6 6 0 1 1-12 0c0-4.5 6-11 6-11z"/>',
  play: '<polygon points="7 5 19 12 7 19 7 5"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  trash: '<path d="M4 6h16M9 6V4h6v2M7 6l1 14h8l1-14"/>',
  pin: '<path d="M12 21s-6-5.2-6-10.5a6 6 0 1 1 12 0C18 15.8 12 21 12 21z"/><circle cx="12" cy="10.5" r="2.2"/>',
  sliders: '<path d="M4 7h16M4 17h16M9 4v6M15 14v6"/>',
  upload: '<path d="M12 16V4M7 9l5-5 5 5M4 20h16"/>',
  download: '<path d="M12 4v12M7 11l5 5 5-5M4 20h16"/>',
  cpu: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
  pet: '<circle cx="7" cy="7.5" r="1.6"/><circle cx="12" cy="5.5" r="1.6"/><circle cx="17" cy="7.5" r="1.6"/><path d="M12 10c3.2 0 5.5 2.4 5.5 5.2 0 1.8-1.4 3-3 3-.9 0-1.6-.4-2.5-.4s-1.6.4-2.5.4c-1.6 0-3-1.2-3-3C6.5 12.4 8.8 10 12 10z"/>',
  capsule: '<rect x="3" y="7" width="18" height="10" rx="5"/><circle cx="8" cy="12" r="1.5"/><path d="M12.5 12h4"/>',
  dot: '<circle cx="12" cy="12" r="5"/>'
};

function uxSvg(name, size = 14) {
  const path = UX_SVG[name] || UX_SVG.dot;
  return `<span class="ux-ico" aria-hidden="true"><svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">${path}</svg></span>`;
}

function escapeHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function safeAssign(target, src) {
  if (!target || typeof target !== "object" || !src || typeof src !== "object") return target;
  for (const k of Object.keys(src)) {
    if (k === "__proto__" || k === "constructor" || k === "prototype") continue;
    target[k] = src[k];
  }
  return target;
}

function sanitizeImageDataUrl(val, maxLen = 2 * 1024 * 1024) {
  const s = typeof val === "string" ? val.trim() : "";
  if (!s || s.length > maxLen) return "";
  return /^data:image\/(png|jpeg|webp|gif);base64,[A-Za-z0-9+/=]+$/.test(s) ? s : "";
}

function isSafeExternalHttpUrl(url) {
  if (typeof url !== "string") return false;
  try {
    const u = new URL(url.trim());
    return u.protocol === "https:" || u.protocol === "http:";
  } catch (_) {
    return false;
  }
}

function scrubSettingsForBroadcast(src) {
  const copy = safeAssign({}, src || {});
  delete copy.googleClientSecret;
  delete copy.geminiApiKey;
  delete copy.aiApiKey;
  delete copy.aiKey;
  delete copy.aiEndpoint;
  return copy;
}

function el(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html !== undefined) e.innerHTML = html;
  return e;
}

/* Lucian UX/UI Prompt #435 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#435 */
const toastState = { items: [], open: false, paused: false, leaveT: 0, wired: false };
function layoutToasts() {
  const rg = document.getElementById("toast");
  if (!rg) return;
  const H = 48;
  const GAP = 8;
  const MAX = 3;
  const live = toastState.items.filter((t) => !t.gone);
  const n = live.length;
  live.forEach((t, k) => {
    const i = n - 1 - k;
    const y = toastState.open ? -i * (H + GAP) : -i * 10;
    const s = toastState.open ? 1 : 1 - i * 0.055;
    t.el.style.setProperty("--y", `${y}px`);
    t.el.style.setProperty("--s", s.toFixed(3));
    t.el.style.setProperty("--o", i < MAX ? "1" : "0");
    t.el.style.zIndex = String(20 - i);
    t.el.classList.toggle("is-back", !toastState.open && i > 0);
  });
  rg.style.height = `${toastState.open && n > 1 ? n * H + (n - 1) * GAP : H + 8}px`;
}

function dismissToast(t, dir = 0) {
  if (!t || t.gone) return;
  t.gone = true;
  clearTimeout(t.tm);
  const node = t.el;
  node.style.pointerEvents = "none";
  const done = () => {
    node.remove();
    const idx = toastState.items.indexOf(t);
    if (idx >= 0) toastState.items.splice(idx, 1);
    layoutToasts();
  };
  layoutToasts();
  const rm = window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches;
  if (rm || !node.animate) {
    done();
    return;
  }
  const y = node.style.getPropertyValue("--y") || "0px";
  const s = node.style.getPropertyValue("--s") || "1";
  if (dir) {
    node.animate(
      [
        { transform: `translate3d(${t.dx || 0}px,${y},0) scale(${s})`, opacity: 1 },
        { transform: `translate3d(${dir * 320}px,${y},0) scale(${s}) rotate(${dir * 5}deg)`, opacity: 0 }
      ],
      { duration: 220, easing: "cubic-bezier(.2,.7,.3,1)", fill: "forwards" }
    ).onfinish = done;
  } else {
    node.animate(
      [
        { opacity: 1 },
        { transform: `translate3d(0,calc(${y} + 12px),0) scale(${Number(s) * 0.94})`, opacity: 0 }
      ],
      { duration: 220, easing: "cubic-bezier(.4,0,.6,1)", fill: "forwards" }
    ).onfinish = done;
  }
}

function wireToastRegion(rg) {
  if (!rg || toastState.wired) return;
  toastState.wired = true;
  const arm = (t) => {
    clearTimeout(t.tm);
    t.t0 = Date.now();
    if (!toastState.paused) {
      t.tm = setTimeout(() => dismissToast(t), t.left);
    }
  };
  toastState.arm = arm;
  const setOpen = (v) => {
    if (toastState.open === v) return;
    toastState.open = v;
    toastState.paused = v;
    rg.classList.toggle("is-paused", v);
    toastState.items.forEach((t) => {
      if (t.gone) return;
      if (v) {
        clearTimeout(t.tm);
        t.left = Math.max(500, t.left - (Date.now() - t.t0));
      } else {
        arm(t);
      }
    });
    layoutToasts();
  };
  rg.addEventListener("pointerenter", () => { clearTimeout(toastState.leaveT); setOpen(true); });
  rg.addEventListener("pointerleave", () => {
    clearTimeout(toastState.leaveT);
    toastState.leaveT = setTimeout(() => setOpen(false), 120);
  });
}

function toast(msg, kind = "") {
  const rg = document.getElementById("toast");
  if (!rg) return;
  wireToastRegion(rg);
  const raw = String(msg || "").trim();
  const isErr = kind === "err" || kind === "error" || /[\u274C]|thất bại|không thể|thiếu client/i.test(raw) || /^lỗi\b/i.test(raw);
  const isWarn = !isErr && (kind === "warn" || /[\u26A0]|chưa có|cảnh báo|hãy /i.test(raw));
  const cleanText = raw.replace(/^[\u2705\u274C\u26A0\uFE0F\u23F3\u2714\u2713\u{1F504}\u2022]\s*/u, "").trim() || raw;

  const node = document.createElement("div");
  node.className = "u435-t" + (isErr ? " is-err" : (isWarn ? " is-warn" : ""));
  node.setAttribute("role", "status");
  const icoPath = isErr ? UX_SVG.x : (isWarn ? UX_SVG.alert : UX_SVG.check);
  node.innerHTML =
    `<span class="u435-ic" aria-hidden="true"><svg viewBox="0 0 24 24">${icoPath}</svg></span>` +
    `<span class="u435-tx"></span>` +
    `<button type="button" class="u435-x" aria-label="Đóng"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg></button>` +
    `<span class="u435-pb" aria-hidden="true"><i style="animation-duration:3000ms"></i></span>`;
  node.querySelector(".u435-tx").textContent = cleanText;

  const t = { el: node, left: 3000, t0: Date.now(), gone: false, dx: 0 };
  node.querySelector(".u435-x").addEventListener("click", () => dismissToast(t));

  let dragging = false;
  let x0 = 0;
  node.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || e.target.closest("button") || t.gone) return;
    dragging = true;
    x0 = e.clientX;
    t.dx = 0;
    node.classList.add("is-drag");
    try { node.setPointerCapture(e.pointerId); } catch (_) {}
  });
  node.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    t.dx = e.clientX - x0;
    node.style.setProperty("--x", `${t.dx.toFixed(1)}px`);
    node.style.opacity = String(Math.max(0.35, 1 - Math.abs(t.dx) / 280));
  });
  const endSwipe = () => {
    if (!dragging) return;
    dragging = false;
    node.style.opacity = "";
    if (Math.abs(t.dx) > 72) {
      dismissToast(t, t.dx > 0 ? 1 : -1);
      return;
    }
    node.classList.remove("is-drag");
    node.style.setProperty("--x", "0px");
    t.dx = 0;
  };
  node.addEventListener("pointerup", endSwipe);
  node.addEventListener("pointercancel", endSwipe);

  toastState.items.push(t);
  node.style.setProperty("--y", "40px");
  node.style.setProperty("--s", ".92");
  node.style.setProperty("--o", "0");
  node.style.transition = "none";
  rg.appendChild(node);
  void node.offsetWidth;
  node.style.transition = "";
  toastState.arm(t);
  const live = toastState.items.filter((x) => !x.gone);
  if (live.length > 3) dismissToast(live[0]);
  layoutToasts();
}

/* Lucian UX/UI Prompt #433 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#433 */
function attachSwitchPress(sw) {
  sw.addEventListener("pointerdown", (e) => {
    if (e.button === 0 && !sw.disabled) sw.classList.add("is-press");
  });
  ["pointerup", "pointerleave", "pointercancel"].forEach((ev) => {
    sw.addEventListener(ev, () => sw.classList.remove("is-press"));
  });
  sw.addEventListener("keydown", (e) => {
    if (e.key === " " && !sw.disabled) sw.classList.add("is-press");
  });
  sw.addEventListener("keyup", () => sw.classList.remove("is-press"));
}

/* Lucian UX/UI Prompt #416 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#416 */
function attachSegThumb(seg) {
  const btns = Array.from(seg.querySelectorAll("button"));
  if (!btns.length) return;
  const th = document.createElement("span");
  th.className = "u416-th";
  th.setAttribute("aria-hidden", "true");
  seg.insertBefore(th, seg.firstChild);
  seg.classList.add("has-thumb");

  let curIdx = Math.max(0, btns.findIndex((b) => b.classList.contains("on")));
  const positionThumb = (idx, animate = true) => {
    const t = btns[idx];
    const W = seg.clientWidth;
    if (!t || !W || !t.offsetWidth) return false;
    if (!animate) th.style.transition = "none";
    const dir = idx >= curIdx ? 1 : -1;
    th.style.setProperty("--tl", dir > 0 ? "0.52s" : "0.34s");
    th.style.setProperty("--tr", dir > 0 ? "0.34s" : "0.52s");
    th.style.setProperty("--l", `${t.offsetLeft}px`);
    th.style.setProperty("--r", `${Math.max(2, W - t.offsetLeft - t.offsetWidth)}px`);
    if (!animate) {
      void th.offsetWidth;
      th.style.transition = "";
    }
    curIdx = idx;
    return true;
  };

  btns.forEach((b, idx) => {
    b.addEventListener("click", () => positionThumb(idx, true));
  });

  requestAnimationFrame(() => {
    if (!seg.isConnected) return;
    curIdx = Math.max(0, btns.findIndex((b) => b.classList.contains("on")));
    positionThumb(curIdx, false);
  });
}

/* Lucian UX/UI Prompt #401 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#401 */
function createGoogleAuthBtn(isBusy) {
  const b = el("button", "u401-b" + (isBusy ? " is-busy" : ""));
  b.type = "button";
  if (isBusy) {
    b.disabled = true;
    b.setAttribute("aria-busy", "true");
  }
  b.innerHTML =
    '<span class="u401-ic" aria-hidden="true">' +
      '<svg class="u401-g" viewBox="0 0 48 48"><path fill="#EA4335" d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"/><path fill="#4285F4" d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"/><path fill="#FBBC05" d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"/><path fill="#34A853" d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"/></svg>' +
      '<svg class="u401-arc" viewBox="0 0 20 20"><g><circle cx="10" cy="10" r="8" stroke="#EA4335" stroke-dashoffset="0"/><circle cx="10" cy="10" r="8" stroke="#4285F4" stroke-dashoffset="-12.57"/><circle cx="10" cy="10" r="8" stroke="#34A853" stroke-dashoffset="-25.13"/><circle cx="10" cy="10" r="8" stroke="#FBBC05" stroke-dashoffset="-37.7"/></g></svg>' +
      '<svg class="u401-ck" viewBox="0 0 20 20"><path d="M4.8 10.4l3.4 3.4 7-7.4"/></svg>' +
    '</span>' +
    '<span class="u401-lb"><span class="s0">Đăng nhập với Google</span><span class="s1" aria-hidden="true">Đang kết nối…</span><span class="s2" aria-hidden="true">Đã liên kết</span></span>';
  return b;
}

/* Lucian UX/UI Prompt #438 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#438 */
function createMorphActionBtn(labelHtml, onRun) {
  const b = el("button", "u438-b");
  b.type = "button";
  b.dataset.s = "idle";
  b.innerHTML =
    `<span class="u438-l">${labelHtml}</span>` +
    '<i class="u438-sp" aria-hidden="true"></i>' +
    '<svg class="u438-ck" viewBox="0 0 24 24" aria-hidden="true"><path d="m5.5 12.5 4.5 4.5 8.5-9.5"/></svg>' +
    '<i class="u438-ring" aria-hidden="true"></i>';
  const lbl = b.querySelector(".u438-l");
  let fullW = 0;
  const measure = () => {
    if (b.dataset.s !== "idle") return;
    b.style.setProperty("--w", "auto");
    const w = lbl.getBoundingClientRect().width;
    if (w > 0) {
      fullW = Math.ceil(w);
      b.style.setProperty("--w", `${fullW}px`);
    }
  };
  requestAnimationFrame(measure);
  b.addEventListener("pointerdown", (e) => {
    if (e.button === 0 && b.dataset.s === "idle") b.classList.add("is-down");
  });
  ["pointerup", "pointerleave", "pointercancel"].forEach((ev) => {
    b.addEventListener(ev, () => b.classList.remove("is-down"));
  });
  b.addEventListener("click", async () => {
    if (b.dataset.s !== "idle") return;
    if (!fullW) measure();
    b.classList.remove("is-down", "is-grow");
    b.dataset.s = "busy";
    b.setAttribute("aria-busy", "true");
    b.style.setProperty("--w", "32px");
    let ok = true;
    try {
      const res = await onRun(b);
      if (res === false) ok = false;
    } catch (_) {
      ok = false;
    }
    if (!b.isConnected) return;
    b.removeAttribute("aria-busy");
    if (ok) {
      b.dataset.s = "ok";
      setTimeout(() => {
        if (!b.isConnected) return;
        b.classList.add("is-grow");
        b.dataset.s = "idle";
        b.style.setProperty("--w", fullW ? `${fullW}px` : "auto");
        setTimeout(() => { if (b.isConnected) b.classList.remove("is-grow"); }, 650);
      }, 900);
    } else {
      b.classList.add("is-grow");
      b.dataset.s = "idle";
      b.style.setProperty("--w", fullW ? `${fullW}px` : "auto");
      setTimeout(() => { if (b.isConnected) b.classList.remove("is-grow"); }, 650);
    }
  });
  return b;
}

let saveTimer = null;
let isSavingFromHere = false;
let hasPendingSave = false;
let saveStatusHideTimer = null;

function renderSaveStatusUI(state, detail = "") {
  const box = document.getElementById("settingsSaveStatus");
  if (!box) return;
  clearTimeout(saveStatusHideTimer);
  box.className = "settings-save-status";
  box.replaceChildren();
  if (state === "idle") {
    box.hidden = true;
    box.setAttribute("role", "status");
    return;
  }
  box.hidden = false;
  if (state === "saving") {
    box.setAttribute("role", "status");
    box.classList.add("is-saving");
    box.appendChild(document.createTextNode("Đang lưu…"));
  } else if (state === "saved") {
    box.setAttribute("role", "status");
    box.classList.add("is-saved");
    box.appendChild(document.createTextNode("Đã lưu"));
    saveStatusHideTimer = setTimeout(() => {
      if (box.classList.contains("is-saved")) box.hidden = true;
    }, 2200);
  } else if (state === "error") {
    box.setAttribute("role", "alert");
    box.classList.add("is-error");
    const msg = el("span", "", detail || "Chưa lưu được thay đổi");
    const retry = el("button", "sss-retry", "Thử lại");
    retry.type = "button";
    retry.addEventListener("click", () => { writeSettingsToDisk(); });
    box.append(msg, retry);
  }
}

async function confirmDangerAction({
  title = "Xác nhận thao tác",
  desc = "",
  scopeLines = [],
  confirmLabel = "Xác nhận",
  cancelLabel = "Hủy",
  danger = true
} = {}) {
  const dlg = document.getElementById("settingsConfirmDialog");
  const ttl = document.getElementById("confirmDlgTitle");
  const dsc = document.getElementById("confirmDlgDesc");
  const scp = document.getElementById("confirmDlgScope");
  const okBtn = document.getElementById("confirmDlgOk");
  const cancelBtn = document.getElementById("confirmDlgCancel");
  if (!dlg || !ttl || !dsc || !scp || !okBtn || !cancelBtn) {
    return false;
  }
  ttl.textContent = title;
  dsc.textContent = desc;
  scp.replaceChildren();
  const lines = Array.isArray(scopeLines) ? scopeLines.filter(Boolean) : [];
  scp.hidden = lines.length === 0;
  lines.forEach((line) => scp.appendChild(el("li", "", String(line))));
  okBtn.textContent = confirmLabel;
  okBtn.className = "btn " + (danger ? "danger" : "primary");
  cancelBtn.textContent = cancelLabel;

  return new Promise((resolve) => {
    let settled = false;
    const finish = (val) => {
      if (settled) return;
      settled = true;
      okBtn.removeEventListener("click", onOk);
      cancelBtn.removeEventListener("click", onCancel);
      dlg.removeEventListener("cancel", onDismiss);
      dlg.removeEventListener("close", onDismiss);
      if (dlg.open) dlg.close();
      resolve(val);
    };
    const onOk = () => finish(true);
    const onCancel = () => finish(false);
    const onDismiss = () => finish(false);
    okBtn.addEventListener("click", onOk);
    cancelBtn.addEventListener("click", onCancel);
    dlg.addEventListener("cancel", onDismiss);
    dlg.addEventListener("close", onDismiss);
    if (typeof dlg.showModal === "function") dlg.showModal();
    else dlg.setAttribute("open", "");
    cancelBtn.focus();
  });
}

async function writeSettingsToDisk() {
  hasPendingSave = false;
  isSavingFromHere = true;
  renderSaveStatusUI("saving");
  try {
    await invoke("save_data_file", {
      filename: "settings.txt",
      content: JSON.stringify(S, null, 2)
    });
    renderSaveStatusUI("saved");
    return true;
  } catch (err) {
    hasPendingSave = true;
    renderSaveStatusUI("error", "Chưa lưu được thay đổi");
    return false;
  } finally {
    setTimeout(() => { isSavingFromHere = false; }, 80);
  }
}

function flushPendingSave() {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (hasPendingSave) {
    return writeSettingsToDisk();
  }
  return Promise.resolve(true);
}

const prefColorMedia = window.matchMedia ? window.matchMedia("(prefers-color-scheme: dark)") : null;
prefColorMedia?.addEventListener?.("change", () => applySettingsWindowTheme());

function applySettingsWindowTheme() {
  try {
    localStorage.setItem('island-ui-appearance', JSON.stringify({colorMode:S.colorMode || 'dark', accentColor:S.accentColor || 'auto', reduceEffects:!!S.reduceEffects}));
  } catch (_) {}
  const mode = S.colorMode === "auto"
    ? (prefColorMedia?.matches ? "dark" : "light")
    : (S.colorMode || "dark");
  document.documentElement.dataset.themeMode = mode;
  document.documentElement.dataset.accent = S.accentColor || "auto";
  document.documentElement.classList.toggle("reduce-fx", !!S.reduceEffects);
}

function commit(key, extra = null) {
  applySettingsWindowTheme();
  const payload = { settings: scrubSettingsForBroadcast(S), changed: key || "" };
  if (extra && typeof extra === "object") Object.assign(payload, extra);
  emit("island-settings", payload).catch(() => {});
  if (["enableWidgets", "autostart", "hideTaskbar", "hideTaskbarMode", "taskbarGlassEnabled"].includes(key)) {
    clearTimeout(saveTimer);
    saveTimer = null;
    writeSettingsToDisk();
    return;
  }
  hasPendingSave = true;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    writeSettingsToDisk();
  }, 120);
}

function set(key, val, extra = null) {
  S[key] = val;
  commit(key, extra);
}

function sliderRow(key, title, desc, min, max, step = 1, unit = "", opts = {}) {
  const row = el("div", "row" + (opts.disabled ? " disabled is-disabled" : ""));
  row.dataset.settingKey = key;
  row.appendChild(rowText(title, desc));
  const wrap = el("div", "slider-ctrl");
  const inp = el("input", "glass-slider");
  inp.type = "range";
  inp.min = String(min);
  inp.max = String(max);
  inp.step = String(step);
  if (opts.disabled) inp.disabled = true;
  const cur = Number(S[key] ?? DEFAULTS[key] ?? min);
  inp.value = String(cur);
  const syncVar = (v) => {
    const pct = max > min ? ((v - min) / (max - min)) * 100 : 0;
    inp.style.setProperty("--val", `${pct.toFixed(1)}%`);
  };
  syncVar(cur);
  const valEl = el("span", "slider-val", `${cur}${unit}`);
  inp.addEventListener("input", () => {
    const num = Number(inp.value);
    valEl.textContent = `${num}${unit}`;
    syncVar(num);
    set(key, num);
  });
  wrap.append(inp, valEl);
  row.appendChild(wrap);
  return row;
}

const ACCENT_PRESETS = [
  ["auto", "Tự động", "linear-gradient(135deg,#0a84ff,#ec4899)"],
  ["blue", "Xanh dương", "#0a84ff"],
  ["indigo", "Chàm", "#6366f1"],
  ["purple", "Tím", "#a855f7"],
  ["pink", "Hồng", "#ec4899"],
  ["red", "Đỏ", "#ef4444"],
  ["orange", "Cam", "#f97316"],
  ["amber", "Vàng hổ phách", "#f59e0b"],
  ["green", "Xanh lá", "#10b981"],
  ["teal", "Ngọc", "#14b8a6"],
  ["cyan", "Cyan", "#06b6d4"],
  ["slate", "Xám thép", "#64748b"]
];

function accentSwatchesRow() {
  const row = el("div", "row col");
  row.dataset.settingKey = "accentColor";
  row.appendChild(rowText("Màu nhấn hệ thống", "Áp dụng đồng bộ cho Cài đặt, Bảng điều khiển nhanh, Thanh ứng dụng và Widget"));
  const box = el("div", "accent-swatches");
  ACCENT_PRESETS.forEach(([id, label, color]) => {
    const sw = el("button", "accent-swatch" + ((S.accentColor || "auto") === id ? " active" : ""));
    sw.type = "button";
    sw.title = label;
    sw.style.background = color;
    sw.addEventListener("click", () => {
      box.querySelectorAll(".accent-swatch").forEach((b) => b.classList.remove("active"));
      sw.classList.add("active");
      set("accentColor", id);
    });
    box.appendChild(sw);
  });
  row.appendChild(box);
  return row;
}

// ------------------------------------------------------------
// Thành phần giao diện chuẩn
// ------------------------------------------------------------
function sectionLabel(text) {
  const heading = el("div", "sec-lbl", text);
  heading.setAttribute("role", "heading");
  heading.setAttribute("aria-level", "2");
  return heading;
}

function card(...rows) {
  const c = el("div", "card");
  rows.filter(Boolean).forEach((r) => c.appendChild(r));
  return c;
}

function rowText(title, desc) {
  const box = el("div", "row-txt");
  box.appendChild(el("div", "row-t", title));
  if (desc) box.appendChild(el("div", "row-d", desc));
  return box;
}

function disabledReasonNote(reason) {
  return el("div", "disabled-reason-note", `${uxSvg("alert", 13)}<span>${reason}</span>`);
}

function setRowDisabled(row, disabled) {
  if (!row) return;
  const off = !!disabled;
  row.classList.toggle("is-disabled", off);
  row.classList.toggle("disabled", off);
  row.querySelectorAll("button, input, select, textarea").forEach((ctrl) => {
    ctrl.disabled = off;
  });
}

function advancedGroup(summaryLabel, ...items) {
  const det = el("section", "cfg-details");
  const sum = el("h3", "cfg-details-sum");
  sum.appendChild(document.createTextNode(summaryLabel || "Tùy chọn nâng cao"));
  const body = el("div", "cfg-details-body");
  items.filter(Boolean).forEach((item) => body.appendChild(item));
  det.append(sum, body);
  return det;
}

function subTabBar(pageId, tabs, onSelect) {
  const curTab = tabs.some((t) => t[0] === activeSubTab[pageId]) ? activeSubTab[pageId] : tabs[0][0];
  activeSubTab[pageId] = curTab;
  const bar = el("div", "settings-subtabs");
  bar.setAttribute("role", "tablist");
  tabs.forEach(([id, label]) => {
    const b = el("button", "settings-subtab" + (curTab === id ? " on" : ""), label);
    b.type = "button";
    b.dataset.subtab = id;
    b.setAttribute("role", "tab");
    b.setAttribute("aria-selected", String(curTab === id));
    b.addEventListener("click", () => {
      if (activeSubTab[pageId] === id) return;
      activeSubTab[pageId] = id;
      if (onSelect) onSelect(id);
      else renderPage();
    });
    bar.appendChild(b);
  });
  return { bar, curTab };
}

function toggleRow(key, title, desc, opts = {}) {
  const row = el("div", "row" + (opts.disabled ? " disabled is-disabled" : ""));
  row.dataset.settingKey = key;
  row.appendChild(rowText(title, desc));
  const sw = el("button", "sw" + (S[key] ? " on" : ""));
  sw.type = "button";
  sw.setAttribute("role", "switch");
  sw.setAttribute("aria-label", title);
  sw.setAttribute("aria-checked", String(!!S[key]));
  sw.title = S[key] ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
  if (opts.disabled) sw.disabled = true;
  attachSwitchPress(sw);
  sw.addEventListener("click", async () => {
    const prev = S[key];
    const v = !prev;
    if (opts.before && (await opts.before(v)) === false) return;
    sw.disabled = true;
    try {
      if (opts.verifyBackend) {
        const res = await opts.verifyBackend(v);
        if (res === false) {
          S[key] = prev;
          sw.classList.toggle("on", !!prev);
          sw.title = prev ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
          return;
        }
      }
      set(key, v, opts.commitExtra || null);
      sw.classList.toggle("on", v);
      sw.title = v ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
      await opts.after?.(v);
    } catch (err) {
      S[key] = prev;
      sw.classList.toggle("on", !!prev);
      sw.title = prev ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
      toast(opts.errorMsg || `Không thể cập nhật: ${String(err)}`, "err");
    } finally {
      sw.setAttribute("aria-checked", String(!!S[key]));
      if (!opts.disabled && sw.isConnected) sw.disabled = false;
    }
  });
  row.appendChild(sw);
  return row;
}

function compactToggleChip(key, title, sub) {
  const chip = el("div", "mini-toggle-chip");
  chip.dataset.settingKey = key;
  const info = el("div", "mini-toggle-info");
  info.appendChild(el("div", "mini-toggle-name", title));
  if (sub) info.appendChild(el("div", "mini-toggle-sub", sub));
  const sw = el("button", "sw" + (S[key] ? " on" : ""));
  sw.type = "button";
  sw.title = `${title}: ${S[key] ? "Đang bật" : "Đang tắt"}`;
  attachSwitchPress(sw);
  sw.addEventListener("click", () => {
    const v = !S[key];
    set(key, v);
    sw.classList.toggle("on", v);
    sw.title = `${title}: ${v ? "Đang bật" : "Đang tắt"}`;
  });
  chip.append(info, sw);
  return chip;
}

function segControl(key, options, full, onChange, disabled = false, commitExtra = null) {
  const seg = el("div", "seg" + (full ? " full" : ""));
  options.forEach(([val, label, tip]) => {
    const b = el("button", String(S[key]) === String(val) ? "on" : "", label);
    b.type = "button";
    if (tip) b.title = tip;
    if (disabled) b.disabled = true;
    b.addEventListener("click", () => {
      if (disabled) return;
      set(key, val, commitExtra);
      seg.querySelectorAll("button").forEach((x) => x.classList.remove("on"));
      b.classList.add("on");
      onChange?.(val);
    });
    seg.appendChild(b);
  });
  attachSegThumb(seg);
  return seg;
}

function segRow(key, title, desc, options, onChange, disabled = false, commitExtra = null) {
  const row = el("div", "row" + (disabled ? " disabled is-disabled" : ""));
  row.dataset.settingKey = key;
  row.appendChild(rowText(title, desc));
  row.appendChild(segControl(key, options, false, onChange, disabled, commitExtra));
  return row;
}

function segBlockRow(key, title, desc, options, onChange, disabled = false, commitExtra = null) {
  const row = el("div", "row col" + (disabled ? " disabled is-disabled" : ""));
  row.dataset.settingKey = key;
  row.appendChild(rowText(title, desc));
  row.appendChild(segControl(key, options, true, onChange, disabled, commitExtra));
  return row;
}

function selectRow(key, title, desc, options, opts = {}) {
  const row = el("div", "row" + (opts.disabled ? " disabled is-disabled" : ""));
  row.dataset.settingKey = key;
  row.appendChild(rowText(title, desc));
  const sel = el("select", "num-sel");
  if (opts.disabled) sel.disabled = true;
  options.forEach(([v, l]) => {
    const o = el("option", "");
    o.textContent = String(l ?? "");
    o.value = String(v);
    if (String(S[key]) === String(v)) o.selected = true;
    sel.appendChild(o);
  });
  sel.addEventListener("change", () => {
    const raw = sel.value;
    const num = Number(raw);
    set(key, !isNaN(num) && String(num) === raw ? num : raw);
    if (opts.onChange) opts.onChange(S[key]);
    else renderPage();
  });
  row.appendChild(sel);
  return row;
}

// ------------------------------------------------------------
// Dữ liệu cấu hình (Pet, Hào quang, Chủ đề, AI Models)
// ------------------------------------------------------------
const PET_GALLERY = [
  { id: "aura", name: "Mắt Tinh Linh Nimovay", desc: "2 mắt trắng tối giản trên nền cực quang xanh tím", avatar: "pet-aura.svg" },
  { id: "bot", name: "Robot Cyber", desc: "Ăng-ten phát sáng & mắt LED xanh băng", avatar: "assets/island-logo.png" },
  { id: "island", name: "Tinh Linh Nimovay", desc: "Vương miện vàng & má hồng đặc trưng", avatar: "assets/island-logo.png" },
  { id: "cat", name: "Mèo Đêm Neko", desc: "Tai mèo vểnh, ria mèo & mắt ngọc bích", avatar: "pet-cat.svg" },
  { id: "bunny", name: "Thỏ Tuyết Mochi", desc: "Tai thỏ dài đung đưa & má hồng dễ thương", avatar: "pet-bunny.svg" },
  { id: "fox", name: "Cáo Lửa Kitsune", desc: "Tai cáo nhọn & ấn lửa hổ phách ấm áp", avatar: "pet-fox.svg" },
  { id: "dragon", name: "Rồng Ngọc Ruri", desc: "Sừng vàng kim & đôi cánh vỗ nhịp nhàng", avatar: "pet-dragon.svg" },
  { id: "panda", name: "Gấu Trúc Bambu", desc: "Tai tròn đen láy & mầm trúc xanh non", avatar: "pet-panda.svg" },
  { id: "shiba", name: "Cún Vàng Shiba", desc: "Tai cún vàng cam & chuông cổ tinh nghịch", avatar: "pet-shiba.svg" },
  { id: "axolotl", name: "Kỳ Nhông Axolotl", desc: "Mang san hô hồng phấn & bong bóng nước", avatar: "pet-axolotl.svg" },
  { id: "owl", name: "Cú Đêm Ngân Hà", desc: "Lông mày sao băng & mắt vàng kim", avatar: "pet-owl.svg" },
  { id: "penguin", name: "Cánh Cụt Pingu", desc: "Mũ len mùa đông & má hồng đáng yêu", avatar: "pet-penguin.svg" },
  { id: "unicorn", name: "Kỳ Lân Cầu Vồng", desc: "Sừng phép thuật & bờm pastel rực rỡ", avatar: "pet-unicorn.svg" }
];

const PET_GLOW_PRESETS = [
  { id: "auto", label: "Theo loài", grad: "radial-gradient(ellipse at 50% 100%, #2d5bff 0%, #7b4bff 42%, transparent 88%)" },
  { id: "island", label: "Xanh Tím", grad: "linear-gradient(90deg, #14b8ff 0%, #2563eb 50%, #6d28d9 100%)" },
  { id: "cyber", label: "Xanh Băng", grad: "linear-gradient(90deg, #00f5d4 0%, #0ea5e9 52%, #3b82f6 100%)" },
  { id: "nebula", label: "Tím Neon", grad: "linear-gradient(90deg, #6366f1 0%, #9333ea 52%, #ec4899 100%)" },
  { id: "emerald", label: "Ngọc", grad: "linear-gradient(90deg, #10b981 0%, #06b6d4 52%, #2563eb 100%)" },
  { id: "sunset", label: "Cam", grad: "linear-gradient(90deg, #f59e0b 0%, #f97316 50%, #e11d48 100%)" },
  { id: "rose", label: "Hồng", grad: "linear-gradient(90deg, #f472b6 0%, #ec4899 50%, #8b5cf6 100%)" },
  { id: "off", label: "Tắt", grad: "transparent" }
];

const PET_EYE_COLOR_PRESETS = [
  { id: "auto", label: "Theo loài", bg: "#ffffff", shadow: "0 0 7px 1px rgba(255,255,255,0.92), 0 0 15px 2px rgba(56,189,248,0.45)" },
  { id: "white", label: "Trắng sáng", bg: "#ffffff", shadow: "0 0 7px 1px rgba(255,255,255,0.95), 0 0 15px 2px rgba(56,189,248,0.45)" },
  { id: "cyan", label: "Xanh băng", bg: "linear-gradient(180deg, #e0f9ff, #38bdf8)", shadow: "0 0 8px 1px rgba(56,189,248,0.95)" },
  { id: "violet", label: "Tím Neon", bg: "linear-gradient(180deg, #f3e8ff, #a855f7)", shadow: "0 0 8px 1px rgba(192,132,252,0.95)" },
  { id: "gold", label: "Vàng kim", bg: "linear-gradient(180deg, #fef9c3, #f59e0b)", shadow: "0 0 8px 1px rgba(251,191,36,0.95)" },
  { id: "pink", label: "Hồng phấn", bg: "linear-gradient(180deg, #fce7f3, #ec4899)", shadow: "0 0 8px 1px rgba(244,114,182,0.95)" },
  { id: "emerald", label: "Xanh ngọc", bg: "linear-gradient(180deg, #d1fae5, #10b981)", shadow: "0 0 8px 1px rgba(52,211,153,0.95)" }
];

const ISLAND_THEME_PRESETS = [
  ["auto", "Mặc định Nimovay (Xanh Lam · Tím)"],
  ["island", "Nimovay Original (Xanh Lam · Tím Neon)"],
  ["obsidian", "Obsidian Dark (Đen tuyền nguyên bản)"],
  ["prism", "Prism Glass (Kính Sáng Pha Lê)"],
  ["neon", "Neon Pulse (Viền Sáng Cyber)"],
  ["aurora", "Aurora Teal (Cực quang Ngọc bích)"],
  ["nebula", "Violet Nebula (Tinh vân Tím)"],
  ["emerald", "Emerald Mint (Ngọc lục bảo)"],
  ["rose", "Rose Sakura (Hồng anh đào)"],
  ["ocean", "Ocean Horizon (Đại dương xanh)"],
  ["sunset", "Sunset Amber (Hoàng hôn cam)"],
  ["crimson", "Crimson Cyber (Đỏ Neon Cyber)"],
  ["gold", "Royal Gold (Vàng Hoàng gia)"],
  ["stealth", "Stealth Black (Đen Nhám Tối Giản)"],
  ["pixel", "Pixel Retro (Góc Vuông Monospace)"]
];

const SHARED_THEME_MAX_BYTES = 16 * 1024;
const SHARED_THEME_MAX_LINES = 200;
const ALLOWED_PRESETS = new Set(["auto", "island", "obsidian", "prism", "neon", "aurora", "nebula", "emerald", "rose", "ocean", "sunset", "crimson", "gold", "stealth", "pixel"]);
const ALLOWED_FONTS = new Set(["default", "inter", "bahnschrift", "mono"]);
const ALLOWED_VIS = new Set(["bars", "spectrum", "wave", "dots"]);

function parseSharedThemeText(rawText) {
  if (typeof rawText !== "string") return { ok: false, reason: "Dữ liệu không phải văn bản." };
  if (rawText.length > SHARED_THEME_MAX_BYTES) return { ok: false, reason: "Tệp chủ đề quá lớn (tối đa 16 KB)." };
  if (rawText.includes("\0")) return { ok: false, reason: "Tệp chứa byte nhị phân không hợp lệ." };
  const cleaned = rawText.replace(/^\uFEFF/, "");
  const allLines = cleaned.split(/\r?\n/);
  if (allLines.length > SHARED_THEME_MAX_LINES) return { ok: false, reason: "Tệp chủ đề vượt quá 200 dòng." };

  const lines = allLines.map((l) => l.trim()).filter((l) => l && !l.startsWith("#"));
  const head = lines.shift();
  if (!head) return { ok: false, reason: "Thiếu dòng tiêu đề island_theme=1." };
  const eq = head.indexOf("=");
  if (eq <= 0) return { ok: false, reason: "Không phải tệp chủ đề Nimovay." };
  const hk = head.slice(0, eq).trim().toLowerCase();
  const hv = parseInt(head.slice(eq + 1).trim(), 10);
  if (hk !== "island_theme" || !Number.isFinite(hv) || hv <= 0) {
    return { ok: false, reason: "Không phải tệp chủ đề Nimovay." };
  }
  if (hv > 1) return { ok: false, reason: "Tệp yêu cầu phiên bản ứng dụng mới hơn." };

  const patch = {};
  const ignored = [];
  let fields = 0;
  const skip = (k) => {
    const cleanKey = String(k || "").replace(/[\x00-\x1F]/g, "").trim().slice(0, 40);
    if (cleanKey && ignored.length < 20 && !ignored.includes(cleanKey)) ignored.push(cleanKey);
  };

  for (const line of lines) {
    const idx = line.indexOf("=");
    if (idx <= 0) {
      skip(line);
      continue;
    }
    const k = line.slice(0, idx).trim().toLowerCase();
    const v = line.slice(idx + 1).trim();
    const vl = v.toLowerCase();
    let handled = false;
    if (k === "name" || k === "author") {
      handled = v.length > 0;
    } else if (k === "preset") {
      const mapped = vl === "default" ? "island" : vl;
      if (ALLOWED_PRESETS.has(mapped)) {
        patch.themePreset = mapped;
        fields++;
        handled = true;
      }
    } else if (k === "style") {
      if (vl === "classic" || vl === "floating") {
        patch.notchStyle = vl;
        fields++;
        handled = true;
      }
    } else if (k === "font") {
      const mapped = vl === "segoe" ? "default" : vl;
      if (ALLOWED_FONTS.has(mapped)) {
        patch.uiFont = mapped;
        fields++;
        handled = true;
      }
    } else if (k === "visualizer") {
      if (ALLOWED_VIS.has(vl)) {
        patch.visualizerStyle = vl;
        fields++;
        handled = true;
      }
    } else if (k === "transparency" || k === "glass_tint") {
      const n = parseInt(v.replace(/%$/, ""), 10);
      if (Number.isFinite(n)) {
        patch.glassTint = Math.max(35, Math.min(98, n));
        patch.glass = n < 95;
        fields++;
        handled = true;
      }
    } else if (k === "top_gap") {
      const n = parseInt(v, 10);
      if (Number.isFinite(n)) {
        patch.floatingTopGap = Math.max(0, Math.min(24, n));
        fields++;
        handled = true;
      }
    } else if (k === "glass") {
      if (["on", "true", "yes", "1", "off", "false", "no", "0"].includes(vl)) {
        patch.glass = ["on", "true", "yes", "1"].includes(vl);
        fields++;
        handled = true;
      }
    } else if (k === "glow" || k === "aurora") {
      if (["on", "true", "yes", "1", "off", "false", "no", "0"].includes(vl)) {
        const on = ["on", "true", "yes", "1"].includes(vl);
        patch.musicAurora = on;
        patch.albumGlow = on;
        fields++;
        handled = true;
      }
    } else if (k === "motion") {
      if (["normal", "full"].includes(vl)) {
        patch.reduceEffects = false;
        fields++;
        handled = true;
      } else if (["reduce", "reduced", "minim", "minimal"].includes(vl)) {
        patch.reduceEffects = true;
        fields++;
        handled = true;
      }
    }
    if (!handled) skip(k);
  }

  if (fields === 0) return { ok: false, reason: "Không có thiết lập giao diện hợp lệ nào trong tệp." };
  return { ok: true, patch, ignored, fields };
}

function exportSharedThemeText(cur = S) {
  return [
    "island_theme=1",
    `name=Nimovay ${cur.themePreset || "auto"}`,
    `preset=${cur.themePreset || "auto"}`,
    `style=${cur.notchStyle || "classic"}`,
    `font=${cur.uiFont || "default"}`,
    `visualizer=${cur.visualizerStyle || "bars"}`,
    `glass=${cur.glass ? "on" : "off"}`,
    `transparency=${Math.max(35, Math.min(98, Number(cur.glassTint) || 78))}`,
    `top_gap=${Math.max(0, Math.min(24, Number(cur.floatingTopGap) || 6))}`,
    `glow=${cur.musicAurora !== false ? "on" : "off"}`,
    `motion=${cur.reduceEffects ? "reduce" : "normal"}`
  ].join("\n") + "\n";
}

const WEATHER_THEME_GALLERY = [
  { id: "auto", ico: "sync", name: "Tự động theo thời tiết thật", desc: "Đổi màu & hiệu ứng trang Thời tiết theo điều kiện ngoài trời", glow: "linear-gradient(90deg, #fbbf24 0%, #38bdf8 52%, #818cf8 100%)" },
  { id: "sunny_gold", ico: "sun", name: "Nắng Vàng Rực Rỡ", desc: "Quầng nắng ấm áp & biểu đồ nhiệt Cam - Vàng", glow: "linear-gradient(90deg, #fbbf24 0%, #f97316 55%, #38bdf8 100%)" },
  { id: "rain_neon", ico: "rain", name: "Mưa Đêm Sài Gòn", desc: "Hạt mưa rơi chéo sống động trên nền xanh lam sâu", glow: "linear-gradient(90deg, #0ea5e9 0%, #2563eb 55%, #6366f1 100%)" },
  { id: "thunder_storm", ico: "storm", name: "Giông Bão Sấm Sét", desc: "Mưa giông kèm tia chớp tím điện quang", glow: "linear-gradient(90deg, #c084fc 0%, #6366f1 55%, #0ea5e9 100%)" },
  { id: "starry_night", ico: "moon", name: "Đêm Sao Ngân Hà", desc: "Bầu trời đêm đầy sao & dải ngân hà Tím", glow: "linear-gradient(90deg, #6366f1 0%, #a855f7 55%, #ec4899 100%)" },
  { id: "aurora_sky", ico: "spark", name: "Cực Quang Bắc Cực", desc: "Dải lụa cực quang Ngọc bích cùng bụi sao sáng", glow: "linear-gradient(90deg, #00f5d4 0%, #06b6d4 55%, #a855f7 100%)" },
  { id: "sunset_beach", ico: "sun", name: "Hoàng Hôn Biển Đảo", desc: "Ánh chiều tà Đỏ San Hô - Cam rực rỡ", glow: "linear-gradient(90deg, #f43f5e 0%, #fb923c 55%, #fbbf24 100%)" },
  { id: "snow_winter", ico: "snow", name: "Tuyết Trắng Mùa Đông", desc: "Bông tuyết rơi nhẹ trên nền Xanh Pha Lê", glow: "linear-gradient(90deg, #e0f2fe 0%, #38bdf8 55%, #818cf8 100%)" },
  { id: "sakura_breeze", ico: "spark", name: "Gió Xuân Anh Đào", desc: "Cánh hoa hồng phấn bay trong làn gió nhẹ", glow: "linear-gradient(90deg, #f9a8d4 0%, #ec4899 55%, #c084fc 100%)" },
  { id: "cyber_weather", ico: "bolt", name: "Cyberpunk Neon", desc: "Đỏ Neon - Xanh Cyan độ tương phản cao", glow: "linear-gradient(90deg, #f43f5e 0%, #00f5d4 55%, #7c3aed 100%)" },
  { id: "emerald_forest", ico: "leaf", name: "Rừng Nhiệt Đới", desc: "Đom đóm xanh ngọc giữa rừng cây tươi mát", glow: "linear-gradient(90deg, #34d399 0%, #10b981 55%, #0ea5e9 100%)" },
  { id: "cloudy_mist", ico: "cloudSun", name: "Mây Mù Sương Khói", desc: "Sương mù xanh xám bạc dịu mắt", glow: "linear-gradient(90deg, #93c5fd 0%, #60a5fa 55%, #94a3b8 100%)" },
  { id: "obsidian_minimal", ico: "moon", name: "Đen Tuyền Tối Giản", desc: "Không hiệu ứng hạt, tập trung tối đa số liệu", glow: "linear-gradient(90deg, #18181b 0%, #27272a 55%, #3f3f46 100%)" }
];

const AI_MODELS = [
  { id: "ag/gemini-3.8-flash", name: "Gemini 3.8 Flash", tag: "Đa năng · Ảnh", desc: "Phản hồi siêu nhanh, hỗ trợ phân tích ảnh/tệp & chọn đủ 4 mức tư duy" },
  { id: "ag/claude-sonnet-4-6", name: "Claude Sonnet 4.6", tag: "Viết & Code", desc: "Diễn đạt tiếng Việt mượt mà, lập trình chuẩn xác & đọc tài liệu" },
  { id: "ag/claude-opus-4-6-thinking", name: "Claude Opus 4.6", tag: "Tư duy đỉnh", desc: "Chuyên xử lý bài toán khó, kiến trúc hệ thống & lập luận chuyên sâu" },
  { id: "ds/deepseek-v4-pro", name: "DeepSeek V4 Pro", tag: "Suy luận mạnh", desc: "Tối ưu cho toán học, logic phức tạp & hỗ trợ mức tư duy thấp/vừa/sâu" },
  { id: "ds/deepseek-v4.1-flash", name: "DeepSeek V4.1 Flash", tag: "Nhanh · Vision", desc: "Tốc độ cao, đọc ảnh tốt, phản hồi súc tích cho tác vụ hằng ngày" },
  { id: "ag/gpt-oss-120b-medium", name: "GPT-OSS 120B", tag: "Cân bằng", desc: "Mô hình mở 120B lý luận vững vàng cho hỏi đáp kiến thức tổng hợp" },
  { id: "oc/muse-spark-1.3-contributor-free", name: "Muse Spark 1.3", tag: "Đa phương thức", desc: "Hỗ trợ đa phương thức sáng tạo, gợi ý ý tưởng và tóm tắt nhanh" }
];

const MOOD_PREVIEWS = [
  { mood: "happy", emote: "spark", label: "Vui vẻ", text: "Vui quá đi thôi!" },
  { mood: "wink", emote: "spark", label: "Nháy mắt", text: "Chúc một ngày tốt lành!" },
  { mood: "love", emote: "spark", label: "Siêu yêu", text: "Rất thích bạn luôn!" },
  { mood: "starry", emote: "spark", label: "Lấp lánh", text: "Tuyệt vời xuất sắc!" },
  { mood: "dancing", emote: "play", label: "Nghe nhạc", text: "Âm thanh thật cuốn!" },
  { mood: "focused", emote: "bolt", label: "Quyết tâm", text: "Tập trung cao độ!" },
  { mood: "relaxed", emote: "clock", label: "Thư giãn", text: "Nghỉ ngơi chút nhé" },
  { mood: "thirsty", emote: "water", label: "Khát nước", text: "Đến giờ uống nước rồi!" },
  { mood: "surprised", emote: "alert", label: "Ngạc nhiên", text: "Ồ có gì đó mới kìa!" },
  { mood: "dizzy", emote: "sync", label: "Chóng mặt", text: "Á chóng mặt quá @_@" },
  { mood: "charging", emote: "bolt", label: "Nạp điện", text: "Đang nạp năng lượng" },
  { mood: "sleepy", emote: "moon", label: "Ngáp ngủ", text: "Khuya rồi, buồn ngủ quá..." },
  { mood: "pat", emote: "spark", label: "Xoa đầu", text: "Xoa đầu thích quá!" },
  { mood: "angry", emote: "alert", label: "Giận dỗi", text: "Đừng chọc nữa mà!" },
  { mood: "cry", emote: "water", label: "Pin yếu", text: "Pin sắp hết rồi..." },
  { mood: "eating", emote: "dot", label: "Nhóp nhép", text: "Ngon quá đi mất!" },
  { mood: "watching", emote: "dot", label: "Xem phim", text: "Đang chăm chú theo dõi" },
  { mood: "welcome_back", emote: "spark", label: "Chào lại", text: "Chào mừng bạn quay lại!" }
];

// ------------------------------------------------------------
// Bộ nhớ đệm màn hình & Khối xem trước dùng chung
// ------------------------------------------------------------
let cachedMonitorsRes = null;
let cachedMonitorsAt = 0;
async function getMonitorsCached(force = false) {
  if (!force && cachedMonitorsRes && Date.now() - cachedMonitorsAt < 2500) {
    return cachedMonitorsRes;
  }
  try {
    const res = await invoke("list_monitors");
    cachedMonitorsRes = res;
    cachedMonitorsAt = Date.now();
    return res;
  } catch (_) {
    return cachedMonitorsRes;
  }
}

function buildNotchStyleCardsRow() {
  const row = el("div", "row col");
  row.appendChild(rowText(
    "Kiểu dáng Đảo nổi",
    "Gắn liền mép trên màn hình với tai lõm cổ điển hoặc viên thuốc nổi hiện đại"
  ));
  const grid = el("div", "notch-style-cards-grid");
  [
    { id: "classic", cls: "classic", title: "Dạng cũ (Dính mép trên)", desc: "Liền mạch với cạnh trên màn hình" },
    { id: "floating", cls: "floating", title: "Dạng mới (Viên thuốc nổi)", desc: "Bo tròn 4 góc tách khỏi mép trên" }
  ].forEach((st) => {
    const isAct = (S.notchStyle || "classic") === st.id;
    const item = el("button", "notch-style-card" + (isAct ? " active" : ""));
    item.innerHTML = `
      <div class="ns-preview-screen">
        <div class="ns-preview-notch ${st.cls}">
          <span class="ns-eye"></span>
          <span class="ns-eye"></span>
        </div>
      </div>
      <div class="ns-title">${st.title} ${isAct ? uxSvg("check", 13) : ""}</div>
      <div class="ns-desc">${st.desc}</div>
    `;
    item.addEventListener("click", () => {
      set("notchStyle", st.id);
      toast(`Đã chuyển kiểu tai thỏ: ${st.title}`);
      renderPage();
    });
    grid.appendChild(item);
  });
  row.appendChild(grid);
  return row;
}

function buildPetLivePreviewRow() {
  const row = el("div", "row col");
  row.appendChild(rowText(
    "Xem trước trực tiếp & Chế độ khi thu gọn",
    "Rê chuột qua khung bên dưới để xem đôi mắt Pet liếc theo; chuyển đổi nhanh giữa Đồng hồ + Pet, Chỉ Pet hoặc Chỉ Đồng hồ"
  ));

  const isMinimalNow = (S.petType || "aura") === "aura" || !!S.petMinimalFace;
  const curGlowObj = PET_GLOW_PRESETS.find((g) => g.id === (S.petGlowColor || (S.petType === "aura" ? "island" : "auto"))) || PET_GLOW_PRESETS[1];
  const curEyeColObj = PET_EYE_COLOR_PRESETS.find((c) => c.id === (S.petEyeColor || "auto")) || PET_EYE_COLOR_PRESETS[0];
  const eyeScale = S.petEyeSize === "small" ? 0.84 : (S.petEyeSize === "large" ? 1.18 : 1);
  const eyeW = (9.5 * eyeScale).toFixed(1);
  const eyeH = (14 * eyeScale).toFixed(1);
  const eyeGap = S.petEyeSize === "small" ? 13 : (S.petEyeSize === "large" ? 16.5 : 15);
  const isFloating = S.notchStyle === "floating";

  let innerNotchHtml = "";
  if (S.restStyle === "capsule") {
    innerNotchHtml = `
      <div class="pet-live-both-layout" id="petLiveEyesBox" style="gap:10px;font-size:11px;font-weight:700">
        <span>${uxSvg("clock", 12)} 19:45</span>
        <span style="opacity:.25">|</span>
        <span>${uxSvg("cloudSun", 12)} 28°C</span>
      </div>
    `;
  } else if (S.restStyle === "idle") {
    innerNotchHtml = `
      <div class="pet-live-both-layout" id="petLiveEyesBox">
        <span class="pl-ring"></span>
        <span class="pl-time">19:45</span>
        <span class="pl-bars"><i></i><i></i><i></i></span>
      </div>
    `;
  } else if (S.restStyle === "both") {
    innerNotchHtml = `
      <div class="pet-live-ambient" style="background:${curGlowObj.grad};opacity:${S.petGlowColor === "off" ? 0 : 0.65}"></div>
      <div class="pet-live-both-layout" id="petLiveEyesBox">
        <span class="pl-ring"></span>
        <span class="pl-time">19:45</span>
        <span class="pl-mini-pet">
          ${!isMinimalNow ? '<i class="pl-mini-crown"></i>' : ""}
          <b class="pl-mini-eye" style="background:${curEyeColObj.bg}"></b>
          <b class="pl-mini-eye" style="background:${curEyeColObj.bg}"></b>
          ${!isMinimalNow ? '<span class="pl-mini-blush l"></span><span class="pl-mini-mouth"></span><span class="pl-mini-blush r"></span>' : ""}
        </span>
        <span class="pl-bars"><i></i><i></i><i></i></span>
      </div>
    `;
  } else if (!isMinimalNow) {
    innerNotchHtml = `
      <div class="pet-live-ambient" style="background:${curGlowObj.grad};opacity:${S.petGlowColor === "off" ? 0 : 0.9}"></div>
      <i class="pet-live-crown"></i>
      <div class="pet-live-eyes" id="petLiveEyesBox" style="gap:${eyeGap}px">
        <span class="pet-live-eye" style="width:${eyeW}px;height:${eyeH}px;background:${curEyeColObj.bg};box-shadow:${curEyeColObj.shadow}"></span>
        <span class="pet-live-eye" style="width:${eyeW}px;height:${eyeH}px;background:${curEyeColObj.bg};box-shadow:${curEyeColObj.shadow}"></span>
      </div>
      <span class="pet-live-blush l"></span>
      <span class="pet-live-mouth"></span>
      <span class="pet-live-blush r"></span>
    `;
  } else {
    innerNotchHtml = `
      <div class="pet-live-ambient" style="background:${curGlowObj.grad};opacity:${S.petGlowColor === "off" ? 0 : 1}"></div>
      <div class="pet-live-eyes" id="petLiveEyesBox" style="gap:${eyeGap}px">
        <span class="pet-live-eye" style="width:${eyeW}px;height:${eyeH}px;background:${curEyeColObj.bg};box-shadow:${curEyeColObj.shadow}"></span>
        <span class="pet-live-eye" style="width:${eyeW}px;height:${eyeH}px;background:${curEyeColObj.bg};box-shadow:${curEyeColObj.shadow}"></span>
      </div>
    `;
  }

  const stage = el("div", "pet-live-preview-stage");
  stage.innerHTML = `
    <div class="pet-live-bezel"><span class="pet-live-cam"></span></div>
    <div class="pet-live-notch ${isFloating ? "floating" : "classic"}" id="petLiveNotchBox">
      ${innerNotchHtml}
    </div>
    <div class="pet-live-actions">
      <div class="pet-live-status">
        Loài: <b>${(PET_GALLERY.find((p) => p.id === (S.petType || "aura")) || PET_GALLERY[0]).name}</b>
      </div>
      <div class="pet-live-btn-group">
        <button class="pet-preset-classic-btn ${S.restStyle === "both" ? "active-mode" : ""}" id="btnRestBoth">${uxSvg("clock", 13)} Đồng hồ + Pet</button>
        <button class="pet-preset-apply-btn ${S.restStyle === "pet" ? "active-mode" : ""}" id="btnRestPet">${uxSvg("pet", 13)} Chỉ Pet</button>
        <button class="pet-preset-classic-btn ${S.restStyle === "idle" ? "active-mode" : ""}" id="btnRestIdle">${uxSvg("clock", 13)} Chỉ Đồng hồ</button>
        <button class="pet-preset-classic-btn ${S.restStyle === "capsule" ? "active-mode" : ""}" id="btnRestCapsule">${uxSvg("capsule", 13)} Viên thuốc</button>
      </div>
    </div>
  `;

  const eyesBox = stage.querySelector("#petLiveEyesBox");
  stage.addEventListener("pointermove", (e) => {
    if (!eyesBox) return;
    const r = stage.getBoundingClientRect();
    const nx = (e.clientX - (r.left + r.width / 2)) / (r.width / 2);
    const ny = (e.clientY - (r.top + r.height / 2)) / (r.height / 2);
    const dx = Math.max(-5, Math.min(5, nx * 4.5)).toFixed(1);
    const dy = Math.max(-2.5, Math.min(2.5, ny * 2.2)).toFixed(1);
    eyesBox.style.transform = `translate(${dx}px, ${dy}px)`;
  });
  stage.addEventListener("pointerleave", () => {
    if (eyesBox) eyesBox.style.transform = "translate(0px, 0px)";
  });

  stage.querySelector("#btnRestBoth")?.addEventListener("click", () => {
    S.restStyle = "both";
    if (S.petType === "aura") {
      S.petType = S.lastClassicPet && S.lastClassicPet !== "aura" ? S.lastClassicPet : "island";
      S.petMinimalFace = false;
      S.petGlowColor = "auto";
    }
    S.mascot = true;
    commit("restStyle");
    toast("Đã bật chế độ Đồng hồ + Pet nhỏ");
    renderPage();
  });
  stage.querySelector("#btnRestPet")?.addEventListener("click", () => {
    S.restStyle = "pet";
    S.mascot = true;
    commit("restStyle");
    toast("Đã bật chế độ Chỉ Pet toàn khung");
    renderPage();
  });
  stage.querySelector("#btnRestIdle")?.addEventListener("click", () => {
    S.restStyle = "idle";
    commit("restStyle");
    toast("Đã chuyển sang Chỉ Đồng hồ khi thu gọn");
    renderPage();
  });
  stage.querySelector("#btnRestCapsule")?.addEventListener("click", () => {
    S.restStyle = "capsule";
    commit("restStyle");
    toast("Đã bật chế độ Viên thuốc Mô-đun (Capsule Idle)");
    renderPage();
  });

  row.appendChild(stage);
  return row;
}

function buildPetGalleryRow() {
  const row = el("div", "row col");
  row.appendChild(rowText(
    `Bộ sưu tập Linh vật (${PET_GALLERY.length} loài)`,
    "Chọn 'Mắt Tinh Linh Nimovay' cho phong cách tối giản hoặc 12 thú cưng đầy đủ phụ kiện"
  ));
  const grid = el("div", "pet-gallery-grid");
  PET_GALLERY.forEach((pet) => {
    const isAct = (S.petType || "aura") === pet.id;
    const item = el("button", "pet-card" + (isAct ? " active" : ""));
    item.innerHTML = `
      <div class="pet-card-img-wrap">
        <img src="${pet.avatar}" alt="${pet.name}" class="pet-card-img" />
        ${isAct ? '<span class="pet-card-badge">Đang chọn</span>' : ""}
      </div>
      <div class="pet-card-info">
        <div class="pet-card-name">${pet.name}</div>
        <div class="pet-card-desc">${pet.desc}</div>
      </div>
    `;
    item.addEventListener("click", () => {
      S.petType = pet.id;
      if (pet.id === "aura") {
        S.restStyle = "pet";
        S.petGlowColor = "island";
      } else {
        S.lastClassicPet = pet.id;
        S.petMinimalFace = false;
        if (S.petGlowColor === "island") S.petGlowColor = "auto";
      }
      commit("petType");
      toast(`Đã chọn thú cưng: ${pet.name}`);
      renderPage();
    });
    grid.appendChild(item);
  });
  row.appendChild(grid);
  return row;
}

function buildPetGlowSelectorRow() {
  const row = el("div", "row col");
  row.appendChild(rowText("Màu hào quang đáy Tai thỏ Pet", "Ánh sáng cực quang ở cạnh dưới đôi mắt Pet khi thu gọn"));
  const seg = el("div", "seg full");
  seg.style.flexWrap = "wrap";
  PET_GLOW_PRESETS.forEach((g) => {
    const b = el("button", (S.petGlowColor || "island") === g.id ? "on" : "", g.label);
    b.addEventListener("click", () => {
      set("petGlowColor", g.id);
      toast(`Đã chọn hào quang: ${g.label}`);
      renderPage();
    });
    seg.appendChild(b);
  });
  row.appendChild(seg);
  return row;
}

function buildPetEyeColorSelectorRow() {
  const row = el("div", "row col");
  row.appendChild(rowText("Màu sắc đôi mắt Pet", "Đổi màu phát sáng của đôi mắt hoặc giữ nguyên theo loài"));
  const seg = el("div", "seg full");
  seg.style.flexWrap = "wrap";
  PET_EYE_COLOR_PRESETS.forEach((c) => {
    const b = el("button", (S.petEyeColor || "auto") === c.id ? "on" : "", c.label);
    b.addEventListener("click", () => {
      set("petEyeColor", c.id);
      toast(`Đã chọn màu mắt: ${c.label}`);
      renderPage();
    });
    seg.appendChild(b);
  });
  row.appendChild(seg);
  return row;
}

function buildPetCapabilitiesRow() {
  const row = el("div", "row col");
  row.dataset.settingKey = "mascot";
  row.appendChild(rowText(
    "Pet có thể làm gì?",
    "Thú cưng sống ngay trên tai thỏ, phản ứng theo nhạc, thời lượng làm việc và tương tác trực tiếp của bạn."
  ));
  const grid = el("div", "pet-cap-grid");
  const caps = [
    {
      title: "Chạm để làm quen",
      desc: "Bấm vào Pet hoặc chạm nhẹ vùng mắt để xem biểu cảm vui, nháy mắt hoặc ngạc nhiên.",
      btn: "Thử chạm mắt",
      action: () => emit("island-action", { type: "test_mood", mood: "wink", emote: "spark", text: "Chào bạn! Có gì vui không?" })
    },
    {
      title: "Bấm đúp xoa đầu",
      desc: "Bấm hai lần liên tiếp vào Pet để thả tim và chuyển sang trạng thái thư giãn.",
      btn: "Thử xoa đầu",
      action: () => emit("island-action", { type: "test_mood", mood: "pat", emote: "spark", text: "Xoa đầu thích quá!" })
    },
    {
      title: "Chuột phải đổi nhanh",
      desc: "Nhấp chuột phải lên Pet bất kỳ lúc nào để chuyển qua loài khác hoặc mở nhanh tùy chọn.",
      btn: "Thử hào hứng",
      action: () => emit("island-action", { type: "test_mood", mood: "starry", emote: "spark", text: "Tuyệt vời xuất sắc!" })
    },
    {
      title: "Nhún theo nhạc & nhắc việc",
      desc: "Tự nhảy khi bạn nghe nhạc (kể cả khi ẩn sóng) và nhắc uống nước hoặc tập trung đúng lúc.",
      btn: "Thử nhảy theo nhạc",
      action: () => emit("island-action", { type: "test_mood", mood: "dancing", emote: "play", text: "Âm thanh thật cuốn!" })
    }
  ];
  caps.forEach((c) => {
    const box = el("div", "pet-cap-card");
    box.append(el("div", "pet-cap-t", c.title), el("div", "pet-cap-d", c.desc));
    const b = el("button", "btn", c.btn);
    b.type = "button";
    b.addEventListener("click", () => {
      c.action().catch(() => {});
      toast(`Đã gửi thử: ${c.title}`);
    });
    box.appendChild(b);
    grid.appendChild(box);
  });
  row.appendChild(grid);
  return row;
}

function buildMoodTesterRow() {
  const row = el("div", "row col");
  row.appendChild(rowText(
    `Thử biểu cảm thú cưng (${MOOD_PREVIEWS.length} biểu cảm)`,
    "Bấm để xem biểu diễn trực tiếp trên tai thỏ"
  ));
  const grid = el("div", "mood-test-grid");
  MOOD_PREVIEWS.forEach((m) => {
    const btn = el("button", "mood-test-btn", m.label);
    btn.addEventListener("click", () => {
      emit("island-action", { type: "test_mood", mood: m.mood, emote: m.emote, text: m.text }).catch(() => {});
      toast(`Đang thử: ${m.label}`);
    });
    grid.appendChild(btn);
  });
  row.appendChild(grid);
  return row;
}

function buildThemeGalleryRow() {
  const row = el("div", "row col");
  row.appendChild(rowText(
    `Chủ đề Bầu trời Thời tiết (${WEATHER_THEME_GALLERY.length} chủ đề)`,
    "Chọn bảng màu & hiệu ứng hạt động cho trang Thời tiết (chạm để áp dụng ngay)"
  ));
  const grid = el("div", "theme-gallery-grid");
  WEATHER_THEME_GALLERY.forEach((th) => {
    const isAct = (S.weatherTheme || "auto") === th.id;
    const item = el("button", "theme-card" + (isAct ? " active" : ""));
    item.innerHTML = `
      <div class="theme-swatch-preview" style="--sw-glow:${th.glow}">
        <div class="theme-swatch-glow"></div>
        <span style="position:relative;z-index:2">${uxSvg(th.ico, 18)}</span>
        ${isAct ? '<span class="pet-card-badge">Đang chọn</span>' : ""}
      </div>
      <div class="pet-card-info">
        <div class="pet-card-name">${th.name}</div>
        <div class="pet-card-desc">${th.desc}</div>
      </div>
    `;
    item.addEventListener("click", () => {
      set("weatherTheme", th.id);
      toast(`Đã chọn chủ đề Thời tiết: ${th.name}`);
      renderPage();
    });
    grid.appendChild(item);
  });
  row.appendChild(grid);
  return row;
}

function buildGpsStatusBox() {
  const box = el("div", "gps-status-box");
  const isAuto = (S.weatherCity || "Auto") === "Auto";
  const hasLoc = !!(weatherInfo.fullAddress || weatherInfo.city);
  const coordTxt = Number.isFinite(weatherInfo.lat) && Number.isFinite(weatherInfo.lon)
    ? `${Number(weatherInfo.lat).toFixed(4)}, ${Number(weatherInfo.lon).toFixed(4)}`
    : "";

  const rawAddr = String(weatherInfo.fullAddress || weatherInfo.city || "");
  const addrLabel = isAuto
    ? (hasLoc ? `${uxSvg("pin", 13)} ${escapeHtml(rawAddr)}` : `${uxSvg("pin", 13)} Đang bật Vị trí tự động theo thiết bị`)
    : `${uxSvg("pin", 13)} Khu vực cố định: ${escapeHtml(S.weatherCity)}`;
  const metaParts = [];
  if (isAuto && weatherInfo.locSource) metaParts.push(String(weatherInfo.locSource));
  if (coordTxt) metaParts.push(`Tọa độ ${coordTxt}`);
  if (Number.isFinite(weatherInfo.tempC)) {
    const tVal = S.weatherUnit === "F" ? Math.round((weatherInfo.tempC * 9) / 5 + 32) : Math.round(weatherInfo.tempC);
    metaParts.push(`Hiện tại ${tVal}°${S.weatherUnit === "F" ? "F" : "C"}`);
  }

  const top = el("div", "gps-status-top");
  const textCol = el("div", "");
  textCol.appendChild(el("div", "gps-addr-main", addrLabel));
  const metaNode = el("div", "gps-addr-meta");
  metaNode.textContent = metaParts.join(" · ") || "Ưu tiên Dịch vụ vị trí Windows; nếu tắt sẽ ước lượng gần đúng theo địa chỉ mạng IP hoặc dùng thành phố bạn tự chọn.";
  textCol.appendChild(metaNode);
  top.appendChild(textCol);

  const actRow = el("div", "gps-actions-row");
  const btnGps = el("button", "btn primary", `${uxSvg("pin", 13)}<span>Cập nhật vị trí tự động</span>`);
  btnGps.addEventListener("click", async () => {
    btnGps.disabled = true;
    btnGps.textContent = "Đang xác định vị trí...";
    S.weatherCity = "Auto";
    commit("weatherCity");

    let gps = null;
    try {
      if (navigator.geolocation) {
        gps = await new Promise((resolve) => {
          const timer = setTimeout(() => resolve(null), 4000);
          navigator.geolocation.getCurrentPosition(
            (pos) => {
              clearTimeout(timer);
              resolve({ lat: pos.coords.latitude, lon: pos.coords.longitude });
            },
            () => {
              clearTimeout(timer);
              resolve(null);
            },
            { enableHighAccuracy: true, timeout: 3800, maximumAge: 60000 }
          );
        });
      }
      const res = await invoke("detect_device_location", {
        latHint: gps ? gps.lat : null,
        lonHint: gps ? gps.lon : null
      });
      if (res) {
        weatherInfo.city = res.city_label;
        weatherInfo.fullAddress = res.full_address;
        weatherInfo.locSource = res.source;
        weatherInfo.lat = res.lat;
        weatherInfo.lon = res.lon;
        toast(`Đã cập nhật vị trí: ${res.full_address || res.city_label}`);
      }
    } catch (_) {
      toast("Không thể xác định vị trí tự động. Hãy kiểm tra mạng hoặc chọn thành phố thủ công bên dưới.", "err");
    } finally {
      emit("island-action", { type: "weather_gps_refresh" }).catch(() => {});
      btnGps.disabled = false;
      renderPage();
    }
  });

  const btnRefresh = el("button", "btn", `${uxSvg("sync", 13)}<span>Cập nhật thời tiết</span>`);
  btnRefresh.addEventListener("click", () => {
    emit("island-action", { type: "weather_refresh" }).catch(() => {});
    toast("Đang làm mới dữ liệu thời tiết...");
  });

  actRow.append(btnGps, btnRefresh);
  box.append(top, actRow);
  return box;
}

// ------------------------------------------------------------
// 8 NHÓM ĐIỀU HƯỚNG CHÍNH + GIỚI THIỆU
// ------------------------------------------------------------
const RENDER = {
  start(p) {
    const goals = [
      {
        id: "music",
        title: "Nghe nhạc",
        desc: "Mở trình phát gọn đẹp, xem lời bài hát đồng bộ và để Pet nhún nhảy theo nhịp điệu.",
        svg: '<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>',
        page: "music",
        steps: [
          "Mở cửa sổ Âm nhạc để tìm bài hát, tạo danh sách và bật lời đồng bộ.",
          "Chọn nguồn hiển thị ở mục 'Tai thỏ điều khiển' để tai thỏ hiển thị đúng nguồn bạn muốn (không đổi loa Windows).",
          "Bật sóng nhạc và viền sáng theo bìa đĩa trong phần Âm nhạc nếu muốn tai thỏ sinh động hơn."
        ],
        quickBtn: { label: "Mở Âm nhạc ngay", run: () => invoke("open_music_window") }
      },
      {
        id: "focus",
        title: "Tập trung làm việc",
        desc: "Theo dõi Lịch Âm/Dương, Việc cần làm, đồng hồ Pomodoro và nhắc uống nước ngay trên tai thỏ.",
        svg: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
        page: "productivity",
        tab: "calendar",
        steps: [
          "Thêm lịch hẹn cục bộ hoặc kết nối Google Calendar (2 chiều) ở Công việc & Nhắc nhở.",
          "Bật đếm ngược tập trung Pomodoro và lịch nhắc uống nước phù hợp với giờ làm việc của bạn.",
          "Ghim widget Lịch thông minh ra màn hình nền nếu muốn xem nhanh cả tháng."
        ],
        quickBtn: { label: "Đi tới Lịch & Nhắc nhở", run: () => navigateToPage("productivity", true, { tab: "calendar" }) }
      },
      {
        id: "desktop",
        title: "Trang trí desktop",
        desc: "Chọn chủ đề hình nền ảnh/video và đặt thêm đồng hồ, thời tiết, sóng nhạc hoặc lịch ra màn hình nền.",
        svg: '<rect x="3" y="4" width="18" height="14" rx="2.5"/><path d="M8 21h8M12 18v3"/><path d="m7 14 3-3 3 3 4-4"/>',
        page: "desktop",
        steps: [
          "Vào Màn hình nền → Chọn chủ đề hoặc bộ widget, chọn đúng màn hình muốn áp dụng và xem trước phạm vi thay đổi.",
          "Chọn 'Thêm Widget Lịch (Âm/Dương)' hoặc mở Thư viện Widget để thêm từng thẻ mà không thay thế các thẻ cũ.",
          "Giữ bật 'Tự dừng hình nền động khi mở full app' để tiết kiệm CPU và GPU khi chơi game hoặc làm việc toàn màn hình."
        ],
        quickBtn: { label: "Mở Màn hình nền", run: () => navigateToPage("desktop", true) }
      },
      {
        id: "windows",
        title: "Tùy chỉnh Windows",
        desc: "Làm trong suốt thanh Taskbar, bật Tự ẩn chuẩn Windows hoặc dùng Thanh ứng dụng và Thanh menu trên cùng.",
        svg: '<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M3 16h18"/>',
        page: "windows_tools",
        tab: "taskbar",
        steps: [
          "Nimovay giữ nguyên Taskbar của bạn mặc định — không tự ẩn hoặc thay đổi nếu bạn chưa bật.",
          "Vào Thanh công cụ Windows → Taskbar & Kính mờ để bật hiệu ứng kính hoặc chọn Tự ẩn (lia chuột xuống để mở lên).",
          "Nếu dùng Thanh ứng dụng ở đáy màn hình, có thể chọn Ẩn hoàn toàn Taskbar Windows và luôn có nút Khôi phục ngay."
        ],
        quickBtn: { label: "Mở Thanh công cụ Windows", run: () => navigateToPage("windows_tools", true, { tab: "taskbar" }) }
      }
    ];

    if (startGoalActive) {
      const g = goals.find((x) => x.id === startGoalActive);
      if (g) {
        const backRow = el("div", "start-detail-nav");
        const btnBack = el("button", "btn", '<svg class="btn-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m15 18-6-6 6-6"/></svg><span>Quay lại</span>');
        btnBack.type = "button";
        btnBack.addEventListener("click", () => {
          startGoalActive = null;
          renderPage();
        });
        backRow.append(btnBack);

        const detailCard = el("div", "card start-detail-card");
        const top = el("div", "start-detail-head");
        top.innerHTML = `<div class="start-goal-ico" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${g.svg}</svg></div>`;
        top.appendChild(rowText(`Thiết lập: ${g.title}`, g.desc));
        const stepList = el("ol", "start-detail-steps");
        g.steps.forEach((txt) => {
          const li = document.createElement("li");
          li.textContent = txt;
          stepList.appendChild(li);
        });
        const safetyNote = el("div", "disabled-reason-note", `${uxSvg("shield", 13)}<span>Mọi tùy chọn đều giữ nguyên trạng thái hiện tại cho tới khi bạn tự bật.</span>`);
        const acts = el("div", "start-detail-actions");
        const btnAction = el("button", "btn primary", g.quickBtn.label);
        btnAction.type = "button";
        btnAction.addEventListener("click", async () => {
          try {
            await g.quickBtn.run();
          } catch (err) {
            toast(`Không thể mở: ${String(err)}`, "err");
          }
        });
        const btnDone = el("button", "btn", "Hoàn tất hướng dẫn");
        btnDone.type = "button";
        btnDone.addEventListener("click", () => {
          set("onboardingDismissed", true);
          startGoalActive = null;
          navigateToPage(g.page, true, g.tab ? { tab: g.tab } : {});
        });
        acts.append(btnAction, btnDone);
        detailCard.append(top, stepList, safetyNote, acts);
        p.append(backRow, detailCard);
        return;
      }
      startGoalActive = null;
    }

    const directory = el("section", "settings-directory");
    const directoryHead = el("div", "directory-heading");
    directoryHead.append(el("span", "directory-kicker", "KHÔNG GIAN CỦA BẠN"), el("h2", "", "Bạn muốn tùy chỉnh gì?"), el("p", "row-d", "Chọn một chức năng để mở đúng nơi thiết lập. Mỗi thay đổi được lưu tự động."));
    directory.appendChild(directoryHead);
    const directoryGrid = el("div", "directory-grid");
    PAGES.filter((pg) => pg.id !== "start").forEach((pg) => {
      const group = el("section", "directory-group");
      const head = el("div", "directory-group-head");
      head.innerHTML = `<span class="nav-ic" aria-hidden="true"><svg viewBox="0 0 16 16">${IC[pg.icon]}</svg></span>`;
      head.appendChild(el("h3", "", pg.label));
      group.appendChild(head);
      SETTINGS_SEARCH_CATALOG.filter((entry) => entry.page === pg.id).forEach((entry) => {
        const link = el("button", "feature-link");
        link.type = "button";
        const text = el("span", "feature-link-text");
        text.append(el("strong", "", entry.title), el("small", "", entry.desc));
        link.appendChild(text);
        if (typeof S[entry.key] === "boolean") {
          link.appendChild(el("span", "feature-state" + (S[entry.key] ? " is-on" : ""), S[entry.key] ? "Đang bật" : "Đang tắt"));
        }
        link.appendChild(el("span", "feature-arrow", "→"));
        link.addEventListener("click", () => navigateToPage(entry.page, { tab: entry.tab, highlight: entry.key }));
        group.appendChild(link);
      });
      directoryGrid.appendChild(group);
    });
    directory.appendChild(directoryGrid);
    p.appendChild(directory);

    const hero = el("div", "start-hero card");
    hero.appendChild(rowText(
      "Lần đầu dùng Nimovay?",
      "Bốn hướng dẫn ngắn giúp bạn làm quen với nhạc, nhắc việc, màn hình nền và thanh công cụ."
    ));
    const grid = el("div", "start-goals-grid");
    goals.forEach((g) => {
      const box = el("div", "start-goal-card");
      box.innerHTML = `<div class="start-goal-ico" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${g.svg}</svg></div>`;
      box.append(el("div", "start-goal-t", g.title), el("div", "start-goal-d", g.desc));
      const setupBtn = el("button", "btn primary start-goal-btn", "Thiết lập");
      setupBtn.type = "button";
      setupBtn.addEventListener("click", () => {
        startGoalActive = g.id;
        renderPage();
      });
      box.appendChild(setupBtn);
      grid.appendChild(box);
    });
    const foot = el("div", "start-footer");
    const footNote = el("span", "row-d", "Bạn luôn có thể mở lại màn Bắt đầu trong Cài đặt chung hoặc Giới thiệu.");
    const btnSkip = el("button", "btn", "Bỏ qua");
    btnSkip.type = "button";
    btnSkip.addEventListener("click", () => {
      set("onboardingDismissed", true);
      startGoalActive = null;
      navigateToPage("island_pet", true);
    });
    foot.append(footNote, btnSkip);
    p.append(hero, grid, foot);
  },

  music(p) {
    const musicLibraryRow = el("div", "row");
    musicLibraryRow.append(rowText(
      "Trình phát Nimovay Music",
      "Tìm bài hát, quản lý hàng đợi và playlist; tiếp tục phát kể cả khi đóng cửa sổ nhạc."
    ));
    const openMusicButton = el("button", "btn primary", "Mở Âm nhạc");
    openMusicButton.type = "button";
    openMusicButton.addEventListener("click", () => invoke("open_music_window").catch((error) => toast(String(error), "err")));
    musicLibraryRow.append(openMusicButton);

    const sourceExplainRow = el("div", "row");
    sourceExplainRow.appendChild(rowText(
      "Tai thỏ điều khiển nguồn nào?",
      "Bạn có thể chuyển nhanh giữa 'Nhạc Nimovay' và 'Ứng dụng khác' ngay trong thanh phát nhạc. Tùy chọn này chỉ đổi phần hiển thị/điều khiển trên tai thỏ & widget — không làm thay đổi loa hay tai nghe của Windows."
    ));

    const musicPrivacyNote = el(
      "section",
      "settings-provider",
      `<h3>${uxSvg("shield", 14)}<span>Kết nối tài khoản nhạc &amp; quyền riêng tư</span></h3><p>Bạn vẫn nghe SoundCloud &amp; YouTube Music, tìm bài, tạo playlist và lưu yêu thích trên máy mà không cần đăng nhập. Khi muốn đồng bộ tài khoản cá nhân, SoundCloud sử dụng luồng OAuth từ dự án nguồn mở <b>MotlySCL</b>, còn YouTube Music đăng nhập trực tiếp trên máy và lưu phiên mã hóa DPAPI.</p>`
    );

    const basicRows = [
      toggleRow("audioVisualizer", "Sóng nhạc & Pet nhún theo âm thanh", "Đồng bộ cột sóng nhạc mượt mà với chuyển động thú cưng"),
      toggleRow("showCollapsedMusicBars", "Sóng nhạc khi thu gọn", "Ẩn hoặc hiện cột sóng cạnh đồng hồ, thú cưng và lời thu gọn. Không đổi sóng ở cửa sổ Âm nhạc."),
      toggleRow("lyrics", "Đồng bộ lời bài hát (Karaoke)", "Tự động tải và chạy lời bài hát theo thời gian thực"),
      toggleRow("albumGlow", "Viền sáng theo bìa đĩa", "Tỏa màu chủ đạo của ảnh bìa bài hát lên tai thỏ")
    ];

    const advMusic = advancedGroup(
      "Tùy chỉnh nâng cao (kiểu sóng, ánh sáng nền & thời gian)",
      segBlockRow("visualizerStyle", "Kiểu hiển thị sóng nhạc", "Áp dụng cho sóng nhạc trên thẻ Âm nhạc và khi thu gọn", [
        ["bars", "Cột"], ["spectrum", "Phổ 16 dải"], ["wave", "Sóng"], ["dots", "Chấm"]
      ]),
      toggleRow("musicAurora", "Cực quang Aurora theo nhịp nhạc", "Dải ánh sáng chuyển động phía dưới thẻ Âm nhạc"),
      toggleRow("miniLyricsBar", "Thanh lời thu gọn (Mini-Lyrics)", "Hiển thị dòng lời đang hát khi tai thỏ đóng lại"),
      toggleRow("showRemaining", "Hiện thời gian còn lại", "Đếm ngược -mm:ss thay cho tổng thời lượng")
    );

    p.append(
      sectionLabel("Trình phát & Nguồn điều khiển"),
      card(musicLibraryRow, sourceExplainRow, musicPrivacyNote),
      sectionLabel("Sóng nhạc & Lời bài hát"),
      card(...basicRows, advMusic)
    );
  },

  async island_pet(p) {
    const { bar, curTab } = subTabBar("island_pet", [
      ["pet", "Thú cưng & Tương tác"],
      ["appearance", "Tai thỏ & Giao diện"],
      ["pages", "Trang trên tai thỏ"]
    ]);
    p.appendChild(bar);

    if (curTab === "pet") {
      const petOn = S.mascot !== false;
      const petCards = [
        toggleRow("mascot", "Hiển thị Thú cưng trên tai thỏ", "Bật linh vật liếc theo chuột và phản ứng biểu cảm cùng âm nhạc, nhắc việc", {
          after: () => renderPage()
        }),
        buildPetLivePreviewRow(),
        buildPetCapabilitiesRow()
      ];
      if (!petOn) {
        petCards.push(disabledReasonNote("Đang tắt Thú cưng — bật công tắc phía trên để chọn loài, mức chuyển động và thử biểu cảm."));
      }
      const basicPet = [
        buildPetGalleryRow(),
        segRow("petMotionLevel", "Mức độ chuyển động", "Điều chỉnh độ sinh động khi Pet nhún theo nhạc và tương tác", [
          ["subtle", "Nhẹ"], ["normal", "Bình thường"], ["lively", "Sinh động"]
        ], null, !petOn),
        buildMoodTesterRow()
      ];
      const advPet = advancedGroup(
        "Tùy chỉnh nâng cao (mắt, hào quang & ngữ cảnh)",
        segRow("petEyeSize", "Kích thước đôi mắt Pet", "Độ lớn đôi mắt ở trạng thái thu gọn", [
          ["small", "Nhỏ"], ["normal", "Chuẩn"], ["large", "Lớn"]
        ], () => renderPage(), !petOn),
        buildPetGlowSelectorRow(),
        buildPetEyeColorSelectorRow(),
        segRow("petContextMode", "Ngữ cảnh hoạt động của Pet", "Chọn Tự động hoặc giữ cố định một trạng thái", [
          ["auto", "Tự động"], ["work", "Tập trung"], ["watching", "Xem phim"], ["music", "Nghe nhạc"]
        ], null, !petOn),
        toggleRow("petMinimalFace", "Mặt tối giản (Chỉ 2 mắt sáng)", "Ẩn tai, vương miện, má hồng và miệng; giữ biểu cảm đôi mắt", {
          disabled: !petOn,
          after: () => renderPage()
        }),
        toggleRow("petAutoSleep", "Tự nhắm mắt ngủ khi rảnh", "Khi tắt (mặc định), Pet luôn mở mắt sáng và chớp tự nhiên", {
          disabled: !petOn
        })
      );
      p.append(
        sectionLabel("Thú cưng & Khám phá tương tác"),
        card(...petCards),
        sectionLabel("Chọn loài & Mức chuyển động"),
        card(...basicPet, advPet)
      );
      return;
    }

    if (curTab === "pages") {
      const ALL_PAGE_META = [
        ["musicPage", "music", "Âm nhạc & Lời", "Trình phát & Lời bài hát"],
        ["todayPage", "today", "Hôm nay", "Lịch hẹn & Thông báo"],
        ["weatherPage", "weather", "Thời tiết", "Dự báo & Vị trí tự động"],
        ["widgetsPage", "widgets", "Thẻ tiện ích trên tai thỏ", "10 loại thẻ song song"],
        ["pomoPage", "pomo", "Pomodoro", "Tập trung sâu 4 phiên"],
        ["waterPage", "water", "Uống nước", "Mục tiêu & Nhắc định kỳ"],
        ["shelfPage", "shelf", "Khay & Clipboard", "Kéo thả tệp & Sao chép"],
        ["todoPage", "todo", "Việc cần làm", "Danh sách & Hẹn giờ"],
        ["prayerPage", "prayer", "Giờ cầu nguyện", "5 mốc giờ trong ngày"],
        ["aiPage", "ai", "Trợ lý AI", "Hỏi đáp & Phân tích tệp"]
      ];
      const pagesCard = el("div", "card");
      const pagesGrid = el("div", "pages-toggle-grid");
      ALL_PAGE_META.forEach(([k, , name, sub]) => pagesGrid.appendChild(compactToggleChip(k, name, sub)));
      const pagesNote = el("div", "tb-note");
      pagesNote.textContent = "Các trang đang tắt sẽ tự động ngủ hoàn toàn (dừng hẹn giờ, cảm biến nền và không nạp dữ liệu) để tiết kiệm CPU/RAM; bật lại là hoạt động ngay.";
      pagesCard.append(pagesGrid, pagesNote);

      const guideRow = el("div", "row");
      guideRow.dataset.settingKey = "islandGuideSeen";
      guideRow.appendChild(rowText(
        "Gợi ý thao tác trên tai thỏ",
        "Hiện lại thanh hướng dẫn ngắn (Rê chuột để mở · Bấm để thao tác · Chuột phải để tùy chỉnh) trên tai thỏ"
      ));
      const btnShowGuide = el("button", "btn", S.islandGuideSeen ? "Hiện lại gợi ý" : "Đang hiển thị");
      btnShowGuide.type = "button";
      btnShowGuide.disabled = !S.islandGuideSeen;
      btnShowGuide.addEventListener("click", () => {
        set("islandGuideSeen", false);
        toast("Đã bật lại gợi ý thao tác trên tai thỏ");
        renderPage();
      });
      guideRow.appendChild(btnShowGuide);

      p.append(
        sectionLabel("Bật / Tắt 10 trang trên tai thỏ"),
        pagesCard,
        sectionLabel("Gợi ý thao tác"),
        card(guideRow)
      );
      return;
    }

    const themeIoRow = el("div", "row");
    themeIoRow.appendChild(rowText("Chia sẻ & Nhập chủ đề", "Xuất giao diện hiện tại thành .islandtheme hoặc nhập tệp .islandtheme (đã kiểm duyệt an toàn)"));
    const themeIoBtns = el("div", "seg");
    const btnExportTheme = el("button", "", `${uxSvg("upload", 12)}<span>Xuất Theme</span>`);
    const btnImportTheme = el("button", "on", `${uxSvg("download", 12)}<span>Nhập Theme</span>`);
    btnExportTheme.addEventListener("click", () => {
      const txt = exportSharedThemeText(S);
      const blob = new Blob([txt], { type: "text/plain;charset=utf-8" });
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = `island-${S.themePreset || "custom"}.islandtheme`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1500);
      toast("Đã xuất tệp cấu hình chủ đề .islandtheme!");
    });
    btnImportTheme.addEventListener("click", () => {
      const inp = document.createElement("input");
      inp.type = "file";
      inp.accept = ".islandtheme,.txt";
      inp.onchange = async () => {
        const f = inp.files?.[0];
        if (!f) return;
        if (f.size > SHARED_THEME_MAX_BYTES) {
          toast("Tệp chủ đề quá lớn (tối đa 16 KB)", "err");
          return;
        }
        const raw = await f.text();
        const res = parseSharedThemeText(raw);
        if (!res.ok) {
          toast(`Lỗi: ${res.reason}`, "err");
          return;
        }
        safeAssign(S, res.patch);
        commit("themePreset");
        renderPage();
        const ign = res.ignored.length ? ` (bỏ qua khóa lạ: ${res.ignored.slice(0, 4).join(", ")})` : "";
        toast(`Đã áp dụng ${res.fields} tùy chọn giao diện${ign}`);
      };
      inp.click();
    });
    themeIoBtns.append(btnExportTheme, btnImportTheme);
    themeIoRow.appendChild(themeIoBtns);

    const scaleRow = (() => {
      const scalePresets = [
        ["auto", "Tự động"], [0.65, "65%"], [0.75, "75%"], [0.85, "85%"],
        [1, "100%"], [1.15, "115%"], [1.3, "130%"], [1.5, "150%"]
      ];
      const row = el("div", "row col");
      row.dataset.settingKey = "scale";
      row.appendChild(rowText("Tỷ lệ kích thước tai thỏ", "Chọn nhanh mức thu nhỏ / phóng to hoặc kéo thanh trượt từ 55% đến 150%"));
      const seg = el("div", "seg full");
      const wrap = el("div", "slider-ctrl");
      wrap.style.width = "100%";
      wrap.style.marginTop = "2px";
      const inp = el("input", "glass-slider");
      inp.type = "range";
      inp.min = "55";
      inp.max = "150";
      inp.step = "5";
      const valEl = el("span", "slider-val");
      valEl.style.minWidth = "86px";
      const syncScaleControls = () => {
        const isAuto = S.scale === "auto" || S.scale == null;
        const numPct = isAuto ? 115 : Math.max(55, Math.min(150, Math.round((parseFloat(S.scale) || 1.15) * 100)));
        inp.value = String(numPct);
        inp.style.setProperty("--val", `${(((numPct - 55) / 95) * 100).toFixed(1)}%`);
        valEl.textContent = isAuto ? "Tự động (115%)" : `${numPct}%`;
        seg.querySelectorAll("button").forEach((b) => {
          const bVal = b.dataset.scaleVal;
          const match = isAuto ? bVal === "auto" : (bVal !== "auto" && Math.round(parseFloat(bVal) * 100) === numPct);
          b.classList.toggle("on", match);
        });
      };
      scalePresets.forEach(([val, label]) => {
        const b = el("button", "", label);
        b.type = "button";
        b.dataset.scaleVal = String(val);
        b.addEventListener("click", () => {
          set("scale", val);
          syncScaleControls();
        });
        seg.appendChild(b);
      });
      inp.addEventListener("input", () => {
        const pct = Number(inp.value) || 100;
        set("scale", Number((pct / 100).toFixed(2)));
        syncScaleControls();
      });
      syncScaleControls();
      wrap.append(inp, valEl);
      row.append(seg, wrap);
      return row;
    })();

    const isCapsule = S.restStyle === "capsule";
    const isClickOpen = S.openMode === "click";
    const isClassicNotch = (S.notchStyle || "classic") === "classic";

    p.append(
      sectionLabel("Giao diện Tổng thể & Điểm nhấn"),
      card(
        segBlockRow("colorMode", "Chế độ màu toàn ứng dụng", "Tự động theo Windows hoặc ép giao diện Sáng / Tối", [
          ["dark", `${uxSvg("moon", 12)}<span>Tối</span>`], ["light", `${uxSvg("sun", 12)}<span>Sáng</span>`], ["auto", "Hệ thống"]
        ]),
        accentSwatchesRow()
      ),
      sectionLabel("Kiểu dáng & Tai thỏ khi nghỉ"),
      card(
        buildNotchStyleCardsRow(),
        segBlockRow("restStyle", "Tai thỏ khi nghỉ", "Kiểu hiển thị mặc định khi tai thỏ đang thu gọn", [
          ["pet", "Chỉ Pet"], ["both", "Đồng hồ + Pet"], ["idle", "Chỉ Đồng hồ"], ["capsule", "Tai thỏ mô-đun"]
        ], () => renderPage()),
        segBlockRow("islandMotionPreset", "Chuyển động tai thỏ", "Cảm giác lò xo khi mở và thu gọn đảo nổi", [
          ["soft", "Mềm gọn"],
          ["elastic", "Đàn hồi nhẹ"],
          ["minimal", "Tối giản"]
        ]),
        segRow("openMode", "Cách mở tai thỏ", "Rê chuột qua để mở nhanh hoặc bấm chuột để tránh chạm nhầm", [
          ["hover", "Rê chuột"],
          ["click", "Bấm chuột"]
        ], () => renderPage()),
        advancedGroup(
          "Tùy chỉnh nâng cao (kính mờ, mô-đun nghỉ, kích thước & độ trễ)",
          selectRow("themePreset", "Bảng màu chủ đề tai thỏ", "Đổi sắc thái điểm nhấn, thanh tiến trình và viền tai thỏ", ISLAND_THEME_PRESETS),
          segBlockRow("uiFont", "Phông chữ tai thỏ", "Đổi kiểu chữ hiển thị trên tai thỏ", [
            ["default", "Hệ thống"], ["inter", "Inter"], ["bahnschrift", "Bahnschrift"], ["mono", "Mono"]
          ]),
          toggleRow("glass", "Hiệu ứng Kính mờ trên tai thỏ", "Làm mờ nền phía sau tai thỏ theo màu chủ đề", {
            after: () => renderPage()
          }),
          sliderRow("glassTint", "Độ đậm nền Kính mờ", "Cần bật Kính mờ để chỉnh độ đậm nền", 35, 98, 1, "%", { disabled: !S.glass }),
          sliderRow("floatingTopGap", "Khoảng cách mép trên (Dạng nổi)", "Chỉ áp dụng khi chọn kiểu Viên thuốc nổi", 0, 24, 1, "px", { disabled: isClassicNotch }),
          selectRow("capsuleLeft", "Thông tin trái khi ở chế độ Tai thỏ mô-đun", "Chỉ dùng khi Tai thỏ khi nghỉ chọn Tai thỏ mô-đun", [
            ["clock", "Đồng hồ"], ["date", "Ngày tháng"], ["media", "Nhạc đang phát"], ["sys", "CPU %"], ["off", "Ẩn"]
          ], { disabled: !isCapsule }),
          selectRow("capsuleRight", "Thông tin phải khi ở chế độ Tai thỏ mô-đun", "Tự ưu tiên lịch họp khi sắp tới giờ", [
            ["weather", "Thời tiết"], ["battery", "Pin"], ["meeting", "Lịch họp sắp tới"], ["pomo", "Pomodoro"], ["sys", "CPU %"], ["off", "Ẩn"]
          ], { disabled: !isCapsule }),
          toggleRow("capsuleEdgeGlow", "Viền phát sáng cho Tai thỏ mô-đun", "Tỏa hào quang nhẹ quanh tai thỏ khi thu gọn", { disabled: !isCapsule }),
          scaleRow,
          segBlockRow("hoverOpenSensitivity", "Độ nhạy mở khi rê chuột", isClickOpen ? "Đang chọn chế độ Bấm chuột để mở" : "Trì hoãn nhẹ để không tự mở khi lướt chuột ngang qua", [
            ["quick", "Nhanh (0ms)"], ["normal", "Vừa (140ms)"], ["relaxed", "Thư thái (420ms)"]
          ], null, isClickOpen),
          segBlockRow("hoverCloseDelay", "Độ trễ tự đóng khi rời chuột", isClickOpen ? "Đang chọn chế độ Bấm chuột để mở" : "Thời gian chờ trước khi tai thỏ thu gọn lại", [
            [150, "150ms"], [240, "240ms"], [400, "400ms"], [600, "600ms"]
          ], null, isClickOpen),
          segBlockRow("statusRing", "Vòng tròn trạng thái", "Hiển thị bên trái đồng hồ khi thu gọn", [
            ["auto", "Pin"], ["cpu", "CPU"], ["ram", "RAM"], ["water", "Nước"], ["todo", "Việc"], ["off", "Ẩn"]
          ]),
          segRow("fastAnim", "Tốc độ chuyển cảnh", "Độ nhanh hiệu ứng co giãn và chuyển trang", [
            [false, "Chuẩn mượt"],
            [true, "Tốc độ cao"]
          ]),
          toggleRow("minimal", "Thu gọn tối giản khi không phát nhạc", "Thu nhỏ tai thỏ để tiết kiệm không gian màn hình"),
          toggleRow("pageIcons", "Hiện tên trang khi rê lên chấm chuyển trang", "Hiện chú thích nhanh trên thanh chấm ở đáy"),
          themeIoRow
        )
      )
    );

    p.append(sectionLabel("Màn hình hiển thị tai thỏ"));
    const res = await getMonitorsCached(true);
    const mons = Array.isArray(res) ? res : (res?.monitors || []);
    const isAll = res?.all_monitors ?? (S.monitorMode === "all");

    const applyMonitorChange = async (allMonitors, target) => {
      const prevMode = S.monitorMode;
      const prevMon = S.monitor ? { ...S.monitor } : null;
      try {
        const ok = await invoke("set_notch_monitors", {
          allMonitors: !!allMonitors,
          targetX: target ? target.x : null,
          targetY: target ? target.y : null
        });
        if (!ok) throw new Error("Không đổi được màn hình hiển thị tai thỏ");
        if (allMonitors) {
          S.monitorMode = "all";
        } else if (target) {
          S.monitorMode = "single";
          S.monitor = { x: target.x, y: target.y };
        }
        clearTimeout(saveTimer);
        await writeSettingsToDisk();
        emit("island-settings", { settings: scrubSettingsForBroadcast(S), changed: "monitorMode" }).catch(() => {});
        cachedMonitorsAt = 0;
        return true;
      } catch (err) {
        S.monitorMode = prevMode;
        if (prevMon) S.monitor = prevMon;
        toast(`Chưa đổi được màn hình: ${String(err)}`, "err");
        return false;
      }
    };

    const segOptions = [];
    mons.forEach((m, i) => segOptions.push([String(i), `Màn ${i + 1}`]));
    if (mons.length >= 2) segOptions.push(["all", `Cả ${mons.length} màn`]);
    const curSegVal = isAll ? "all" : String(Math.max(0, mons.findIndex((m) => m.current)));

    const modeRow = el("div", "row");
    modeRow.dataset.settingKey = "monitorMode";
    modeRow.appendChild(rowText("Vị trí màn hình", "Hiển thị trên một màn hình cố định hoặc đồng bộ tất cả màn hình"));
    const seg = el("div", "seg");
    segOptions.forEach(([val, label]) => {
      const b = el("button", curSegVal === val ? "on" : "", label);
      b.addEventListener("click", async () => {
        if (val === "all") {
          if (await applyMonitorChange(true, null)) {
            toast(`Đã bật trên cả ${mons.length} màn hình!`);
            renderPage();
          }
        } else {
          const target = mons[parseInt(val, 10)];
          if (target && (await applyMonitorChange(false, target))) {
            toast(`Đã chuyển sang Màn hình ${parseInt(val, 10) + 1}`);
            renderPage();
          }
        }
      });
      seg.appendChild(b);
    });
    modeRow.appendChild(seg);

    const mapRow = el("div", "row col");
    mapRow.appendChild(rowText("Sơ đồ màn hình trực quan", "Bấm trực tiếp vào màn hình bên dưới để chuyển vị trí tai thỏ"));
    const wrap = el("div", "mon-wrap");
    mapRow.appendChild(wrap);
    p.appendChild(card(modeRow, mapRow));

    if (!mons.length) {
      wrap.style.height = "56px";
      wrap.appendChild(el("div", "row-d", "Không đọc được danh sách màn hình."));
      return;
    }

    const minX = Math.min(...mons.map((m) => m.x));
    const minY = Math.min(...mons.map((m) => m.y));
    const maxX = Math.max(...mons.map((m) => m.x + m.width));
    const maxY = Math.max(...mons.map((m) => m.y + m.height));
    const W = wrap.clientWidth || 420;
    const H = 165;
    const pad = 10;
    const k = Math.min((W - pad * 2) / (maxX - minX), (H - pad * 2) / (maxY - minY));
    const offX = (W - (maxX - minX) * k) / 2;
    const offY = (H - (maxY - minY) * k) / 2;

    mons.forEach((m, i) => {
      const isCur = isAll || m.current;
      const d = el("button", "mon" + (isCur ? " cur" : ""));
      d.style.left = offX + (m.x - minX) * k + 3 + "px";
      d.style.top = offY + (m.y - minY) * k + 3 + "px";
      d.style.width = m.width * k - 6 + "px";
      d.style.height = m.height * k - 6 + "px";
      d.innerHTML = `<b>${i + 1}</b><span>${m.width}×${m.height}${m.primary ? " · Chính" : ""}</span><span class="mon-status">${isCur ? (isAll ? "Đồng thời" : "Đang hiện") : "Bấm chọn"}</span>`;
      d.addEventListener("click", async () => {
        if (await applyMonitorChange(false, m)) {
          toast(`Đã chuyển sang Màn hình ${i + 1}`);
          renderPage();
        }
      });
      wrap.appendChild(d);
    });
  },

  windows_tools(p) {
    const { bar: wtBar, curTab: wtTab } = subTabBar("windows_tools", [
      ["taskbar", "Thanh tác vụ Windows"],
      ["deck", "Thanh ứng dụng"],
      ["rail", "Thanh menu trên cùng"],
      ["shortcuts", "Phím tắt & Góc nóng"]
    ]);
    p.appendChild(wtBar);

    const note = el("div", "caution-note", `${uxSvg("alert", 14)} <span>Khi bật <b>Ẩn thanh tác vụ Windows</b>, thanh tác vụ sẽ được khôi phục tự động nếu bạn tắt tùy chọn này, bấm Khôi phục bên dưới hoặc thoát ứng dụng.</span>`);
    const recRow = el("div", "row");
    recRow.appendChild(rowText("Khôi phục thanh tác vụ khẩn cấp", "Hiển thị lại thanh tác vụ Windows ngay lập tức nếu đang bị ẩn"));
    const tbDisabledNote = disabledReasonNote("Đang tắt ẩn thanh tác vụ. Bật lên để chọn giữa Tự ẩn khi rê chuột hoặc Ẩn hoàn toàn.");
    const glassDisabledNote = disabledReasonNote("Đang tắt Kính làm mờ thanh tác vụ. Bật công tắc phía trên để chỉnh màn hình, kiểu kính và độ đục.");
    let syncHideTaskbarControls = () => {};
    let syncGlassControls = () => {};

    const btnRec = el("button", "btn", `${uxSvg("shield", 13)}<span>Khôi phục thanh tác vụ ngay</span>`);
    btnRec.addEventListener("click", async () => {
      set("hideTaskbar", false);
      syncHideTaskbarControls();
      await invoke("set_taskbar_hidden", { hidden: false }).catch(() => {});
      toast("Đã khôi phục thanh tác vụ Windows!");
      renderPage();
    });
    recRow.appendChild(btnRec);

    let lastGlassStatus = null;
    let glassMonitors = [];
    let statusRefreshTimer = null;
    let glassApplySeq = 0;
    let glassApplyDebounceTimer = null;

    const glassWarnNote = el("div", "caution-note");
    glassWarnNote.hidden = true;

    const glassEnableRow = el("div", "row");
    const glassEnableText = rowText(
      "Bật Kính Taskbar",
      "Làm trong suốt hoặc kính mờ trực tiếp cho thanh Taskbar Windows gốc (tắt mặc định)"
    );
    const glassEnableSw = el("button", "sw" + (S.taskbarGlassEnabled ? " on" : ""));
    glassEnableSw.type = "button";
    glassEnableSw.title = S.taskbarGlassEnabled ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
    attachSwitchPress(glassEnableSw);
    glassEnableRow.append(glassEnableText, glassEnableSw);

    const previewWrap = el("div", "row col");
    const statusHeader = el("div", "tbg-status-row");
    const statusBadge = el("span", "tbg-status-badge", "Chưa áp dụng");
    statusBadge.dataset.state = "disabled";
    const statusDetail = el("span", "tbg-status-detail", "Đang dùng giao diện Taskbar Windows mặc định.");
    const btnQuickDisablePerf = el("button", "btn", "<span>Tắt Ưu tiên hiệu năng</span>");
    btnQuickDisablePerf.type = "button";
    btnQuickDisablePerf.hidden = true;
    statusHeader.append(statusBadge, statusDetail, btnQuickDisablePerf);

    const previewBox = el("div", "tbg-preview");
    const previewWall = el("div", "tbg-preview-wall");
    const previewBar = el("div", "tbg-preview-bar");
    previewBar.innerHTML =
      '<div class="tbg-pv-left"><span class="tbg-pv-dot"></span><span class="tbg-pv-pill"></span><span class="tbg-pv-pill"></span><span class="tbg-pv-pill"></span></div>' +
      '<div class="tbg-pv-right"><span class="tbg-pv-sys"></span><span class="tbg-pv-clk">12:00</span></div>';
    previewBox.append(previewWall, previewBar);
    previewWrap.append(statusHeader, previewBox);

    const monRow = el("div", "row col");
    monRow.appendChild(rowText("Màn hình áp dụng Kính Taskbar", "Chọn tất cả màn hình hoặc chỉ định từng màn hình kết nối"));
    const monChipsBox = el("div", "desktop-monitor-picker");
    monRow.appendChild(monChipsBox);

    const GLASS_MODES = [
      ["default", "Mặc định"],
      ["tinted", "Trong suốt có màu"],
      ["blur", "Kính mờ"],
      ["dark_glass", "Kính tối"]
    ];
    const modeRow = el("div", "row col");
    modeRow.appendChild(rowText("Kiểu kính Taskbar", "Hiệu ứng mờ yêu cầu bật Hiệu ứng trong suốt trên Windows và tắt chế độ Hiệu năng"));
    const modeSeg = el("div", "seg full tbg-mode-seg");
    const modeButtons = new Map();
    GLASS_MODES.forEach(([val, lbl]) => {
      const b = el("button", (S.taskbarGlassMode || "dark_glass") === val ? "on" : "", lbl);
      b.type = "button";
      b.dataset.modeVal = val;
      b.addEventListener("click", () => {
        if (b.disabled) return;
        set("taskbarGlassMode", val, { glassAppliedDirectly: true });
        if ((val === "blur" || val === "dark_glass") && S.taskbarGlassPerfMode) {
          set("taskbarGlassPerfMode", false, { glassAppliedDirectly: true });
          const perfSw = perfModeRow?.querySelector("button.sw");
          if (perfSw) {
            perfSw.classList.remove("on");
            perfSw.setAttribute("aria-checked", "false");
            perfSw.title = "Đang tắt — bấm để bật";
          }
          toast("Đã tự tắt Ưu tiên hiệu năng để bật Kính mờ Glassmorphism.");
        }
        modeButtons.forEach((btn, k) => btn.classList.toggle("on", k === val));
        updatePreviewVisual();
        applyTaskbarGlassDirect({ immediate: true });
      });
      modeButtons.set(val, b);
      modeSeg.appendChild(b);
    });
    modeRow.appendChild(modeSeg);

    const alphaRow = el("div", "row");
    alphaRow.appendChild(rowText("Độ đục nền Taskbar", "Điều chỉnh độ đậm màu phủ từ trong suốt hoàn toàn đến đục (0–100%)"));
    const alphaWrap = el("div", "slider-ctrl");
    const alphaInp = el("input", "glass-slider");
    alphaInp.type = "range";
    alphaInp.min = "0";
    alphaInp.max = "255";
    alphaInp.step = "1";
    const initAlpha = Math.max(0, Math.min(255, Math.round(Number(S.taskbarGlassAlpha ?? 155))));
    alphaInp.value = String(initAlpha);
    const alphaValEl = el("span", "slider-val", `${Math.round((initAlpha / 255) * 100)}%`);
    const syncAlphaSliderVar = (v) => {
      alphaInp.style.setProperty("--val", `${((v / 255) * 100).toFixed(1)}%`);
    };
    syncAlphaSliderVar(initAlpha);
    alphaInp.addEventListener("input", () => {
      const num = Math.max(0, Math.min(255, Math.round(Number(alphaInp.value) || 0)));
      alphaValEl.textContent = `${Math.round((num / 255) * 100)}%`;
      syncAlphaSliderVar(num);
      set("taskbarGlassAlpha", num, { glassAppliedDirectly: true });
      updatePreviewVisual();
      applyTaskbarGlassDirect({ immediate: false });
    });
    alphaWrap.append(alphaInp, alphaValEl);
    alphaRow.appendChild(alphaWrap);

    const manualColorRow = el("div", "row col");
    manualColorRow.appendChild(rowText("Màu Taskbar tự chọn", "Chọn màu RGB tùy chỉnh hoặc chọn nhanh từ bảng màu gợi ý"));
    const manualPickerBar = el("div", "tbg-color-bar");
    const colorInput = document.createElement("input");
    colorInput.type = "color";
    colorInput.className = "tbg-color-input";
    colorInput.setAttribute("aria-label", "Chọn màu Kính Taskbar");
    const curManualHex = /^#[0-9a-fA-F]{6}$/.test(String(S.taskbarGlassColor || "")) ? String(S.taskbarGlassColor).toLowerCase() : "#0b101a";
    colorInput.value = curManualHex;
    const colorHexLbl = el("span", "tbg-color-hex", curManualHex.toUpperCase());
    const presetSwatchHexes = ["#0b101a", "#141b2d", "#0a84ff", "#6366f1", "#10b981", "#ec4899", "#f59e0b", "#f4f6fb"];
    const swatchRow = el("div", "tbg-swatches");
    const swatchBtns = [];
    const syncSwatchActive = (hex) => {
      swatchBtns.forEach((sb) => sb.classList.toggle("active", sb.dataset.hex === hex));
    };
    colorInput.addEventListener("input", () => {
      const hx = String(colorInput.value || "#0b101a").toLowerCase();
      colorHexLbl.textContent = hx.toUpperCase();
      syncSwatchActive(hx);
      set("taskbarGlassColor", hx, { glassAppliedDirectly: true });
      updatePreviewVisual();
      applyTaskbarGlassDirect({ immediate: false });
    });
    presetSwatchHexes.forEach((hx) => {
      const sb = el("button", "tbg-swatch" + (curManualHex === hx ? " active" : ""));
      sb.type = "button";
      sb.dataset.hex = hx;
      sb.title = hx.toUpperCase();
      sb.style.background = hx;
      sb.addEventListener("click", () => {
        colorInput.value = hx;
        colorHexLbl.textContent = hx.toUpperCase();
        syncSwatchActive(hx);
        set("taskbarGlassColor", hx, { glassAppliedDirectly: true });
        updatePreviewVisual();
        applyTaskbarGlassDirect({ immediate: true });
      });
      swatchBtns.push(sb);
      swatchRow.appendChild(sb);
    });
    manualPickerBar.append(colorInput, colorHexLbl, swatchRow);
    manualColorRow.appendChild(manualPickerBar);
    manualColorRow.hidden = (S.taskbarGlassColorSource || "theme") !== "manual";

    const colorSourceRow = segBlockRow(
      "taskbarGlassColorSource",
      "Nguồn màu Taskbar",
      "Tự đồng bộ màu nền theo chủ đề sáng/tối & màu nhấn Nimovay hoặc tự chọn màu riêng",
      [
        ["theme", "Theo chủ đề Nimovay"],
        ["manual", "Tự chọn màu"]
      ],
      (val) => {
        manualColorRow.hidden = val !== "manual";
        updatePreviewVisual();
        applyTaskbarGlassDirect({ immediate: true });
      },
      false,
      { glassAppliedDirectly: true }
    );

    const smartMaxRow = toggleRow("taskbarGlassSmartMax", "Tăng độ đục khi cửa sổ phóng to", "Tự động tăng độ đục Taskbar khi có cửa sổ maximized để dễ đọc chữ", {
      commitExtra: { glassAppliedDirectly: true },
      after: () => applyTaskbarGlassDirect({ immediate: true })
    });
    const pauseFsRow = toggleRow("taskbarGlassPauseFs", "Tạm dừng khi toàn màn hình / ẩn taskbar", "Nhả hiệu ứng tức thì khi chơi game hoặc xem phim toàn màn hình", {
      commitExtra: { glassAppliedDirectly: true },
      after: () => applyTaskbarGlassDirect({ immediate: true })
    });
    const perfModeRow = toggleRow("taskbarGlassPerfMode", "Ưu tiên hiệu năng (dùng màu trong nhẹ thay kính mờ)", "Giảm tải GPU DWM bằng lớp phủ trong suốt nhẹ thay vì blur", {
      commitExtra: { glassAppliedDirectly: true },
      after: () => {
        updatePreviewVisual();
        applyTaskbarGlassDirect({ immediate: true });
      }
    });
    const hideBorderRow = toggleRow("taskbarGlassHideBorder", "Ẩn đường viền trên Taskbar", "Loại bỏ viền mỏng phía trên thanh Taskbar Windows", {
      commitExtra: { glassAppliedDirectly: true },
      after: () => {
        updatePreviewVisual();
        applyTaskbarGlassDirect({ immediate: true });
      }
    });

    const restoreGlassRow = el("div", "row");
    restoreGlassRow.appendChild(rowText("Khôi phục Taskbar Windows", "Tắt hiệu ứng Kính Taskbar và trả thanh Taskbar Windows về nguyên bản"));
    const btnRestoreGlass = el("button", "btn", `${uxSvg("shield", 13)}<span>Khôi phục Taskbar Windows</span>`);
    btnRestoreGlass.type = "button";
    btnRestoreGlass.addEventListener("click", async () => {
      clearTimeout(glassApplyDebounceTimer);
      glassApplyDebounceTimer = null;
      const seq = ++glassApplySeq;
      const st = await invoke("restore_taskbar_glass").catch(() => null);
      S.taskbarGlassEnabled = false;
      commit("taskbarGlassEnabled", { glassAppliedDirectly: true });
      glassEnableSw.classList.remove("on");
      glassEnableSw.title = "Đang tắt — bấm để bật";
      syncGlassControls();
      if (seq === glassApplySeq && p.isConnected) {
        applyGlassStatus(st || { state: "disabled", reason: "disabled", supportedModes: ["default", "tinted", "blur", "dark_glass"], system: {} });
        updatePreviewVisual();
      }
      toast("Đã khôi phục Taskbar Windows!");
    });
    restoreGlassRow.appendChild(btnRestoreGlass);

    function previewThemeRgb() {
      const light = document.documentElement.dataset.themeMode === "light";
      const accMap = {
        blue: [10, 132, 255], indigo: [99, 102, 241], purple: [168, 85, 247], pink: [236, 72, 153],
        red: [239, 68, 68], orange: [249, 115, 22], amber: [245, 158, 11], green: [16, 185, 129],
        teal: [20, 184, 166], cyan: [6, 182, 212], slate: [100, 116, 139]
      };
      const base = light ? [244, 246, 251] : [11, 16, 26];
      const acc = accMap[S.accentColor] || [56, 189, 248];
      const mix = light ? 0.14 : 0.18;
      return [
        Math.round(base[0] * (1 - mix) + acc[0] * mix),
        Math.round(base[1] * (1 - mix) + acc[1] * mix),
        Math.round(base[2] * (1 - mix) + acc[2] * mix)
      ];
    }

    function rgbToHex(rgb) {
      const toHex = (n) => Math.max(0, Math.min(255, Math.round(Number(n) || 0))).toString(16).padStart(2, "0");
      return `#${toHex(rgb?.[0] ?? 11)}${toHex(rgb?.[1] ?? 16)}${toHex(rgb?.[2] ?? 26)}`;
    }

    function buildTaskbarGlassConfigFromS() {
      const rawColor = String(S.taskbarGlassColor || "#0b101a").trim();
      const color = /^#[0-9a-fA-F]{6}$/.test(rawColor) ? rawColor.toLowerCase() : "#0b101a";
      const allowedModes = new Set(["default", "tinted", "blur", "dark_glass"]);
      const mode = allowedModes.has(S.taskbarGlassMode) ? S.taskbarGlassMode : "dark_glass";
      const alpha = Math.max(0, Math.min(255, Math.round(Number(S.taskbarGlassAlpha ?? 155))));
      const maximizedAlpha = Math.max(0, Math.min(255, Math.round(Number(S.taskbarGlassMaxAlpha ?? 168))));
      const colorSource = S.taskbarGlassColorSource === "manual" ? "manual" : "theme";
      const monitorIds = Array.isArray(S.taskbarGlassMonitors)
        ? S.taskbarGlassMonitors.map((x) => String(x || "").trim()).filter(Boolean)
        : [];
      return {
        enabled: !!S.taskbarGlassEnabled,
        mode,
        color,
        alpha,
        colorSource,
        themeColor: rgbToHex(previewThemeRgb()),
        applyAllMonitors: S.taskbarGlassApplyAll !== false,
        monitorIds,
        smartMaximized: !!S.taskbarGlassSmartMax,
        maximizedAlpha,
        pauseFullscreen: S.taskbarGlassPauseFs !== false,
        performanceMode: !!S.taskbarGlassPerfMode,
        hideBorder: !!S.taskbarGlassHideBorder
      };
    }

    async function applyTaskbarGlassDirect({ immediate = true, forceDisable = false } = {}) {
      if (!immediate) {
        clearTimeout(glassApplyDebounceTimer);
        return new Promise((resolve) => {
          glassApplyDebounceTimer = setTimeout(() => {
            glassApplyDebounceTimer = null;
            applyTaskbarGlassDirect({ immediate: true, forceDisable }).then(resolve);
          }, 60);
        });
      }
      clearTimeout(glassApplyDebounceTimer);
      glassApplyDebounceTimer = null;
      const seq = ++glassApplySeq;
      try {
        const st = (forceDisable || !S.taskbarGlassEnabled)
          ? await invoke("restore_taskbar_glass")
          : await invoke("configure_taskbar_glass", { config: buildTaskbarGlassConfigFromS() });
        if (seq === glassApplySeq && p.isConnected && st && typeof st === "object") {
          applyGlassStatus(st);
        }
        return st;
      } catch (err) {
        if (seq === glassApplySeq && p.isConnected) {
          toast(`Không thể cập nhật Kính Taskbar: ${String(err)}`, "err");
          refreshGlassHardwareState();
        }
        return null;
      }
    }

    btnQuickDisablePerf.addEventListener("click", async () => {
      if (!S.taskbarGlassPerfMode) return;
      set("taskbarGlassPerfMode", false, { glassAppliedDirectly: true });
      const perfSw = perfModeRow?.querySelector("button.sw");
      if (perfSw) {
        perfSw.classList.remove("on");
        perfSw.setAttribute("aria-checked", "false");
        perfSw.title = "Đang tắt — bấm để bật";
      }
      updatePreviewVisual();
      await applyTaskbarGlassDirect({ immediate: true });
      toast("Đã tắt Ưu tiên hiệu năng để bật lại Kính mờ Glassmorphism.");
    });

    function hexToRgb(hex) {
      const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(String(hex || ""));
      return m ? [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)] : [11, 16, 26];
    }

    const isCompleteTaskbarHide = () => !!S.hideTaskbar && ["complete", "complete_no_autohide"].includes(S.hideTaskbarMode || "autohide");

    function updatePreviewVisual() {
      const enabled = !!S.taskbarGlassEnabled && !isCompleteTaskbarHide();
      const mode = S.taskbarGlassMode || "dark_glass";
      const rgb = (S.taskbarGlassColorSource || "theme") === "manual"
        ? hexToRgb(S.taskbarGlassColor || "#0b101a")
        : previewThemeRgb();
      const rawA = Math.max(0, Math.min(255, Number(S.taskbarGlassAlpha ?? 155))) / 255;
      let bgCss = "rgba(18, 22, 32, 0.72)";
      let blurCss = "blur(0px)";
      if (enabled) {
        if (mode === "default") {
          bgCss = "rgba(24, 28, 38, 0.85)";
        } else if (mode === "tinted" || S.taskbarGlassPerfMode) {
          bgCss = `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${rawA.toFixed(2)})`;
        } else if (mode === "blur") {
          bgCss = `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${Math.max(0.22, rawA * 0.72).toFixed(2)})`;
          blurCss = "blur(10px)";
        } else {
          bgCss = `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${Math.max(0.45, rawA * 0.9).toFixed(2)})`;
          blurCss = "blur(14px)";
        }
      }
      previewBar.style.setProperty("--tbg-bar-bg", bgCss);
      previewBar.style.setProperty("--tbg-bar-blur", blurCss);
      previewBar.classList.toggle("no-border", !!S.taskbarGlassHideBorder && enabled);
      previewBar.classList.toggle("is-disabled", !enabled);
    }

    function renderGlassMonitors() {
      monChipsBox.innerHTML = "";
      const allOn = S.taskbarGlassApplyAll !== false;
      const allBtn = el("button", allOn ? "btn primary" : "btn", `<span>Tất cả màn hình${glassMonitors.length ? ` (${glassMonitors.length})` : ""}</span>`);
      allBtn.type = "button";
      allBtn.setAttribute("aria-pressed", String(allOn));
      allBtn.addEventListener("click", () => {
        set("taskbarGlassApplyAll", true, { glassAppliedDirectly: true });
        renderGlassMonitors();
        applyTaskbarGlassDirect({ immediate: true });
      });
      monChipsBox.appendChild(allBtn);

      const selectedSet = new Set(Array.isArray(S.taskbarGlassMonitors) ? S.taskbarGlassMonitors : []);
      glassMonitors.forEach((m, i) => {
        const mid = (typeof m.id === "string" && m.id.trim()) ? m.id.trim() : `IDX:${i}`;
        const isSelected = !allOn && selectedSet.has(mid);
        const idx = Number.isInteger(m.index) ? m.index : i;
        const dims = (m.width && m.height) ? ` ${m.width}x${m.height}` : "";
        const tag = m.primary ? " · Chính" : "";
        const chip = el("button", isSelected ? "btn primary" : "btn", `<span>Màn ${idx + 1}${tag}${dims}</span>`);
        chip.type = "button";
        chip.title = mid;
        chip.setAttribute("aria-pressed", String(isSelected));
        chip.addEventListener("click", () => {
          let next = new Set(Array.isArray(S.taskbarGlassMonitors) ? S.taskbarGlassMonitors : []);
          if (S.taskbarGlassApplyAll !== false) {
            next = new Set([mid]);
            S.taskbarGlassApplyAll = false;
            S.taskbarGlassMonitors = Array.from(next);
            commit("taskbarGlassApplyAll", { glassAppliedDirectly: true });
          } else {
            if (next.has(mid)) next.delete(mid);
            else next.add(mid);
            if (next.size === 0) {
              S.taskbarGlassApplyAll = true;
              S.taskbarGlassMonitors = [];
              commit("taskbarGlassApplyAll", { glassAppliedDirectly: true });
            } else {
              S.taskbarGlassMonitors = Array.from(next);
              commit("taskbarGlassMonitors", { glassAppliedDirectly: true });
            }
          }
          renderGlassMonitors();
          applyTaskbarGlassDirect({ immediate: true });
        });
        monChipsBox.appendChild(chip);
      });
    }

    function formatGlassStatus(st) {
      const state = String(st?.state || "disabled");
      const reason = String(st?.reason || "");
      const sys = st?.system || {};
      if (isCompleteTaskbarHide()) {
        return {
          badge: "Tạm dừng",
          tone: "paused",
          detail: "Đang bật Ẩn hoàn toàn Taskbar Windows — chuyển sang Tự ẩn hoặc tắt để dùng Kính Taskbar.",
          warn: "Đang bật Ẩn hoàn toàn Taskbar Windows gốc: Kính Taskbar được khóa tạm để tránh xung đột.",
          hardBlocked: true
        };
      }
      if (state === "conflict" || sys.conflict) {
        const cname = sys.conflictName || "Ứng dụng tùy biến Taskbar khác";
        return {
          badge: `Xung đột: ${cname}`,
          tone: "conflict",
          detail: `Xung đột: Đang nhường quyền cho ${cname} để tránh nháy thanh Taskbar.`,
          warn: `Phát hiện ${cname} đang chạy. Hãy tắt ứng dụng đó trước khi bật Kính Taskbar.`,
          hardBlocked: true
        };
      }
      if (state === "unsupported" || state === "error") {
        const rs = st?.error || reason || "Môi trường chưa sẵn sàng";
        return {
          badge: "Không hỗ trợ",
          tone: "unsupported",
          detail: `Chưa áp dụng / Không hỗ trợ: ${rs}`,
          warn: `Chưa áp dụng / Không hỗ trợ: ${rs}`,
          hardBlocked: state === "unsupported"
        };
      }
      if (state === "degraded") {
        let detail = "Suy giảm: Đang dùng màu trong nhẹ thay cho kính mờ.";
        if (reason === "transparency_disabled" || sys.transparencyEnabled === false) {
          detail = "Suy giảm: Windows đang tắt hiệu ứng trong suốt (Personalization > Transparency effects).";
        } else if (reason === "power_saver" || sys.powerSaver) {
          detail = "Suy giảm: Windows đang bật Tiết kiệm pin (tạm hạ xuống màu trong nhẹ).";
        } else if (reason === "performance_mode") {
          detail = "Đang bật Ưu tiên hiệu năng (tắt kính mờ) — tắt mục này hoặc chọn Kính mờ / Kính tối để bật lại Glassmorphism.";
        }
        return { badge: "Suy giảm", tone: "degraded", detail, warn: "", hardBlocked: false };
      }
      if (state === "paused") {
        let detail = "Tạm dừng.";
        if (reason === "fullscreen") detail = "Tạm dừng: Đang có ứng dụng toàn màn hình.";
        else if (reason === "hide_taskbar") detail = "Tạm dừng: Đang bật Ẩn Taskbar Windows.";
        else if (reason === "no_monitors_selected") detail = "Tạm dừng: Chưa chọn màn hình nào.";
        else if (reason === "explorer_restart_guard") detail = "Tạm dừng: Tạm ngưng an toàn do Explorer vừa khởi động lại liên tiếp.";
        return { badge: "Tạm dừng", tone: "paused", detail, warn: "", hardBlocked: false };
      }
      if (state === "active") {
        const modeMap = { default: "Mặc định", tinted: "Trong suốt có màu", blur: "Kính mờ", dark_glass: "Kính tối" };
        const effLabel = modeMap[st?.effectiveMode] || st?.effectiveMode || "Kính tối";
        const autoHideNote = sys.autoHide ? " · Tương thích Tự ẩn của Windows" : "";
        return {
          badge: "Đang áp dụng",
          tone: "active",
          detail: `Đang áp dụng: ${effLabel} (${st?.backend === "xaml_tap" ? "Hệ thống hiện đại" : "Cổ điển"})${autoHideNote}.`,
          warn: "",
          hardBlocked: false
        };
      }
      return {
        badge: "Chưa áp dụng",
        tone: "disabled",
        detail: "Chưa áp dụng: Đang giữ thanh Taskbar Windows mặc định.",
        warn: "",
        hardBlocked: false
      };
    }

    function applyGlassStatus(st) {
      lastGlassStatus = st;
      const info = formatGlassStatus(st);
      statusBadge.textContent = info.badge;
      statusBadge.dataset.state = info.tone;
      statusDetail.textContent = info.detail;
      btnQuickDisablePerf.hidden =
        isCompleteTaskbarHide() ||
        !(st?.state === "degraded" && st?.reason === "performance_mode" && S.taskbarGlassPerfMode);

      if (info.warn) {
        glassWarnNote.innerHTML = `${uxSvg("alert", 14)} <span></span>`;
        const spanEl = glassWarnNote.querySelector("span");
        if (spanEl) spanEl.textContent = info.warn;
        glassWarnNote.hidden = false;
      } else {
        glassWarnNote.hidden = true;
      }

      const blockEnable = isCompleteTaskbarHide() || (info.hardBlocked && !S.taskbarGlassEnabled);
      glassEnableSw.disabled = blockEnable;
      glassEnableRow.classList.toggle("disabled", blockEnable);
      glassEnableSw.classList.toggle("on", !!S.taskbarGlassEnabled);
      glassEnableSw.title = S.taskbarGlassEnabled ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";

      const supportedSet = Array.isArray(st?.supportedModes)
        ? new Set(st.supportedModes)
        : new Set(["default", "tinted", "blur", "dark_glass"]);
      const sys = st?.system && typeof st.system === "object" ? st.system : null;
      const sysBlocksBlur =
        sys?.transparencyEnabled === false ||
        sys?.powerSaver === true ||
        (!sys && !supportedSet.has("blur") && !supportedSet.has("dark_glass"));
      modeButtons.forEach((btn, modeKey) => {
        const isBlurMode = modeKey === "blur" || modeKey === "dark_glass";
        const ok = isBlurMode ? !sysBlocksBlur : supportedSet.has(modeKey);
        btn.disabled = !ok;
        btn.classList.toggle("is-unsupported", !ok);
        btn.title = ok ? "" : "Không khả dụng khi Windows tắt Hiệu ứng trong suốt hoặc đang bật Tiết kiệm pin";
      });
    }

    glassEnableSw.addEventListener("click", async () => {
      if (glassEnableSw.disabled) return;
      if (isCompleteTaskbarHide()) {
        toast("Hãy chuyển sang kiểu Tự ẩn hoặc tắt Ẩn Taskbar trước khi bật Kính Taskbar.");
        return;
      }
      const next = !S.taskbarGlassEnabled;
      glassEnableSw.disabled = true;
      try {
        set("taskbarGlassEnabled", next, { glassAppliedDirectly: true });
        glassEnableSw.classList.toggle("on", next);
        glassEnableSw.title = next ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
        syncGlassControls();
        updatePreviewVisual();
        await applyTaskbarGlassDirect({ immediate: true, forceDisable: !next });
      } finally {
        if (p.isConnected) {
          const blockEnable = isCompleteTaskbarHide() || (formatGlassStatus(lastGlassStatus).hardBlocked && !S.taskbarGlassEnabled);
          glassEnableSw.disabled = blockEnable;
        }
      }
    });

    async function refreshGlassHardwareState() {
      if (!p.isConnected) return;
      const [stRes, monRes] = await Promise.all([
        invoke("get_taskbar_glass_status").catch(() => null),
        invoke("list_monitors").catch(() => null)
      ]);
      if (!p.isConnected) return;
      if (monRes && Array.isArray(monRes.monitors)) {
        glassMonitors = monRes.monitors;
        renderGlassMonitors();
      }
      if (stRes && typeof stRes === "object") {
        applyGlassStatus(stRes);
      }
    }

    function scheduleGlassStatusRefresh(delayMs = 180) {
      clearTimeout(statusRefreshTimer);
      statusRefreshTimer = setTimeout(() => {
        if (p.isConnected) refreshGlassHardwareState();
      }, delayMs);
    }

    const tbHideStatusBox = el("div", "tb-hide-status");
    tbHideStatusBox.hidden = true;

    function applyTaskbarHideStatus(st) {
      if (!st || (!st.active && st.status !== "conflict" && st.status !== "error" && st.status !== "waiting")) {
        tbHideStatusBox.hidden = true;
        tbHideStatusBox.replaceChildren();
        return;
      }
      tbHideStatusBox.hidden = false;
      tbHideStatusBox.dataset.tbHideState = String(st.status || "inactive");
      const statusCls = st.status === "conflict"
        ? "is-conflict"
        : st.status === "waiting"
          ? "is-warn"
          : st.status === "error"
            ? "is-err"
            : "is-ok";
      tbHideStatusBox.className = `tb-hide-status ${statusCls}`;

      const row = el("div", "tb-hide-status-row");
      row.insertAdjacentHTML("beforeend", uxSvg(st.status === "hidden" ? "check" : "alert", 14));
      const body = el("div", "tb-hide-status-body");
      const title = document.createElement("strong");
      const detail = document.createElement("div");

      const makeBtn = (label, cls, handler) => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = cls;
        b.textContent = label;
        b.addEventListener("click", handler);
        return b;
      };
      const openWinTaskbarBtn = () => makeBtn("Mở cài đặt Taskbar Windows", "btn", async () => {
        await invoke("run_system_action", { action: "ms-settings:taskbar" }).catch(() => {});
      });

      let extraNodes = [];
      let actionBtns = [];

      if (st.status === "conflict") {
        const who = st.conflict?.process_name || st.conflict?.class_name || "ứng dụng dock khác";
        const edge = st.conflict?.edge_name || "cạnh màn hình";
        title.textContent = `Xung đột tự ẩn với ${who} (${edge})`;
        detail.textContent = String(st.message || "Nimovay đã dừng ẩn Taskbar để tránh hộp thoại cảnh báo của Windows.");
        if (S.hideTaskbar) {
          S.hideTaskbar = false;
          const sw = hideTaskbarRow.querySelector("button.sw");
          if (sw) sw.classList.remove("on");
          syncHideTaskbarControls();
          applyGlassStatus(lastGlassStatus);
          scheduleGlassStatusRefresh(160);
        }
        actionBtns = [
          makeBtn("Thử lại", "btn", async () => {
            set("hideTaskbar", true);
            const ok = await invoke("set_taskbar_hidden", { hidden: true, mode: S.hideTaskbarMode || "autohide" }).catch(() => false);
            if (!ok) await refreshTaskbarHideStatus();
          }),
          makeBtn("Khôi phục Taskbar", "btn ghost", async () => {
            set("hideTaskbar", false);
            await invoke("set_taskbar_hidden", { hidden: false }).catch(() => {});
            await refreshTaskbarHideStatus();
            toast("Đã khôi phục thanh Taskbar Windows!");
          })
        ];
      } else if (st.status === "waiting") {
        title.textContent = "Đang chờ Windows khôi phục Tự ẩn Taskbar";
        detail.textContent = String(st.message || "Nimovay giữ hiệu ứng kính và không ép bật lại Tự ẩn để tránh xung đột.")
          + (st.secondary_count > 0
            ? " Nếu vừa tắt/mở màn hình rời, hãy tắt \"Show my taskbar on all displays\" trong Cài đặt Windows để tránh Windows tự tắt Auto-Hide."
            : "");
        actionBtns = [
          openWinTaskbarBtn(),
          makeBtn("Thử bật lại", "btn ghost", async () => {
            set("hideTaskbar", true);
            const ok = await invoke("set_taskbar_hidden", { hidden: true, mode: S.hideTaskbarMode || "autohide" }).catch(() => false);
            if (!ok) await refreshTaskbarHideStatus();
          }),
          makeBtn("Tắt ẩn Taskbar", "btn ghost", async () => {
            set("hideTaskbar", false);
            syncHideTaskbarControls();
            applyGlassStatus(lastGlassStatus);
            updatePreviewVisual();
            await invoke("set_taskbar_hidden", { hidden: false }).catch(() => {});
            await refreshTaskbarHideStatus();
          })
        ];
      } else if (st.status === "error") {
        title.textContent = "Không thể cập nhật trạng thái ẩn Taskbar";
        detail.textContent = String(st.message || "Vui lòng thử lại hoặc bấm Khôi phục Taskbar ngay.");
      } else {
        const mode = String(st.mode || S.hideTaskbarMode || "autohide");
        if (mode === "complete_no_autohide") {
          title.textContent = "Đang ẩn hoàn toàn Taskbar (an toàn đa màn)";
          detail.textContent = st.secondary_count > 0
            ? `Đang ẩn cửa sổ Taskbar trên màn chính và ${st.secondary_count} thanh màn hình phụ mà không bật Tự ẩn Windows (tránh lỗi tắt màn hình; cửa sổ phóng to giữ chừa 48 px đáy màn hình).`
            : "Đang ẩn cửa sổ Taskbar mà không bật Tự ẩn Windows (tránh lỗi hộp thoại tắt màn hình; cửa sổ phóng to giữ chừa 48 px đáy màn hình).";
        } else if (mode === "complete") {
          title.textContent = st.changed_autohide
            ? "Đang ẩn hoàn toàn thanh Taskbar Windows gốc"
            : "Đang ẩn hoàn toàn Taskbar (giữ nguyên cờ tự ẩn sẵn có)";
          detail.textContent = st.secondary_count > 0
            ? `Đang áp dụng ẩn hẳn cho màn hình chính và ${st.secondary_count} thanh màn hình phụ (lia chuột xuống sẽ không mở).`
            : "Đang ẩn hẳn để dùng Deck; tự động khôi phục nguyên trạng khi tắt hoặc thoát Nimovay.";
        } else {
          title.textContent = st.changed_autohide
            ? "Đang bật Tự ẩn Taskbar Windows (lia chuột xuống để mở lên)"
            : "Đang giữ Tự ẩn Taskbar sẵn có của Windows (lia chuột xuống để mở lên)";
          detail.textContent = st.secondary_count > 0
            ? `Áp dụng cho màn hình chính và ${st.secondary_count} thanh màn hình phụ · tương thích Kính Taskbar.`
            : "Tương thích Kính Taskbar · tự động khôi phục nguyên trạng khi tắt hoặc thoát Nimovay.";
        }
        if (st.secondary_count > 0 && mode !== "complete_no_autohide") {
          const mmWarn = el("div", "tb-hide-mm-warn");
          mmWarn.textContent = "Cảnh báo đa màn hình: Windows đang hiển thị Taskbar trên nhiều màn hình. Khi tắt màn hình rời, Windows 11 có thể hiện hộp thoại \"A toolbar is already hidden\" và tắt Auto-Hide. Hãy bỏ tích \"Show my taskbar on all displays\" trong Cài đặt Taskbar Windows hoặc chuyển sang chế độ \"Ẩn hoàn toàn · an toàn đa màn\".";
          extraNodes.push(mmWarn);
          actionBtns.push(openWinTaskbarBtn());
        }
      }

      body.append(title, detail);
      row.appendChild(body);
      tbHideStatusBox.replaceChildren(row, ...extraNodes);

      if (actionBtns.length > 0) {
        const acts = el("div", "tb-hide-actions");
        acts.append(...actionBtns);
        tbHideStatusBox.appendChild(acts);
      }
    }

    async function refreshTaskbarHideStatus() {
      const st = await invoke("get_taskbar_hide_status").catch(() => null);
      if (p.isConnected) applyTaskbarHideStatus(st);
    }

    if (typeof window.__nimovayTbHideUnlisten === "function") {
      try { window.__nimovayTbHideUnlisten(); } catch {}
      window.__nimovayTbHideUnlisten = null;
    }
    listen("island-taskbar-hide-status", (ev) => {
      if (!p.isConnected) return;
      applyTaskbarHideStatus(ev?.payload || null);
    }).then((unlisten) => {
      window.__nimovayTbHideUnlisten = unlisten;
    }).catch(() => {});

    const hideTaskbarRow = toggleRow("hideTaskbar", "Ẩn thanh Taskbar Windows gốc", "Tự ẩn Windows (lia chuột xuống để mở lên + dùng được Kính Taskbar) hoặc ẩn hoàn toàn khi dùng Deck làm thanh chính", {
      commitExtra: { glassAppliedDirectly: true },
      verifyBackend: async (v) => {
        const ok = await invoke("set_taskbar_hidden", { hidden: !!v, mode: S.hideTaskbarMode || "autohide" }).catch(() => false);
        const st = await invoke("get_taskbar_hide_status").catch(() => null);
        if (p.isConnected && st) applyTaskbarHideStatus(st);
        if (v && st?.status === "conflict") return false;
        if (v && !ok && st?.status !== "waiting") return false;
        return true;
      },
      after: async () => {
        syncHideTaskbarControls();
        applyGlassStatus(lastGlassStatus);
        updatePreviewVisual();
        if (S.taskbarGlassEnabled) {
          await applyTaskbarGlassDirect({ immediate: true });
        } else {
          scheduleGlassStatusRefresh(120);
        }
        if (p.isConnected) await refreshTaskbarHideStatus();
      }
    });

    const hideTaskbarModeRow = segBlockRow(
      "hideTaskbarMode",
      "Kiểu ẩn Taskbar Windows",
      "Tự ẩn: lia chuột mở lên và dùng được Kính Taskbar. Ẩn hoàn toàn: khóa hẳn Taskbar để dùng Deck. An toàn đa màn: chỉ ẩn cửa sổ Taskbar mà không bật Tự ẩn Windows (tránh lỗi tắt màn hình rời, cửa sổ phóng to chừa 48 px đáy màn hình).",
      [
        ["autohide", "Tự ẩn · lia chuột mở lên"],
        ["complete", "Ẩn hoàn toàn (dùng Deck)"],
        ["complete_no_autohide", "Ẩn hoàn toàn · an toàn đa màn"]
      ],
      async (nextMode) => {
        applyGlassStatus(lastGlassStatus);
        updatePreviewVisual();
        if (S.hideTaskbar) {
          await invoke("set_taskbar_hidden", { hidden: true, mode: nextMode }).catch(() => {});
          if (p.isConnected) await refreshTaskbarHideStatus();
        }
        if (S.taskbarGlassEnabled) {
          await applyTaskbarGlassDirect({ immediate: true });
        } else {
          scheduleGlassStatusRefresh(120);
        }
      },
      false,
      { glassAppliedDirectly: true }
    );

    if (wtTab === "taskbar") {
      renderGlassMonitors();
      applyGlassStatus(null);
      updatePreviewVisual();
      requestAnimationFrame(() => {
        if (p.isConnected) {
          refreshGlassHardwareState();
          refreshTaskbarHideStatus();
        }
      });

      syncGlassControls = () => {
        const enabled = !!S.taskbarGlassEnabled;
        glassDisabledNote.hidden = enabled;
        [monRow, modeRow, alphaRow, colorSourceRow, manualColorRow, smartMaxRow, pauseFsRow, perfModeRow, hideBorderRow].forEach((r) => {
          setRowDisabled(r, !enabled);
        });
      };
      syncHideTaskbarControls = () => {
        const enabled = !!S.hideTaskbar;
        tbDisabledNote.hidden = enabled;
        setRowDisabled(hideTaskbarModeRow, !enabled);
      };
      syncGlassControls();
      syncHideTaskbarControls();

      const glassAdv = advancedGroup(
        "Tùy chọn nâng cao (màu riêng, phóng to & hiệu năng)",
        colorSourceRow,
        manualColorRow,
        smartMaxRow,
        pauseFsRow,
        perfModeRow,
        hideBorderRow,
        restoreGlassRow
      );

      const windowsColorRow = el("div", "row col");
      windowsColorRow.dataset.settingKey = "windowsDarkMode";
      windowsColorRow.appendChild(rowText("Màu biểu tượng thanh tác vụ Windows", "Đổi chế độ màu Windows: Sáng cho biểu tượng tối; Tối cho biểu tượng sáng. Thay đổi này áp dụng chung cho Windows."));
      const windowsColorActions = el("div", "windows-color-actions");
      for (const [dark, label] of [[false, "Sáng · biểu tượng tối"], [true, "Tối · biểu tượng sáng"]]) {
        const button = el("button", "btn", `<span>${label}</span>`);
        button.type = "button";
        button.addEventListener("click", async () => {
          const buttons = [...windowsColorActions.querySelectorAll("button")];
          buttons.forEach(b => b.disabled = true);
          try {
            await invoke("set_windows_dark_mode", {dark});
            buttons.forEach(b => b.setAttribute("aria-pressed", String(b === button)));
            toast("Đã đổi chế độ màu Windows. Một số ứng dụng cần mở lại để cập nhật.");
          } catch (_) { toast("Không đổi được màu Windows. Hãy thử trong Cài đặt Windows → Cá nhân hóa → Màu sắc."); }
          finally { buttons.forEach(b => b.disabled = false); }
        });
        windowsColorActions.appendChild(button);
      }
      windowsColorRow.appendChild(windowsColorActions);

      const tbCard = card(hideTaskbarRow, tbDisabledNote, hideTaskbarModeRow, tbHideStatusBox, note, recRow);

      const glassCard = card(
        glassEnableRow,
        glassWarnNote,
        glassDisabledNote,
        previewWrap,
        monRow,
        modeRow,
        alphaRow,
        glassAdv
      );

      p.append(
        sectionLabel("Ẩn hoặc tự ẩn thanh tác vụ Windows"),
        tbCard,
        sectionLabel("Kính trong suốt & mờ cho thanh tác vụ"),
        glassCard,
        sectionLabel("Màu sắc biểu tượng hệ thống Windows"),
        card(windowsColorRow)
      );
    } else if (wtTab === "deck") {
      const deckDisabled = !S.enableDeck;
      const monOpts = [["primary", "Màn hình chính"]];
      if (S.deckMonitorScope && S.deckMonitorScope !== "primary") {
        monOpts.push([S.deckMonitorScope, S.deckMonitorScope]);
      }
      const monRow = selectRow(
        "deckMonitorScope",
        "Hiển thị trên màn hình",
        "Chọn màn hình hiển thị Thanh ứng dụng nổi của Nimovay",
        monOpts,
        {
          disabled: deckDisabled
        }
      );
      getMonitorsCached(false).then((res) => {
        const mons = Array.isArray(res) ? res : (res?.monitors || []);
        const sel = monRow.querySelector("select");
        if (!sel || mons.length === 0) return;
        const cur = S.deckMonitorScope || "primary";
        sel.innerHTML = "";
        const defOpt = el("option", "", "Màn hình chính");
        defOpt.value = "primary";
        sel.appendChild(defOpt);
        mons.forEach((m) => {
          const mid = m.id || "";
          if (!mid) return;
          const opt = el("option", "");
          opt.textContent = `${m.name || mid} (${m.width}×${m.height})${m.primary ? " · Chính" : ""}`;
          opt.value = mid;
          sel.appendChild(opt);
        });
        if (cur !== "primary" && !mons.some((m) => m.id === cur)) {
          const fallbackOpt = el("option", "");
          fallbackOpt.textContent = cur;
          fallbackOpt.value = cur;
          sel.appendChild(fallbackOpt);
        }
        sel.value = cur;
      }).catch(() => {});

      const deckItems = [
        segBlockRow("deckBehavior", "Cách hiện thanh ứng dụng", "Tự ẩn thông minh sẽ ẩn xuống khi không dùng và hiện ra khi đưa chuột xuống cạnh đáy màn hình", [
          ["overlay", "Nổi đè nhẹ"], ["fixed", "Luôn hiện cố định"], ["smart", "Ẩn thông minh"]
        ]),
        segBlockRow("deckLauncherAction", "Nút góc trái thanh ứng dụng", "Chọn mở Lưới ứng dụng Nimovay hoặc Start Menu Windows khi bấm nút góc trái", [
          ["app_grid", "Lưới ứng dụng"], ["start_menu", "Start Menu Windows"]
        ]),
        sliderRow("deckSize", "Kích thước biểu tượng", "Điều chỉnh độ lớn từng ô ứng dụng trên thanh đáy", 36, 72, 2, "px"),
        sliderRow("deckMaxWidth", "Độ rộng tối đa", "Giới hạn bề ngang tối đa của khung kính theo chiều rộng màn hình", 55, 98, 2, "%"),
        sliderRow("deckBottomOffset", "Khoảng cách mép dưới", "Khoảng hở giữa thanh ứng dụng nổi và mép dưới vùng làm việc", 4, 28, 2, "px"),
        sliderRow("deckOpacity", "Độ đậm nền kính", "Điều chỉnh độ trong/đặc của vật liệu Liquid Glass trên thanh nổi", 35, 100, 5, "%"),
        toggleRow("deckShowStatus", "Hiện cụm trạng thái bên phải", "Hiển thị Wi-Fi, âm lượng, tìm kiếm nhanh, pin và giờ/ngày (bấm để mở Control Center)"),
        toggleRow("deckShowPerf", "Hiện thông số CPU & RAM", "Hiển thị mức sử dụng CPU và RAM theo thời gian thực cạnh đồng hồ"),
        toggleRow("deckMagnify", "Phóng to mượt khi rê chuột", "Biểu tượng nở lớn nhẹ theo vị trí con trỏ"),
        toggleRow("deckShowRecents", "Hiện ứng dụng vừa đóng gần đây", "Giữ tối đa 3 ứng dụng vừa dùng cạnh các ứng dụng đã ghim"),
        toggleRow("deckShowDownloads", "Hiện ngăn Tải xuống", "Xem nhanh tệp vừa tải về ngay trên thanh ứng dụng"),
        toggleRow("deckShowTrash", "Hiện biểu tượng Thùng rác", "Theo dõi Thùng rác đầy hay trống và dọn nhanh bằng chuột phải"),
        monRow
      ];
      if (deckDisabled) deckItems.forEach((r) => setRowDisabled(r, true));
      p.append(
        sectionLabel("Thanh ứng dụng ở đáy màn hình"),
        card(
          toggleRow("enableDeck", "Bật Thanh ứng dụng", "Thanh ứng dụng nổi của Nimovay — hiển thị app ghim, cửa sổ đang mở, Tải xuống, Thùng rác và trạng thái thật; không thay thế hoặc giả lập toàn bộ khay hệ thống Windows.", {
            after: () => renderPage()
          }),
          deckDisabled ? disabledReasonNote("Thanh ứng dụng đang tắt. Bật công tắc phía trên để chỉnh kích thước, khoảng cách mép, độ trong và cụm trạng thái.") : null,
          ...deckItems
        )
      );
    } else if (wtTab === "rail") {
      const railDisabled = !S.enableRail;
      const railItems = [
        segBlockRow("railBehavior", "Cách hiện thanh menu trên cùng", "Ẩn thông minh sẽ trượt xuống khi chạm chuột lên mép trên màn hình", [
          ["overlay", "Nổi ở mép trên"], ["fixed", "Luôn hiện cố định"], ["smart", "Ẩn thông minh"]
        ]),
        toggleRow("railShowAppMenu", "Hiện tên & trình đơn ứng dụng đang mở", "Hiển thị Tệp / Chỉnh sửa / Xem theo cửa sổ đang làm việc"),
        toggleRow("railShowWifi", "Hiện trạng thái & trình chọn Wi-Fi", "Xem tên mạng và chuyển Wi-Fi nhanh ở góc phải"),
        toggleRow("railShowBattery", "Hiện phần trăm Pin & Sạc", "Cập nhật mức pin còn lại theo thời gian thực"),
        toggleRow("railShowClock", "Hiện đồng hồ trên thanh", "Hiển thị giờ hiện tại ở góc phải màn hình")
      ];
      if (railDisabled) railItems.forEach((r) => setRowDisabled(r, true));
      p.append(
        sectionLabel("Thanh menu trên cùng"),
        card(
          toggleRow("enableRail", "Bật Thanh menu trên cùng", "Hiển thị đồng hồ, Wi-Fi, pin và menu ứng dụng dọc theo mép trên màn hình (tự né tai thỏ ở giữa).", {
            after: () => renderPage()
          }),
          railDisabled ? disabledReasonNote("Thanh menu trên cùng đang tắt. Bật công tắc phía trên để tùy chỉnh các mục hiển thị.") : null,
          ...railItems
        )
      );
    } else {
      const hotCard = el("div", "card");
      const hkGrid = el("div", "hotkey-grid");
      [
        ["Tìm kiếm nhanh", "Ctrl + Space"],
        ["Bảng điều khiển nhanh", "Ctrl + Alt + C"],
        ["Trợ lý AI", "Alt + Space"],
        ["Chụp màn hình gửi AI", "Alt + S"],
        ["Thêm nhanh Việc", "Ctrl + Alt + N"],
        ["Hút màu màn hình", "Alt + C"]
      ].forEach(([lbl, keys]) => {
        const it = el("div", "hotkey-item");
        it.innerHTML = `<span>${lbl}</span><kbd>${keys}</kbd>`;
        hkGrid.appendChild(it);
      });
      hotCard.appendChild(hkGrid);

      const cornerOpts = [
        ["none", "— Không làm gì —"],
        ["quick_search", "Tìm kiếm nhanh"],
        ["quick_panel", "Bảng điều khiển nhanh"],
        ["app_grid", "Danh sách ứng dụng"],
        ["overview", "Xem nhanh mọi cửa sổ"],
        ["desktop", "Thu gọn mọi cửa sổ về Desktop"],
        ["notifications", "Trung tâm Thông báo Windows"],
        ["screenshot", "Chụp ảnh màn hình"],
        ["lock", "Khóa màn hình"],
        ["toggle_island", "Ẩn / Hiện Tai thỏ"]
      ];
      const cornerCard = el("div", "card");
      const cGrid = el("div", "corner-grid");
      [
        ["hotCornerTL", "Góc Trên - Trái"],
        ["hotCornerTR", "Góc Trên - Phải"],
        ["hotCornerBL", "Góc Dưới - Trái"],
        ["hotCornerBR", "Góc Dưới - Phải"]
      ].forEach(([key, title]) => {
        const box = el("div", "corner-box");
        box.dataset.settingKey = key;
        const lbl = el("div", "corner-lbl", title);
        const sel = el("select", "num-sel");
        cornerOpts.forEach(([v, t]) => sel.appendChild(el("option", "", t)).value = v);
        sel.value = S[key] || "none";
        sel.addEventListener("change", () => set(key, sel.value));
        box.append(lbl, sel);
        cGrid.appendChild(box);
      });
      cornerCard.appendChild(cGrid);

      const hkAdv = advancedGroup(
        "Tùy chọn phím tắt hệ thống",
        toggleRow("macShortcuts", "Phím tắt chuyển & đóng cửa sổ nhanh", "Hỗ trợ Alt+` chuyển cửa sổ cùng ứng dụng, Ctrl+W/M/Q tương ứng", {
          after: (v) => invoke("set_mac_shortcuts", { enable: v }).catch(() => {})
        }),
        toggleRow("suppressNativeOsd", "Ẩn khung âm lượng mặc định của Windows", "Chỉ hiển thị thông báo nổi âm lượng gọn gàng trên tai thỏ")
      );

      p.append(
        sectionLabel("Phím tắt toàn cục"),
        card(
          toggleRow("globalHotkeys", "Bật phím tắt nhanh Nimovay", "Cho phép gọi Trợ lý AI, Tìm kiếm nhanh, Hút màu và Thêm việc từ bất kỳ đâu.", {
            after: (v) => invoke("set_global_hotkeys", { enable: v }).catch(() => {})
          }),
          hkAdv
        ),
        sectionLabel("Bảng phím tắt đang dùng"),
        hotCard,
        sectionLabel("Góc nóng màn hình (giữ chuột 0.25 giây ở góc)"),
        cornerCard
      );
    }
  },

  desktop(p) {
    const galRow = el("div", "row");
    galRow.appendChild(rowText("Thư viện Desktop Widgets", "4 chủ đề desktop · 9 bộ widget · Tùy chỉnh từng màn hình"));
    const btnGal = el("button", "btn primary", '<svg class="btn-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3" width="8" height="8" rx="2"/><rect x="13" y="3" width="8" height="8" rx="2"/><rect x="3" y="13" width="8" height="8" rx="2"/><rect x="13" y="13" width="8" height="8" rx="2"/></svg><span>Quản lý Widgets</span>');
    btnGal.addEventListener("click", async () => {
      if (!S.enableWidgets) {
        set("enableWidgets", true);
        setTimeout(() => emit("island-open-widget-gallery", {view: "active"}).catch(() => {}), 450);
      } else {
        await invoke("sync_widget_windows").catch(() => {});
        emit("island-open-widget-gallery", {view: "active"}).catch(() => {});
      }
      toast("Đã mở Thư viện Desktop Widgets!");
    });
    galRow.appendChild(btnGal);

    const desktopIconsRow = el("div", "row");
    desktopIconsRow.append(rowText("Biểu tượng ứng dụng trên desktop", "Ẩn/hiện lối tắt và tệp trên desktop; giữ nguyên nền và widgets."));
    const iconsButton = el("button", "btn", "Đang kiểm tra…");
    iconsButton.type = "button"; iconsButton.disabled = true;
    const showIconState = visible => {
      iconsButton.textContent = visible ? "Ẩn biểu tượng desktop" : "Hiện biểu tượng desktop";
      iconsButton.setAttribute("aria-pressed", String(!visible)); iconsButton.disabled = false;
    };
    invoke("get_desktop_icons_visible").then(value => {
      if (typeof value === "boolean") showIconState(value);
      else iconsButton.textContent = "Explorer chưa sẵn sàng";
    }).catch(() => { iconsButton.textContent = "Explorer chưa sẵn sàng"; });
    iconsButton.addEventListener("click", async () => {
      iconsButton.disabled = true;
      try {
        const current = await invoke("get_desktop_icons_visible");
        if (typeof current !== "boolean") throw new Error("Không đọc được trạng thái desktop");
        showIconState(await invoke("set_desktop_icons_visible", {visible: !current}));
      } catch (error) { iconsButton.disabled = false; toast(String(error)); }
    });
    desktopIconsRow.append(iconsButton);

    const themeStatusNote = el("div", "row-d", "Chọn chủ đề, chế độ Ảnh tĩnh hoặc Video của tôi, chọn tệp cho chủ đề rồi bấm Áp dụng.");
    themeStatusNote.style.marginTop = "4px";

    let settingsPackId = "rung_xanh";
    let settingsThemeMode = "static";
    let settingsThemeFit = "fill";
    let settingsThemeMon = 0;
    let settingsMonitors = [];
    let settingsTargetMonIds = [];
    let settingsPacks = [];
    let settingsThemeState = null;
    let cachedDesktopWidgets = [];
    let lastCollectionUndo = null;
    const quickWpPathByMode = { static: {}, video: {} };

    function getDesktopFullPacks() {
      return settingsPacks.length ? settingsPacks : [
        { id: "rung_xanh", title: "Rừng Xanh" },
        { id: "goku", title: "Chiến Binh Saiya" },
        { id: "robot", title: "Robot Tương Lai" },
        { id: "pastel_bloom", title: "Pastel Bloom" }
      ];
    }

    function activeWallpaperPackId() {
      const fullIds = new Set(getDesktopFullPacks().map((pk) => pk.id));
      if (fullIds.has(settingsPackId)) return settingsPackId;
      const fromState = settingsThemeState?.active_pack_id;
      if (fromState && fullIds.has(fromState)) return fromState;
      return "rung_xanh";
    }

    const themeChoices = el("div", "desktop-theme-grid");
    const packSel = el("select", "sel desktop-select");
    packSel.hidden = true;
    packSel.setAttribute("aria-label", "Chủ đề desktop");
    packSel.innerHTML = '<option value="rung_xanh">Rừng xanh</option><option value="goku">Goku</option><option value="robot">Robot</option><option value="pastel_bloom">Pastel Bloom</option>';

    const pauseBatteryLabel = el("label", "row-d");
    const pauseBatteryInput = document.createElement("input");
    pauseBatteryInput.type = "checkbox";
    pauseBatteryInput.checked = true;
    pauseBatteryLabel.append(pauseBatteryInput, document.createTextNode(" Tạm dừng video khi dùng pin"));
    const modeSel = el("select", "sel desktop-select");
    modeSel.id = "desktopBgMode";
    modeSel.innerHTML = '<option value="static">Ảnh tĩnh</option><option value="video">Video của tôi</option>';

    const fitSel = el("select", "sel desktop-select");
    fitSel.id = "desktopBgFit";
    fitSel.innerHTML = '<option value="fill">Phủ kín (Fill)</option><option value="fit">Vừa khung (Fit)</option>';

    const monPickerBar = el("div", "desktop-monitor-picker");
    const quickWpMonsBar = el("div", "wp-quick-monitors");
    const quickWpBadge = el("span", "wp-quick-badge", "Ảnh nền Windows");
    quickWpBadge.id = "quickWpBadge";
    const quickWpFileInfo = el("div", "row-d wp-quick-file", "");
    quickWpFileInfo.id = "quickWpFileInfo";
    const btnQuickWpPick = el("button", "btn", `${uxSvg("desktop", 13)}<span class="wp-pick-lbl">Chọn ảnh nền…</span>`);
    btnQuickWpPick.type = "button";
    btnQuickWpPick.id = "btnQuickWpPick";
    const btnQuickWpApply = el("button", "btn primary", "<span>Áp dụng hình nền</span>");
    btnQuickWpApply.type = "button";
    btnQuickWpApply.id = "btnQuickWpApply";
    const btnQuickWpStopVideo = el("button", "btn", "<span>Dừng video nền</span>");
    btnQuickWpStopVideo.type = "button";
    btnQuickWpStopVideo.id = "btnQuickWpStopVideo";
    btnQuickWpStopVideo.hidden = true;
    const btnQuickWpUndo = el("button", "btn", '<svg class="btn-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg><span>Hoàn tác hình nền</span>');
    btnQuickWpUndo.type = "button";
    btnQuickWpUndo.id = "btnQuickWpUndo";
    btnQuickWpUndo.hidden = true;

    const mediaInfoLbl = el("div", "row-d", "");
    mediaInfoLbl.style.marginTop = "4px";

    const btnPickBg = el("button", "btn", "<span>Chọn video…</span>");
    btnPickBg.type = "button";
    const btnClearBg = el("button", "btn", "<span>Bỏ video</span>");
    btnClearBg.type = "button";
    btnClearBg.hidden = true;

    const btnApplyTheme = el("button", "btn primary", "<span>Áp dụng</span>");
    btnApplyTheme.type = "button";
    const btnUndoTheme = el("button", "btn", '<svg class="btn-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg><span>Hoàn tác</span>');
    btnUndoTheme.type = "button";

    function shortBase(p) {
      if (!p) return "";
      const c = String(p).replace(/\\/g, "/");
      return c.split("/").pop() || c;
    }

    function settingsMonId(m, i = 0) {
      if (!m) return `IDX:${i}`;
      return (typeof m.id === "string" && m.id.trim()) ? m.id.trim() : `IDX:${Number.isInteger(m.index) ? m.index : i}`;
    }

    function ensureSettingsTargetMonIds() {
      const mons = settingsMonitors.length > 0
        ? settingsMonitors
        : [{ index: 0, id: "IDX:0", name: "Màn hình 1", width: 1920, height: 1080, scale_factor: 1, primary: true }];
      const validSet = new Set(mons.map((m, i) => settingsMonId(m, i)));
      settingsTargetMonIds = settingsTargetMonIds.filter((id) => validSet.has(id));
      if (settingsTargetMonIds.length === 0) {
        const prim = mons.find((m) => m.primary) || mons[0];
        settingsTargetMonIds = [settingsMonId(prim, 0)];
      }
      const firstM = mons.find((m, i) => settingsMonId(m, i) === settingsTargetMonIds[0]) || mons[0];
      settingsThemeMon = Number.isInteger(firstM?.index) ? firstM.index : 0;
      return mons;
    }

    function resolveSettingsPackMedia(curPack, isVid, focusId) {
      if (isVid) {
        const monE = curPack.monitor_media && curPack.monitor_media[focusId];
        if (monE && monE.path) {
          return { path: monE.path, exists: Boolean(monE.exists) };
        }
        return { path: curPack.saved_video_path || null, exists: Boolean(curPack.saved_video_exists) };
      }
      const monStE = curPack.monitor_static_media && curPack.monitor_static_media[focusId];
      if (monStE && monStE.path) {
        return { path: monStE.path, exists: Boolean(monStE.exists) };
      }
      return { path: curPack.saved_static_path || null, exists: Boolean(curPack.saved_static_exists) };
    }

    function resolveQuickWpPath(kind, focusId) {
      const mem = quickWpPathByMode[kind]?.[focusId] || quickWpPathByMode[kind]?.__all;
      if (mem) return mem;
      const wpPackId = activeWallpaperPackId();
      const wpPack = getDesktopFullPacks().find((pk) => pk.id === wpPackId);
      if (wpPack) {
        const media = resolveSettingsPackMedia(wpPack, kind === "video", focusId);
        if (media.path && media.exists) return media.path;
      }
      const monState = (settingsThemeState?.monitors && settingsThemeState.monitors[focusId]) || settingsThemeState;
      if (monState?.mode === kind && monState?.custom_bg_path && !monState?.video_missing) {
        return monState.custom_bg_path;
      }
      return null;
    }

    function renderQuickWpMonitors() {
      if (!quickWpMonsBar.isConnected) return;
      const mons = ensureSettingsTargetMonIds();
      quickWpMonsBar.innerHTML = "";
      const allIds = mons.map((m, i) => settingsMonId(m, i));
      const allOn = allIds.length > 0 && allIds.every((id) => settingsTargetMonIds.includes(id));

      if (mons.length > 1) {
        const allBtn = el("button", allOn ? "btn primary" : "btn", `<span>Tất cả màn (${mons.length})</span>`);
        allBtn.type = "button";
        allBtn.setAttribute("aria-pressed", String(allOn));
        allBtn.addEventListener("click", () => {
          settingsTargetMonIds = allOn ? [allIds[0]] : [...allIds];
          renderSettingsMonPicker();
          renderSettingsThemeUi();
        });
        quickWpMonsBar.appendChild(allBtn);
      }

      mons.forEach((m, i) => {
        const mid = settingsMonId(m, i);
        const isOn = settingsTargetMonIds.includes(mid);
        const idx = Number.isInteger(m.index) ? m.index : i;
        const tags = [];
        if (m.primary) tags.push("Chính");
        if (m.portrait || m.height > m.width) tags.push("Dọc");
        const dims = (m.width && m.height) ? ` ${m.width}x${m.height}` : "";
        const btn = el("button", isOn ? "btn primary" : "btn", `<span>Màn ${idx + 1}${tags.length ? " · " + tags.join("·") : ""}${dims}</span>`);
        btn.type = "button";
        btn.setAttribute("aria-pressed", String(isOn));
        btn.addEventListener("click", () => {
          if (mons.length === 1) return;
          if (isOn && settingsTargetMonIds.length > 1) {
            settingsTargetMonIds = settingsTargetMonIds.filter((id) => id !== mid);
          } else if (!isOn) {
            settingsTargetMonIds = [...settingsTargetMonIds, mid];
          }
          renderSettingsMonPicker();
          renderSettingsThemeUi();
        });
        quickWpMonsBar.appendChild(btn);
      });
    }

    function renderQuickWpCard() {
      if (!quickWpFileInfo.isConnected) return;
      renderQuickWpMonitors();
      const focusId = settingsTargetMonIds[0];
      const isVid = settingsThemeMode === "video";
      const kind = isVid ? "video" : "static";
      const chosenPath = resolveQuickWpPath(kind, focusId);
      const monState = (settingsThemeState?.monitors && settingsThemeState.monitors[focusId]) || settingsThemeState;
      const wp = monState?.wallpaper_status || settingsThemeState?.wallpaper_status;
      const anyTargetVideoActive = Boolean(
        monState?.mode === "video" && (wp?.active || wp?.playing)
      );

      document.querySelectorAll("#quickWpMode button").forEach((b) => {
        const on = b.dataset.v === kind;
        b.classList.toggle("on", on);
        b.setAttribute("aria-pressed", String(on));
      });
      document.querySelectorAll("#quickWpFit button").forEach((b) => {
        const on = b.dataset.v === settingsThemeFit;
        b.classList.toggle("on", on);
        b.setAttribute("aria-pressed", String(on));
      });

      if (monState?.mode === "video" && wp?.active && wp?.playing) {
        quickWpBadge.textContent = "Đang phát video";
        quickWpBadge.classList.add("is-video");
      } else if (monState?.mode === "video" && wp?.active) {
        quickWpBadge.textContent = "Video tạm dừng";
        quickWpBadge.classList.add("is-video");
      } else {
        quickWpBadge.textContent = "Ảnh nền Windows";
        quickWpBadge.classList.remove("is-video");
      }

      const pickLbl = btnQuickWpPick.querySelector(".wp-pick-lbl") || btnQuickWpPick;
      if (isVid) {
        pickLbl.textContent = chosenPath ? "Đổi video nền…" : "Chọn video nền…";
        quickWpFileInfo.textContent = chosenPath
          ? `Video đã chọn: ${shortBase(chosenPath)}`
          : "Chưa chọn tệp video. Bấm \"Chọn video nền…\" để chọn tệp MP4, WebM hoặc MOV trên máy.";
        quickWpFileInfo.title = chosenPath || "";
      } else {
        pickLbl.textContent = chosenPath ? "Đổi ảnh nền…" : "Chọn ảnh nền…";
        quickWpFileInfo.textContent = chosenPath
          ? `Ảnh đã chọn: ${shortBase(chosenPath)}`
          : "Chưa chọn ảnh riêng — có thể bấm \"Chọn ảnh nền…\" để chọn ảnh JPG, PNG, WebP trên máy.";
        quickWpFileInfo.title = chosenPath || "";
      }

      btnQuickWpStopVideo.hidden = !anyTargetVideoActive;
      btnQuickWpUndo.hidden = !Boolean(settingsThemeState?.can_undo);
      btnQuickWpUndo.disabled = !Boolean(settingsThemeState?.can_undo);
    }

    function renderSettingsMonPicker() {
      renderQuickWpMonitors();
      if (!monPickerBar.isConnected) return;
      const mons = ensureSettingsTargetMonIds();
      monPickerBar.innerHTML = "";
      const allIds = mons.map((m, i) => settingsMonId(m, i));
      const allOn = allIds.length > 0 && allIds.every((id) => settingsTargetMonIds.includes(id));

      if (mons.length > 1) {
        const allBtn = el("button", allOn ? "btn primary" : "btn", `<span>Tất cả màn (${mons.length})</span>`);
        allBtn.type = "button";
        allBtn.setAttribute("aria-pressed", String(allOn));
        allBtn.addEventListener("click", () => {
          settingsTargetMonIds = allOn ? [allIds[0]] : [...allIds];
          renderSettingsMonPicker();
          renderSettingsThemeUi();
        });
        monPickerBar.appendChild(allBtn);
      }

      mons.forEach((m, i) => {
        const mid = settingsMonId(m, i);
        const isOn = settingsTargetMonIds.includes(mid);
        const idx = Number.isInteger(m.index) ? m.index : i;
        const tags = [];
        if (m.primary) tags.push("Chính");
        if (m.portrait || m.height > m.width) tags.push("Dọc");
        const dims = (m.width && m.height) ? ` ${m.width}x${m.height}` : "";
        const btn = el("button", isOn ? "btn primary" : "btn", `<span>Màn ${idx + 1}${tags.length ? " · " + tags.join("·") : ""}${dims}</span>`);
        btn.type = "button";
        btn.setAttribute("aria-pressed", String(isOn));
        btn.addEventListener("click", () => {
          if (mons.length === 1) return;
          if (isOn && settingsTargetMonIds.length > 1) {
            settingsTargetMonIds = settingsTargetMonIds.filter((id) => id !== mid);
          } else if (!isOn) {
            settingsTargetMonIds = [...settingsTargetMonIds, mid];
          }
          renderSettingsMonPicker();
          renderSettingsThemeUi();
        });
        monPickerBar.appendChild(btn);
      });
    }

    function renderSettingsThemeUi() {
      if (!packSel.isConnected) return;
      const desktopPacks = getDesktopFullPacks();
      const collectionPacks = REFERENCE_WIDGET_PRESETS.map((pk) => ({
        ...pk,
        id: `collection:${pk.id}`,
        collectionId: pk.id,
        widget_count: pk.items.length
      }));
      const packs = [...desktopPacks, ...collectionPacks];
      const collection = packs.find(pk => pk.id === settingsPackId)?.collectionId;
      backgroundStep.hidden = performance.hidden = btnUndoTheme.hidden = Boolean(collection);
      btnApplyTheme.querySelector("span").textContent = collection ? "Thay widget trên màn đã chọn" : "Áp dụng cho màn đã chọn";
      themeChoices.replaceChildren();
      packSel.replaceChildren(...packs.map(pk => {
        const option = document.createElement("option"); option.value = pk.id; option.textContent = pk.title; return option;
      }));
      packSel.value = settingsPackId;
      const appendPackOption = (pk) => {
        const button = el("button", "desktop-theme-option"); button.type = "button";
        button.setAttribute("aria-pressed", String(pk.id === settingsPackId));
        const image = document.createElement("img"); image.alt = ""; image.loading = "lazy";
        image.src = pk.collectionId ? `assets/widget-collections/${pk.collectionId}.webp` : sanitizeImageDataUrl(pk.preview_data_url) || `themes/${pk.id}/preview.jpg`;
        const title = el("span", "desktop-theme-title"); title.textContent = pk.title;
        const note = el("span", "desktop-theme-caption"); note.textContent = pk.collectionId ? `${pk.widget_count} widget · Giữ nguyên hình nền` : ({rung_xanh:"6 widget · Giờ, mây & sóng nhạc",goku:"6 widget · Giờ, nhạc & trích dẫn",robot:"4 widget · Thứ & ngày lớn",pastel_bloom:"7 widget · Đồng hồ & nhạc"})[pk.id] || `${pk.widget_count || ""} widget`;
        button.append(image, title, note);
        button.addEventListener("click", () => { settingsPackId = pk.id; renderSettingsThemeUi(); });
        themeChoices.append(button);
      };
      const hdrFull = el("div", "desktop-theme-group-hdr", "Chủ đề trọn bộ (Hình nền + Widget)");
      themeChoices.append(hdrFull);
      desktopPacks.forEach(appendPackOption);
      const hdrCol = el("div", "desktop-theme-group-hdr", "Bộ chỉ-Widget (Giữ nguyên hình nền)");
      themeChoices.append(hdrCol);
      collectionPacks.forEach(appendPackOption);
      ensureSettingsTargetMonIds();
      renderQuickWpCard();
      const targetNames = (() => {
        const mons = settingsMonitors.length > 0
          ? settingsMonitors
          : [{ index: 0, id: "IDX:0", primary: true }];
        const names = settingsTargetMonIds.map((id) => {
          const i = mons.findIndex((m, idx) => settingsMonId(m, idx) === id);
          const idxNum = i >= 0 ? (Number.isInteger(mons[i].index) ? mons[i].index : i) : 0;
          return `Màn hình ${idxNum + 1}`;
        });
        return names.length === mons.length && mons.length > 1
          ? `tất cả ${mons.length} màn hình`
          : names.join(", ");
      })();
      if (collection) {
        const primaryMon = settingsMonitors.find((m) => m.primary) || settingsMonitors[0];
        const primaryId = primaryMon ? settingsMonId(primaryMon, 0) : "IDX:0";
        const targetSet = new Set(settingsTargetMonIds);
        const curCount = cachedDesktopWidgets.filter((w) => {
          const widMon = (typeof w?.monitorId === "string" && w.monitorId.trim()) ? w.monitorId.trim() : primaryId;
          return targetSet.has(widMon);
        }).length;
        const newCount = packs.find((pk) => pk.id === settingsPackId)?.widget_count || 0;
        themeStatusNote.textContent = curCount > 0
          ? `Phạm vi thay đổi: Thay ${curCount} widget hiện tại bằng ${newCount} widget mới trên ${targetNames}. Giữ nguyên hình nền (muốn đổi ảnh/video nền, dùng khung Hình nền phía trên).`
          : `Phạm vi thay đổi: Thêm ${newCount} widget mới trên ${targetNames}. Giữ nguyên hình nền (muốn đổi ảnh/video nền, dùng khung Hình nền phía trên).`;
        themeStatusNote.style.color = "";
        btnUndoTheme.hidden = !lastCollectionUndo;
        btnUndoTheme.disabled = !lastCollectionUndo;
        return;
      }
      btnUndoTheme.hidden = false;
      const focusId = settingsTargetMonIds[0];
      const curPack = settingsPacks.find((pk) => pk.id === settingsPackId) || { id: settingsPackId, title: settingsPackId };
      const isVid = settingsThemeMode === "video";
      const mediaInfo = resolveSettingsPackMedia(curPack, isVid, focusId);
      if (isVid) {
        if (!mediaInfo.path) {
          btnPickBg.querySelector("span").textContent = "Chọn video…";
          btnClearBg.hidden = true;
          mediaInfoLbl.textContent = `Chủ đề "${curPack.title || settingsPackId}" chưa chọn video. Hãy bấm "Chọn video…" để chọn tệp trên máy.`;
          mediaInfoLbl.style.color = "";
        } else if (!mediaInfo.exists) {
          btnPickBg.querySelector("span").textContent = "Chọn lại video…";
          btnClearBg.querySelector("span").textContent = "Bỏ video";
          btnClearBg.hidden = false;
          mediaInfoLbl.textContent = `Không tìm thấy video đã chọn (đã bị di chuyển hoặc xóa): ${shortBase(mediaInfo.path)}`;
          mediaInfoLbl.style.color = "#fbbf24";
        } else {
          btnPickBg.querySelector("span").textContent = "Đổi video…";
          btnClearBg.querySelector("span").textContent = "Bỏ video";
          btnClearBg.hidden = false;
          mediaInfoLbl.textContent = `Video đã nhớ cho "${curPack.title || settingsPackId}": ${shortBase(mediaInfo.path)}`;
          mediaInfoLbl.title = mediaInfo.path;
          mediaInfoLbl.style.color = "";
        }
      } else {
        if (!mediaInfo.path) {
          btnPickBg.querySelector("span").textContent = "Chọn ảnh…";
          btnClearBg.hidden = true;
          mediaInfoLbl.textContent = curPack.background_note || `Dùng ảnh tĩnh mặc định của chủ đề "${curPack.title || settingsPackId}".`;
          mediaInfoLbl.style.color = "";
        } else if (!mediaInfo.exists) {
          btnPickBg.querySelector("span").textContent = "Chọn lại ảnh…";
          btnClearBg.querySelector("span").textContent = "Ảnh mặc định";
          btnClearBg.hidden = false;
          mediaInfoLbl.textContent = `Không tìm thấy ảnh riêng (đã bị di chuyển hoặc xóa): ${shortBase(mediaInfo.path)}`;
          mediaInfoLbl.style.color = "#fbbf24";
        } else {
          btnPickBg.querySelector("span").textContent = "Đổi ảnh…";
          btnClearBg.querySelector("span").textContent = "Ảnh mặc định";
          btnClearBg.hidden = false;
          mediaInfoLbl.textContent = `Ảnh riêng của "${curPack.title || settingsPackId}": ${shortBase(mediaInfo.path)}`;
          mediaInfoLbl.title = mediaInfo.path;
          mediaInfoLbl.style.color = "";
        }
      }
      btnUndoTheme.disabled = !Boolean(settingsThemeState?.can_undo);
      if (settingsThemeState) {
        const monState = (settingsThemeState.monitors && settingsThemeState.monitors[focusId]) || settingsThemeState;
        const wp = monState?.wallpaper_status || settingsThemeState.wallpaper_status;
        const err = monState?.video_error || wp?.fallback_error || "";
        const targetSummary = settingsTargetMonIds.length > 1
          ? `${settingsTargetMonIds.length} màn hình`
          : `Màn hình ${(settingsThemeMon || 0) + 1}`;
        if (monState?.video_missing || err) {
          themeStatusNote.textContent = err || monState?.status_message || "Video nền bị thiếu hoặc lỗi phát.";
          themeStatusNote.style.color = "#fbbf24";
        } else if (monState?.mode === "video" && wp?.active && wp?.playing) {
          themeStatusNote.textContent = `Đang phát video: ${shortBase(wp.source_path || monState.custom_bg_path)} · ${targetSummary}`;
          themeStatusNote.style.color = "";
        } else if (settingsThemeState.status_message) {
          themeStatusNote.textContent = settingsThemeState.status_message;
          themeStatusNote.style.color = "";
        } else {
          const curPack = settingsPacks.find((pk) => pk.id === settingsPackId) || { title: settingsPackId };
          themeStatusNote.textContent = `Phạm vi thay đổi: Áp dụng chủ đề "${curPack.title || settingsPackId}" và hình nền trên ${targetSummary}.`;
          themeStatusNote.style.color = "";
        }
      }
    }

    async function loadSettingsMonitors() {
      const res = await invoke("list_monitors").catch(() => null);
      const mons = Array.isArray(res?.monitors) ? res.monitors : [];
      if (mons.length > 0 && monPickerBar.isConnected) {
        settingsMonitors = mons;
        renderSettingsMonPicker();
        renderSettingsThemeUi();
      }
    }

    async function refreshSettingsThemeData(syncSelections = false) {
      const [packsRes, stateRes, widRes] = await Promise.allSettled([
        invoke("list_theme_packs"),
        invoke("get_active_theme_state"),
        invoke("load_data_file", { filename: "desktop_widgets.txt" })
      ]);
      if (widRes.status === "fulfilled" && typeof widRes.value === "string") {
        try {
          const parsed = JSON.parse(widRes.value || "[]");
          if (Array.isArray(parsed)) cachedDesktopWidgets = parsed;
        } catch (_) {}
      }
      if (packsRes.status === "fulfilled" && Array.isArray(packsRes.value)) {
        settingsPacks = packsRes.value;
      }
      if (stateRes.status === "fulfilled" && stateRes.value) {
        settingsThemeState = stateRes.value;
        if (syncSelections && !settingsPackId.startsWith("collection:")) {
          if (typeof stateRes.value.pause_on_battery === "boolean") pauseBatteryInput.checked = stateRes.value.pause_on_battery;
          if (stateRes.value.active_pack_id) {
            settingsPackId = stateRes.value.active_pack_id;
            packSel.value = settingsPackId;
          }
          if (stateRes.value.mode === "static" || stateRes.value.mode === "video") {
            settingsThemeMode = stateRes.value.mode;
            modeSel.value = settingsThemeMode;
          }
          if (stateRes.value.fit_mode === "fit" || stateRes.value.fit_mode === "fill") {
            settingsThemeFit = stateRes.value.fit_mode;
            fitSel.value = settingsThemeFit;
          }
          if (stateRes.value.monitor_id && settingsMonitors.length > 0) {
            settingsTargetMonIds = [stateRes.value.monitor_id];
            renderSettingsMonPicker();
          }
        }
      }
      renderSettingsThemeUi();
    }

    packSel.addEventListener("change", () => {
      settingsPackId = packSel.value;
      renderSettingsThemeUi();
    });
    modeSel.addEventListener("change", () => {
      settingsThemeMode = modeSel.value === "video" ? "video" : "static";
      renderSettingsThemeUi();
    });
    fitSel.addEventListener("change", () => {
      settingsThemeFit = fitSel.value === "fit" ? "fit" : "fill";
    });

    loadSettingsMonitors();

    btnPickBg.addEventListener("click", async () => {
      const kind = settingsThemeMode === "video" ? "video" : "static";
      ensureSettingsTargetMonIds();
      try {
        const picked = await invoke("pick_theme_bg_file", { kind });
        if (typeof picked === "string" && picked.trim()) {
          const cleanPath = picked.trim();
          settingsTargetMonIds.forEach((id) => { quickWpPathByMode[kind][id] = cleanPath; });
          quickWpPathByMode[kind].__all = cleanPath;
          await invoke("set_theme_pack_media", {
            packId: settingsPackId,
            kind,
            path: cleanPath,
            targetMonitorIds: settingsTargetMonIds
          });
          await refreshSettingsThemeData(false);
          toast(kind === "video" ? "Đã lưu video cho chủ đề! Bấm Áp dụng để dùng." : "Đã lưu ảnh cho chủ đề!");
        }
      } catch (err) {
        toast(`Không chọn được tệp: ${String(err)}`);
      }
    });

    btnClearBg.addEventListener("click", async () => {
      const kind = settingsThemeMode === "video" ? "video" : "static";
      ensureSettingsTargetMonIds();
      try {
        settingsTargetMonIds.forEach((id) => { delete quickWpPathByMode[kind][id]; });
        delete quickWpPathByMode[kind].__all;
        await invoke("set_theme_pack_media", {
          packId: settingsPackId,
          kind,
          path: null,
          targetMonitorIds: settingsTargetMonIds
        });
        await refreshSettingsThemeData(false);
        toast(kind === "video" ? "Đã bỏ video riêng của chủ đề" : "Đã trả về ảnh mặc định");
      } catch (err) {
        toast(`Lỗi cập nhật: ${String(err)}`);
      }
    });

    btnQuickWpPick.addEventListener("click", async () => {
      const kind = settingsThemeMode === "video" ? "video" : "static";
      const wpPackId = activeWallpaperPackId();
      ensureSettingsTargetMonIds();
      try {
        const picked = await invoke("pick_theme_bg_file", { kind });
        if (typeof picked === "string" && picked.trim()) {
          const cleanPath = picked.trim();
          settingsTargetMonIds.forEach((id) => { quickWpPathByMode[kind][id] = cleanPath; });
          quickWpPathByMode[kind].__all = cleanPath;
          await invoke("set_theme_pack_media", {
            packId: wpPackId,
            kind,
            path: cleanPath,
            targetMonitorIds: settingsTargetMonIds
          }).catch(() => {});
          await refreshSettingsThemeData(false);
          toast(kind === "video" ? "Đã chọn video! Bấm \"Áp dụng hình nền\" để chạy." : "Đã chọn ảnh! Bấm \"Áp dụng hình nền\" để đặt ngay.");
        }
      } catch (err) {
        toast(`Không chọn được tệp: ${String(err)}`, "err");
      }
    });

    btnQuickWpApply.addEventListener("click", async () => {
      ensureSettingsTargetMonIds();
      const kind = settingsThemeMode === "video" ? "video" : "static";
      const wpPackId = activeWallpaperPackId();
      const selectedPath = resolveQuickWpPath(kind, settingsTargetMonIds[0]);
      if (kind === "video" && !selectedPath) {
        toast("Chưa chọn video! Hãy bấm \"Chọn video nền…\" trước.");
        return;
      }
      if (kind === "static" && !selectedPath) {
        toast("Chưa chọn ảnh riêng — bấm \"Chọn ảnh nền…\" hoặc chọn Chủ đề trọn bộ bên dưới.");
        return;
      }
      btnQuickWpApply.disabled = true;
      try {
        const res = await invoke("apply_theme_pack", {
          packId: wpPackId,
          mode: kind,
          fitMode: settingsThemeFit,
          monitorIndex: settingsThemeMon,
          targetMonitorIds: settingsTargetMonIds,
          pauseOnBattery: pauseBatteryInput.checked,
          customBgPath: selectedPath,
          keepWidgets: true
        });
        await refreshSettingsThemeData(false);
        toast(res?.status_message || "Đã đổi hình nền (giữ nguyên widget)!");
      } catch (err) {
        toast(`Lỗi đổi hình nền: ${String(err)}`, "err");
      } finally {
        if (btnQuickWpApply.isConnected) btnQuickWpApply.disabled = false;
      }
    });

    btnQuickWpStopVideo.addEventListener("click", async () => {
      ensureSettingsTargetMonIds();
      btnQuickWpStopVideo.disabled = true;
      try {
        for (const mid of settingsTargetMonIds) {
          await invoke("stop_video_wallpaper", { monitorId: mid });
        }
        await refreshSettingsThemeData(false);
        toast("Đã dừng video nền!");
      } catch (err) {
        toast(`Không thể dừng video nền: ${String(err)}`, "err");
      } finally {
        if (btnQuickWpStopVideo.isConnected) btnQuickWpStopVideo.disabled = false;
      }
    });

    btnQuickWpUndo.addEventListener("click", () => {
      btnUndoTheme.click();
    });

    btnApplyTheme.addEventListener("click", async () => {
      ensureSettingsTargetMonIds();
      if (settingsPackId.startsWith("collection:")) {
        const collectionId = settingsPackId.slice(11);
        const targets = [...settingsTargetMonIds];
        const monitors = ensureSettingsTargetMonIds().map((m, i) => ({ ...m, id: settingsMonId(m, i) }));
        const primaryId = (monitors.find((m) => m.primary) || monitors[0])?.id || "IDX:0";
        const targetSet = new Set(targets);
        const monNames = targets.map((id) => {
          const i = monitors.findIndex((m) => m.id === id);
          const idxNum = i >= 0 ? (Number.isInteger(monitors[i].index) ? monitors[i].index : i) : 0;
          return `Màn hình ${idxNum + 1}`;
        }).join(", ");
        btnApplyTheme.disabled = true;
        try {
          const baseContent = await invoke("load_data_file", { filename: "desktop_widgets.txt" });
          if (typeof baseContent !== "string") throw new Error("Không đọc được dữ liệu widget");
          const current = JSON.parse(baseContent || "[]");
          if (!Array.isArray(current)) throw new Error("Dữ liệu widget không hợp lệ");
          const existingOnTargets = current.filter((w) => {
            const widMon = (typeof w?.monitorId === "string" && w.monitorId.trim()) ? w.monitorId.trim() : primaryId;
            return targetSet.has(widMon);
          });
          const presetObj = REFERENCE_WIDGET_PRESETS.find((pk) => pk.id === collectionId);
          const nextCount = presetObj?.items?.length || 0;
          if (existingOnTargets.length > 0) {
            const ok = await confirmDangerAction({
              title: "Xác nhận thay bộ widget",
              desc: `Thao tác này sẽ thay các widget hiện có trên ${monNames}.`,
              scopeLines: [
                `Thay ${existingOnTargets.length} widget hiện tại bằng ${nextCount} widget mới trên ${monNames}`,
                "Giữ nguyên hình nền hiện tại và không ảnh hưởng màn hình khác",
                "Có thể bấm Hoàn tác ngay sau khi áp dụng"
              ],
              confirmLabel: "Thay bộ widget",
              danger: false
            });
            if (!ok) return;
          }
          const widgets = mergeReferenceCollectionWidgets(current, collectionId, targets, monitors);
          lastCollectionUndo = { baseContent: baseContent || "[]" };
          await invoke("save_widget_changes", { baseContent: baseContent || "[]", content: JSON.stringify(widgets) });
          cachedDesktopWidgets = widgets;
          if (!S.enableWidgets) {
            const enabled = { ...S, enableWidgets: true };
            await invoke("save_data_file", { filename: "settings.txt", content: JSON.stringify(enabled, null, 2) });
            S.enableWidgets = true;
            await emit("island-settings", { settings: scrubSettingsForBroadcast(S), changed: "enableWidgets" });
          }
          await invoke("sync_widget_windows");
          renderSettingsThemeUi();
          toast("Đã thay bộ widget · Giữ nguyên hình nền");
        } catch (err) {
          toast(`Không thể thêm bộ widget: ${String(err)}`, "err");
        } finally {
          if (btnApplyTheme.isConnected) btnApplyTheme.disabled = false;
        }
        return;
      }
      const curPack = settingsPacks.find((pk) => pk.id === settingsPackId);
      const isVid = settingsThemeMode === "video";
      const mediaInfo = curPack ? resolveSettingsPackMedia(curPack, isVid, settingsTargetMonIds[0]) : { path: null, exists: false };
      if (isVid) {
        if (!mediaInfo.path) {
          toast("Chưa chọn video cho chủ đề này. Hãy bấm \"Chọn video…\" trước.");
          return;
        }
        if (!mediaInfo.exists) {
          toast("Tệp video đã bị di chuyển hoặc xóa. Hãy bấm \"Chọn lại video…\".");
          return;
        }
      }
      btnApplyTheme.disabled = true;
      try {
        const res = await invoke("apply_theme_pack", {
          packId: settingsPackId,
          mode: settingsThemeMode,
          fitMode: settingsThemeFit,
          monitorIndex: settingsThemeMon,
          targetMonitorIds: settingsTargetMonIds,
          pauseOnBattery: pauseBatteryInput.checked,
          customBgPath: null
        });
        await refreshSettingsThemeData(false);
        toast(res?.status_message || "Đã áp dụng chủ đề!");
      } catch (err) {
        toast(`Lỗi áp dụng chủ đề: ${String(err)}`, "err");
      } finally {
        if (btnApplyTheme.isConnected) btnApplyTheme.disabled = false;
      }
    });

    btnUndoTheme.addEventListener("click", async () => {
      try {
        ensureSettingsTargetMonIds();
        if (settingsPackId.startsWith("collection:") && lastCollectionUndo) {
          const curRaw = await invoke("load_data_file", { filename: "desktop_widgets.txt" }).catch(() => "[]");
          await invoke("save_widget_changes", {
            baseContent: typeof curRaw === "string" ? curRaw : "[]",
            content: lastCollectionUndo.baseContent
          });
          lastCollectionUndo = null;
          await invoke("sync_widget_windows");
          await refreshSettingsThemeData(false);
          toast("Đã hoàn tác bộ widget trước đó!");
          return;
        }
        const res = await invoke("undo_theme_pack", {
          targetMonitorIds: settingsTargetMonIds.length > 0 ? settingsTargetMonIds : null
        });
        await refreshSettingsThemeData(true);
        toast(res?.status_message || "Đã hoàn tác chủ đề trước đó!");
      } catch (err) {
        toast(`Không thể hoàn tác: ${String(err)}`, "err");
      }
    });

    const wpQuickCard = el("div", "desktop-wp-card card");
    wpQuickCard.dataset.settingKey = "quick_wallpaper";
    const wpQuickHead = el("div", "wp-quick-head");
    wpQuickHead.append(
      rowText("Hình nền màn hình", "Đổi ảnh tĩnh hoặc video động (MP4, WebM, MOV) trên từng màn hình mà không mất widget hiện tại."),
      quickWpBadge
    );
    const wpQuickMonRow = el("div", "wp-quick-block");
    wpQuickMonRow.append(el("span", "wp-quick-lbl", "Màn hình áp dụng"), quickWpMonsBar);

    const makeQuickSeg = (id, curVal, opts, onPick) => {
      const seg = el("div", "seg");
      seg.id = id;
      opts.forEach(([v, lbl]) => {
        const b = el("button", curVal === v ? "on" : "", lbl);
        b.type = "button";
        b.dataset.v = v;
        b.setAttribute("aria-pressed", String(curVal === v));
        b.addEventListener("click", () => onPick(v));
        seg.append(b);
      });
      return seg;
    };
    const quickModeSeg = makeQuickSeg("quickWpMode", settingsThemeMode, [["static", "Ảnh tĩnh"], ["video", "Video động"]], (v) => {
      settingsThemeMode = v === "video" ? "video" : "static";
      modeSel.value = settingsThemeMode;
      renderSettingsThemeUi();
    });
    const quickFitSeg = makeQuickSeg("quickWpFit", settingsThemeFit, [["fill", "Phủ kín"], ["fit", "Vừa khung"]], (v) => {
      settingsThemeFit = v === "fit" ? "fit" : "fill";
      fitSel.value = settingsThemeFit;
      renderQuickWpCard();
    });
    const wpQuickGrid = el("div", "wp-quick-grid");
    const wpFieldMode = el("div", "wp-quick-block");
    wpFieldMode.append(el("span", "wp-quick-lbl", "Loại hình nền"), quickModeSeg);
    const wpFieldFit = el("div", "wp-quick-block");
    wpFieldFit.append(el("span", "wp-quick-lbl", "Cách hiển thị"), quickFitSeg);
    wpQuickGrid.append(wpFieldMode, wpFieldFit);

    const wpQuickBox = el("div", "wp-quick-box");
    const wpQuickActions = el("div", "wp-quick-actions");
    wpQuickActions.append(btnQuickWpPick, btnQuickWpStopVideo, btnQuickWpUndo, btnQuickWpApply);
    wpQuickBox.append(quickWpFileInfo, wpQuickActions);
    wpQuickCard.append(wpQuickHead, wpQuickMonRow, wpQuickGrid, wpQuickBox);

    const presetRow = el("div", "desktop-setup card");
    const intro = el("div", "desktop-intro");
    intro.append(el("div", "desktop-eyebrow", "CHỦ ĐỀ & BỐ CỤC WIDGET"), el("h2", "", "Chủ đề trọn bộ & Bộ Widget"), el("p", "row-d", "Chọn bộ widget dựng sẵn cho desktop. Để đổi riêng ảnh hoặc video nền, dùng khung Hình nền ngay phía trên."));
    function step(number, title, description, ...controls) {
      const block = el("section", "desktop-step");
      const heading = el("div", "desktop-step-heading");
      heading.append(el("span", "desktop-step-number", number), rowText(title, description));
      block.append(heading, ...controls); return block;
    }
    const fields = el("div", "desktop-fields");
    function field(title, control) {
      const label = el("label", "desktop-field"); label.append(el("span", "", title), control); return label;
    }
    fields.append(field("Loại hình nền", modeSel), field("Cách hiển thị", fitSel));
    const media = el("div", "desktop-media");
    const mediaActions = el("div", "desktop-media-actions"); mediaActions.append(btnPickBg, btnClearBg);
    media.append(mediaInfoLbl, mediaActions);
    const computeWallpaperPauseMode = (enabled, scope) =>
      enabled === false ? "off" : scope === "monitor" ? "monitor" : "all";
    const perfBadge = el("span", "desktop-auto-badge", "TỰ ĐỘNG");
    const perfText = rowText(
      "Nhường tài nguyên cho game",
      "Tạm dừng toàn bộ video nền khi mở app toàn màn hình hoặc phóng to. Tự phát tiếp khi trở về desktop."
    );
    const performance = el("div", "desktop-performance");
    performance.append(perfBadge, perfText, pauseBatteryLabel);
    const footer = el("div", "desktop-apply");
    themeStatusNote.setAttribute("role", "status"); themeStatusNote.setAttribute("aria-live", "polite");
    btnApplyTheme.querySelector("span").textContent = "Áp dụng cho màn đã chọn";
    footer.append(themeStatusNote, btnUndoTheme, btnApplyTheme);
    const backgroundStep = step("3", "Chọn hình nền", "Video cần do bạn chọn từ máy. Ảnh tĩnh sẽ thay hình nền Windows trên màn đã chọn.", fields, media);
    presetRow.append(intro, packSel,
      step("1", "Chọn chủ đề", "Áp dụng sẵn vị trí, màu sắc và kiểu widget. Bạn vẫn có thể sửa từng widget.", themeChoices),
      step("2", "Chọn màn hình", "Áp dụng cho màn đã chọn. Các bộ chỉ widget sẽ giữ nguyên hình nền.", monPickerBar),
      backgroundStep,
      performance, footer);

    let wallpaperPauseScopeRow = null;
    const syncWallpaperPauseUI = () => {
      const enabled = S.wallpaperPauseOnFullApp !== false;
      const scope = S.wallpaperPauseScope === "monitor" ? "monitor" : "all";
      perfBadge.textContent = enabled ? "TỰ ĐỘNG" : "ĐANG TẮT";
      perfBadge.classList.toggle("is-off", !enabled);
      const perfDesc = perfText.querySelector(".row-d");
      if (perfDesc) {
        perfDesc.textContent = !enabled
          ? "Hình nền động vẫn tiếp tục chạy ngay cả khi bạn mở app toàn màn hình hoặc phóng to."
          : scope === "monitor"
            ? "Dừng video trên màn hình có game toàn màn hình hoặc cửa sổ phóng to. Tự phát tiếp khi trở về desktop."
            : "Tạm dừng toàn bộ video nền khi mở app toàn màn hình hoặc phóng to ở bất kỳ màn nào. Tự phát tiếp khi trở về desktop.";
      }
      if (wallpaperPauseScopeRow) {
        wallpaperPauseScopeRow.classList.toggle("is-disabled", !enabled);
        wallpaperPauseScopeRow.querySelectorAll("button").forEach((btn) => {
          btn.disabled = !enabled;
        });
      }
    };
    const wallpaperPauseToggleRow = toggleRow(
      "wallpaperPauseOnFullApp",
      "Tự dừng hình nền động khi mở full app",
      "Tạm dừng giải mã video nền khi có ứng dụng toàn màn hình hoặc phóng to để tiết kiệm CPU/GPU; tự phát tiếp khi trở về desktop.",
      {
        after: (v) => {
          syncWallpaperPauseUI();
          invoke("set_wallpaper_pause_policy", {
            mode: computeWallpaperPauseMode(!!v, S.wallpaperPauseScope)
          }).catch(() => {});
        }
      }
    );
    wallpaperPauseScopeRow = segBlockRow(
      "wallpaperPauseScope",
      "Phạm vi tạm dừng hình nền động",
      "Tất cả màn hình sẽ tắt hẳn bộ giải mã dùng chung để tiết kiệm tối đa tài nguyên; Chỉ màn hình bị che giữ màn phụ tiếp tục phát.",
      [
        ["all", "Tất cả màn hình · tiết kiệm tối đa"],
        ["monitor", "Chỉ màn hình bị che"]
      ],
      (nextScope) => {
        syncWallpaperPauseUI();
        invoke("set_wallpaper_pause_policy", {
          mode: computeWallpaperPauseMode(S.wallpaperPauseOnFullApp !== false, nextScope)
        }).catch(() => {});
      }
    );
    syncWallpaperPauseUI();

    renderSettingsMonPicker();
    refreshSettingsThemeData(true);
    {
      let desktopPageActive = true;
      pageCleanups.push(() => { desktopPageActive = false; });
      listen("island-theme-applied", () => {
        if (!desktopPageActive || !packSel.isConnected) return;
        refreshSettingsThemeData(false);
      }).then((unlisten) => {
        if (desktopPageActive) pageCleanups.push(unlisten);
        else try { unlisten(); } catch (_) {}
      }).catch(() => {});
      listen("island-monitors-changed", () => {
        if (!desktopPageActive || !monPickerBar.isConnected) return;
        loadSettingsMonitors();
      }).then((unlisten) => {
        if (desktopPageActive) pageCleanups.push(unlisten);
        else try { unlisten(); } catch (_) {}
      }).catch(() => {});
    }

    const addCalWidgetRow = el("div", "row");
    addCalWidgetRow.dataset.settingKey = "smart_calendar";
    addCalWidgetRow.appendChild(rowText(
      "Widget Lịch Âm / Dương thông minh",
      "Xem lịch Việt Nam (Dương lịch, Âm lịch, tháng nhuận), ghi chú và đồng bộ Google Calendar ngay trên màn hình nền"
    ));
    const btnAddCalWid = el("button", "btn", `${uxSvg("calendar", 13)}<span>Thêm Widget Lịch (Âm/Dương)</span>`);
    btnAddCalWid.type = "button";
    btnAddCalWid.addEventListener("click", async () => {
      btnAddCalWid.disabled = true;
      try {
        ensureSettingsTargetMonIds();
        const mons = ensureSettingsTargetMonIds().map((m, i) => ({ ...m, id: settingsMonId(m, i) }));
        const targetId = settingsTargetMonIds[0] || mons[0]?.id || "IDX:0";
        const baseContent = await invoke("load_data_file", { filename: "desktop_widgets.txt" }).catch(() => "[]");
        let list = [];
        try { list = JSON.parse(baseContent || "[]"); } catch (_) {}
        if (!Array.isArray(list)) list = [];
        const existingCal = list.find((w) => w?.type === "smart_calendar" && (w.monitorId || mons[0]?.id || "IDX:0") === targetId);
        if (existingCal) {
          toast("Màn hình này đã có Widget Lịch Âm / Dương. Đang mở Thư viện Widget để bạn điều chỉnh!");
          if (!S.enableWidgets) set("enableWidgets", true);
          await invoke("sync_widget_windows").catch(() => {});
          emit("island-open-widget-gallery", { view: "active" }).catch(() => {});
          return;
        }
        const newWid = {
          id: `cal_${Date.now().toString(36)}`,
          type: "smart_calendar",
          size: "md",
          style: S.widgetsStyle || "original",
          monitorId: targetId,
          calendarDisplay: "both",
          x: 40,
          y: 40
        };
        const nextList = [...list, newWid];
        await invoke("save_widget_changes", { baseContent: typeof baseContent === "string" ? baseContent : "[]", content: JSON.stringify(nextList) });
        cachedDesktopWidgets = nextList;
        if (!S.enableWidgets) set("enableWidgets", true);
        await invoke("sync_widget_windows").catch(() => {});
        renderSettingsThemeUi();
        toast("Đã thêm Widget Lịch Âm / Dương lên màn hình đã chọn!");
      } catch (err) {
        toast(`Không thể thêm Widget Lịch: ${String(err)}`, "err");
      } finally {
        if (btnAddCalWid.isConnected) btnAddCalWid.disabled = false;
      }
    });
    addCalWidgetRow.appendChild(btnAddCalWid);

    const scRow = el("div", "row");
    scRow.appendChild(rowText("Khôi phục các cửa sổ đang cất", "Đưa toàn bộ cửa sổ thu gọn ở cạnh trái trở lại vị trí bình đầu"));
    const btnUnpark = el("button", "btn", '<svg class="btn-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg><span>Khôi phục mọi cửa sổ</span>');
    btnUnpark.addEventListener("click", async () => {
      await invoke("scene_unpark_all").catch(() => {});
      toast("Đã khôi phục toàn bộ cửa sổ!");
    });
    scRow.appendChild(btnUnpark);

    const widgetsDisabled = !S.enableWidgets;
    const widStyleRow = segRow("widgetsStyle", "Phong cách khung Widget", "Original thanh lịch, Crystal kính pha lê, Obsidian tối sâu hoặc Kính lỏng CSS bo 24–26px (giữ nguyên widget đã ghim riêng)", [
      ["original", "Original"], ["crystal", "Crystal"], ["obsidian", "Obsidian"], ["liquid_glass", "Kính lỏng"]
    ]);
    const widTopmostRow = toggleRow("widgetsTopmost", "Giữ Widget luôn nổi trên cửa sổ khác", "Bật để ghim nổi lên trên; tắt để nằm nền màn hình");
    if (widgetsDisabled) {
      setRowDisabled(widStyleRow, true);
      setRowDisabled(widTopmostRow, true);
    }

    const sceneEnableRow = toggleRow("enableScene", "Bật Xem nhanh cửa sổ ở cạnh trái", "Hiển thị thẻ thu nhỏ để chuyển nhanh cửa sổ đang mở hoặc gom nhóm ứng dụng", {
      after: () => renderPage()
    });
    if (!S.enableScene) setRowDisabled(scRow, true);
    const desktopAdv = advancedGroup(
      "Tùy chọn nâng cao (khung widget & xem nhanh cửa sổ)",
      widTopmostRow,
      desktopIconsRow,
      sceneEnableRow,
      !S.enableScene ? disabledReasonNote("Đang tắt Xem nhanh cửa sổ. Bật lên nếu cần nút khôi phục các cửa sổ đang thu gọn.") : null,
      scRow
    );

    p.append(
      sectionLabel("Hình nền (Ảnh tĩnh & Video động)"),
      wpQuickCard,
      sectionLabel("Chủ đề & Bộ Widget dựng sẵn"),
      presetRow,
      sectionLabel("Widget trên màn hình nền"),
      card(
        toggleRow("enableWidgets", "Bật lớp Widget trên màn hình nền", "Hiển thị đồng hồ, thời tiết, ghi chú và lịch trên desktop; vùng trống tự xuyên chuột.", {
          after: () => renderPage()
        }),
        widgetsDisabled ? disabledReasonNote("Đang tắt Widget màn hình nền. Bật công tắc phía trên để chọn kiểu khung và quản lý từng widget.") : null,
        widStyleRow,
        addCalWidgetRow,
        galRow,
        desktopAdv
      ),
      sectionLabel("Tiết kiệm tài nguyên cho hình nền động"),
      card(
        wallpaperPauseToggleRow,
        !S.wallpaperPauseOnFullApp ? disabledReasonNote("Tự tạm dừng đang tắt. Hình nền động sẽ chạy liên tục kể cả khi mở ứng dụng toàn màn hình.") : null,
        wallpaperPauseScopeRow
      )
    );
  },

  ai(p) {
    const PROMPT_PRESETS = [
      { id: "general", label: "Hỏi nhanh", desc: "Giải đáp trực tiếp, ngắn gọn bằng tiếng Việt", prompt: "Bạn là Nimovay AI Assistant - một trợ lý thông minh trên Desktop Windows. Hãy trả lời ngắn gọn, chuẩn xác, súc tích bằng tiếng Việt." },
      { id: "translate", label: "Dịch đoạn văn", desc: "Dịch tự nhiên Việt - Anh - Trung - Nhật", prompt: "Bạn là chuyên gia biên dịch song ngữ Việt - Anh - Trung - Nhật. Hãy dịch tự nhiên, giữ nguyên sắc thái ngữ cảnh và giải thích thuật ngữ nếu cần." },
      { id: "summary", label: "Tóm tắt nội dung", desc: "Rút gọn ý chính và hành động quan trọng", prompt: "Hãy tóm tắt mọi nội dung được cung cấp thành các gạch đầu dòng ngắn gọn, làm nổi bật số liệu, kết luận và hành động quan trọng bằng tiếng Việt." },
      { id: "coder", label: "Hỗ trợ kỹ thuật", prompt: "Bạn là chuyên gia phần mềm Rust, JavaScript, TypeScript và hệ thống Windows. Trả lời thẳng trọng tâm, đưa mã nguồn sạch, giải thích ngắn gọn nguyên nhân và cách sửa.", desc: "Giải thích code và gỡ lỗi hệ thống" }
    ];

    const aiStatusRow = el("div", "row");
    const activeModelObj = AI_MODELS.find((m) => m.id === S.aiModel) || AI_MODELS[0];
    aiStatusRow.appendChild(rowText(
      `<span class="status-dot on" aria-hidden="true"></span>Trợ lý AI sẵn sàng (${activeModelObj?.name || "Mặc định"})`,
      "Dùng để hỏi đáp nhanh, dịch thuật và tóm tắt văn bản. Bấm Alt + Space ở bất kỳ đâu để gọi nhanh trên tai thỏ."
    ));
    const btnOpenAi = el("button", "btn primary", `${uxSvg("spark", 13)}<span>Mở Trợ lý trên Tai thỏ</span>`);
    btnOpenAi.type = "button";
    btnOpenAi.addEventListener("click", () => {
      emit("island-action", { type: "open_page", page: "ai" }).catch(() => {});
      toast("Đang mở Trợ lý AI trên tai thỏ (Alt + Space)");
    });
    aiStatusRow.appendChild(btnOpenAi);

    const quickTaskRow = el("div", "row col");
    quickTaskRow.dataset.settingKey = "aiSystemPrompt";
    quickTaskRow.appendChild(rowText("Tác vụ mẫu dùng nhanh", "Chọn một tình huống phổ biến để áp dụng ngay và mở khung trò chuyện trên tai thỏ"));
    const quickGrid = el("div", "ai-quick-tasks");
    PROMPT_PRESETS.slice(0, 3).forEach((pr) => {
      const b = el("button", "btn", `<span>${pr.label}</span>`);
      b.type = "button";
      b.title = pr.desc;
      b.addEventListener("click", () => {
        set("aiSystemPrompt", pr.prompt);
        emit("island-action", { type: "open_page", page: "ai" }).catch(() => {});
        toast(`Đã chọn chế độ "${pr.label}" và mở Trợ lý AI`);
        renderPage();
      });
      quickGrid.appendChild(b);
    });
    quickTaskRow.appendChild(quickGrid);

    // Chọn Mô hình AI
    const modelRow = el("div", "row col");
    modelRow.dataset.settingKey = "aiModel";
    modelRow.appendChild(rowText(
      "Bộ não AI mặc định",
      "Chuyển đổi giữa các bộ não xử lý khác nhau (cũng đổi nhanh được ngay trên tai thỏ)"
    ));
    const modelGrid = el("div", "ai-model-card-grid");
    const curModel = AI_MODELS.some((m) => m.id === S.aiModel) ? S.aiModel : "ag/gemini-3.8-flash";
    AI_MODELS.forEach((m) => {
      const isAct = curModel === m.id;
      const btn = el("button", "ai-model-card" + (isAct ? " active" : ""));
      btn.type = "button";
      btn.innerHTML = `
        <div class="ai-model-card-top">
          <span class="ai-model-card-name">${m.name}</span>
          <span class="ai-model-card-tag">${isAct ? `${uxSvg("check", 12)} Đang dùng` : m.tag}</span>
        </div>
        <div class="ai-model-card-desc">${m.desc}</div>
      `;
      btn.addEventListener("click", () => {
        set("aiModel", m.id);
        toast(`Đã chọn bộ não AI: ${m.name}`);
        renderPage();
      });
      modelGrid.appendChild(btn);
    });
    modelRow.appendChild(modelGrid);

    const thinkDescMap = {
      fast: "Nhanh: Trả lời trực tiếp tức thì",
      low: "Thấp: Suy luận ngắn gọn cho câu hỏi đơn giản",
      medium: "Vừa: Cân bằng tốc độ và độ chi tiết",
      high: "Sâu: Phân tích kỹ nhiều bước cho bài toán khó"
    };

    const curSizeKey = (Number(S.aiHeight) || 220) >= 400 ? "large" : ((Number(S.aiHeight) || 220) >= 300 ? "medium" : "compact");
    const sizeRow = el("div", "row col");
    sizeRow.dataset.settingKey = "aiWidth";
    sizeRow.appendChild(rowText("Kích thước khung trò chuyện AI", "Cũng có thể kéo trực tiếp cạnh đáy tai thỏ để chỉnh tự do"));
    const sizeSeg = el("div", "seg full");
    [
      { id: "compact", w: 520, h: 220, label: "Nhỏ gọn (520×220)" },
      { id: "medium", w: 580, h: 320, label: "Tiêu chuẩn (580×320)" },
      { id: "large", w: 640, h: 440, label: "Mở rộng (640×440)" }
    ].forEach((sz) => {
      const b = el("button", curSizeKey === sz.id ? "on" : "", sz.label);
      b.type = "button";
      b.addEventListener("click", () => {
        S.aiWidth = sz.w;
        S.aiHeight = sz.h;
        commit("aiWidth");
        toast(`Khung AI: ${sz.w}×${sz.h}`);
        renderPage();
      });
      sizeSeg.appendChild(b);
    });
    sizeRow.appendChild(sizeSeg);

    const promptRow = el("div", "row col");
    promptRow.appendChild(rowText("Hướng dẫn phong cách trả lời riêng", "Chọn mẫu sẵn có hoặc viết yêu cầu riêng về cách AI xưng hô và trình bày"));
    const ta = el("textarea", "cfg-textarea");
    ta.rows = 3;
    ta.placeholder = "Ví dụ: Trả lời ngắn gọn bằng tiếng Việt, ưu tiên ví dụ dễ hiểu...";
    ta.value = S.aiSystemPrompt || PROMPT_PRESETS[0].prompt;

    const presetsWrap = el("div", "prompt-presets-row");
    PROMPT_PRESETS.forEach((pr) => {
      const isAct = (S.aiSystemPrompt || "").trim() === pr.prompt;
      const pb = el("button", "prompt-preset-btn" + (isAct ? " active" : ""), pr.label);
      pb.type = "button";
      pb.addEventListener("click", () => {
        ta.value = pr.prompt;
        set("aiSystemPrompt", pr.prompt);
        toast(`Đã áp dụng mẫu: ${pr.label}`);
        renderPage();
      });
      presetsWrap.appendChild(pb);
    });
    ta.addEventListener("change", () => {
      set("aiSystemPrompt", ta.value.trim() || PROMPT_PRESETS[0].prompt);
      toast("Đã lưu hướng dẫn AI!");
    });
    promptRow.append(presetsWrap, ta);

    const clearHistRow = el("div", "row");
    clearHistRow.appendChild(rowText("Xóa lịch sử trò chuyện AI", "Xóa toàn bộ các cuộc trò chuyện đã lưu trên máy"));
    const btnClrHist = el("button", "btn danger", `${uxSvg("trash", 13)}<span>Xóa lịch sử</span>`);
    btnClrHist.type = "button";
    btnClrHist.addEventListener("click", async () => {
      const ok = await confirmDangerAction({
        title: "Xóa lịch sử trò chuyện AI?",
        desc: "Thao tác này sẽ xóa toàn bộ tin nhắn đã lưu với Trợ lý AI.",
        scopeLines: ["Làm trống hội thoại hiện tại trên tai thỏ", "Xóa lịch sử đã lưu trên máy (không thể hoàn tác)"],
        confirmLabel: "Xóa lịch sử",
        danger: true
      });
      if (!ok) return;
      emit("island-action", { type: "ai_clear_history" }).catch(() => {});
      toast("Đã xóa toàn bộ lịch sử trò chuyện AI");
    });
    clearHistRow.appendChild(btnClrHist);

    const aiAdv = advancedGroup(
      "Tùy chọn nâng cao (mô hình, mức phân tích & phong cách trả lời)",
      modelRow,
      segBlockRow("aiThinkingLevel", "Độ sâu phân tích câu hỏi", thinkDescMap[S.aiThinkingLevel || "high"] || thinkDescMap.high, [
        ["fast", "Nhanh"],
        ["low", "Thấp"],
        ["medium", "Vừa"],
        ["high", "Sâu (Tối đa)"]
      ], () => renderPage()),
      toggleRow("aiStream", "Hiện chữ dần khi AI đang trả lời", "Hiển thị từng câu ngay khi AI vừa nghĩ xong thay vì chờ xong toàn bộ"),
      sizeRow,
      promptRow
    );

    p.append(
      sectionLabel("Bắt đầu nhanh với Trợ lý AI"),
      card(
        aiStatusRow,
        quickTaskRow,
        toggleRow("aiSaveHistory", "Tự động lưu lịch sử trò chuyện", "Giữ lại 20 tin nhắn gần nhất để xem tiếp khi mở lại app"),
        clearHistRow,
        aiAdv
      )
    );
  },

  productivity(p) {
    if (activeSubTab.productivity === "notifications") activeSubTab.productivity = "calendar";
    const { bar: prodBar, curTab: prodTab } = subTabBar("productivity", [
      ["calendar", "Lịch & Google Calendar"],
      ["tasks", "Công việc & Google Tasks"],
      ["focus", "Tập trung & Sức khỏe"]
    ]);
    p.appendChild(prodBar);

    if (prodTab === "calendar") {
      const calRow = el("div", "row col");
      calRow.appendChild(buildCalendarPreview());

      const calSyncCard = el("div", "card");
      const gcalStatusRow = el("div", "row connection-row");
      const gcalDetailsWrap = el("div", "gcal-details-wrap");
      const gcalConflictWrap = el("div", "gcal-conflict-wrap");

      async function runGcalAuth() {
        if (isGoogleCalAuthBusy) return false;
        isGoogleCalAuthBusy = true;
        renderGoogleCalendarSection();
        try {
          const res = await invoke("google_calendar_start_auth", {
            clientId: (S.googleClientId || "").trim() || null,
            clientSecret: (S.googleClientSecret || "").trim() || null
          });
          if (res) googleCalendarStatus = res;
          const freshState = await invoke("calendar_get_state").catch(() => null);
          if (freshState) calendarStoreState = freshState;
          if (res?.last_error) {
            toast(res.last_error, "err");
          } else {
            toast(`Đã kết nối Google Calendar${res?.email ? ` (${res.email})` : ""}!`);
          }
          return !res?.last_error;
        } catch (err) {
          toast(`Không thể kết nối: ${String(err)}`, "err");
          return false;
        } finally {
          isGoogleCalAuthBusy = false;
          renderGoogleCalendarSection();
        }
      }

      function renderGoogleCalendarSection() {
        gcalStatusRow.replaceChildren();
        gcalDetailsWrap.replaceChildren();
        gcalConflictWrap.replaceChildren();

        const st = googleCalendarStatus || {};
        const store = calendarStoreState || {};
        const pendingCount = Number(store.pending_count || 0);
        const descParts = [];
        if (st.connected) {
          descParts.push("Đồng bộ 2 chiều với lịch trên điện thoại và trình duyệt");
          if (st.last_sync) descParts.push(`Lần cuối: ${st.last_sync}`);
          if (pendingCount > 0) descParts.push(`${pendingCount} thay đổi đang chờ gửi lại`);
        } else {
          descParts.push("Đăng nhập Google để xem và thêm sự kiện trực tiếp từ Widget Lịch Âm / Dương");
        }
        if (st.last_error) descParts.push(`Lưu ý: ${st.last_error}`);
        const gcalTextBox = el("div", "row-txt");
        const gcalTitleEl = el("div", "row-t");
        const gcalDot = el("span", "status-dot" + (st.connected ? " on" : ""));
        gcalDot.setAttribute("aria-hidden", "true");
        gcalTitleEl.append(
          gcalDot,
          document.createTextNode(
            st.connected
              ? `Đã kết nối Google Calendar${st.email ? `: ${st.email}` : ""}`
              : "Chưa kết nối Google Calendar"
          )
        );
        const gcalDescEl = el("div", "row-d");
        gcalDescEl.textContent = descParts.join(" · ");
        gcalTextBox.append(gcalTitleEl, gcalDescEl);
        gcalStatusRow.appendChild(gcalTextBox);

        const actions = el("div", "connection-actions");
        if (st.connected) {
          const btnSyncCal = createMorphActionBtn(`${uxSvg("sync", 13)}<span>Đồng bộ ngay</span>`, async () => {
            try {
              const res = await invoke("google_calendar_sync");
              if (res?.status) googleCalendarStatus = res.status;
              if (res?.state) calendarStoreState = res.state;
              toast(res?.synced_summary || "Đã đồng bộ Google Calendar");
              renderGoogleCalendarSection();
              return true;
            } catch (err) {
              const [stRes, storeRes] = await Promise.allSettled([
                invoke("google_calendar_get_status"),
                invoke("calendar_get_state")
              ]);
              if (stRes.status === "fulfilled" && stRes.value && typeof stRes.value === "object") {
                googleCalendarStatus = stRes.value;
              } else {
                googleCalendarStatus = { ...googleCalendarStatus, last_error: String(err) };
              }
              if (storeRes.status === "fulfilled" && storeRes.value && typeof storeRes.value === "object") {
                calendarStoreState = storeRes.value;
              }
              toast(`Không thể đồng bộ: ${String(err)}`, "err");
              renderGoogleCalendarSection();
              return false;
            }
          });
          const btnDiscCal = el("button", "btn danger", "Ngắt kết nối");
          btnDiscCal.type = "button";
          btnDiscCal.addEventListener("click", async () => {
            const ok = await confirmDangerAction({
              title: "Ngắt kết nối Google Calendar?",
              desc: "Nimovay sẽ xóa phiên đăng nhập Google Calendar trên máy này. Các sự kiện cục bộ vẫn được giữ lại.",
              scopeLines: ["Dừng đồng bộ 2 chiều với Google Calendar", "Giữ nguyên sự kiện tạo cục bộ trên máy"],
              confirmLabel: "Ngắt kết nối",
              danger: true
            });
            if (!ok) return;
            await invoke("google_calendar_disconnect").catch(() => {});
            googleCalendarStatus = { ...googleCalendarStatus, connected: false, email: "", last_sync: "", last_error: "", error_kind: "", action_url: "", calendars: [], selected_calendar_ids: [], conflicts: 0 };
            toast("Đã ngắt kết nối Google Calendar");
            renderGoogleCalendarSection();
          });
          actions.append(btnSyncCal, btnDiscCal);
        } else {
          const btnConnectCal = el("button", "btn primary", `${uxSvg("calendar", 13)}<span>Kết nối Google Calendar</span>`);
          btnConnectCal.type = "button";
          btnConnectCal.disabled = isGoogleCalAuthBusy;
          btnConnectCal.addEventListener("click", () => { void runGcalAuth(); });
          actions.appendChild(btnConnectCal);
        }
        gcalStatusRow.appendChild(actions);

        const rawErr = String(st.last_error || "").trim();
        if (rawErr) {
          const errBox = el("div", "gcal-error-box");
          const errTitle = el("div", "gcal-error-title");
          errTitle.innerHTML = uxSvg("alert", 14);
          errTitle.appendChild(document.createTextNode(" Đồng bộ Google Calendar gặp lỗi"));
          const errDesc = el("div", "gcal-error-desc");
          errDesc.textContent = rawErr;
          errBox.append(errTitle, errDesc);

          const rawUrl = String(st.action_url || "").trim();
          const hasConsoleUrl = /^https:\/\/console\.(cloud|developers)\.google\.com\//.test(rawUrl);
          const safeConsoleUrl = hasConsoleUrl
            ? rawUrl
            : "https://console.cloud.google.com/apis/library/calendar-json.googleapis.com";
          if (st.error_kind === "api_disabled" || hasConsoleUrl || st.connected) {
            const errActions = el("div", "gcal-error-actions");
            if (st.error_kind === "api_disabled" || hasConsoleUrl) {
              const btnConsole = el("button", "btn primary", "Mở Google Cloud Console để bật Calendar API");
              btnConsole.type = "button";
              btnConsole.addEventListener("click", () => {
                if (isSafeExternalHttpUrl(safeConsoleUrl)) {
                  invoke("open_path_in_explorer", { path: safeConsoleUrl }).catch((e) => toast(String(e), "err"));
                }
              });
              errActions.appendChild(btnConsole);
            }
            if (st.connected) {
              const btnReauth = el("button", "btn", "Cấp quyền lại Google Calendar");
              btnReauth.type = "button";
              btnReauth.disabled = isGoogleCalAuthBusy;
              btnReauth.addEventListener("click", () => { void runGcalAuth(); });
              errActions.appendChild(btnReauth);
            }
            errBox.appendChild(errActions);
          }
          gcalDetailsWrap.appendChild(errBox);
        }

        const cals = Array.isArray(st.calendars) && st.calendars.length ? st.calendars : (Array.isArray(store.calendars) ? store.calendars : []);
        if (st.connected && cals.length > 0) {
          const selSet = new Set(Array.isArray(st.selected_calendar_ids) ? st.selected_calendar_ids : cals.filter((c) => c.selected !== false).map((c) => c.id));
          const calListRow = el("div", "row col");
          calListRow.appendChild(rowText("Chọn lịch hiển thị & đồng bộ", "Lịch chỉ xem (ví dụ ngày lễ) không thể tạo hoặc sửa sự kiện từ Nimovay"));
          const listBox = el("div", "gcal-cal-list");
          cals.forEach((c) => {
            const writable = c.writable !== false && (c.access_role === "owner" || c.access_role === "writer" || c.writable === true);
            const item = el("label", "gcal-cal-item");
            const cb = document.createElement("input");
            cb.type = "checkbox";
            cb.checked = selSet.has(c.id);
            cb.addEventListener("change", async () => {
              if (cb.checked) selSet.add(c.id);
              else selSet.delete(c.id);
              try {
                const updated = await invoke("google_calendar_update_prefs", {
                  selectedCalendarIds: [...selSet],
                  writableCalendarId: st.writable_calendar_id || null
                });
                if (updated) googleCalendarStatus = updated;
                if (cb.checked && c.id !== "local") {
                  toast("Đang đồng bộ lịch vừa chọn...");
                  const res = await invoke("google_calendar_sync");
                  if (res?.status) googleCalendarStatus = res.status;
                  if (res?.state) calendarStoreState = res.state;
                  toast(res?.synced_summary || "Đã đồng bộ lịch vừa chọn");
                  renderGoogleCalendarSection();
                } else {
                  toast("Đã cập nhật danh sách lịch đồng bộ");
                }
              } catch (err) {
                toast(String(err), "err");
              }
            });
            const dot = el("span", "gcal-cal-dot");
            const safeDotColor = /^#[0-9a-fA-F]{3,8}$/.test(String(c.background_color || "").trim())
              ? String(c.background_color).trim()
              : "#0a84ff";
            dot.style.background = safeDotColor;
            const name = el("span", "gcal-cal-name", "");
            name.textContent = c.summary || c.id;
            const roleTag = el("span", "gcal-cal-role" + (writable ? "" : " is-ro"), writable ? "Đọc & Ghi" : "Chỉ xem");
            item.append(cb, dot, name, roleTag);
            listBox.appendChild(item);
          });
          calListRow.appendChild(listBox);

          const writableCals = cals.filter((c) => c.writable !== false && (c.access_role === "owner" || c.access_role === "writer" || c.writable === true));
          if (writableCals.length > 0) {
            const defRow = el("div", "row");
            defRow.appendChild(rowText("Lịch mặc định khi thêm sự kiện mới", "Áp dụng khi bấm '+ Thêm lịch' từ Widget Lịch"));
            const defSel = el("select", "num-sel");
            writableCals.forEach((c) => {
              const op = document.createElement("option");
              op.value = c.id;
              op.textContent = c.summary || c.id;
              defSel.appendChild(op);
            });
            defSel.value = st.writable_calendar_id || writableCals[0].id;
            defSel.addEventListener("change", async () => {
              try {
                const updated = await invoke("google_calendar_update_prefs", {
                  selectedCalendarIds: [...selSet],
                  writableCalendarId: defSel.value
                });
                if (updated) googleCalendarStatus = updated;
                toast("Đã chọn lịch mặc định khi thêm sự kiện");
              } catch (err) {
                toast(String(err), "err");
              }
            });
            defRow.appendChild(defSel);
            gcalDetailsWrap.append(calListRow, defRow);
          } else {
            gcalDetailsWrap.appendChild(calListRow);
          }
        }

        const conflicts = Array.isArray(store.conflicts) ? store.conflicts : [];
        if (conflicts.length > 0) {
          const cHdr = el("div", "gcal-conflict-hdr", `${uxSvg("alert", 14)}<span>Phát hiện ${conflicts.length} xung đột đồng bộ cần bạn chọn</span>`);
          gcalConflictWrap.appendChild(cHdr);
          conflicts.forEach((cf) => {
            const cardEl = el("div", "gcal-conflict-card");
            const titleEl = el("div", "gcal-conflict-title");
            titleEl.textContent = cf.local_event?.title || cf.remote_event?.title || "Sự kiện xung đột";
            const diffEl = el("div", "gcal-conflict-diff");
            const fmtEvMoment = (ev) => {
              if (!ev) return "?";
              const d = ev.start_date || ev.start || "?";
              if (ev.all_day) return `${d} (Cả ngày)`;
              const t = ev.start_time || "";
              return t ? `${d} ${t}` : d;
            };
            diffEl.textContent = `Trên máy: ${fmtEvMoment(cf.local_event)} · Google Calendar: ${fmtEvMoment(cf.remote_event)}`;
            const btns = el("div", "gcal-conflict-btns");
            const bLocal = el("button", "btn", "Giữ bản trên máy");
            bLocal.type = "button";
            bLocal.addEventListener("click", async () => {
              try {
                const res = await invoke("calendar_resolve_conflict", { eventId: cf.event_id, resolution: "keep_local" });
                if (res?.state) calendarStoreState = res.state;
                toast("Đã giữ bản trên máy");
                renderGoogleCalendarSection();
              } catch (err) {
                toast(String(err), "err");
              }
            });
            const bRemote = el("button", "btn primary", "Dùng bản Google Calendar");
            bRemote.type = "button";
            bRemote.addEventListener("click", async () => {
              try {
                const res = await invoke("calendar_resolve_conflict", { eventId: cf.event_id, resolution: "keep_remote" });
                if (res?.state) calendarStoreState = res.state;
                toast("Đã cập nhật theo bản Google Calendar");
                renderGoogleCalendarSection();
              } catch (err) {
                toast(String(err), "err");
              }
            });
            btns.append(bLocal, bRemote);
            cardEl.append(titleEl, diffEl, btns);
            gcalConflictWrap.appendChild(cardEl);
          });
        }
      }

      calSyncCard.append(gcalStatusRow, gcalDetailsWrap, gcalConflictWrap);
      renderGoogleCalendarSection();
      Promise.allSettled([
        invoke("google_calendar_get_status"),
        invoke("calendar_get_state")
      ]).then(([stRes, storeRes]) => {
        if (stRes.status === "fulfilled" && stRes.value && typeof stRes.value === "object") {
          googleCalendarStatus = stRes.value;
        }
        if (storeRes.status === "fulfilled" && storeRes.value && typeof storeRes.value === "object") {
          calendarStoreState = storeRes.value;
        }
        if (calSyncCard.isConnected) renderGoogleCalendarSection();
      });

      const advCalOauth = advancedGroup(
        "Tùy chọn nâng cao (mã kết nối Google riêng — dùng chung với Google Tasks)",
        rowText("Tùy chỉnh khóa Google Desktop", "Chỉ dùng nếu bạn muốn dùng dự án Google Cloud cá nhân thay cho khóa mặc định.")
      );
      calSyncCard.appendChild(advCalOauth);

      p.append(
        sectionLabel("Đồng bộ 2 chiều Google Calendar"),
        calSyncCard,
        sectionLabel("Hiển thị lịch Âm / Dương & Lịch họp Windows"),
        card(
          toggleRow("calendarCompanion", "Đồng hành Lịch họp Windows", "Đọc lịch hẹn cục bộ của Windows, báo đếm ngược 10 phút và hiện nút Tham gia"),
          segRow("weekMonday", "Ngày đầu tuần", "Áp dụng cho lịch trên tai thỏ, lịch xem trước và widget Lịch", [[false, "Chủ nhật"], [true, "Thứ hai"]], () => renderPage()),
          segRow("calendarView", "Chế độ xem lịch mặc định", "Lưới lịch theo tháng hoặc tuần", [["month", "Tháng"], ["week", "Tuần"]], () => renderPage()),
          calRow
        )
      );
      return;
    }

    if (prodTab === "focus") {
      const drinks = Math.max(1, Math.ceil(S.waterGoal / S.waterBottle));
      const activeMin = Math.max(60, (S.waterTo - S.waterFrom) * 60);
      const autoMin = Math.max(10, Math.round(activeMin / drinks));
      const hours = [];
      for (let h = 5; h <= 23; h++) hours.push([h, `${String(h).padStart(2, "0")}:00`]);

      const pct = Math.min(100, Math.round((waterToday.intakeMl / (S.waterGoal || 1)) * 100));
      const waterProgRow = el("div", "row");
      const txt = rowText("Lượng nước đã nạp hôm nay", `${(waterToday.intakeMl / 1000).toFixed(2)} L / ${(S.waterGoal / 1000).toFixed(1)} L · ${pct}%`);
      txt.appendChild(el("div", "wprog", `<i style="width:${pct}%"></i>`));
      waterProgRow.appendChild(txt);
      const resetWater = el("button", "btn danger", "Đặt lại");
      resetWater.type = "button";
      resetWater.addEventListener("click", () => {
        emit("island-action", { type: "water_reset" }).catch(() => {});
        waterToday.intakeMl = 0;
        toast("Đã đặt lại lượng nước hôm nay về 0");
        renderPage();
      });
      waterProgRow.appendChild(resetWater);

      const waterDisabled = !S.waterRemind;
      const waterSubRows = [
        segRow("waterInterval", "Chu kỳ nhắc", S.waterInterval === 0 ? `Tự động ≈ ${autoMin} phút/lần` : "Khoảng cách giữa các lần nhắc", [
          [0, "Tự động"], [15, "15p"], [30, "30p"], [45, "45p"], [60, "60p"]
        ], () => renderPage()),
        segRow("waterGoal", "Mục tiêu mỗi ngày", "Tổng lượng nước cần nạp", [[1500, "1.5 L"], [2000, "2 L"], [2500, "2.5 L"], [3000, "3 L"]], () => renderPage()),
        segRow("waterBottle", "Mỗi lần uống", "Lượng nước cộng thêm mỗi lần bấm", [[150, "150 ml"], [250, "250 ml"], [330, "330 ml"], [500, "500 ml"]], () => renderPage()),
        selectRow("waterFrom", "Nhắc từ giờ", "Giờ bắt đầu trong ngày", hours.filter(([h]) => h < S.waterTo)),
        selectRow("waterTo", "Ngừng lúc", "Giờ kết thúc tránh làm phiền ban đêm", hours.filter(([h]) => h > S.waterFrom))
      ];
      if (waterDisabled) waterSubRows.forEach((r) => setRowDisabled(r, true));

      p.append(
        sectionLabel("Đồng hồ Tập trung (Pomodoro)"),
        card(
          segRow("pomoFocus", "Thời lượng Tập trung", "Phút mỗi phiên làm việc sâu", [[15, "15p"], [25, "25p"], [45, "45p"], [60, "60p"]]),
          segRow("pomoShort", "Nghỉ ngắn", "Phút nghỉ giữa các phiên", [[3, "3p"], [5, "5p"], [10, "10p"]]),
          segRow("pomoLong", "Nghỉ dài", "Phút nghỉ sau chu kỳ 4 phiên", [[10, "10p"], [15, "15p"], [20, "20p"], [30, "30p"]]),
          toggleRow("pomoAutoBreak", "Tự động chuyển sang Nghỉ giải lao", "Tự bắt đầu đồng hồ nghỉ ngay khi hoàn thành một phiên tập trung"),
          toggleRow("pomoAutoLong", "Tự động Nghỉ dài sau 4 phiên", "Áp dụng thời lượng nghỉ dài sau mỗi 4 phiên tập trung")
        ),
        sectionLabel("Nhắc uống nước"),
        card(
          waterProgRow,
          toggleRow("waterRemind", "Nhắc nhở uống nước định kỳ", "Thông báo trong khung giờ hoạt động bên dưới", {
            after: () => renderPage()
          }),
          waterDisabled ? disabledReasonNote("Đang tắt nhắc uống nước. Bật công tắc phía trên để chọn chu kỳ và khung giờ nhắc.") : null,
          ...waterSubRows
        )
      );
      return;
    }

    // Sub-tab: tasks (Công việc & Google Tasks)
    const gSyncRow = el("div", "row connection-row");
    const gStatusTitle = googleTasksStatus.connected
      ? `<span class="status-dot on" aria-hidden="true"></span>Đã liên kết${googleTasksStatus.email ? `: ${escapeHtml(googleTasksStatus.email)}` : ""}`
      : '<span class="status-dot" aria-hidden="true"></span>Chưa liên kết tài khoản Google';
    const gStatusDesc = googleTasksStatus.connected
      ? `Tự động đồng bộ 2 chiều với Google Tasks trên điện thoại${googleTasksStatus.last_sync ? ` · Đồng bộ lúc ${escapeHtml(googleTasksStatus.last_sync)}` : ""}`
      : (googleTasksStatus.has_default_creds
        ? "Bấm Đăng nhập, chọn tài khoản Google và cho phép quyền Google Tasks để đồng bộ 2 chiều tự động"
        : "Đăng nhập Google 1 lần để đồng bộ danh sách việc cần làm 2 chiều");
    const gStatusRowText = el("div", "row-txt");
    gStatusRowText.appendChild(el("div", "row-t", gStatusTitle));
    const gDescEl = el("div", "row-d");
    gDescEl.textContent = googleTasksStatus.connected
      ? `Tự động đồng bộ 2 chiều với Google Tasks trên điện thoại${googleTasksStatus.last_sync ? ` · Đồng bộ lúc ${googleTasksStatus.last_sync}` : ""}`
      : gStatusDesc;
    gStatusRowText.appendChild(gDescEl);
    gSyncRow.appendChild(gStatusRowText);
    const gBtnWrap = el("div", "connection-actions");
    let inpCid = null;
    let inpCsec = null;

    if (googleTasksStatus.connected) {
      const btnSyncNow = createMorphActionBtn(`${uxSvg("sync", 13)}<span>Đồng bộ ngay</span>`, async () => {
        toast("Đang đồng bộ Google Tasks...");
        try {
          let localTodos = [];
          try {
            const rawTodo = await invoke("load_data_file", { filename: "todo.txt" });
            if (rawTodo) {
              const parsed = JSON.parse(rawTodo);
              if (Array.isArray(parsed)) localTodos = parsed;
            }
          } catch (_) {}
          let deletedIds = [];
          try {
            const rawDelFile = await invoke("load_data_file", { filename: "gtasks_deleted.txt" }).catch(() => "");
            const rawDel = rawDelFile || localStorage.getItem("island_gtasks_deleted");
            if (rawDel) {
              const parsedDel = JSON.parse(rawDel);
              if (Array.isArray(parsedDel)) deletedIds = parsedDel.filter(Boolean);
            }
            if (localStorage.getItem("island_gtasks_deleted") !== null) {
              if (!rawDelFile && deletedIds.length > 0) {
                await invoke("save_data_file", { filename: "gtasks_deleted.txt", content: JSON.stringify(deletedIds) }).catch(() => {});
              }
              localStorage.removeItem("island_gtasks_deleted");
            }
          } catch (_) {}
          const res = await invoke("google_tasks_sync", {
            localTodos: localTodos.map((t) => ({
              text: String(t.text || ""),
              done: !!t.done,
              google_id: t.google_id || null,
              updated: t.updated || null,
              notes: t.notes || null,
              due: t.due || null,
              local_dirty: !!t.local_dirty
            })),
            deletedGoogleIds: deletedIds
          });
          if (res?.status) googleTasksStatus = res.status;
          toast(`Đã đồng bộ Google Tasks (${res?.todos?.length || 0} công việc)`);
          setTimeout(() => { if (document.getElementById("page")?.isConnected) renderPage(); }, 950);
          return true;
        } catch (err) {
          const st = await invoke("google_tasks_get_status").catch(() => null);
          if (st) googleTasksStatus = st;
          toast(`Lỗi: ${err}`, "err");
          return false;
        }
      });
      const btnDisc = el("button", "btn danger", "Ngắt kết nối");
      btnDisc.type = "button";
      btnDisc.addEventListener("click", async () => {
        const ok = await confirmDangerAction({
          title: "Ngắt kết nối Google Tasks?",
          desc: "Công việc hiện có trên máy vẫn giữ nguyên, nhưng sẽ ngừng đồng bộ với Google Tasks.",
          scopeLines: ["Xóa phiên đăng nhập Google Tasks cục bộ", "Giữ nguyên danh sách công việc hiện có trên máy"],
          confirmLabel: "Ngắt kết nối",
          danger: true
        });
        if (!ok) return;
        btnDisc.disabled = true;
        try {
          await invoke("google_tasks_disconnect");
          googleTasksStatus = { ...googleTasksStatus, connected: false, email: "", last_sync: "" };
          toast("Đã ngắt liên kết Google Tasks");
          renderPage();
        } catch (error) {
          btnDisc.disabled = false;
          toast(`Không thể ngắt kết nối: ${error}`, "err");
        }
      });
      gBtnWrap.append(btnSyncNow, btnDisc);
    } else {
      const btnAuth = createGoogleAuthBtn(isGoogleAuthBusy);
      btnAuth.addEventListener("click", async () => {
        if (isGoogleAuthBusy) return;
        const liveCid = (inpCid ? inpCid.value : S.googleClientId || "").trim();
        const liveCsec = (inpCsec ? inpCsec.value : S.googleClientSecret || "").trim();
        const prevCid = String(S.googleClientId || "").trim();
        const prevCsec = String(S.googleClientSecret || "").trim();
        if (liveCid !== prevCid || (liveCsec && liveCsec !== prevCsec)) {
          S.googleClientId = liveCid;
          if (liveCsec) S.googleClientSecret = liveCsec;
          commit("googleClientId");
        }
        let hasSavedCustomCreds = Boolean(googleTasksStatus.has_custom_secret && (liveCid || googleTasksStatus.client_id));
        if (!googleTasksStatus.has_default_creds && !hasSavedCustomCreds && (!liveCid || !liveCsec)) {
          const latest = await invoke("google_tasks_get_status").catch(() => null);
          if (latest) googleTasksStatus = latest;
          hasSavedCustomCreds = Boolean(googleTasksStatus.has_custom_secret && (liveCid || googleTasksStatus.client_id));
        }
        if (!googleTasksStatus.has_default_creds && !hasSavedCustomCreds && (!liveCid || !liveCsec)) {
          if (!liveCid && inpCid) inpCid.focus();
          else if (!liveCsec && inpCsec) inpCsec.focus();
          toast("Chưa có khóa kết nối Google! Hãy mở mục nâng cao bên dưới để nạp file khóa.", "warn");
          return;
        }
        isGoogleAuthBusy = true;
        btnAuth.classList.add("is-busy");
        btnAuth.disabled = true;
        btnAuth.setAttribute("aria-busy", "true");
        try {
          const res = await invoke("google_tasks_start_auth", {
            clientId: liveCid || null,
            clientSecret: liveCsec || null
          });
          if (res) googleTasksStatus = res;
          btnAuth.classList.remove("is-busy");
          btnAuth.removeAttribute("aria-busy");
          btnAuth.classList.add("is-ok");
          toast(`Đã liên kết & đồng bộ ${res?.email || "Google Tasks"}!`);
          setTimeout(() => { isGoogleAuthBusy = false; renderPage(); }, 950);
        } catch (err) {
          isGoogleAuthBusy = false;
          toast(`Lỗi: ${err}`, "err");
          renderPage();
        }
      });
      gBtnWrap.appendChild(btnAuth);
    }
    gSyncRow.appendChild(gBtnWrap);
    if (!googleTasksStatus.connected) {
      const help = el("div", "connection-help");
      help.appendChild(el("ol", "", "<li>Mở trang đăng nhập trên trình duyệt.</li><li>Chọn tài khoản và cho phép đồng bộ công việc.</li><li>Quay lại Nimovay; trạng thái kết nối sẽ tự cập nhật.</li>"));
      help.style.flexBasis = "100%";
      gSyncRow.appendChild(help);
    }

    const gCredRow = el("div", "row col");
    const advDetails = el("section", "cfg-details");
    const advSummary = el(
      "h3",
      "cfg-details-sum",
      googleTasksStatus.has_default_creds
        ? "Tùy chọn nâng cao: Dùng mã kết nối Google riêng (không bắt buộc — đã cấu hình sẵn)"
        : "Cấu hình mã kết nối Google (cần nạp file client_secret.json)"
    );
    const advBody = el("div", "cfg-details-body");

    const gCredHdr = el("div", "gtask-cred-hdr");
    gCredHdr.appendChild(rowText(
      "Mã kết nối Google Desktop",
      googleTasksStatus.has_default_creds
        ? "Đã phát hiện sẵn khóa dự án — bạn chỉ cần bấm Đăng nhập ở trên"
        : "Hãy nạp tệp client_secret.json từ Google Cloud Console hoặc dán thông tin bên dưới."
    ));
    const gCredBtns = el("div", "gtask-cred-btns");
    const btnOpenConsole = el("button", "btn", `${uxSvg("globe", 13)}<span>Lấy khóa Google</span>`);
    btnOpenConsole.type = "button";
    btnOpenConsole.addEventListener("click", () => {
      invoke("open_path_in_explorer", { path: "https://console.cloud.google.com/apis/credentials" }).catch(() => {});
    });
    const btnImportJson = el("button", "btn", `${uxSvg("folder", 13)}<span>Nạp client_secret.json</span>`);
    btnImportJson.type = "button";
    btnImportJson.addEventListener("click", () => {
      const inp = document.createElement("input");
      inp.type = "file";
      inp.accept = ".json";
      inp.onchange = async () => {
        const f = inp.files?.[0];
        if (!f) return;
        try {
          const text = await f.text();
          const parsed = JSON.parse(text);
          const root = parsed.installed || parsed.web || parsed;
          const cid = String(root.client_id || "").trim();
          const csec = String(root.client_secret || "").trim();
          if (!cid || !csec) {
            toast("Lỗi: File JSON thiếu client_id hoặc client_secret", "err");
            return;
          }
          S.googleClientId = cid;
          S.googleClientSecret = csec;
          commit("googleClientId");
          toast("Đã nạp khóa kết nối Google! Bấm 'Đăng nhập với Google' để liên kết.");
          renderPage();
        } catch (_) {
          toast("Lỗi: Không thể đọc file JSON", "err");
        }
      };
      inp.click();
    });
    gCredBtns.append(btnOpenConsole, btnImportJson);
    gCredHdr.appendChild(gCredBtns);

    const gInputs = el("div", "gtask-cred-inputs");
    inpCid = el("input", "cfg-input");
    inpCid.placeholder = googleTasksStatus.has_default_creds
      ? "Mã ứng dụng (để trống = dùng mặc định)"
      : "Dán Google Client ID";
    inpCid.value = S.googleClientId || "";
    inpCid.addEventListener("input", () => {
      S.googleClientId = inpCid.value.trim();
    });
    inpCid.addEventListener("change", () => {
      set("googleClientId", inpCid.value.trim());
      toast("Đã lưu thông tin kết nối");
    });
    inpCsec = el("input", "cfg-input");
    inpCsec.type = "password";
    inpCsec.placeholder = googleTasksStatus.has_custom_secret
      ? "Đã lưu mã bí mật an toàn (để trống = giữ nguyên)"
      : googleTasksStatus.has_default_creds
        ? "Mã bí mật (để trống = dùng mặc định)"
        : "Dán Google Client Secret";
    inpCsec.value = S.googleClientSecret || "";
    inpCsec.addEventListener("input", () => {
      S.googleClientSecret = inpCsec.value.trim();
    });
    inpCsec.addEventListener("change", () => {
      const nextVal = inpCsec.value.trim();
      if (!nextVal) return;
      set("googleClientSecret", nextVal);
      toast("Đã lưu mã bí mật");
    });
    gInputs.append(inpCid, inpCsec);
    advBody.append(gCredHdr, gInputs);
    advDetails.append(advSummary, advBody);
    gCredRow.appendChild(advDetails);

    p.append(
      sectionLabel("Đồng bộ Google Tasks (Điện thoại & Máy tính)"),
      card(gSyncRow, gCredRow),
      sectionLabel("Nhắc nhở & Sắp xếp việc cần làm"),
      card(
        toggleRow("todoOrdered", "Ưu tiên việc có giờ hẹn lên đầu", "Tự sắp xếp công việc theo giờ ở trang Hôm nay"),
        toggleRow("todoStart", "Nhắc khi đến giờ bắt đầu", "Phát thông báo đúng giờ bắt đầu công việc"),
        toggleRow("todoEnd", "Nhắc khi hết thời lượng dự kiến", "Báo hoàn tất khi hết thời gian ước tính"),
        segRow("snoozeMin", "Thời gian nhắc lại", "Khoảng chờ trước khi báo lại lần nữa", [[5, "5p"], [10, "10p"], [15, "15p"]])
      )
    );
  },

  general(p) {
    if (activeSubTab.general === "notifications") activeSubTab.general = "data";
    const { bar: genBar, curTab: genTab } = subTabBar("general", [
      ["system", "Hệ thống & Khởi động"],
      ["weather", "Vị trí & Thời tiết"],
      ["data", "Thông báo & Dữ liệu"]
    ]);
    p.appendChild(genBar);

    if (genTab === "weather") {
      const cityOpts = [
        ["Auto", "Tự động theo Vị trí tự động của máy"],
        ["Hà Nội", "Hà Nội"],
        ["TP.HCM", "TP. Hồ Chí Minh"],
        ["Đà Nẵng", "Đà Nẵng"],
        ["Hải Phòng", "Hải Phòng"],
        ["Cần Thơ", "Cần Thơ"],
        ["Huế", "Huế"],
        ["Nha Trang", "Nha Trang"],
        ["Đà Lạt", "Đà Lạt"],
        ["Vũng Tàu", "Vũng Tàu"],
        ["Quy Nhơn", "Quy Nhơn"],
        ["Hạ Long", "Hạ Long"],
        ["Sa Pa", "Sa Pa"],
        ["Phú Quốc", "Phú Quốc"],
        ["Tokyo", "Tokyo"],
        ["Seoul", "Seoul"],
        ["Singapore", "Singapore"]
      ];
      p.append(
        sectionLabel("Vị trí tự động & Dự báo thời tiết"),
        card(
          buildGpsStatusBox(),
          selectRow("weatherCity", "Khu vực theo dõi", "Mặc định dùng Vị trí tự động của Windows để lấy đúng phường/quận/thành phố hiện tại", cityOpts),
          segRow("weatherUnit", "Đơn vị nhiệt độ", "Áp dụng cho trang Thời tiết và Widget thời tiết", [
            ["C", "Độ C (°C)"],
            ["F", "Độ F (°F)"]
          ]),
          segRow("weatherForecastMode", "Biểu đồ mặc định", "Tab biểu đồ hiển thị sẵn trên trang Thời tiết", [
            ["hourly", "Nhiệt độ"],
            ["rain", "Mưa & UV"],
            ["daily", "5 ngày"]
          ]),
          toggleRow("weatherHeaderBadge", "Hiện nhiệt độ trên thanh đầu tai thỏ", "Hiển thị thẻ Nhiệt độ cạnh đồng hồ khi mở tai thỏ"),
          toggleRow("weatherAlert", "Cảnh báo mưa to / dông bão", "Đẩy thông báo khi phát hiện thời tiết cực đoan")
        ),
        sectionLabel("Chủ đề bầu trời trang Thời tiết"),
        card(buildThemeGalleryRow())
      );
      return;
    }

    if (genTab === "system") {
      const guideRow = el("div", "row");
      guideRow.appendChild(rowText(
        "Hướng dẫn Bắt đầu nhanh",
        "Mở lại màn hình chọn mục tiêu sử dụng (Nghe nhạc, Tập trung, Desktop, Thanh công cụ) như lần đầu"
      ));
      const btnReopenStart = el("button", "btn primary", `${uxSvg("spark", 13)}<span>Xem hướng dẫn lần nữa</span>`);
      btnReopenStart.type = "button";
      btnReopenStart.addEventListener("click", () => {
        S.onboardingDismissed = false;
        commit("onboardingDismissed");
        startGoalActive = null;
        navigateToPage("start");
      });
      guideRow.appendChild(btnReopenStart);

      const backupRow = el("div", "row");
      backupRow.appendChild(rowText("Sao lưu cấu hình ra một tệp", "Xuất toàn bộ cài đặt, ghi chú, việc cần làm và bố cục widget thành tệp dự phòng"));
      const backupBtns = el("div", "connection-actions");
      const btnExport = el("button", "btn", `${uxSvg("download", 13)}<span>Xuất bản sao lưu</span>`);
      btnExport.type = "button";
      btnExport.addEventListener("click", async () => {
        try {
          const jsonStr = await invoke("export_backup_json");
          const blob = new Blob([jsonStr], { type: "application/json" });
          const url = URL.createObjectURL(blob);
          const a = document.createElement("a");
          a.href = url;
          a.download = `nimovay-backup-${new Date().toISOString().slice(0, 10)}.json`;
          document.body.appendChild(a);
          a.click();
          a.remove();
          URL.revokeObjectURL(url);
          toast("Đã xuất tệp sao lưu cấu hình!");
        } catch (err) {
          toast(`Không thể sao lưu: ${String(err)}`, "err");
        }
      });

      const btnImport = el("button", "btn", `${uxSvg("upload", 13)}<span>Khôi phục từ tệp</span>`);
      btnImport.type = "button";
      btnImport.addEventListener("click", () => {
        const inp = document.createElement("input");
        inp.type = "file";
        inp.accept = ".json";
        inp.onchange = async () => {
          const f = inp.files?.[0];
          if (!f) return;
          const ok = await confirmDangerAction({
            title: "Khôi phục cấu hình từ tệp sao lưu?",
            desc: `Tệp "${f.name}" sẽ ghi đè cấu hình và bố cục widget hiện tại.`,
            scopeLines: ["Cập nhật lại các tệp cấu hình nằm trong gói sao lưu", "Không ảnh hưởng tới tệp cá nhân ngoài thư mục ứng dụng"],
            confirmLabel: "Khôi phục ngay",
            danger: true
          });
          if (!ok) return;
          try {
            const rawJson = await f.text();
            const count = await invoke("import_backup_json", { rawJson });
            toast(`Đã khôi phục ${count} mục cấu hình! Đang tải lại...`);
            setTimeout(() => location.reload(), 650);
          } catch (err) {
            toast(`Không thể khôi phục: ${String(err)}`, "err");
          }
        };
        inp.click();
      });
      backupBtns.append(btnExport, btnImport);
      backupRow.appendChild(backupBtns);

      const resetRow = el("div", "row");
      resetRow.appendChild(rowText("Đưa cài đặt giao diện về mặc định", "Khôi phục toàn bộ công tắc trong Cài đặt về trạng thái ban đầu; giữ nguyên nhạc và sự kiện lịch"));
      const btnResetDef = el("button", "btn danger", `${uxSvg("sync", 13)}<span>Đặt lại mặc định</span>`);
      btnResetDef.type = "button";
      btnResetDef.addEventListener("click", async () => {
        const ok = await confirmDangerAction({
          title: "Đặt lại toàn bộ cài đặt về mặc định?",
          desc: "Tất cả tùy chọn bật/tắt, chủ đề, vị trí và thanh công cụ sẽ quay về mặc định ban đầu.",
          scopeLines: ["Giữ nguyên thư viện nhạc, playlist, việc cần làm và sự kiện lịch", "Tắt Thanh ứng dụng, Thanh menu trên cùng và Ẩn thanh tác vụ để đảm bảo an toàn"],
          confirmLabel: "Đặt lại mặc định",
          danger: true
        });
        if (!ok) return;
        const keepAuto = S.autostart;
        safeAssign(S, { ...DEFAULTS, autostart: keepAuto, onboardingDismissed: false });
        await writeSettingsToDisk();
        emit("island-settings", { settings: scrubSettingsForBroadcast(S), changed: "" }).catch(() => {});
        toast("Đã đưa cài đặt về mặc định!");
        renderPage();
      });
      resetRow.appendChild(btnResetDef);

      const trimRow = el("div", "row");
      trimRow.appendChild(rowText("Giải phóng RAM ngay", "Thu gọn bộ nhớ đệm không cần thiết của tiến trình nền"));
      const btnTrim = el("button", "btn", `${uxSvg("cpu", 13)}<span>Dọn RAM ngay</span>`);
      btnTrim.type = "button";
      btnTrim.addEventListener("click", async () => {
        await invoke("trim_system_memory").catch(() => {});
        toast("Đã giải phóng bộ nhớ đệm!");
      });
      trimRow.appendChild(btnTrim);

      const sysAdv = advancedGroup(
        "Tùy chọn nâng cao (tối ưu bộ nhớ)",
        toggleRow("autoTrimMemory", "Tự động giải phóng RAM khi nhàn rỗi", "Giúp Nimovay tiêu thụ ít bộ nhớ hơn khi chạy nền lâu dài", {
          after: (v) => invoke("set_auto_trim_memory", { enable: !!v }).catch(() => {})
        }),
        trimRow
      );

      const acrylicStatusEl = el("div", "row-d", "Đang kiểm tra khả năng hỗ trợ Windows 11 Acrylic…");
      acrylicStatusEl.id = "qpAcrylicStatusNote";
      acrylicStatusEl.style.padding = "4px 2px 2px";
      const refreshAcrylicStatus = (st = null) => {
        const applyText = (info) => {
          if (!acrylicStatusEl.isConnected || !info) return;
          if (!info.supported) {
            acrylicStatusEl.textContent = info.reason || "Hệ thống hiện tại chưa hỗ trợ Windows 11 Acrylic — tự động dùng Liquid Glass CSS.";
          } else if (S.reduceEffects) {
            acrylicStatusEl.textContent = "Đang bật Giảm hiệu ứng — tự động dùng Liquid Glass CSS.";
          } else {
            acrylicStatusEl.textContent = info.reason || (info.enabled ? "Đã bật Acrylic thật cho Control Center." : "Đang dùng Liquid Glass CSS (Acrylic thật đang tắt).");
          }
        };
        if (st) {
          applyText(st);
          return;
        }
        invoke("get_quick_panel_acrylic_status").then(applyText).catch(() => {
          if (acrylicStatusEl.isConnected) {
            acrylicStatusEl.textContent = "Đang dùng Liquid Glass CSS (chế độ mô phỏng an toàn).";
          }
        });
      };
      requestAnimationFrame(() => refreshAcrylicStatus());

      const keepAwakeStatusEl = el("div", "sub-note", "Đang tắt · Không can thiệp gói nguồn hệ thống.");
      const keepAwakeRow = el("div", "row");
      keepAwakeRow.appendChild(rowText(
        "Giữ màn hình luôn sáng (Không ngủ)",
        "Ngăn Windows tự tắt màn hình hoặc vào chế độ ngủ tạm thời bằng API hệ thống (mặc định tắt khi mở app)."
      ));
      const keepAwakeSw = el("button", "sw");
      keepAwakeSw.type = "button";
      keepAwakeSw.title = "Đang tắt — bấm để bật";
      attachSwitchPress(keepAwakeSw);
      let keepAwakeEnabledNow = false;
      const applyKeepAwakeUi = (st) => {
        if (!keepAwakeSw.isConnected) return;
        keepAwakeEnabledNow = Boolean(st?.enabled);
        keepAwakeSw.classList.toggle("on", keepAwakeEnabledNow);
        keepAwakeSw.title = keepAwakeEnabledNow ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật";
        if (!st || !st.enabled) {
          keepAwakeStatusEl.textContent = "Đang tắt · Máy tự tắt màn hình / ngủ theo cài đặt Windows bình thường.";
        } else if (st.paused_reason === "low_battery") {
          keepAwakeStatusEl.textContent = "Tạm dừng tự động do pin yếu (<= 20%) khi chưa cắm sạc.";
        } else {
          const modeTxt = st.mode === "system"
            ? "Đang giữ máy thức (vẫn cho phép tắt màn hình)"
            : "Đang giữ sáng màn hình & không ngủ";
          const remTxt = st.remaining_secs !== null && st.remaining_secs !== undefined
            ? `Còn ${Math.max(1, Math.ceil(Number(st.remaining_secs) / 60))} phút`
            : "Luôn bật tới khi bạn tắt hoặc đóng Nimovay";
          keepAwakeStatusEl.textContent = `${modeTxt} · ${remTxt}`;
        }
      };
      const syncKeepAwakePrefs = () => {
        invoke("set_keep_awake", {
          enabled: keepAwakeEnabledNow,
          mode: S.keepAwakeMode === "system" ? "system" : "display",
          durationMins: Number(S.keepAwakeDuration) || 0,
          pauseOnLowBattery: S.keepAwakePauseLowBattery !== false,
          prefsOnly: true
        }).then(applyKeepAwakeUi).catch(() => {});
      };
      keepAwakeSw.addEventListener("click", async () => {
        keepAwakeSw.disabled = true;
        try {
          const res = await invoke("set_keep_awake", {
            enabled: !keepAwakeEnabledNow,
            mode: S.keepAwakeMode === "system" ? "system" : "display",
            durationMins: Number(S.keepAwakeDuration) || 0,
            pauseOnLowBattery: S.keepAwakePauseLowBattery !== false,
            prefsOnly: false
          });
          if (res) applyKeepAwakeUi(res);
        } catch (err) {
          toast(`Không thể cập nhật giữ sáng màn hình: ${String(err)}`, "err");
        } finally {
          if (keepAwakeSw.isConnected) keepAwakeSw.disabled = false;
        }
      });
      keepAwakeRow.appendChild(keepAwakeSw);

      let keepAwakeSysAlive = true;
      let unlistenKeepAwake = null;
      pageCleanups.push(() => {
        keepAwakeSysAlive = false;
        if (typeof unlistenKeepAwake === "function") unlistenKeepAwake();
      });
      invoke("get_keep_awake_status").then((st) => {
        if (keepAwakeSysAlive && st) applyKeepAwakeUi(st);
      }).catch(() => {});
      listen("island-keep-awake-status", (e) => {
        if (keepAwakeSysAlive && e?.payload) applyKeepAwakeUi(e.payload);
      }).then((fn) => {
        if (!keepAwakeSysAlive && typeof fn === "function") fn();
        else unlistenKeepAwake = fn;
      }).catch(() => {});

      p.append(
        sectionLabel("Khởi động & Hướng dẫn"),
        card(
          toggleRow("autostart", "Tự động mở Nimovay cùng Windows", "Khởi chạy gọn nhẹ ở khay hệ thống khi bạn bật máy", {
            verifyBackend: async (v) => {
              const res = await invoke("set_autostart", { enable: !!v });
              if (res !== !!v) throw new Error("Không thể cập nhật mục Khởi động cùng Windows");
              return true;
            }
          }),
          guideRow
        ),
        sectionLabel("Giữ màn hình luôn sáng (Không ngủ)"),
        card(
          keepAwakeRow,
          keepAwakeStatusEl,
          segRow(
            "keepAwakeDuration",
            "Thời lượng tự tắt",
            "Tự động nhả sau mốc thời gian đã chọn (hoặc chuột phải trên nút trong Quick Panel để xoay nhanh)",
            [[0, "Luôn bật"], [30, "30 phút"], [60, "1 giờ"], [120, "2 giờ"]],
            syncKeepAwakePrefs
          ),
          segRow(
            "keepAwakeMode",
            "Chế độ giữ thức",
            "Giữ sáng màn hình hoặc chỉ giữ máy thức khi tải tệp / build code",
            [["display", "Giữ sáng màn hình"], ["system", "Chỉ giữ máy thức"]],
            syncKeepAwakePrefs
          ),
          toggleRow(
            "keepAwakePauseLowBattery",
            "Tự dừng khi rút sạc & pin yếu (<= 20%)",
            "Tránh quên tắt làm hao cạn pin trên laptop",
            { after: syncKeepAwakePrefs }
          )
        ),
        sectionLabel("Trung tâm điều khiển & Vật liệu kính"),
        card(
          toggleRow("quietMode", "Chế độ Yên lặng (Nimovay)", "Tắt âm thanh phản hồi và thông báo nổi của Nimovay; tách biệt hoàn toàn với Focus Assist của Windows"),
          toggleRow(
            "quickPanelNativeAcrylic",
            "Kính mờ Acrylic thật của Windows cho Control Center (Tùy chọn)",
            "Mặc định tắt. Bật làm mờ nền desktop qua Windows DWM chỉ riêng cho Control Center; Desktop Widgets và Thanh ứng dụng vẫn dùng Liquid Glass CSS để giữ click-through và kéo thả.",
            {
              disabled: !!S.reduceEffects,
              after: (v) => {
                const isDark = (document.documentElement.dataset.themeMode || "dark") !== "light";
                invoke("set_quick_panel_native_acrylic", {
                  enabled: !!v && !S.reduceEffects,
                  darkMode: isDark
                }).then(refreshAcrylicStatus).catch(() => refreshAcrylicStatus());
              }
            }
          ),
          acrylicStatusEl
        ),
        sectionLabel("Sao lưu & Khôi phục"),
        card(backupRow, resetRow, sysAdv)
      );
      return;
    }

    // Sub-tab: data (Thông báo & Dữ liệu)
    const widgetOptions = [
      ["this_week", "Tuần này (Lịch & Việc)"],
      ["weather", "Thời tiết trực tiếp"],
      ["system_monitor", "Hiệu năng máy (CPU, RAM & Mạng)"],
      ["water", "Nước uống 7 ngày"],
      ["focus_today", "Tập trung Pomodoro"],
      ["world_clock", "Đồng hồ thế giới"],
      ["battery", "Năng lượng Pin"],
      ["moon", "Chu kỳ Mặt trăng"],
      ["countdown", "Đếm ngược Sự kiện"],
      ["next_prayer", "Giờ cầu nguyện"]
    ];
    const cityOptions = [
      ["Hà Nội", "Hà Nội (GMT+7)"],
      ["TP.HCM", "TP.HCM (GMT+7)"],
      ["Đà Nẵng", "Đà Nẵng (GMT+7)"],
      ["Tokyo", "Tokyo (GMT+9)"],
      ["Seoul", "Seoul (GMT+9)"],
      ["Singapore", "Singapore (GMT+8)"],
      ["London", "London"],
      ["Paris", "Paris"],
      ["New York", "New York"],
      ["Sydney", "Sydney"],
      ["Mecca", "Mecca"]
    ];
    const eventOptions = [
      ["new_year", "Tết Dương Lịch (01/01)"],
      ["tet_am", "Tết Nguyên Đán"],
      ["valentine", "Lễ Tình Nhân (14/02)"],
      ["quoc_khanh", "Quốc Khánh (02/09)"],
      ["christmas", "Giáng Sinh (25/12)"]
    ];

    const quickCleanRow = el("div", "row");
    quickCleanRow.appendChild(rowText("Dọn nhanh Khay tệp & Thông báo", "Làm trống nhanh các mục tạm trên tai thỏ sau khi xác nhận"));
    const cleanBtns = el("div", "seg");
    const bShelf = el("button", "", `${uxSvg("trash", 12)}<span>Khay tệp</span>`);
    bShelf.type = "button";
    bShelf.addEventListener("click", async () => {
      const ok = await confirmDangerAction({
        title: "Làm trống Khay tệp trên tai thỏ?",
        desc: "Xóa danh sách tệp tạm đang giữ trên Khay tệp (tệp gốc trên ổ đĩa không bị xóa).",
        scopeLines: ["Xóa danh sách lối tắt tạm trong Khay tệp", "Không xóa tệp gốc trên máy"],
        confirmLabel: "Làm trống",
        danger: true
      });
      if (!ok) return;
      emit("island-action", { type: "shelf_clear" }).catch(() => {});
      toast("Đã dọn sạch khay tệp");
    });
    const bNotif = el("button", "", `${uxSvg("trash", 12)}<span>Thông báo</span>`);
    bNotif.type = "button";
    bNotif.addEventListener("click", async () => {
      const ok = await confirmDangerAction({
        title: "Xóa toàn bộ lịch sử thông báo?",
        desc: "Làm trống danh sách thông báo đã lưu trên tai thỏ.",
        scopeLines: ["Xóa danh sách thông báo hiện có trong Nimovay"],
        confirmLabel: "Xóa thông báo",
        danger: true
      });
      if (!ok) return;
      emit("island-action", { type: "notif_clear" }).catch(() => {});
      toast("Đã xóa toàn bộ thông báo");
    });
    cleanBtns.append(bShelf, bNotif);
    quickCleanRow.appendChild(cleanBtns);

    // Lưới 2 cột Thông báo nổi & Cảnh báo nhanh (không dùng từ kỹ thuật HUD)
    const hudCard = el("div", "card");
    const hudGrid = el("div", "pages-toggle-grid");
    [
      ["hudVolume", "Thông báo Âm lượng", "Vòng tròn khi tăng hoặc giảm tiếng"],
      ["hudBrightness", "Thông báo Độ sáng", "Thanh trượt khi đổi sáng màn hình"],
      ["hudCaps", "Báo Caps Lock", "Trạng thái viết hoa khi bấm phím"],
      ["hudLanguage", "Báo Bộ gõ (VIE/ENG)", "Hiện ngắn khi chuyển ngôn ngữ bàn phím"],
      ["popupBattery", "Cảnh báo Pin", "Cắm sạc, pin yếu dưới 20% và pin đầy"],
      ["popupWifi", "Trạng thái Wi-Fi", "Báo khi mất hoặc có mạng trở lại"],
      ["popupBluetooth", "Bluetooth & USB", "Báo khi kết nối hoặc ngắt thiết bị ngoài"],
      ["privacyIndicator", "Camera & Micro", "Chấm báo và nhắc khi ứng dụng bật mic/cam"],
      ["popupDownloads", "Tiến trình tải về", "Theo dõi tải tệp từ trình duyệt & Steam"]
    ].forEach(([k, name, sub]) => hudGrid.appendChild(compactToggleChip(k, name, sub)));
    hudCard.appendChild(hudGrid);

    const prayerCities = [
      ["Hà Nội", "Hà Nội"], ["TP.HCM", "TP. Hồ Chí Minh"], ["Đà Nẵng", "Đà Nẵng"],
      ["Jakarta", "Jakarta"], ["Kuala Lumpur", "Kuala Lumpur"], ["Mecca", "Mecca"], ["Tokyo", "Tokyo"]
    ];

    const clipClearAllRow = el("div", "row");
    clipClearAllRow.appendChild(rowText("Xóa toàn bộ ảnh & lịch sử Clipboard", "Gỡ bỏ cả mục đã ghim, ảnh đã chụp và lịch sử sao chép đã lưu trên máy"));
    const btnClipClearAll = el("button", "btn danger", `${uxSvg("trash", 13)}<span>Xóa toàn bộ Clipboard</span>`);
    btnClipClearAll.type = "button";
    btnClipClearAll.addEventListener("click", async () => {
      const ok = await confirmDangerAction({
        title: "Xóa toàn bộ ảnh & lịch sử Clipboard?",
        desc: "Mọi văn bản và ảnh sao chép (kể cả mục đã ghim) sẽ bị xóa khỏi Nimovay.",
        scopeLines: ["Xóa toàn bộ mục đã ghim và lịch sử sao chép", "Xóa các ảnh chụp tạm lưu trong Clipboard"],
        confirmLabel: "Xóa toàn bộ",
        danger: true
      });
      if (!ok) return;
      await invoke("clear_clipboard_images", { includePinned: true }).catch(() => {});
      await invoke("save_data_file", { filename: "clipboard.txt", content: "[]" }).catch(() => {});
      emit("island-action", { type: "clipboard_clear" }).catch(() => {});
      toast("Đã xóa toàn bộ ảnh & lịch sử Clipboard!");
    });
    clipClearAllRow.appendChild(btnClipClearAll);

    const prayerAdv = advancedGroup(
      "Tùy chọn nâng cao: Giờ cầu nguyện",
      selectRow("prayerCity", "Thành phố tính giờ", "Áp dụng cho thẻ Giờ cầu nguyện trên tai thỏ", prayerCities),
      toggleRow("prayerReminder", "Thông báo khi đến giờ", "Đẩy nhắc nhở tự động theo từng mốc giờ"),
      toggleRow("prayerEarly", "Nhắc sớm 15 phút", "Báo chuẩn bị trước mỗi mốc giờ"),
      toggleRow("prayerSound", "Âm báo dịu nhẹ", "Phát chuông nhẹ khi đến giờ"),
      toggleRow("prayerPauseMedia", "Tạm dừng nhạc khi đến giờ", "Tự dừng nhạc đang phát khi đúng mốc")
    );

    const slotAdv = advancedGroup(
      "Thành phố & Mốc đếm ngược cho Thẻ tiện ích",
      selectRow("widgetCity1", "Đồng hồ thế giới 1", "Thành phố dòng đầu", cityOptions),
      selectRow("widgetCity2", "Đồng hồ thế giới 2", "Thành phố dòng hai", cityOptions),
      selectRow("widgetEvent", "Sự kiện đếm ngược", "Mốc đếm ngược trên thẻ", eventOptions)
    );

    const openShotRow = el("div", "row");
    openShotRow.appendChild(rowText("Thư mục ảnh chụp màn hình", "Mở nhanh nơi lưu các ảnh chụp từ Nimovay"));
    const btnOpenShots = el("button", "btn", `${uxSvg("folder", 13)}<span>Mở thư mục</span>`);
    btnOpenShots.type = "button";
    btnOpenShots.addEventListener("click", () => {
      invoke("open_screenshots_folder").catch(() => {});
    });
    openShotRow.appendChild(btnOpenShots);

    p.append(
      sectionLabel("Thẻ tiện ích Đôi trên tai thỏ"),
      card(
        selectRow("widgetLeft", "Thẻ bên trái", "Hoặc bấm biểu tượng đổi thẻ trực tiếp trên tai thỏ", widgetOptions),
        selectRow("widgetRight", "Thẻ bên phải", "Hoặc bấm biểu tượng đổi thẻ trực tiếp trên tai thỏ", widgetOptions),
        slotAdv
      ),
      sectionLabel("Khay tệp, Clipboard & Trung tâm thông báo"),
      card(
        toggleRow("quickLookEnabled", "Xem nhanh tệp bằng phím Space (Quick Look)", "Bấm Space trên tệp trong File Explorer hoặc Desktop để xem trước ngay (mũi tên đổi tệp, Esc đóng)", {
          after: (v) => {
            invoke("set_quick_look_enabled", { enable: !!v }).catch(() => {});
          }
        }),
        segRow("shelfDragMode", "Chế độ kéo tệp ra khỏi Khay", "Sao chép giữ tệp gốc hoặc di chuyển sang thư mục đích", [
          ["copy", "Sao chép"],
          ["move", "Di chuyển"]
        ]),
        toggleRow("internalScreenshot", "Chụp ảnh màn hình tích hợp", "Chọn vùng hoặc cửa sổ trực tiếp, tự lưu vào Khay tệp & Clipboard"),
        openShotRow,
        toggleRow("clipboard", "Ghi nhớ lịch sử Clipboard", "Lưu văn bản sao chép (tự bỏ qua trình quản lý mật khẩu)", {
          after: (v) => {
            invoke("set_clipboard_monitoring", { enable: !!v }).catch(() => {});
          }
        }),
        segRow("clipboardMax", "Giới hạn mục lưu", "Số bản ghi giữ trong bộ nhớ", [[5, "5"], [15, "15"], [30, "30"], [50, "50"]]),
        toggleRow("clipboardKeep", "Lưu Clipboard ra đĩa", "Giữ lại sau khi khởi động lại máy", {
          after: (val) => {
            invoke("set_clipboard_keep", { keep: !!val }).catch(() => {});
          }
        }),
        clipClearAllRow,
        toggleRow("shelfClear", "Làm trống Khay tệp khi mở app", "Tự dọn thẻ tệp tạm từ phiên trước"),
        toggleRow("notifications", "Trung tâm thông báo & Chuông", "Hiện biểu tượng chuông và lưu lịch sử nhắc nhở"),
        toggleRow("notificationPreview", "Mở hé tai thỏ khi có thông báo mới", "Tự hé tóm tắt ngắn khi có thông báo quan trọng"),
        quickCleanRow,
        prayerAdv
      ),
      sectionLabel("Thông báo nổi & Cảnh báo nhanh"),
      hudCard
    );
  },

  about(p) {
    const top = el("div", "about-top");
    top.innerHTML = `
      <div class="about-logo"><img src="assets/island-logo.png" alt="Nimovay Avatar" /></div>
      <div>
        <div class="about-name">Nimovay 1.0.3</div>
        <div class="row-d">Người bạn đồng hành thông minh, mang sức sống đến Windows với AI, tiện ích tương tác, thú cưng ảo và khả năng cá nhân hóa.</div>
      </div>`;
    const info = el("div", "row");
    info.appendChild(rowText(
      "Tính năng tích hợp",
      "Tai thỏ nổi (Thú cưng, Đồng hồ & Lịch họp), Nhạc & Sóng nhạc trực quan, Bảng điều khiển nhanh, Tìm kiếm nhanh, Thanh ứng dụng, Thanh menu trên cùng, Widget màn hình nền, Sao lưu 1 tệp và Trợ lý AI."
    ));

    const updCard = el("div", "card upd-card");
    const updRow = el("div", "row upd-head");
    const updTitle = rowText("Cập nhật Nimovay", "Kiểm tra, xem thay đổi, tải có xác minh và tự chọn lúc khởi động lại");
    const updBadges = el("div", "upd-badges");
    const updVerBadge = el("span", "upd-badge", "v1.0.3");
    const updModeBadge = el("span", "upd-badge");
    const updChanBadge = el("span", "upd-badge");
    updBadges.append(updVerBadge, updModeBadge, updChanBadge);
    const updHeaderLeft = el("div", "upd-head-left");
    updHeaderLeft.append(updTitle, updBadges);

    const btnChkUpd = createMorphActionBtn(`${uxSvg("sync", 13)}<span>Kiểm tra cập nhật</span>`, async () => runCheckUpdate());
    updRow.append(updHeaderLeft, btnChkUpd);

    const updBox = el("div", "update-box");
    updCard.append(updRow, updBox);

    const fmtBytes = (bytes) => {
      const n = Number(bytes) || 0;
      if (n <= 0) return "0 MB";
      if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
      return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    };
    const fmtDate = (iso) => {
      if (!iso) return "";
      const d = new Date(iso);
      return Number.isNaN(d.getTime()) ? String(iso) : d.toLocaleDateString("vi-VN");
    };

    const updState = {
      status: "idle", // idle | checking | up_to_date | available | downloading | ready | network_error | verify_error
      current: "1.0.3",
      latest: "",
      publishedAt: "",
      notes: "",
      pageUrl: "",
      installMode: "installed",
      buildChannel: "public",
      isPersonal: false,
      canAutoUpdate: false,
      manifestVerified: false,
      assetName: "",
      assetSize: 0,
      downloadedBytes: 0,
      totalBytes: 0,
      percent: 0,
      personalConfirmed: false,
      confirmRestartOpen: false,
      recovery: null,
      errorMsg: "",
      unlistenProgress: null,
    };

    const applyModeBadges = () => {
      updVerBadge.textContent = `v${updState.current || "1.0.3"}`;
      updModeBadge.textContent = updState.installMode === "portable" ? "Bản Portable" : "Bản cài đặt";
      updChanBadge.textContent = updState.isPersonal ? "Bản cá nhân" : "Bản công khai";
      updChanBadge.classList.toggle("is-personal", !!updState.isPersonal);
    };

    const mkBtn = (label, cls, onClick, iconName) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = cls || "btn";
      if (iconName) {
        b.insertAdjacentHTML("beforeend", uxSvg(iconName, 13));
      }
      const sp = document.createElement("span");
      sp.textContent = label;
      b.appendChild(sp);
      b.addEventListener("click", onClick);
      return b;
    };

    const renderUpdaterBox = () => {
      applyModeBadges();
      const frag = document.createDocumentFragment();

      if (updState.recovery && updState.recovery.message) {
        const rec = el("div", `upd-banner ${updState.recovery.recovered_from_failure ? "is-warn" : "is-ok"}`);
        rec.setAttribute("data-upd-recovery", updState.recovery.recovered_from_failure ? "recovered" : "ok");
        const recTxt = document.createElement("span");
        recTxt.textContent = String(updState.recovery.message);
        rec.appendChild(recTxt);
        frag.appendChild(rec);
      }

      if (updState.status === "idle") {
        const hint = el("div", "upd-meta", "Bấm \"Kiểm tra cập nhật\" để đối chiếu phiên bản mới nhất trên GitHub Releases. Cài đặt, widget, playlist và tài khoản luôn được giữ nguyên.");
        frag.appendChild(hint);
        updBox.replaceChildren(frag);
        return;
      }

      if (updState.status === "checking") {
        btnChkUpd.disabled = true;
        const msg = el("div", "upd-banner is-info", "Đang kiểm tra phiên bản mới và xác minh manifest từ GitHub Releases...");
        frag.appendChild(msg);
        updBox.replaceChildren(frag);
        return;
      }

      btnChkUpd.disabled = updState.status === "downloading";

      if (updState.status === "up_to_date") {
        const ban = el("div", "upd-banner is-ok");
        ban.textContent = `Bạn đang dùng phiên bản mới nhất (${updState.current}).`;
        frag.appendChild(ban);
        if (isSafeExternalHttpUrl(updState.pageUrl)) {
          const actions = el("div", "upd-actions");
          actions.appendChild(mkBtn("Xem trang phát hành", "btn ghost", () => invoke("open_path_in_explorer", { path: updState.pageUrl }).catch(() => {}), "open"));
          frag.appendChild(actions);
        }
        updBox.replaceChildren(frag);
        return;
      }

      if (updState.status === "network_error" || updState.status === "verify_error") {
        const isVerify = updState.status === "verify_error";
        const ban = el("div", `upd-banner ${isVerify ? "is-err" : "is-warn"}`);
        ban.setAttribute("data-upd-state", updState.status);
        const title = document.createElement("strong");
        title.textContent = isVerify ? "Lỗi xác minh gói cập nhật" : "Không thể kết nối kiểm tra hoặc tải cập nhật";
        const detail = document.createElement("div");
        detail.textContent = String(updState.errorMsg || (isVerify ? "Chữ ký Ed25519 hoặc mã SHA-256 không hợp lệ." : "Vui lòng kiểm tra kết nối mạng rồi thử lại."));
        ban.append(title, detail);
        frag.appendChild(ban);

        const actions = el("div", "upd-actions");
        actions.appendChild(mkBtn("Thử lại", "btn", () => runCheckUpdate(), "sync"));
        if (isSafeExternalHttpUrl(updState.pageUrl)) {
          actions.appendChild(mkBtn("Mở trang phát hành", "btn ghost", () => invoke("open_path_in_explorer", { path: updState.pageUrl }).catch(() => {}), "open"));
        }
        frag.appendChild(actions);
        updBox.replaceChildren(frag);
        return;
      }

      // Summary header for available / downloading / ready
      const meta = el("div", "upd-meta");
      const verLine = document.createElement("div");
      verLine.className = "upd-ver-line";
      const curB = document.createElement("b");
      curB.textContent = `v${updState.current}`;
      const latB = document.createElement("b");
      latB.textContent = `v${updState.latest || "?"}`;
      verLine.append(
        document.createTextNode("Hiện tại: "),
        curB,
        document.createTextNode(" → Phiên bản mới: "),
        latB
      );
      if (updState.publishedAt) {
        const dt = document.createElement("span");
        dt.className = "upd-date";
        dt.textContent = ` · Phát hành: ${fmtDate(updState.publishedAt)}`;
        verLine.appendChild(dt);
      }
      meta.appendChild(verLine);

      if (updState.assetName) {
        const pkgLine = document.createElement("div");
        pkgLine.className = "upd-pkg-line";
        pkgLine.textContent = `Gói phù hợp (${updState.installMode === "portable" ? "Portable" : "Cài đặt"}): ${updState.assetName}${updState.assetSize > 0 ? ` · ${fmtBytes(updState.assetSize)}` : ""}${updState.manifestVerified ? " · Đã xác minh chữ ký Ed25519" : ""}`;
        meta.appendChild(pkgLine);
      }
      frag.appendChild(meta);

      if (updState.notes) {
        const notesLabel = el("div", "upd-notes-label", "Nội dung thay đổi");
        const notesBox = el("div", "upd-notes");
        notesBox.textContent = String(updState.notes);
        frag.append(notesLabel, notesBox);
      }

      if (updState.status === "available") {
        if (updState.isPersonal) {
          const warn = el("label", "upd-personal-guard");
          const cb = document.createElement("input");
          cb.type = "checkbox";
          cb.checked = !!updState.personalConfirmed;
          cb.addEventListener("change", () => {
            updState.personalConfirmed = cb.checked;
            renderUpdaterBox();
          });
          const wTxt = document.createElement("span");
          wTxt.textContent = "Bạn đang chạy bản cá nhân (có cấu hình/khóa cục bộ riêng). Bản phát hành GitHub là bản công khai không kèm khóa cá nhân; xác nhận nếu vẫn muốn tải.";
          warn.append(cb, wTxt);
          frag.appendChild(warn);
        }

        const actions = el("div", "upd-actions");
        const dlBtn = mkBtn("Tải bản mới", "btn primary", () => runDownloadUpdate());
        dlBtn.disabled = !updState.canAutoUpdate || (updState.isPersonal && !updState.personalConfirmed);
        actions.appendChild(dlBtn);
        if (isSafeExternalHttpUrl(updState.pageUrl)) {
          actions.appendChild(mkBtn("Xem trên GitHub", "btn ghost", () => invoke("open_path_in_explorer", { path: updState.pageUrl }).catch(() => {}), "open"));
        }
        frag.appendChild(actions);
      } else if (updState.status === "downloading") {
        const total = updState.totalBytes || updState.assetSize || 0;
        const pct = total > 0 ? Math.min(100, Math.round((updState.downloadedBytes / total) * 100)) : Math.round(updState.percent || 0);
        const progWrap = el("div", "upd-progress-wrap");
        const progInfo = el("div", "upd-progress-info");
        const pLeft = document.createElement("span");
        pLeft.textContent = pct >= 100 ? "Đang xác minh SHA-256 và tệp cài đặt..." : "Đang tải gói cập nhật...";
        const pRight = document.createElement("span");
        pRight.textContent = total > 0 ? `${fmtBytes(updState.downloadedBytes)} / ${fmtBytes(total)} (${pct}%)` : `${fmtBytes(updState.downloadedBytes)}`;
        progInfo.append(pLeft, pRight);

        const barTrack = el("div", "upd-progress");
        const barFill = el("div", "upd-progress-bar");
        barFill.style.width = `${pct}%`;
        barTrack.appendChild(barFill);
        progWrap.append(progInfo, barTrack);
        frag.appendChild(progWrap);

        const actions = el("div", "upd-actions");
        actions.appendChild(mkBtn("Hủy tải", "btn danger", () => cancelDownloadUpdate()));
        frag.appendChild(actions);
      } else if (updState.status === "ready") {
        const readyBan = el("div", "upd-banner is-ok");
        readyBan.setAttribute("data-upd-state", "ready");
        readyBan.textContent = `Đã tải và xác minh xong bản ${updState.latest || "mới"}. Dữ liệu cài đặt, widget, playlist và tài khoản được giữ nguyên; hệ thống chỉ cài khi bạn chọn khởi động lại.`;
        frag.appendChild(readyBan);

        if (!updState.confirmRestartOpen) {
          const actions = el("div", "upd-actions");
          actions.appendChild(mkBtn("Khởi động lại để cập nhật", "btn primary", () => {
            updState.confirmRestartOpen = true;
            renderUpdaterBox();
          }));
          actions.appendChild(mkBtn("Để sau", "btn ghost", () => {
            updState.status = "available";
            renderUpdaterBox();
          }));
          actions.appendChild(mkBtn("Mở thư mục tạm", "btn ghost", () => invoke("open_update_staging_dir").catch(() => {}), "open"));
          frag.appendChild(actions);
        } else {
          const confirmBox = el("div", "upd-confirm");
          const cTxt = document.createElement("div");
          cTxt.textContent = updState.installMode === "portable"
            ? "Nimovay sẽ sao lưu dữ liệu, đóng ứng dụng, hoán đổi tệp Portable (giữ nguyên dữ liệu) và tự mở lại."
            : "Nimovay sẽ sao lưu dữ liệu, đóng ứng dụng, chạy trình cài đặt bản mới và tự mở lại (không tắt Explorer).";
          const cActs = el("div", "upd-actions");
          cActs.appendChild(mkBtn("Xác nhận khởi động lại & cài đặt", "btn primary", () => runApplyUpdate()));
          cActs.appendChild(mkBtn("Quay lại", "btn ghost", () => {
            updState.confirmRestartOpen = false;
            renderUpdaterBox();
          }));
          confirmBox.append(cTxt, cActs);
          frag.appendChild(confirmBox);
        }
      }

      updBox.replaceChildren(frag);
    };

    const runCheckUpdate = async () => {
      updState.status = "checking";
      updState.errorMsg = "";
      updState.confirmRestartOpen = false;
      renderUpdaterBox();
      const res = await invoke("check_app_update", { repo: "ThanhDuy-Dev2006/Nimovay-Island" }).catch((err) => ({
        error: String(err || "Không thể kết nối"),
        error_kind: "network",
      }));
      if (!res || res.error) {
        updState.status = res?.error_kind === "verify" ? "verify_error" : "network_error";
        updState.errorMsg = res?.error || "Không thể kết nối GitHub Releases.";
        updState.pageUrl = res?.page_url || updState.pageUrl;
        renderUpdaterBox();
        return false;
      }
      updState.current = res.current || updState.current;
      updState.latest = res.latest || updState.current;
      updState.publishedAt = res.published_at || "";
      updState.notes = res.notes || "";
      updState.pageUrl = res.page_url || "";
      updState.installMode = res.install_mode || updState.installMode;
      updState.buildChannel = res.build_channel || updState.buildChannel;
      updState.isPersonal = !!res.is_personal;
      updState.canAutoUpdate = !!res.can_auto_update;
      updState.manifestVerified = !!res.manifest_verified;
      updState.assetName = res.asset_name || "";
      updState.assetSize = Number(res.asset_size) || 0;

      if (!res.has_update) {
        updState.status = "up_to_date";
      } else if (!res.manifest_verified) {
        updState.status = "verify_error";
        updState.errorMsg = res.manifest_error || "Bản phát hành chưa có chữ ký manifest hợp lệ để tự động tải.";
      } else {
        updState.status = "available";
      }
      renderUpdaterBox();
      return true;
    };

    const runDownloadUpdate = async () => {
      updState.status = "downloading";
      updState.downloadedBytes = 0;
      updState.totalBytes = updState.assetSize || 0;
      updState.percent = 0;
      updState.errorMsg = "";
      renderUpdaterBox();
      try {
        const snap = await invoke("download_app_update", {
          version: updState.latest,
          allowPersonalOverride: !!updState.personalConfirmed,
        });
        if (snap && snap.stage === "ready") {
          updState.status = "ready";
          updState.downloadedBytes = Number(snap.downloaded_bytes) || updState.totalBytes;
          updState.totalBytes = Number(snap.total_bytes) || updState.downloadedBytes;
          updState.percent = 100;
          renderUpdaterBox();
          return;
        }
      } catch (err) {
        const msg = String(err || "Tải cập nhật thất bại");
        if (msg.toLowerCase().includes("hủy")) {
          updState.status = "available";
        } else if (msg.toLowerCase().includes("sha-256") || msg.toLowerCase().includes("chữ ký") || msg.toLowerCase().includes("định dạng")) {
          updState.status = "verify_error";
          updState.errorMsg = msg;
        } else {
          updState.status = "network_error";
          updState.errorMsg = msg;
        }
        renderUpdaterBox();
      }
    };

    const cancelDownloadUpdate = async () => {
      await invoke("cancel_app_update_download").catch(() => false);
      updState.status = "available";
      renderUpdaterBox();
    };

    const runApplyUpdate = async () => {
      try {
        await invoke("apply_app_update");
      } catch (err) {
        updState.confirmRestartOpen = false;
        updState.status = "network_error";
        updState.errorMsg = String(err || "Không thể khởi chạy trình cập nhật.");
        renderUpdaterBox();
      }
    };

    if (typeof window.__nimovayUpdaterUnlisten === "function") {
      try { window.__nimovayUpdaterUnlisten(); } catch {}
      window.__nimovayUpdaterUnlisten = null;
    }
    listen("nimovay-update-progress", (ev) => {
      const payload = ev?.payload;
      if (!payload || !updBox.isConnected) return;
      updState.downloadedBytes = Number(payload.downloaded_bytes) || updState.downloadedBytes;
      updState.totalBytes = Number(payload.total_bytes) || updState.totalBytes;
      updState.percent = Number(payload.percent) || updState.percent;
      if (payload.stage === "ready") {
        updState.status = "ready";
      } else if (payload.stage === "downloading" || payload.stage === "verifying") {
        updState.status = "downloading";
      }
      renderUpdaterBox();
    }).then((unlisten) => {
      window.__nimovayUpdaterUnlisten = unlisten;
    }).catch(() => {});

    renderUpdaterBox();
    invoke("get_update_status").then((snap) => {
      if (!snap || !updBox.isConnected) return;
      updState.current = snap.current || updState.current;
      updState.installMode = snap.install_mode || updState.installMode;
      updState.buildChannel = snap.build_channel || updState.buildChannel;
      updState.isPersonal = !!snap.is_personal;
      updState.recovery = snap.last_recovery || null;
      if (snap.stage === "ready" && snap.staged_version) {
        updState.status = "ready";
        updState.latest = snap.staged_version;
        updState.assetName = snap.staged_asset_name || "";
        updState.downloadedBytes = Number(snap.downloaded_bytes) || 0;
        updState.totalBytes = Number(snap.total_bytes) || 0;
      } else if (snap.stage === "verify_error" && snap.error) {
        updState.status = "verify_error";
        updState.errorMsg = snap.error;
      } else if (snap.stage === "network_error" && snap.error) {
        updState.status = "network_error";
        updState.errorMsg = snap.error;
      }
      renderUpdaterBox();
    }).catch(() => {});

    const credit = el("div", "row");
    credit.appendChild(rowText(
      "Kiến trúc & Quyền riêng tư",
      "Xử lý bản địa trên Windows; mọi dữ liệu cấu hình và lịch cục bộ được lưu an toàn ngay trên máy của bạn."
    ));

    const made = el("div", "row");
    made.appendChild(rowText("Nền tảng", "Nimovay · Ứng dụng Desktop Windows"));

    const guideAboutRow = el("div", "row");
    guideAboutRow.appendChild(rowText("Hướng dẫn người mới", "Xem lại màn hình Bắt đầu để chọn mục tiêu sử dụng và làm quen từng khu vực"));
    const btnGuideAbout = el("button", "btn", `${uxSvg("spark", 13)}<span>Xem lại hướng dẫn</span>`);
    btnGuideAbout.type = "button";
    btnGuideAbout.addEventListener("click", () => {
      S.onboardingDismissed = false;
      commit("onboardingDismissed");
      startGoalActive = null;
      navigateToPage("start");
    });
    guideAboutRow.appendChild(btnGuideAbout);

    const recoverRow = el("div", "row");
    recoverRow.appendChild(rowText("Khôi phục thanh tác vụ & Cửa sổ", "Hiện lại thanh tác vụ Windows và đưa mọi cửa sổ đang thu gọn về vị trí bình thường"));
    const btnRecAll = el("button", "btn", `${uxSvg("shield", 13)}<span>Khôi phục ngay</span>`);
    btnRecAll.type = "button";
    btnRecAll.addEventListener("click", async () => {
      set("hideTaskbar", false);
      set("enableScene", false);
      set("taskbarGlassEnabled", false);
      await flushPendingSave();
      await invoke("set_taskbar_hidden", { hidden: false }).catch(() => {});
      await invoke("restore_taskbar_glass").catch(() => {});
      await invoke("scene_unpark_all").catch(() => {});
      toast("Đã khôi phục thanh tác vụ và toàn bộ cửa sổ!");
    });
    recoverRow.appendChild(btnRecAll);

    const exitRow = el("div", "row");
    exitRow.appendChild(rowText("Thoát ứng dụng", "Lưu cài đặt đang chờ rồi đóng hoàn toàn Nimovay"));
    const ex = el("button", "btn danger", "Thoát Nimovay");
    ex.type = "button";
    ex.addEventListener("click", async () => {
      await flushPendingSave();
      invoke("exit_app").catch(() => {});
    });
    exitRow.appendChild(ex);

    p.append(card(top), updCard, sectionLabel("Chi tiết & Bản quyền"), card(info, credit, made, guideAboutRow), sectionLabel("An toàn & Ứng dụng"), card(recoverRow, exitRow));
  }
};

// ------------------------------------------------------------
// Lịch xem trước
// ------------------------------------------------------------
function buildCalendarPreview() {
  const wrap = el("div", "cal");
  const now = new Date();
  const monthNames = ["Tháng 1", "Tháng 2", "Tháng 3", "Tháng 4", "Tháng 5", "Tháng 6", "Tháng 7", "Tháng 8", "Tháng 9", "Tháng 10", "Tháng 11", "Tháng 12"];
  const wdSun = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
  const wds = S.weekMonday ? [...wdSun.slice(1), wdSun[0]] : wdSun;
  const startIdx = (d) => (S.weekMonday ? (d.getDay() + 6) % 7 : d.getDay());
  const vl = window.VnLunar;
  const todayLunar = vl ? vl.solarToLunar(now.getDate(), now.getMonth() + 1, now.getFullYear()) : null;
  const canChi = (vl && todayLunar) ? ` · Âm lịch ${todayLunar.day}/${todayLunar.month}${todayLunar.leap ? "N" : ""} (${vl.getCanChiYear(todayLunar.year)})` : "";

  const hd = el("div", "cal-hd");
  hd.innerHTML = `<span>${S.calendarView === "week" ? "Tuần này" : monthNames[now.getMonth()]} ${now.getFullYear()}</span><span class="row-d">${S.calendarView === "week" ? "Theo tuần" : "Theo tháng"}${canChi}</span>`;
  wrap.appendChild(hd);

  const grid = el("div", "cal-grid");
  wds.forEach((w) => grid.appendChild(el("div", "wd", w)));

  let start;
  let count;
  if (S.calendarView === "week") {
    start = new Date(now);
    start.setDate(now.getDate() - startIdx(now));
    count = 7;
  } else {
    const first = new Date(now.getFullYear(), now.getMonth(), 1);
    start = new Date(first);
    start.setDate(1 - startIdx(first));
    const last = new Date(now.getFullYear(), now.getMonth() + 1, 0);
    count = Math.ceil((startIdx(first) + last.getDate()) / 7) * 7;
  }
  for (let i = 0; i < count; i++) {
    const d = new Date(start);
    d.setDate(start.getDate() + i);
    const c = el("div", "d");
    const solarSpan = document.createElement("span");
    solarSpan.textContent = String(d.getDate());
    c.appendChild(solarSpan);
    if (vl) {
      const lu = vl.solarToLunar(d.getDate(), d.getMonth() + 1, d.getFullYear());
      const luEl = el("span", "cal-lunar", vl.formatLunarShort(lu));
      if (lu.day === 1 || lu.day === 15) luEl.classList.add("is-key");
      c.appendChild(luEl);
    }
    if (d.getMonth() !== now.getMonth()) c.classList.add("mute");
    if (d.toDateString() === now.toDateString()) c.classList.add("today");
    grid.appendChild(c);
  }
  wrap.appendChild(grid);
  return wrap;
}

// ------------------------------------------------------------
// Điều hướng & Tìm kiếm Toàn cục
// ------------------------------------------------------------
let navHistory = ["island_pet"];
let navIdx = 0;
let pendingHighlightKey = "";

function updateNavHistButtons() {
  const bBack = document.getElementById("btnNavBack");
  const bFwd = document.getElementById("btnNavFwd");
  if (bBack) bBack.disabled = navIdx <= 0;
  if (bFwd) bFwd.disabled = navIdx >= navHistory.length - 1;
}

function resolvePageTarget(rawId, rawTab) {
  const alias = PAGE_ALIAS[rawId] || { page: rawId };
  const allIds = new Set([...PAGES, ...BOTTOM_PAGES].map((x) => x.id));
  const pageId = allIds.has(alias.page) ? alias.page : "island_pet";
  const tab = rawTab || alias.tab || "";
  return { pageId, tab };
}

function navigateToPage(id, pushOrOpts = true, explicitTab = "", highlightKey = "") {
  const opts = (typeof pushOrOpts === "object" && pushOrOpts !== null)
    ? pushOrOpts
    : { push: pushOrOpts, tab: explicitTab, highlight: highlightKey };
  const push = opts.push !== false;
  const resolved = resolvePageTarget(id, opts.tab);
  const searchInp = document.getElementById("navSearchInput");
  if (searchInp && searchInp.value.trim()) {
    searchInp.value = "";
    document.getElementById("navSearchClear")?.classList.remove("show");
  }
  if (resolved.tab) {
    activeSubTab[resolved.pageId] = resolved.tab;
  }
  pendingHighlightKey = opts.highlight || "";
  if (push && resolved.pageId !== currentPage) {
    navHistory = navHistory.slice(0, navIdx + 1);
    navHistory.push(resolved.pageId);
    navIdx = navHistory.length - 1;
  }
  currentPage = resolved.pageId;
  document.querySelectorAll(".nav-item").forEach((x) => {
    x.classList.toggle("active", x.dataset.id === resolved.pageId);
    x.setAttribute("aria-current", x.dataset.id === resolved.pageId ? "page" : "false");
  });
  updateNavHistButtons();
  renderPage();
}

document.getElementById("btnNavBack")?.addEventListener("click", () => {
  if (navIdx > 0) {
    navIdx--;
    navigateToPage(navHistory[navIdx], false);
  }
});

document.getElementById("btnNavFwd")?.addEventListener("click", () => {
  if (navIdx < navHistory.length - 1) {
    navIdx++;
    navigateToPage(navHistory[navIdx], false);
  }
});

function navButton(pg) {
  const b = el("button", "nav-item" + (pg.id === currentPage ? " active" : ""));
  b.dataset.id = pg.id;
  b.setAttribute("aria-current", pg.id === currentPage ? "page" : "false");
  b.innerHTML = `<span class="nav-ic" aria-hidden="true"><svg viewBox="0 0 16 16">${IC[pg.icon]}</svg></span><span class="nav-lbl">${pg.label}</span>`;
  const descriptions = {
    start: "Tất cả chức năng", island_pet: "Kiểu dáng · Linh vật · Trang ghim", music: "Trình phát · Sóng nhạc · Lời bài hát",
    productivity: "Lịch · Việc cần làm · Tập trung", desktop: "Hình nền · Chủ đề · Widget", windows_tools: "Taskbar · Dock · Phím tắt",
    ai: "Hỏi đáp · Dịch · Tóm tắt", general: "Khởi động · Dữ liệu · Thời tiết", about: "Phiên bản · Cập nhật · Trợ giúp"
  };
  const label = b.querySelector(".nav-lbl");
  label.appendChild(el("small", "nav-description", descriptions[pg.id] || ""));
  b.addEventListener("click", () => navigateToPage(pg.id, pg.id !== currentPage));
  return b;
}

function renderNav() {
  const nav = document.getElementById("nav");
  const bottom = document.getElementById("navBottom");
  nav.innerHTML = "";
  bottom.innerHTML = "";
  PAGES.forEach((pg) => nav.appendChild(navButton(pg)));
  BOTTOM_PAGES.forEach((pg) => bottom.appendChild(navButton(pg)));
}

function foldVi(str) {
  return String(str || "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D")
    .toLowerCase()
    .trim();
}

const SETTINGS_SEARCH_CATALOG = [
  { page: "start", tab: "", key: "", title: "Hướng dẫn Bắt đầu nhanh", desc: "Chọn mục tiêu Nghe nhạc, Tập trung, Trang trí desktop hoặc Tùy chỉnh Windows", synonyms: "bat dau huong dan nguoi moi onboarding tutorial setup" },
  { page: "island_pet", tab: "pet", key: "mascot", title: "Hiển thị Linh vật & Pet có thể làm gì?", desc: "Chọn loài thú cưng, thử biểu cảm và bật chuyển động theo nhạc", synonyms: "thu cung pet linh vat pet khong nhay mascot bieu cam mat hao quang" },
  { page: "island_pet", tab: "pet", key: "petMotionLevel", title: "Mức độ chuyển động & mắt Pet", desc: "Chỉnh độ nhún theo nhạc, kích thước mắt, ngủ khi rảnh", synonyms: "pet nhun chuyen dong giam chuyen dong motion mat pet ngu" },
  { page: "island_pet", tab: "appearance", key: "themePreset", title: "Kiểu dáng, kích thước & Tai thỏ khi nghỉ", desc: "Đổi bảng màu, cỡ chữ, chiều cao tai thỏ và chế độ viên thuốc", synonyms: "tai tho dao noi capsule idle vien thuoc kich thuoc mau chu de thu nho" },
  { page: "island_pet", tab: "pages", key: "p_weather", title: "Ghim trang & Thẻ tiện ích trên tai thỏ", desc: "Chọn trang xuất hiện trực tiếp hoặc nằm trong Thêm tiện ích", synonyms: "ghim trang notch page picker them tien ich an hien trang" },
  { page: "music", tab: "", key: "audioVisualizer", title: "Sóng nhạc & Tai thỏ điều khiển", desc: "Bật tắt sóng nhạc, sóng khi thu gọn và nguồn điều khiển nhạc trên tai thỏ", synonyms: "tat song song nhac nhac visualizer aurora loi bai hat karaoke tai tho dieu khien" },
  { page: "music", tab: "", key: "albumGlow", title: "Viền sáng bìa đĩa & Âm lượng", desc: "Màu tỏa theo bìa nhạc, thời gian còn lại, mở trang Âm nhạc", synonyms: "am nhac nhac loa tai nghe am thanh eq equalizer playlist" },
  { page: "productivity", tab: "calendar", key: "calendarCompanion", title: "Lịch Âm / Dương & Google Calendar", desc: "Đồng bộ 2 chiều Google Calendar, xem lịch âm Việt Nam, xử lý xung đột", synonyms: "lich am duong google calendar su kien lich hop ngay dau tuan" },
  { page: "productivity", tab: "tasks", key: "todoOrdered", title: "Công việc & Đồng bộ Google Tasks", desc: "Quản lý việc cần làm, nhắc giờ bắt đầu/kết thúc và báo lại", synonyms: "viec can lam todo google tasks cong viec nhac viec" },
  { page: "productivity", tab: "focus", key: "pomoFocus", title: "Tập trung Pomodoro & Nhắc uống nước", desc: "Thời lượng tập trung, nghỉ ngắn/dài và mục tiêu uống nước mỗi ngày", synonyms: "pomodoro tap trung nghi ngoi uong nuoc suc khoe water" },
  { page: "desktop", tab: "", key: "quick_wallpaper", title: "Đổi hình nền (Ảnh tĩnh & Video động)", desc: "Chọn ảnh JPG/PNG/WebP hoặc video MP4/WebM/MOV cho từng màn hình mà không mất widget", synonyms: "hinh nen wallpaper anh tinh video dong thay hinh nen mp4 webm" },
  { page: "desktop", tab: "", key: "enableWidgets", title: "Widget màn hình nền & Chủ đề desktop", desc: "Thêm Widget Lịch Âm/Dương, đổi bộ widget theo từng màn hình và giữ nguyên nền", synonyms: "widget man hinh nen desktop lich am duong khung crystal obsidian da man hinh" },
  { page: "desktop", tab: "", key: "wallpaperPauseOnFullApp", title: "Tự dừng hình nền động khi mở ứng dụng toàn màn hình", desc: "Tiết kiệm CPU và GPU khi chơi game hoặc phóng to cửa sổ", synonyms: "hinh nen dong video choi game toan man hinh tam dung tiet kiem pin ram cpu gpu" },
  { page: "desktop", tab: "", key: "enableScene", title: "Xem nhanh cửa sổ & Khôi phục cửa sổ", desc: "Thu gọn và chuyển cửa sổ cạnh trái (nâng cao)", synonyms: "scene xem nhanh cua so gom nhom khoi phuc cua so" },
  { page: "windows_tools", tab: "taskbar", key: "hideTaskbar", title: "Ẩn / Tự ẩn thanh tác vụ Windows & Khôi phục", desc: "Tự ẩn khi rê chuột xuống, ẩn hoàn toàn và nút Khôi phục khẩn cấp", synonyms: "an thanh duoi taskbar windows tu an khoi phuc taskbar bi mat thanh tac vu" },
  { page: "windows_tools", tab: "taskbar", key: "taskbarGlassEnabled", title: "Kính trong suốt & mờ cho thanh tác vụ", desc: "Chỉnh kiểu kính mờ, độ đục, màu riêng và chọn màn hình", synonyms: "kinh mo taskbar trong suot blur glass do duc mau bieu tuong" },
  { page: "windows_tools", tab: "deck", key: "enableDeck", title: "Thanh ứng dụng ở đáy màn hình", desc: "Bật tắt thanh ứng dụng, cỡ biểu tượng, phóng to, Tải xuống và Thùng rác", synonyms: "thanh ung dung deck dock day man hinh thung rac downloads" },
  { page: "windows_tools", tab: "rail", key: "enableRail", title: "Thanh menu trên cùng", desc: "Hiện đồng hồ, Wi-Fi, pin và menu ứng dụng theo mép trên", synonyms: "thanh menu tren cung rail bar wifi pin dong ho" },
  { page: "windows_tools", tab: "shortcuts", key: "globalHotkeys", title: "Phím tắt toàn cục & Góc nóng màn hình", desc: "Phím gọi AI, tìm kiếm nhanh, hút màu và hành động 4 góc màn hình", synonyms: "phim tat hotkeys goc nong hot corner chup anh man hinh" },
  { page: "ai", tab: "", key: "aiSystemPrompt", title: "Trợ lý AI — Tác vụ nhanh & Bộ não AI", desc: "Hỏi nhanh, Dịch, Tóm tắt, chọn mô hình và độ sâu phân tích", synonyms: "tro ly ai hoi dap dich tom tat mo hinh gemini claude chat" },
  { page: "general", tab: "system", key: "autostart", title: "Khởi động cùng Windows, Sao lưu & Đặt lại", desc: "Mở cùng máy, xuất/nhập bản sao lưu, xem lại hướng dẫn và giải phóng RAM", synonyms: "khoi dong autostart sao luu backup khoi phuc dat lai mac dinh ram" },
  { page: "general", tab: "system", key: "keepAwakeMode", title: "Giữ màn hình luôn sáng (Không ngủ)", desc: "Ngăn tắt màn hình hoặc Sleep với hẹn giờ và bảo vệ pin yếu", synonyms: "giu man hinh sang khong ngu keep awake caffeine sleep pin yeu hen gio" },
  { page: "general", tab: "system", key: "quickPanelNativeAcrylic", title: "Trung tâm điều khiển, Yên lặng & Acrylic thật", desc: "Bật tắt chế độ Yên lặng Nimovay và hiệu ứng Windows Acrylic tùy chọn cho Control Center", synonyms: "trung tam dieu khien control center yen lang quiet mode acrylic dwm kinh mo" },
  { page: "general", tab: "weather", key: "weatherCity", title: "Vị trí tự động & Thời tiết", desc: "Nguồn định vị thực tế, khu vực theo dõi, độ C/F và cảnh báo mưa dông", synonyms: "vi tri tu dong gps thoi tiet thanh pho nhiet do canh bao mua" },
  { page: "general", tab: "data", key: "quickLookEnabled", title: "Xem nhanh tệp Space (Quick Look) & Chụp màn hình", desc: "Xem trước ảnh/văn bản trong Explorer bằng phím Space, kéo thả 2 chiều và chụp vùng màn hình", synonyms: "quick look space xem nhanh tep explorer chup man hinh screenshot keo tha chuyen doi file pdf mp3 mp4" },
  { page: "general", tab: "data", key: "clipboard", title: "Thông báo nổi, Clipboard & Khay tệp", desc: "Xóa toàn bộ ảnh & lịch sử Clipboard, cảnh báo pin/âm lượng/độ sáng", synonyms: "clipboard sao chep khay tep thong bao noi hud am luong do sang pin" },
  { page: "about", tab: "", key: "", title: "Giới thiệu, Kiểm tra cập nhật & An toàn", desc: "Phiên bản 1.0.3, khôi phục khẩn cấp toàn bộ và thoát Nimovay", synonyms: "gioi thieu cap nhat update thoat app phien ban" }
];

let searchRenderToken = 0;

async function renderGlobalSearch(rawQuery) {
  const token = ++searchRenderToken;
  const qRaw = String(rawQuery || "").trim();
  const qFold = foldVi(qRaw);
  const tokens = qFold.split(/\s+/).filter(Boolean);
  const scroller = document.getElementById("pageScroll");
  const keepScroll = scroller.dataset.page === "__search__" ? scroller.scrollTop : 0;
  scroller.dataset.page = "__search__";

  const old = document.getElementById("page");
  const page = el("div", "page");
  page.id = "page";
  page.style.animation = "none";

  const all = [...PAGES, ...BOTTOM_PAGES];
  const matchedEntries = [];
  for (const entry of SETTINGS_SEARCH_CATALOG) {
    const pg = all.find((x) => x.id === entry.page);
    const hay = foldVi(`${pg?.label || ""} ${entry.title} ${entry.desc} ${entry.synonyms || ""}`);
    if (tokens.length > 0 && tokens.every((tk) => hay.includes(tk))) {
      matchedEntries.push({ entry, pg });
    }
  }

  if (token !== searchRenderToken) return;

  const grouped = new Map();
  matchedEntries.forEach(({ entry, pg }) => {
    const pid = entry.page;
    if (!grouped.has(pid)) grouped.set(pid, { pg, items: [] });
    grouped.get(pid).items.push(entry);
  });

  grouped.forEach(({ pg, items }) => {
    const hdr = el("div", "search-sec-hdr");
    hdr.appendChild(sectionLabel(`${pg?.label || pg?.id || "Cài đặt"} (${items.length})`));
    const jumpBtn = el("button", "search-jump-btn", "Mở trang →");
    jumpBtn.type = "button";
    jumpBtn.addEventListener("click", () => navigateToPage(pg.id, true));
    hdr.appendChild(jumpBtn);

    const groupCard = el("div", "card");
    items.forEach((it) => {
      const row = el("button", "row search-hit-row");
      row.type = "button";
      const txt = rowText(it.title, it.desc);
      if (it.tab) {
        const subMap = {
          pet: "Thú cưng", appearance: "Kiểu dáng", pages: "Trang & Tiện ích",
          calendar: "Lịch & Google Calendar", tasks: "Công việc", focus: "Tập trung & Nước",
          taskbar: "Thanh tác vụ", deck: "Thanh ứng dụng", rail: "Thanh menu", shortcuts: "Phím tắt",
          system: "Hệ thống", weather: "Thời tiết", data: "Thông báo & Dữ liệu"
        };
        const crumb = el("span", "search-hit-crumb", `${pg?.label || ""} › ${subMap[it.tab] || it.tab}`);
        txt.prepend(crumb);
      }
      const go = el("span", "search-hit-go", "Đi tới →");
      row.append(txt, go);
      row.addEventListener("click", () => {
        navigateToPage(it.page, { push: true, tab: it.tab, highlight: it.key });
      });
      groupCard.appendChild(row);
    });
    page.append(hdr, groupCard);
  });

  document.getElementById("pageTitle").textContent = `Tìm kiếm: "${qRaw}"`;
  const subEl = document.getElementById("pageSubTitle");
  if (subEl) {
    subEl.textContent = matchedEntries.length > 0
      ? `Tìm thấy ${matchedEntries.length} mục phù hợp trong ${grouped.size} nhóm`
      : "Không tìm thấy tùy chọn nào khớp với từ khóa của bạn";
  }

  if (matchedEntries.length === 0) {
    const empty = el("div", "search-empty-state");
    empty.innerHTML = `<b>Không tìm thấy kết quả cho "${qRaw.replace(/[<>&"]/g, "")}"</b>Thử tìm: tắt sóng, pet không nhảy, ẩn thanh dưới, lịch âm, google calendar, kính mờ, vị trí tự động, sao lưu...`;
    page.appendChild(empty);
  }

  old.replaceWith(page);
  scroller.scrollTop = keepScroll;
}

const pageCleanups = [];
function cleanupPageResources() {
  pageCleanups.splice(0).forEach((fn) => {
    try { fn(); } catch (_) {}
  });
}

async function renderPage() {
  cleanupPageResources();
  const searchInp = document.getElementById("navSearchInput");
  const activeQuery = searchInp ? searchInp.value.trim() : "";
  if (activeQuery) {
    return renderGlobalSearch(activeQuery);
  }

  const all = [...PAGES, ...BOTTOM_PAGES];
  const pg = all.find((x) => x.id === currentPage) || PAGES[0];
  document.getElementById("pageTitle").textContent = pg.label;
  const subEl = document.getElementById("pageSubTitle");
  if (subEl) {
    subEl.textContent = pg.sub || "Tùy chỉnh cá nhân hóa & đồng bộ tức thì";
  }

  const scroller = document.getElementById("pageScroll");
  const keepScroll = scroller.dataset.page === pg.id ? scroller.scrollTop : 0;
  scroller.dataset.page = pg.id;

  const old = document.getElementById("page");
  const page = el("div", "page");
  page.id = "page";
  if (keepScroll) page.style.animation = "none";
  old.replaceWith(page);
  await RENDER[pg.id]?.(page);

  const headings = [...page.querySelectorAll(":scope > .sec-lbl, .cfg-details > h3")];
  if (headings.length > 1) {
    const contents = el("nav", "settings-contents");
    contents.setAttribute("aria-label", "Các mục trong trang");
    contents.appendChild(el("span", "", "TRONG TRANG NÀY"));
    headings.forEach((heading, index) => {
      heading.id = `settings-section-${index}`;
      const link = el("button", "", heading.textContent);
      link.type = "button";
      link.addEventListener("click", () => {
        heading.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth" });
        heading.tabIndex = -1;
        heading.focus({ preventScroll: true });
      });
      contents.appendChild(link);
    });
    page.prepend(contents);
  }

  if (pendingHighlightKey) {
    const key = pendingHighlightKey;
    pendingHighlightKey = "";
    const targetEl = page.querySelector(`[data-setting-key="${key}"]`);
    if (targetEl) {
      const parentDet = targetEl.closest("details");
      if (parentDet) parentDet.open = true;
      requestAnimationFrame(() => {
        targetEl.scrollIntoView({ block: "center", behavior: "smooth" });
        targetEl.classList.add("setting-highlight-pulse");
        setTimeout(() => targetEl.classList.remove("setting-highlight-pulse"), 1800);
      });
    } else {
      scroller.scrollTop = 0;
    }
  } else {
    scroller.scrollTop = keepScroll;
  }
}

const navSearchEl = document.getElementById("navSearchInput");
const navSearchClearEl = document.getElementById("navSearchClear");
let searchDebounceTimer = null;

if (navSearchEl) {
  navSearchEl.addEventListener("input", () => {
    const q = navSearchEl.value.trim();
    navSearchClearEl?.classList.toggle("show", q.length > 0);
    clearTimeout(searchDebounceTimer);
    searchDebounceTimer = setTimeout(() => {
      renderPage();
    }, q ? 90 : 0);
  });
}

if (navSearchClearEl) {
  navSearchClearEl.addEventListener("click", () => {
    if (navSearchEl) {
      navSearchEl.value = "";
      navSearchEl.focus();
    }
    navSearchClearEl.classList.remove("show");
    renderPage();
  });
}

// ------------------------------------------------------------
// Khởi tạo & Phím tắt
// ------------------------------------------------------------
async function closeSettingsSafely() {
  await flushPendingSave();
  await invoke("close_settings_window").catch(() => {});
  if (curWin) curWin.hide().catch(() => {});
}

document.getElementById("btnWinClose").addEventListener("click", closeSettingsSafely);

document.addEventListener("keydown", async (e) => {
  if (e.altKey && e.key === "ArrowLeft") {
    e.preventDefault();
    document.getElementById("btnNavBack")?.click();
    return;
  }
  if (e.altKey && e.key === "ArrowRight") {
    e.preventDefault();
    document.getElementById("btnNavFwd")?.click();
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
    e.preventDefault();
    navSearchEl?.focus();
    navSearchEl?.select();
    return;
  }
  if (e.key === "Escape") {
    if (navSearchEl && navSearchEl.value.trim()) {
      navSearchEl.value = "";
      navSearchClearEl?.classList.remove("show");
      renderPage();
      return;
    }
    await closeSettingsSafely();
  }
});

window.addEventListener("beforeunload", () => {
  if (hasPendingSave) writeSettingsToDisk();
});

document.addEventListener("contextmenu", (e) => e.preventDefault());

(async function init() {
  let hasSavedSettings = false;
  try {
    const raw = await invoke("load_data_file", { filename: "settings.txt" });
    if (raw && raw.trim()) {
      const parsed = JSON.parse(raw);
      hasSavedSettings = true;
      safeAssign(S, parsed);
      if (!parsed._v127AutoGpsAndAiMigrated) {
        S.weatherCity = "Auto";
        if (!parsed.aiModel || String(parsed.aiModel).startsWith("ag/gemini-3.8-flash")) {
          S.aiModel = "ag/gemini-3.8-flash";
        }
        if (!parsed.aiThinkingLevel) S.aiThinkingLevel = "high";
        S._v127AutoGpsAndAiMigrated = true;
      }
    }
  } catch (_) {}
  try {
    const rawWth = await invoke("load_data_file", { filename: "weather.txt" });
    if (rawWth && rawWth.trim().startsWith("{")) {
      const parsed = JSON.parse(rawWth);
      if (parsed && typeof parsed === "object") safeAssign(weatherInfo, parsed);
    }
  } catch (_) {}
  try {
    S.autostart = !!(await invoke("get_autostart_status"));
  } catch (_) {}
  try {
    const gtSt = await invoke("google_tasks_get_status");
    if (gtSt && typeof gtSt === "object") googleTasksStatus = gtSt;
  } catch (_) {}
  try {
    const [gcSt, calSt] = await Promise.allSettled([
      invoke("google_calendar_get_status"),
      invoke("calendar_get_state")
    ]);
    if (gcSt.status === "fulfilled" && gcSt.value && typeof gcSt.value === "object") {
      googleCalendarStatus = gcSt.value;
    }
    if (calSt.status === "fulfilled" && calSt.value && typeof calSt.value === "object") {
      calendarStoreState = calSt.value;
    }
  } catch (_) {}

  // Đồng bộ từ tai thỏ và các cửa sổ khác
  await listen("island-google-tasks-auth", (e) => {
    if (e.payload && typeof e.payload === "object") {
      googleTasksStatus = e.payload;
      if (currentPage === "productivity" || (navSearchEl && navSearchEl.value.trim())) renderPage();
    }
  });

  await listen("island-calendar-updated", async () => {
    try {
      const [gcSt, calSt] = await Promise.allSettled([
        invoke("google_calendar_get_status"),
        invoke("calendar_get_state")
      ]);
      if (gcSt.status === "fulfilled" && gcSt.value) googleCalendarStatus = gcSt.value;
      if (calSt.status === "fulfilled" && calSt.value) calendarStoreState = calSt.value;
      if (currentPage === "productivity") renderPage();
    } catch (_) {}
  });

  await listen("island-settings-navigate", (e) => {
    const rawPage = String(e.payload?.page || "").trim();
    const rawTab = String(e.payload?.tab || "").trim();
    if (rawPage) {
      navigateToPage(rawPage, { push: true, tab: rawTab });
    }
  });

  await listen("island-settings-sync", (e) => {
    if (e.payload?.settings) {
      safeAssign(S, e.payload.settings);
      applySettingsWindowTheme();
    }
    if (e.payload?.water) waterToday = e.payload.water;
    if (e.payload?.weather) safeAssign(weatherInfo, e.payload.weather);
    const searchActive = !!(navSearchEl && navSearchEl.value.trim());
    if (searchActive || ["island_pet", "music", "productivity", "desktop", "windows_tools", "ai", "general"].includes(currentPage)) {
      renderPage();
    }
  });

  await listen("island-file-changed", async (e) => {
    if (isSavingFromHere) return;
    const fn = e.payload?.filename;
    if (!fn || !["settings.txt", "water.txt", "weather.txt"].includes(fn)) return;
    const content = await invoke("load_data_file", { filename: fn }).catch(() => "");
    if (!content) return;
    try {
      if (fn === "settings.txt") {
        safeAssign(S, JSON.parse(content));
        applySettingsWindowTheme();
        renderPage();
      } else if (fn === "water.txt") {
        const w = JSON.parse(content);
        if (typeof w.intakeMl === "number") waterToday.intakeMl = w.intakeMl;
        if (typeof w.goalMl === "number") waterToday.goalMl = w.goalMl;
        if (currentPage === "productivity") renderPage();
      } else if (fn === "weather.txt") {
        const wth = JSON.parse(content);
        if (wth && typeof wth === "object") {
          safeAssign(weatherInfo, wth);
          if (currentPage === "general") renderPage();
        }
      }
    } catch (_) {}
  });

  // Chọn trang mặc định an toàn: người dùng mới vào "Bắt đầu", người dùng cũ vào "Tai thỏ & Thú cưng"
  const qs = new URLSearchParams(window.location.search || "");
  const qPage = qs.get("page");
  const qTab = qs.get("tab");
  if (qPage) {
    const resolved = resolvePageTarget(qPage, qTab || "");
    currentPage = resolved.pageId;
    if (resolved.tab) activeSubTab[resolved.pageId] = resolved.tab;
  } else {
    currentPage = (!hasSavedSettings && !S.onboardingDismissed) ? "start" : "island_pet";
  }
  navHistory = [currentPage];
  navIdx = 0;

  applySettingsWindowTheme();
  invoke("set_clipboard_monitoring", { enable: S.clipboard !== false }).catch(() => {});
  renderNav();
  updateNavHistButtons();
  renderPage();
  emit("island-request-state", {}).catch(() => {});
})();
