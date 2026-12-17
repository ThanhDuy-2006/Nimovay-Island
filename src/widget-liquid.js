/* ============================================================================
   NIMOVAY LIQUID GLASS DESKTOP WIDGETS
   Horizontal Strip (Image 1) + 15 Liquid Glass Widgets (Images 1, 2, 4)
   Reuses existing weather, media, tasks, calendar, battery, water & notes state.
   Zero emoji characters. Vanilla JS.
   ============================================================================ */
(function () {
  const TYPES = [
    { type: "glass_strip", cat: "liquid", color: "#38bdf8", title: "Thanh kính ngang tổng hợp", desc: "Nhóm 4 ô liền khối: đồng hồ LED, nhạc ngang, thời tiết & vòng pin" },
    { type: "led_clock", cat: "liquid", color: "#818cf8", title: "Đồng hồ chấm LED", desc: "Số chấm LED ma trận HH:MM; hỗ trợ giây & định dạng 12/24 giờ" },
    { type: "media_strip", cat: "liquid", color: "#ec4899", title: "Nhạc ngang kính lỏng", desc: "Ảnh bìa, tên bài, tiến trình, phát/dừng & trộn bài theo nguồn hỗ trợ" },
    { type: "weather_mini", cat: "liquid", color: "#f59e0b", title: "Thời tiết mini kính lỏng", desc: "Buổi trong ngày, nhiệt độ thật & đồ họa mặt trời/mưa" },
    { type: "battery_ring", cat: "liquid", color: "#10b981", title: "Pin dạng vòng", desc: "Vòng tròn phần trăm pin đổi màu theo mức & trạng thái sạc" },
    { type: "weather_hero", cat: "liquid", color: "#0ea5e9", title: "Thời tiết lớn & Theo giờ", desc: "Thành phố, nhiệt độ hiện tại, thấp–cao trong ngày & dự báo 5 giờ" },
    { type: "prayer_times", cat: "liquid", color: "#10b981", title: "Giờ cầu nguyện", desc: "Tính giờ thiên văn theo vị trí, đếm ngược tới giờ tiếp theo & bảng 5 khung" },
    { type: "tasks_today", cat: "liquid", color: "#f59e0b", title: "Việc hôm nay (Thẻ gọn)", desc: "Số việc còn lại hôm nay, danh sách ngắn, tick xong & mở danh sách" },
    { type: "notes_glass", cat: "liquid", color: "#eab308", title: "Ghi chú nhanh kính lỏng", desc: "Sửa trực tiếp nhiều dòng trên desktop, tự lưu có xử lý & thử lại khi lỗi" },
    { type: "vinyl_media", cat: "liquid", color: "#f97316", title: "Nhạc đĩa than kính lỏng", desc: "Đĩa than xoay khi phát, dừng khi pause/ẩn, tiến trình & điều khiển thật" },
    { type: "hybrid_clock", cat: "liquid", color: "#38bdf8", title: "Đồng hồ kết hợp Kim & Số", desc: "Mặt kim bên trái; thứ/ngày, giờ số lớn & trạng thái pin bên phải" },
    { type: "day_card", cat: "liquid", color: "#ef4444", title: "Thẻ ngày lớn kính lỏng", desc: "Thứ nổi bật màu nhấn, tháng & số ngày lớn dễ đọc" },
    { type: "water_ring", cat: "liquid", color: "#06b6d4", title: "Uống nước dạng vòng", desc: "Theo dõi lít đã uống/mục tiêu dùng chung dữ liệu, nút thêm nhanh ml" },
    { type: "calendar_agenda", cat: "liquid", color: "#0a84ff", title: "Lịch tháng & Agenda kính", desc: "Lưới lịch tháng kết hợp danh sách sự kiện Google Calendar/cục bộ" },
    { type: "minimal_clock", cat: "liquid", color: "#e2e8f0", title: "Đồng hồ lớn tối giản", desc: "Thứ ngày phía trên, giờ đậm tối giản đọc rõ trên mọi hình nền" },
    { type: "memo_checklist", cat: "liquid", color: "#f59e0b", title: "Checklist kính lỏng", desc: "Ghi chú dạng danh sách đánh dấu tích gọn, thêm/xóa & tự lưu" }
  ];

  const PRESETS = [
    {
      id: "liquid_strip_bar",
      title: "Thanh kính ngang (Mẫu 1)",
      count: 1,
      tag: "Kính lỏng · Thanh 4-trong-1",
      desc: "Đồng hồ chấm LED, nhạc ngang có shuffle, thời tiết mini & vòng pin trên 1 thanh",
      swatch: "linear-gradient(135deg,#0f172a,#38bdf8)"
    },
    {
      id: "liquid_bento_board",
      title: "Bảng kính Bento (Mẫu 2)",
      count: 9,
      tag: "Kính lỏng · Đa tiện ích",
      desc: "Thời tiết lớn, giờ cầu nguyện, việc hôm nay, đĩa than, ghi chú, đồng hồ kết hợp, ngày, pin & nước",
      swatch: "linear-gradient(135deg,#111827,#10b981)"
    },
    {
      id: "liquid_desktop_trio",
      title: "Bộ ba Desktop kính (Mẫu 4)",
      count: 3,
      tag: "Kính lỏng · Thoáng màn hình",
      desc: "Lịch tháng + agenda góc trái, đồng hồ lớn tối giản ở giữa & checklist kính góc phải",
      swatch: "linear-gradient(135deg,#334155,#f8fafc)"
    }
  ];

  const LIQUID_TYPES_SET = new Set(TYPES.map((t) => t.type));
  const DEFAULT_PARTS = { clock: true, media: true, weather: true, battery: true };

  const PRAYER_CITIES = [
    { id: "auto", name: "Tự động theo thời tiết", lat: null, lon: null },
    { id: "hanoi", name: "Hà Nội", lat: 21.0285, lon: 105.8542 },
    { id: "hcm", name: "TP. Hồ Chí Minh", lat: 10.8231, lon: 106.6297 },
    { id: "danang", name: "Đà Nẵng", lat: 16.0544, lon: 108.2022 },
    { id: "cantho", name: "Cần Thơ", lat: 10.0452, lon: 105.7469 },
    { id: "singapore", name: "Singapore", lat: 1.3521, lon: 103.8198 },
    { id: "kl", name: "Kuala Lumpur", lat: 3.1390, lon: 101.6869 },
    { id: "jakarta", name: "Jakarta", lat: -6.2088, lon: 106.8456 },
    { id: "mecca", name: "Mecca", lat: 21.3891, lon: 39.8579 },
    { id: "tokyo", name: "Tokyo", lat: 35.6762, lon: 139.6503 }
  ];

  const PRAYER_METHODS = {
    singapore: { label: "Đông Nam Á (MUIS 20° / 18°)", fajr: 20, isha: 18 },
    mwl: { label: "Liên đoàn Hồi giáo Thế giới (MWL)", fajr: 18, isha: 17 },
    isna: { label: "Bắc Mỹ (ISNA 15° / 15°)", fajr: 15, isha: 15 },
    egypt: { label: "Ai Cập (19.5° / 17.5°)", fajr: 19.5, isha: 17.5 },
    makkah: { label: "Umm al-Qura (Makkah 18.5° / +90p)", fajr: 18.5, isha: 0, ishaOffset: 90 }
  };

  // 5x7 crisp dot matrix for digits 0-9 and colon ':'
  const LED_GLYPHS = {
    "0": ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
    "1": ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
    "2": ["01110", "10001", "00001", "00110", "01000", "10000", "11111"],
    "3": ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
    "4": ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
    "5": ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
    "6": ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
    "7": ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
    "8": ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
    "9": ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
    ":": ["00", "00", "01", "00", "01", "00", "00"]
  };

  function renderLedTimeSvg(now, opts = {}) {
    const pad = (n) => String(n).padStart(2, "0");
    const use12 = !!opts.hour12;
    const showSec = !!opts.showSeconds;
    const rawHr = now.getHours();
    const dispHr = use12 ? (rawHr % 12 || 12) : rawHr;
    const str = `${pad(dispHr)}:${pad(now.getMinutes())}${showSec ? `:${pad(now.getSeconds())}` : ""}`;
    const step = 4.6;
    const r = 1.65;
    let x = 2;
    const dots = [];
    for (let c = 0; c < str.length; c++) {
      const ch = str[c];
      const mat = LED_GLYPHS[ch];
      if (!mat) continue;
      const cols = mat[0].length;
      for (let row = 0; row < 7; row++) {
        for (let col = 0; col < cols; col++) {
          const lit = mat[row][col] === "1";
          const cx = (x + col * step).toFixed(1);
          const cy = (2.6 + row * step).toFixed(1);
          dots.push(
            lit
              ? `<circle cx="${cx}" cy="${cy}" r="${r}" class="lg-dot-on"/>`
              : ch === ":" ? "" : `<circle cx="${cx}" cy="${cy}" r="${(r * 0.78).toFixed(2)}" class="lg-dot-off"/>`
          );
        }
      }
      x += cols * step + (ch === ":" ? 3.2 : 4.6);
    }
    const totalW = Math.max(80, x - 2.6);
    const totalH = 34;
    return `<svg class="lg-led-svg" viewBox="0 0 ${totalW.toFixed(1)} ${totalH}" aria-label="${str}">${dots.join("")}</svg>`;
  }

  // Offline Astronomical Prayer Times (solar declination + equation of time)
  function toRad(d) { return (d * Math.PI) / 180; }
  function toDeg(r) { return (r * 180) / Math.PI; }

  function solarParams(jd) {
    const D = jd - 2451545.0;
    const g = ((357.529 + 0.98560028 * D) % 360 + 360) % 360;
    const q = ((280.459 + 0.98564736 * D) % 360 + 360) % 360;
    const L = ((q + 1.915 * Math.sin(toRad(g)) + 0.020 * Math.sin(toRad(2 * g))) % 360 + 360) % 360;
    const e = 23.439 - 0.00000036 * D;
    const decl = toDeg(Math.asin(Math.sin(toRad(e)) * Math.sin(toRad(L))));
    let RA = toDeg(Math.atan2(Math.cos(toRad(e)) * Math.sin(toRad(L)), Math.cos(toRad(L)))) / 15;
    RA = ((RA % 24) + 24) % 24;
    const eqT = q / 15 - RA;
    const fixedEqT = eqT > 12 ? eqT - 24 : (eqT < -12 ? eqT + 24 : eqT);
    return { decl, eqT: fixedEqT };
  }

  function julianDay(y, m, d) {
    if (m <= 2) { y -= 1; m += 12; }
    const A = Math.floor(y / 100);
    const B = 2 - A + Math.floor(A / 4);
    return Math.floor(365.25 * (y + 4716)) + Math.floor(30.6001 * (m + 1)) + d + B - 1524.5;
  }

  function sunAngleHour(angleDeg, lat, decl, midday, morning) {
    const num = -Math.sin(toRad(angleDeg)) - Math.sin(toRad(lat)) * Math.sin(toRad(decl));
    const den = Math.cos(toRad(lat)) * Math.cos(toRad(decl));
    const cosH = Math.max(-0.999, Math.min(0.999, num / (den || 1e-6)));
    const diff = toDeg(Math.acos(cosH)) / 15;
    return morning ? midday - diff : midday + diff;
  }

  function computePrayerTimes(now, opts = {}, weather = null, settings = {}) {
    const cityKey = opts.prayerCity || settings.prayerCity || "auto";
    const cityEntry = PRAYER_CITIES.find((c) => c.id === cityKey) || PRAYER_CITIES[0];
    let lat = 10.8231;
    let lon = 106.6297;
    let cityLabel = cityEntry.name;
    if (cityKey === "auto") {
      if (weather && Number.isFinite(Number(weather.lat)) && Number.isFinite(Number(weather.lon))) {
        lat = Number(weather.lat);
        lon = Number(weather.lon);
        cityLabel = String(weather.city || "Vị trí hiện tại");
      } else {
        cityLabel = "TP. Hồ Chí Minh";
      }
    } else if (cityEntry.lat !== null && cityEntry.lon !== null) {
      lat = cityEntry.lat;
      lon = cityEntry.lon;
    }

    const methodId = PRAYER_METHODS[opts.prayerMethod] ? opts.prayerMethod : "singapore";
    const method = PRAYER_METHODS[methodId];
    const tzHours = -now.getTimezoneOffset() / 60;
    const jd = julianDay(now.getFullYear(), now.getMonth() + 1, now.getDate());
    const { decl, eqT } = solarParams(jd + 0.5 - tzHours / 24);
    const midday = 12 + tzHours - lon / 15 - eqT;

    const fajrH = sunAngleHour(method.fajr, lat, decl, midday, true);
    const dhuhrH = midday + 1 / 60;
    const asrAlt = -toDeg(Math.atan(1 / (1 + Math.tan(Math.abs(toRad(lat - decl))))));
    const asrH = sunAngleHour(asrAlt, lat, decl, midday, false);
    const maghribH = sunAngleHour(0.833, lat, decl, midday, false);
    const ishaH = method.ishaOffset
      ? maghribH + method.ishaOffset / 60
      : sunAngleHour(method.isha, lat, decl, midday, false);

    const adjMap = {
      fajr: Number(settings.prayerAdjSubuh) || 0,
      dhuhr: Number(settings.prayerAdjDzuhur) || 0,
      asr: Number(settings.prayerAdjAshar) || 0,
      maghrib: Number(settings.prayerAdjMaghrib) || 0,
      isha: Number(settings.prayerAdjIsya) || 0
    };

    const toMin = (h, adj) => {
      const m = Math.round(h * 60 + adj);
      return ((m % 1440) + 1440) % 1440;
    };
    const fmtMin = (m) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;

    const rows = [
      { id: "fajr", label: "Fajr", min: toMin(fajrH, adjMap.fajr) },
      { id: "dhuhr", label: "Dhuhr", min: toMin(dhuhrH, adjMap.dhuhr) },
      { id: "asr", label: "Asr", min: toMin(asrH, adjMap.asr) },
      { id: "maghrib", label: "Maghrib", min: toMin(maghribH, adjMap.maghrib) },
      { id: "isha", label: "Isha", min: toMin(ishaH, adjMap.isha) }
    ].map((r) => ({ ...r, timeStr: fmtMin(r.min) }));

    const curMin = now.getHours() * 60 + now.getMinutes();
    let nextIdx = rows.findIndex((r) => r.min > curMin);
    let diffMin = 0;
    if (nextIdx === -1) {
      nextIdx = 0;
      diffMin = (1440 - curMin) + rows[0].min;
    } else {
      diffMin = rows[nextIdx].min - curMin;
    }
    const nextRow = rows[nextIdx];
    const countdownText = diffMin >= 60
      ? `Còn ${Math.floor(diffMin / 60)}g ${diffMin % 60}p`
      : `Còn ${diffMin} phút`;

    return {
      cityLabel,
      methodLabel: method.label,
      nextName: nextRow.label,
      nextTimeStr: nextRow.timeStr,
      countdownText,
      rows: rows.map((r, idx) => ({ ...r, isNext: idx === nextIdx }))
    };
  }

  function dayPeriodLabelVi(hour) {
    if (hour >= 5 && hour < 11) return "Buổi sáng";
    if (hour >= 11 && hour < 14) return "Buổi trưa";
    if (hour >= 14 && hour < 18) return "Buổi chiều";
    if (hour >= 18 && hour < 22) return "Buổi tối";
    return "Ban đêm";
  }

  function convertTemp(cVal, settings) {
    if (!Number.isFinite(Number(cVal))) return "--";
    const c = Number(cVal);
    return settings?.weatherUnit === "F" ? `${Math.round((c * 9) / 5 + 32)}` : `${Math.round(c)}`;
  }

  function formatHourLabel(rawLabel) {
    const s = String(rawLabel || "").trim();
    const m = s.match(/^(\d{1,2})/);
    return m ? m[1] : (s || "--");
  }

  function buildAnalogClockMarkup(now, compact) {
    const hAngle = ((now.getHours() % 12) + now.getMinutes() / 60) * 30;
    const mAngle = (now.getMinutes() + now.getSeconds() / 60) * 6;
    const sAngle = now.getSeconds() * 6;
    const ticks = [];
    for (let i = 0; i < 60; i++) {
      const a = i * 6;
      const major = i % 5 === 0;
      ticks.push(`<line x1="50" y1="${major ? 6 : 7.2}" x2="50" y2="${major ? 11.5 : 9.8}" stroke="currentColor" stroke-opacity="${major ? 0.88 : 0.34}" stroke-width="${major ? 1.8 : 0.9}" stroke-linecap="round" transform="rotate(${a} 50 50)"/>`);
    }
    const nums = compact ? [12, 3, 6, 9] : [12, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    const numEls = nums.map((n) => {
      const rad = ((n * 30 - 90) * Math.PI) / 180;
      const rr = compact ? 32 : 31.5;
      const nx = (50 + rr * Math.cos(rad)).toFixed(1);
      const ny = (50 + rr * Math.sin(rad) + 3.2).toFixed(1);
      return `<text x="${nx}" y="${ny}" text-anchor="middle" class="lg-clk-num">${n}</text>`;
    }).join("");
    return `
      <svg class="lg-analog-svg" viewBox="0 0 100 100" aria-hidden="true">
        <circle cx="50" cy="50" r="46" class="lg-clk-face"/>
        ${ticks.join("")}
        ${numEls}
        <line x1="50" y1="50" x2="50" y2="27" class="lg-clk-hand-h" transform="rotate(${hAngle.toFixed(1)} 50 50)"/>
        <line x1="50" y1="50" x2="50" y2="17" class="lg-clk-hand-m" transform="rotate(${mAngle.toFixed(1)} 50 50)"/>
        <line x1="50" y1="56" x2="50" y2="15" class="lg-clk-hand-s" transform="rotate(${sAngle.toFixed(1)} 50 50)"/>
        <circle cx="50" cy="50" r="2.7" class="lg-clk-pin"/>
      </svg>
    `;
  }

  function getBounds(w) {
    const s = w?.size || "md";
    switch (w?.type) {
      case "glass_strip":
        return { cardW: s === "lg" ? 880 : (s === "sm" ? 680 : 780), minLeft: 12 };
      case "weather_hero":
        return { cardW: s === "lg" ? 360 : (s === "sm" ? 280 : 320), minLeft: 16 };
      case "prayer_times":
      case "vinyl_media":
      case "calendar_agenda":
      case "memo_checklist":
        return { cardW: s === "lg" ? 416 : (s === "sm" ? 316 : 364), minLeft: 16 };
      case "hybrid_clock":
        return { cardW: s === "lg" ? 340 : (s === "sm" ? 256 : 300), minLeft: 16 };
      case "media_strip":
        return { cardW: s === "lg" ? 360 : (s === "sm" ? 280 : 320), minLeft: 16 };
      case "tasks_today":
      case "notes_glass":
      case "day_card":
      case "battery_ring":
      case "water_ring":
      case "led_clock":
      case "weather_mini":
        return { cardW: s === "lg" ? 212 : (s === "sm" ? 162 : 184), minLeft: 16 };
      case "minimal_clock":
        return { cardW: s === "lg" ? 360 : (s === "sm" ? 240 : 300), minLeft: 16 };
      default:
        return null;
    }
  }

  const SVGS = {
    shuffle: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/></svg>',
    hourglass: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3h12M6 21h12"/><path d="M7 3v4.5a5 5 0 0 0 10 0V3"/><path d="M7 21v-4.5a5 5 0 0 1 10 0V21"/></svg>',
    drop: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2.5C12 2.5 5.5 10.2 5.5 14.5A6.5 6.5 0 0 0 18.5 14.5C18.5 10.2 12 2.5 12 2.5Z"/></svg>',
    chevRight: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 6 15 12 9 18"/></svg>',
    bolt: '<svg viewBox="0 0 24 24" fill="currentColor"><polygon points="13 2 4 14 11 14 10 22 20 10 13 10 13 2"/></svg>',
    batTiny: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="7" width="17" height="10" rx="2.5"/><path d="M22 10.5v3"/></svg>'
  };

  function buildMediaInner(w, ctx, stripCompact) {
    const m = ctx.media || {};
    const has = !!m.has_session;
    const playing = has && !!m.playing;
    const title = has ? (m.title || "Chưa rõ tên bài") : "Chưa phát nhạc";
    const artist = has ? (m.artist || m.source_app || "Trình phát hệ thống") : "Mở Nimovay Music hoặc trình duyệt";
    const dur = has ? (Number(m.duration_secs) || 0) : 0;
    const pos = has ? Math.max(0, Math.min(dur || 99999, Number(ctx.mediaPosSecs) || 0)) : 0;
    const pct = dur > 0 ? Math.max(0, Math.min(100, (pos / dur) * 100)) : 0;
    const canShuffle = !!m.can_shuffle;
    const shuffleOn = canShuffle && !!m.shuffle;
    const shufTitle = canShuffle
      ? (shuffleOn ? "Đang bật phát ngẫu nhiên" : "Bật phát ngẫu nhiên")
      : "Nguồn phát hiện tại không hỗ trợ phát ngẫu nhiên";
    return `
      <div class="lg-media${stripCompact ? " is-in-strip" : ""}">
        <div class="lg-media-art-wrap">
          <div class="lg-media-art" data-lg-art>${ctx.widIcon("media")}</div>
          <span class="lg-media-eq${playing ? " is-playing" : ""}" aria-hidden="true"><i></i><i></i><i></i></span>
        </div>
        <div class="lg-media-main">
          <div class="lg-media-top">
            <div class="lg-media-meta">
              <div class="lg-media-title">${ctx.escapeHtml(title)}</div>
              <div class="lg-media-artist">${ctx.escapeHtml(artist)}</div>
            </div>
            <div class="lg-media-ctrls">
              <button type="button" class="lg-ctrl-btn${shuffleOn ? " is-on" : ""}" data-media-act="shuffle" title="${ctx.escapeHtml(shufTitle)}" aria-label="${ctx.escapeHtml(shufTitle)}"${canShuffle ? "" : " disabled"}>${SVGS.shuffle}</button>
              <button type="button" class="lg-ctrl-btn primary" data-media-act="play_pause" title="${playing ? "Tạm dừng" : "Phát"}" aria-label="Phát hoặc tạm dừng">${ctx.widIcon(playing ? "pause" : "play", "dw-svg-sm")}</button>
              <button type="button" class="lg-ctrl-btn" data-media-act="prev" title="Bài trước" aria-label="Bài trước">${ctx.widIcon("prev", "dw-svg-sm")}</button>
              <button type="button" class="lg-ctrl-btn" data-media-act="next" title="Bài sau" aria-label="Bài sau">${ctx.widIcon("next", "dw-svg-sm")}</button>
            </div>
          </div>
          <div class="lg-media-prog">
            <span class="lg-media-time tabular" data-lg-pos>${has && dur > 0 ? ctx.fmtMmSs(pos) : "0:00"}</span>
            <div class="lg-prog-track" data-lg-seek role="slider" aria-label="Tua nhạc" aria-valuemin="0" aria-valuemax="${Math.round(dur)}" aria-valuenow="${Math.round(pos)}">
              <i class="lg-prog-fill" style="width:${pct.toFixed(1)}%"></i>
            </div>
            <span class="lg-media-time tabular" data-lg-dur>${has && dur > 0 ? ctx.fmtMmSs(dur) : "--:--"}</span>
          </div>
        </div>
      </div>
    `;
  }

  function buildWeatherMiniInner(ctx) {
    const wd = ctx.weather;
    const period = dayPeriodLabelVi(ctx.now.getHours());
    const hasWd = Boolean(wd && Number.isFinite(Number(wd.tempC)));
    const temp = hasWd ? `${convertTemp(wd.tempC, ctx.settings)}°` : "--°";
    const info = hasWd ? ctx.decodeWeather(wd.wmoCode, wd.isDay) : { desc: "Chưa có dữ liệu" };
    const isRain = hasWd && Number(wd.wmoCode) >= 51;
    const isNight = wd && wd.isDay === 0;
    return `
      <div class="lg-wmini${isRain ? " is-rain" : ""}${isNight ? " is-night" : ""}">
        <div class="lg-wmini-top">
          <span class="lg-wmini-period">${ctx.escapeHtml(period)}</span>
          <span class="lg-wmini-temp tabular">${temp}</span>
        </div>
        <div class="lg-wmini-cond">${ctx.escapeHtml(info.desc)}</div>
        <div class="lg-wmini-horizon" aria-hidden="true">
          <svg viewBox="0 0 120 36">
            <path d="M4 32 Q 60 8 116 32" fill="none" stroke="rgba(251,191,36,0.48)" stroke-width="1.3"/>
            <circle cx="60" cy="20" r="5" fill="#fbbf24"/>
            ${isRain ? '<line x1="22" y1="6" x2="22" y2="13" class="lg-rain-drop"/><line x1="88" y1="4" x2="88" y2="11" class="lg-rain-drop"/><line x1="104" y1="16" x2="104" y2="23" class="lg-rain-drop"/>' : ""}
          </svg>
        </div>
      </div>
    `;
  }

  function buildBatteryRingInner(ctx, standalone) {
    const pct = Math.max(0, Math.min(100, Number(ctx.hw?.battery_pct) || 0));
    const chg = !!ctx.hw?.is_charging;
    const r = 24;
    const c = 2 * Math.PI * r;
    const off = c * (1 - pct / 100);
    const tone = pct <= 20 ? "is-low" : (pct <= 45 ? "is-mid" : "is-good");
    return `
      <div class="lg-batring ${tone}${standalone ? " is-standalone" : ""}">
        ${standalone ? '<div class="lg-mini-hdr">Pin</div>' : ""}
        <div class="lg-ring-box">
          <svg viewBox="0 0 60 60" class="lg-ring-svg" aria-hidden="true">
            <circle cx="30" cy="30" r="${r}" class="lg-ring-track"/>
            <circle cx="30" cy="30" r="${r}" class="lg-ring-arc" data-lg-bat-arc style="stroke-dasharray:${c.toFixed(1)};stroke-dashoffset:${off.toFixed(1)}"/>
          </svg>
          <span class="lg-ring-val tabular" data-lg-bat-val>${standalone ? `${pct}%` : pct}</span>
        </div>
        ${standalone ? `<div class="lg-ring-sub" data-lg-bat-sub>${chg ? `${SVGS.bolt} Đang sạc` : "Không sạc"}</div>` : (chg ? `<span class="lg-bat-chg-dot" title="Đang sạc">${SVGS.bolt}</span>` : "")}
      </div>
    `;
  }

  function getLinkedNoteTaskTitle(w) {
    return (w?.title || "").trim() || "Ghi chú nhanh";
  }

  function findLinkedNoteTaskIndex(w, todos) {
    if (!Array.isArray(todos) || todos.length === 0) return -1;
    const googleId = typeof w?.opts?.linkedTaskGoogleId === "string" ? w.opts.linkedTaskGoogleId.trim() : "";
    if (googleId) {
      const byGid = todos.findIndex((t) => t && t.google_id === googleId);
      if (byGid >= 0) return byGid;
    }
    const title = getLinkedNoteTaskTitle(w);
    const pendingIdx = todos.findIndex((t) => t && !t.done && String(t.text || "").trim() === title);
    if (pendingIdx >= 0) return pendingIdx;
    return todos.findIndex((t) => t && String(t.text || "").trim() === title);
  }

  function buildTasksSyncActionHtml(ctx, extraStateHtml = "") {
    const gt = ctx?.googleTasks || {};
    const connected = !!gt.connected;
    const email = gt.email ? String(gt.email) : "";
    const label = connected ? "Google Tasks" : "Tasks";
    const title = connected
      ? `Đã liên kết Google Tasks${email ? ` (${email})` : ""} — Bấm để đồng bộ ngay`
      : "Đang liên kết Công việc cục bộ — Bấm để đồng bộ / đăng nhập";
    return `${extraStateHtml}<button type="button" class="lg-tasks-sync-btn${connected ? " is-connected" : ""}" data-lg-tasks-sync title="${ctx.escapeHtml(title)}"><i class="lg-tasks-sync-dot"></i><span>${label}</span></button>`;
  }

  function buildGoogleTasksLinkInfoHtml(googleTasks, widgetType) {
    const connected = !!googleTasks?.connected;
    const email = googleTasks?.email ? String(googleTasks.email) : "";
    const statusText = connected
      ? `Tài khoản đang dùng: ${email || "Google Tasks"} (tự đồng bộ 2 chiều với Công việc & Google Tasks)`
      : "Chưa đăng nhập Google Tasks — sẽ đồng bộ cục bộ với Công việc & Nhắc nhở.";
    const noteHint = widgetType === "notes_glass"
      ? `<div class="dwe-tasks-link-note">Nội dung ghi chú sẽ đồng bộ vào mục ghi chú chi tiết (notes) của công việc trùng tiêu đề widget (mặc định: "Ghi chú nhanh").</div>`
      : "";
    return `
      <div class="dwe-tasks-link-status">${statusText.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")}</div>
      ${noteHint}
      <button type="button" class="dwe-btn dwe-tasks-link-btn" data-dwe-open-tasks-settings>Mở Cài đặt Công việc</button>
    `;
  }

  function renderMemoRowsHtml(items, ctx, isLinkedTasks = false) {
    if (isLinkedTasks) {
      return items.length > 0
        ? items.slice(0, 6).map((item, idx) => {
            const dueYmd = typeof item?.due === "string" && /^\d{4}-\d{2}-\d{2}/.test(item.due) ? item.due.slice(0, 10) : "";
            const dueLabel = dueYmd ? `${dueYmd.slice(8, 10)}/${dueYmd.slice(5, 7)}` : "";
            const tip = [item?.text || "", dueYmd ? `Hạn: ${dueYmd}` : "", item?.notes || ""].filter(Boolean).join("\n");
            return `
              <div class="lg-memo-row${item?.done ? " is-done" : ""}">
                <button type="button" class="lg-memo-chk" data-lg-check-toggle="${idx}" aria-label="Đánh dấu hoàn thành">${item?.done ? ctx.widIcon("check", "dw-svg-sm") : ""}</button>
                <button type="button" class="lg-memo-txt lg-memo-txt-btn" data-lg-task-open="${idx}" title="${ctx.escapeHtml(tip)}">
                  <span class="lg-memo-txt-span">${ctx.escapeHtml(item?.text || "")}</span>
                  ${dueLabel ? `<span class="lg-memo-due">${ctx.escapeHtml(dueLabel)}</span>` : ""}
                </button>
                <button type="button" class="lg-memo-del" data-lg-check-del="${idx}" title="Xóa dòng" aria-label="Xóa dòng">×</button>
              </div>
            `;
          }).join("")
        : `<div class="lg-ag-empty">Chưa có công việc nào</div>`;
    }
    return items.length > 0
      ? items.slice(0, 6).map((item, idx) => `
          <div class="lg-memo-row${item?.done ? " is-done" : ""}">
            <button type="button" class="lg-memo-chk" data-lg-check-toggle="${idx}" aria-label="Đánh dấu hoàn thành">${item?.done ? ctx.widIcon("check", "dw-svg-sm") : ""}</button>
            <span class="lg-memo-txt">${ctx.escapeHtml(item?.text || "")}</span>
            <button type="button" class="lg-memo-del" data-lg-check-del="${idx}" title="Xóa dòng" aria-label="Xóa dòng">×</button>
          </div>
        `).join("")
      : `<div class="lg-ag-empty">Chưa có mục ghi nhớ nào</div>`;
  }

  function buildInnerHtml(w, ctx) {
    const opts = w.opts || {};
    const now = ctx.now;
    const pad = ctx.pad;

    if (w.type === "glass_strip") {
      const parts = { ...DEFAULT_PARTS, ...(opts.parts && typeof opts.parts === "object" ? opts.parts : {}) };
      const blocks = [];
      if (parts.clock) {
        blocks.push(`<div class="lg-strip-cell lg-strip-clock">${renderLedTimeSvg(now, opts)}</div>`);
      }
      if (parts.media) {
        blocks.push(`<div class="lg-strip-cell lg-strip-media">${buildMediaInner(w, ctx, true)}</div>`);
      }
      if (parts.weather) {
        blocks.push(`<div class="lg-strip-cell lg-strip-weather">${buildWeatherMiniInner(ctx)}</div>`);
      }
      if (parts.battery) {
        blocks.push(`<div class="lg-strip-cell lg-strip-bat">${buildBatteryRingInner(ctx, false)}</div>`);
      }
      if (blocks.length === 0) {
        blocks.push(`<div class="lg-strip-cell"><span class="lg-empty">Chưa chọn thành phần hiển thị</span></div>`);
      }
      return `<div class="lg-strip">${blocks.join("")}</div>`;
    }

    if (w.type === "led_clock") {
      return `<div class="lg-led-card">${renderLedTimeSvg(now, opts)}</div>`;
    }
    if (w.type === "media_strip") {
      return buildMediaInner(w, ctx, false);
    }
    if (w.type === "weather_mini") {
      return `<div class="lg-wmini-card">${buildWeatherMiniInner(ctx)}</div>`;
    }
    if (w.type === "battery_ring") {
      return buildBatteryRingInner(ctx, true);
    }

    if (w.type === "weather_hero") {
      const wd = ctx.weather;
      const has = Boolean(wd && Number.isFinite(Number(wd.tempC)));
      const period = dayPeriodLabelVi(now.getHours());
      const info = has ? ctx.decodeWeather(wd.wmoCode, wd.isDay) : { desc: "Chưa định vị thời tiết" };
      const tempNow = has ? `${convertTemp(wd.tempC, ctx.settings)}°` : "--°";
      const city = has ? String(wd.city || "Vị trí của bạn") : "Mở Cài đặt để bật vị trí";
      const high = has ? `${convertTemp(wd.highC, ctx.settings)}°` : "--°";
      const low = has ? `${convertTemp(wd.lowC, ctx.settings)}°` : "--°";
      const hourly = has && Array.isArray(wd.hourly) && wd.hourly.length > 0
        ? wd.hourly.slice(0, 5)
        : [];
      const isNight = wd && wd.isDay === 0;
      const hourlyHtml = hourly.length > 0
        ? hourly.map((slot, idx) => `
            <div class="lg-wh-hour">
              <span class="lg-wh-hlbl">${idx === 0 ? "Bây giờ" : ctx.escapeHtml(formatHourLabel(slot.label))}</span>
              <b class="lg-wh-htemp tabular">${convertTemp(slot.tempC, ctx.settings)}°</b>
            </div>
          `).join("")
        : `<div class="lg-wh-empty">Đang chờ dự báo theo giờ từ hệ thống</div>`;
      return `
        <div class="lg-whero${isNight ? " is-night" : ""}">
          <div class="lg-wh-sky">
            <div class="lg-wh-top">
              <div>
                <div class="lg-wh-period">${ctx.escapeHtml(period)}</div>
                <div class="lg-wh-cond">${ctx.escapeHtml(info.desc)}</div>
              </div>
              <div class="lg-wh-temp tabular">${tempNow}</div>
            </div>
            <div class="lg-wh-orb" aria-hidden="true"></div>
          </div>
          <div class="lg-wh-ground">
            <div class="lg-wh-city-row">
              <span class="lg-wh-city">${ctx.escapeHtml(city)}</span>
              <span class="lg-wh-range tabular">${low}–${high}</span>
            </div>
            <div class="lg-wh-hours">${hourlyHtml}</div>
          </div>
        </div>
      `;
    }

    if (w.type === "prayer_times") {
      const p = computePrayerTimes(now, opts, ctx.weather, ctx.settings);
      return `
        <div class="lg-prayer">
          <div class="lg-prayer-left">
            <div class="lg-prayer-hdr">
              ${ctx.widIcon("calendar", "dw-svg-sm")}
              <span>Giờ cầu nguyện</span>
            </div>
            <div class="lg-prayer-main">
              <div class="lg-prayer-name">${ctx.escapeHtml(p.nextName)}</div>
              <div class="lg-prayer-time tabular">${ctx.escapeHtml(p.nextTimeStr)}</div>
              <div class="lg-prayer-city">${ctx.escapeHtml(p.cityLabel)}</div>
            </div>
            <div class="lg-prayer-cd">${SVGS.hourglass}<span>${ctx.escapeHtml(p.countdownText)}</span></div>
          </div>
          <div class="lg-prayer-right">
            ${p.rows.map((r) => `
              <div class="lg-prayer-row${r.isNext ? " is-active" : ""}">
                <span>${ctx.escapeHtml(r.label)}</span>
                <b class="tabular">${ctx.escapeHtml(r.timeStr)}</b>
              </div>
            `).join("")}
          </div>
        </div>
      `;
    }

    if (w.type === "tasks_today") {
      const todos = Array.isArray(ctx.todos) ? ctx.todos : [];
      const pending = todos.map((t, idx) => ({ t, idx })).filter((x) => !x.t?.done);
      const shown = todos.map((t, idx) => ({ t, idx })).slice(0, 3);
      return `
        <div class="lg-tasks">
          <button type="button" class="lg-tasks-hdr" data-lg-task-open="-1" title="Mở danh sách công việc">
            <span class="lg-tasks-badge">${ctx.widIcon("check", "dw-svg-sm")}</span>
            <span class="lg-tasks-title">Việc cần làm</span>
            <span class="lg-tasks-arrow">${SVGS.chevRight}</span>
          </button>
          <div class="lg-tasks-big">
            <b class="tabular">${pending.length}</b>
            <span>còn lại hôm nay</span>
          </div>
          <div class="lg-tasks-dots">
            ${shown.length > 0
              ? shown.map(({ t, idx }) => `
                  <button type="button" class="lg-task-dot${t?.done ? " is-done" : ""}" data-task-idx="${idx}" title="${ctx.escapeHtml(t?.text || "Công việc")}" aria-label="${ctx.escapeHtml(t?.text || "Đánh dấu việc")}">
                    ${t?.done ? ctx.widIcon("check", "dw-svg-sm") : ""}
                  </button>
                `).join("")
              : `<button type="button" class="lg-tasks-add-link" data-lg-task-open="-1">+ Thêm việc</button>`
            }
          </div>
        </div>
      `;
    }

    if (w.type === "notes_glass") {
      const isLinked = !!opts.linkTasks;
      const notesState = ctx.notes || { notes: {}, status: {}, errors: {} };
      let val = "";
      if (isLinked) {
        const todos = Array.isArray(ctx.todos) ? ctx.todos : [];
        const tidx = findLinkedNoteTaskIndex(w, todos);
        val = tidx >= 0 && typeof todos[tidx]?.notes === "string" ? todos[tidx].notes : "";
      } else {
        val = typeof notesState.notes?.[w.id] === "string"
          ? notesState.notes[w.id]
          : (typeof opts.noteText === "string" ? opts.noteText : "");
      }
      const st = notesState.status?.[w.id] || "";
      const err = notesState.errors?.[w.id] || "";
      const labelTxt = (w.title || "").trim() || (isLinked ? "Ghi chú · Tasks" : "Ghi chú");
      const actionsHtml = isLinked
        ? buildTasksSyncActionHtml(ctx, st ? `<span class="lg-save-state">${ctx.escapeHtml(st)}</span>` : "")
        : (err
          ? `<button type="button" class="lg-save-retry" data-lg-note-retry title="${ctx.escapeHtml(err)}">Lỗi lưu · Thử lại</button>`
          : st ? `<span class="lg-save-state">${ctx.escapeHtml(st)}</span>` : ctx.widIcon("edit", "dw-svg-sm"));
      return `
        <div class="lg-notes">
          <div class="lg-notes-hdr">
            <span class="lg-notes-label"><i class="lg-dot-accent"></i>${ctx.escapeHtml(labelTxt)}</span>
            <span class="lg-notes-actions">${actionsHtml}</span>
          </div>
          <textarea class="lg-note-input" data-lg-note-input rows="3" maxlength="1200" placeholder="Nhập ghi chú trên màn hình…" aria-label="Nội dung ghi chú">${ctx.escapeHtml(val)}</textarea>
        </div>
      `;
    }

    if (w.type === "vinyl_media") {
      const m = ctx.media || {};
      const has = !!m.has_session;
      const playing = has && !!m.playing;
      const spinClass = playing && !ctx.paused ? " is-spinning" : "";
      const title = has ? (m.title || "Chưa rõ bài hát") : "Chưa phát nhạc";
      const artist = has ? (m.artist || m.source_app || "Trình phát hệ thống") : "Mở nhạc để xoay đĩa";
      const dur = has ? (Number(m.duration_secs) || 0) : 0;
      const pos = has ? Math.max(0, Math.min(dur || 99999, Number(ctx.mediaPosSecs) || 0)) : 0;
      const pct = dur > 0 ? Math.max(0, Math.min(100, (pos / dur) * 100)) : 0;
      return `
        <div class="lg-vinyl">
          <div class="lg-vinyl-disc${spinClass}" aria-hidden="true">
            <div class="lg-vinyl-grooves"></div>
            <div class="lg-vinyl-label" data-lg-art>${ctx.widIcon("media")}</div>
            <div class="lg-vinyl-hole"></div>
          </div>
          <div class="lg-vinyl-info">
            <div class="lg-vinyl-title">${ctx.escapeHtml(title)}</div>
            <div class="lg-vinyl-artist">${ctx.escapeHtml(artist)}</div>
            <div class="lg-vinyl-bar">
              <div class="lg-prog-track" data-lg-seek><i class="lg-prog-fill" style="width:${pct.toFixed(1)}%"></i></div>
              <div class="lg-vinyl-times tabular">
                <span data-lg-pos>${has && dur > 0 ? ctx.fmtMmSs(pos) : "0:00"}</span>
                <span data-lg-dur>${has && dur > 0 ? ctx.fmtMmSs(dur) : "--:--"}</span>
              </div>
            </div>
            <div class="lg-vinyl-ctrls">
              <button type="button" class="lg-ctrl-btn" data-media-act="prev" title="Bài trước" aria-label="Bài trước">${ctx.widIcon("prev", "dw-svg-sm")}</button>
              <button type="button" class="lg-ctrl-btn primary" data-media-act="play_pause" title="${playing ? "Tạm dừng" : "Phát"}" aria-label="Phát hoặc tạm dừng">${ctx.widIcon(playing ? "pause" : "play", "dw-svg-sm")}</button>
              <button type="button" class="lg-ctrl-btn" data-media-act="next" title="Bài sau" aria-label="Bài sau">${ctx.widIcon("next", "dw-svg-sm")}</button>
            </div>
          </div>
        </div>
      `;
    }

    if (w.type === "hybrid_clock") {
      const use12 = !!opts.hour12;
      const showSec = !!opts.showSeconds;
      const rawHr = now.getHours();
      const dispHr = use12 ? (rawHr % 12 || 12) : rawHr;
      const timeStr = `${pad(dispHr)}:${pad(now.getMinutes())}${showSec ? `:${pad(now.getSeconds())}` : ""}`;
      const dateStr = `${ctx.DAYS_SHORT[now.getDay()]}, ${now.getDate()} ${ctx.MONTHS_SHORT[now.getMonth()]}`;
      const pct = Math.max(0, Math.min(100, Number(ctx.hw?.battery_pct) || 0));
      const chg = !!ctx.hw?.is_charging;
      return `
        <div class="lg-hybrid">
          <div class="lg-hybrid-dial">${buildAnalogClockMarkup(now, false)}</div>
          <div class="lg-hybrid-meta">
            <div class="lg-hybrid-date" data-lg-date>${ctx.escapeHtml(dateStr)}</div>
            <div class="lg-hybrid-time tabular" data-lg-hm>${ctx.escapeHtml(timeStr)}</div>
            <div class="lg-hybrid-bat tabular" data-lg-hbat>
              <span class="lg-hbat-pill"><i style="width:${pct}%"></i></span>
              <span>${pct}%${chg ? " · Sạc" : ""}</span>
            </div>
          </div>
        </div>
      `;
    }

    if (w.type === "day_card") {
      const dayShort = ctx.DAYS_SHORT[now.getDay()];
      const monShort = `Th${now.getMonth() + 1}`;
      return `
        <div class="lg-daycard">
          <div class="lg-daycard-top">
            <span class="lg-daycard-wd">${ctx.escapeHtml(dayShort)}</span>
            <span class="lg-daycard-mon">${ctx.escapeHtml(monShort)}</span>
          </div>
          <div class="lg-daycard-num tabular">${now.getDate()}</div>
        </div>
      `;
    }

    if (w.type === "water_ring") {
      const wt = ctx.water || { intakeMl: 0, goalMl: 2000 };
      const intake = Math.max(0, Number(wt.intakeMl) || 0);
      const goal = Math.max(500, Number(wt.goalMl) || 2000);
      const step = Math.max(50, Math.min(1000, Number(opts.waterStepMl) || 100));
      const ratio = Math.max(0, Math.min(1, intake / goal));
      const r = 24;
      const c = 2 * Math.PI * r;
      const off = c * (1 - ratio);
      const litStr = intake >= 100 ? `${(intake / 1000).toFixed(1)} L` : `${intake} ml`;
      const goalStr = goal % 1000 === 0 ? `${goal / 1000} L` : `${(goal / 1000).toFixed(1)} L`;
      return `
        <div class="lg-water">
          <div class="lg-ring-box is-water">
            <svg viewBox="0 0 60 60" class="lg-ring-svg" aria-hidden="true">
              <circle cx="30" cy="30" r="${r}" class="lg-ring-track"/>
              <circle cx="30" cy="30" r="${r}" class="lg-ring-arc is-water" style="stroke-dasharray:${c.toFixed(1)};stroke-dashoffset:${off.toFixed(1)}"/>
            </svg>
            <div class="lg-water-center">
              <span class="lg-water-drop">${SVGS.drop}</span>
              <span class="lg-water-val tabular">${litStr}</span>
            </div>
          </div>
          <div class="lg-water-goal">Mục tiêu ${goalStr}</div>
          <div class="lg-water-acts">
            <button type="button" class="lg-water-btn" data-lg-water-add="${step}">+${step} ml</button>
            ${intake >= step ? `<button type="button" class="lg-water-undo" data-lg-water-undo="${step}" title="Hoàn tác ${step} ml" aria-label="Hoàn tác ${step} ml">-</button>` : ""}
          </div>
        </div>
      `;
    }

    if (w.type === "calendar_agenda") {
      const st = ctx.getSmartCalView(w);
      const todayStr = ctx.localYmd(now);
      const selStr = st.selectedDate || todayStr;
      const selParts = selStr.split("-").map(Number);
      const selD = selParts.length === 3 ? selParts[2] : now.getDate();
      const selM = selParts.length === 3 ? selParts[1] : (now.getMonth() + 1);
      const selY = selParts.length === 3 ? selParts[0] : now.getFullYear();
      const selDateObj = new Date(selY, selM - 1, selD);
      const selHeader = `${ctx.DAYS_VI[selDateObj.getDay()]}, ${selD} Tháng ${selM}`;
      const first = new Date(st.year, st.month - 1, 1);
      const offset = (first.getDay() + 6) % 7;
      const daysInMon = new Date(st.year, st.month, 0).getDate();
      const wds = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
      let cells = wds.map((d) => `<span class="lg-cal-wd">${d}</span>`).join("");
      for (let i = 0; i < offset; i++) cells += `<span class="lg-cal-cell is-pad"></span>`;
      for (let d = 1; d <= daysInMon; d++) {
        const ymd = `${st.year}-${pad(st.month)}-${pad(d)}`;
        const evs = ctx.eventsOnLocalDate(ymd);
        const isToday = ymd === todayStr;
        const isSel = ymd === selStr;
        cells += `<button type="button" class="lg-cal-cell${isToday ? " is-today" : ""}${isSel ? " is-sel" : ""}${evs.length ? " has-ev" : ""}" data-scal-day="${ymd}">${d}</button>`;
      }
      const dayEvs = ctx.eventsOnLocalDate(selStr).slice(0, 4);
      const agendaHtml = dayEvs.length > 0
        ? dayEvs.map((ev) => `
            <button type="button" class="lg-ag-item" data-scal-ev="${ctx.escapeHtml(ev.id)}">
              <span class="lg-ag-time tabular">${ctx.escapeHtml(ev.all_day ? "Cả ngày" : (ev.start_time || "09:00"))}</span>
              <span class="lg-ag-title">${ctx.escapeHtml(ev.title || "Sự kiện")}</span>
            </button>
          `).join("")
        : `<div class="lg-ag-empty">Không có sự kiện</div>`;
      return `
        <div class="lg-calag">
          <div class="lg-calag-left">
            <div class="lg-calag-top">
              <span class="lg-calag-mon">THÁNG ${st.month}</span>
              <div class="lg-calag-nav">
                <span class="tabular">${st.year}</span>
                <button type="button" class="lg-calag-nbtn" data-scal-nav="-1" title="Tháng trước" aria-label="Tháng trước">‹</button>
                <button type="button" class="lg-calag-nbtn" data-scal-nav="1" title="Tháng sau" aria-label="Tháng sau">›</button>
              </div>
            </div>
            <div class="lg-cal-grid">${cells}</div>
          </div>
          <div class="lg-calag-right">
            <div class="lg-calag-rhdr">
              <span>LỊCH HÔM NAY</span>
              <button type="button" class="lg-calag-add" data-scal-add title="Thêm sự kiện" aria-label="Thêm sự kiện">+</button>
            </div>
            <div class="lg-calag-day">${ctx.escapeHtml(selHeader)}</div>
            <div class="lg-calag-list">${agendaHtml}</div>
          </div>
        </div>
      `;
    }

    if (w.type === "minimal_clock") {
      const use12 = !!opts.hour12;
      const rawHr = now.getHours();
      const dispHr = use12 ? (rawHr % 12 || 12) : rawHr;
      const dateStr = `${ctx.DAYS_VI[now.getDay()]}, ${now.getDate()} Tháng ${now.getMonth() + 1}`;
      const timeStr = `${pad(dispHr)}:${pad(now.getMinutes())}`;
      return `
        <div class="lg-minclock">
          <div class="lg-minclock-date" data-lg-date>${ctx.escapeHtml(dateStr)}</div>
          <div class="lg-minclock-time tabular" data-lg-hm>${ctx.escapeHtml(timeStr)}</div>
        </div>
      `;
    }

    if (w.type === "memo_checklist") {
      const isLinked = !!opts.linkTasks;
      const notesState = ctx.notes || { checklists: {}, status: {}, errors: {} };
      const items = isLinked
        ? (Array.isArray(ctx.todos) ? ctx.todos : [])
        : (Array.isArray(notesState.checklists?.[w.id]) ? notesState.checklists[w.id] : []);
      const st = notesState.status?.[w.id] || "";
      const err = notesState.errors?.[w.id] || "";
      const rowsHtml = renderMemoRowsHtml(items, ctx, isLinked);
      const labelTxt = (w.title || "").trim() || (isLinked ? "GHI CHÚ · TASKS" : "GHI CHÚ");
      const actionsHtml = isLinked
        ? buildTasksSyncActionHtml(ctx)
        : (err
          ? `<button type="button" class="lg-save-retry" data-lg-note-retry title="${ctx.escapeHtml(err)}">Lỗi lưu · Thử lại</button>`
          : st ? `<span class="lg-save-state">${ctx.escapeHtml(st)}</span>` : "");
      return `
        <div class="lg-memo">
          <div class="lg-memo-hdr">
            <span class="lg-notes-label"><i class="lg-dot-accent"></i>${ctx.escapeHtml(labelTxt)}</span>
            <span class="lg-notes-actions">${actionsHtml}</span>
          </div>
          <div class="lg-memo-list">${rowsHtml}</div>
          <form class="lg-memo-form" data-lg-check-form>
            <input type="text" class="lg-check-input" data-lg-check-input maxlength="120" placeholder="${isLinked ? "+ Thêm công việc mới…" : "+ Thêm mục mới…"}" aria-label="${isLinked ? "Thêm công việc mới" : "Thêm mục checklist"}"/>
            <button type="submit" class="lg-check-add-btn" title="Thêm">+</button>
          </form>
        </div>
      `;
    }

    return "";
  }

  function hydrateImages(body, w, media, sanitizeImageDataUrl) {
    if (!body || !w) return;
    if (!["media_strip", "glass_strip", "vinyl_media"].includes(w.type)) return;
    const safeThumb = media?.has_session ? sanitizeImageDataUrl(media.thumbnail_b64) : "";
    const slot = body.querySelector("[data-lg-art]");
    if (slot && safeThumb) {
      slot.textContent = "";
      const img = document.createElement("img");
      img.alt = "Ảnh bìa";
      img.src = safeThumb;
      slot.appendChild(img);
    }
  }

  function updateInPlace(card, body, w, reason, ctx) {
    if (!card || !body || !w) return false;
    const opts = w.opts || {};
    if (reason === "notes" && ["notes_glass", "memo_checklist"].includes(w.type) && !opts.linkTasks) {
      const slot = body.querySelector(".lg-notes-actions");
      if (slot) {
        const st = ctx.notes?.status?.[w.id] || "";
        const err = ctx.notes?.errors?.[w.id] || "";
        if (err) {
          slot.innerHTML = `<button type="button" class="lg-save-retry" data-lg-note-retry title="${ctx.escapeHtml(err)}">Lỗi lưu · Thử lại</button>`;
        } else if (st) {
          slot.innerHTML = `<span class="lg-save-state">${ctx.escapeHtml(st)}</span>`;
        } else {
          slot.innerHTML = w.type === "notes_glass" ? ctx.widIcon("edit", "dw-svg-sm") : "";
        }
      }
      if (w.type === "memo_checklist") {
        const listEl = body.querySelector(".lg-memo-list");
        if (listEl) {
          const items = Array.isArray(ctx.notes?.checklists?.[w.id]) ? ctx.notes.checklists[w.id] : [];
          listEl.innerHTML = renderMemoRowsHtml(items, ctx, false);
        }
        return true;
      }
      const focused = document.activeElement;
      if (focused && body.contains(focused)) return true;
      return false;
    }
    if (reason === "tasks" && ["notes_glass", "memo_checklist"].includes(w.type) && !!opts.linkTasks) {
      const slot = body.querySelector(".lg-notes-actions");
      const st = ctx.notes?.status?.[w.id] || "";
      if (slot) {
        slot.innerHTML = buildTasksSyncActionHtml(
          ctx,
          w.type === "notes_glass" && st ? `<span class="lg-save-state">${ctx.escapeHtml(st)}</span>` : ""
        );
      }
      if (w.type === "memo_checklist") {
        const listEl = body.querySelector(".lg-memo-list");
        if (listEl) {
          const todos = Array.isArray(ctx.todos) ? ctx.todos : [];
          listEl.innerHTML = renderMemoRowsHtml(todos, ctx, true);
        }
        return true;
      }
      const focused = document.activeElement;
      if (focused && body.contains(focused)) return true;
      const ta = body.querySelector("[data-lg-note-input]");
      if (ta) {
        const todos = Array.isArray(ctx.todos) ? ctx.todos : [];
        const tidx = findLinkedNoteTaskIndex(w, todos);
        ta.value = tidx >= 0 && typeof todos[tidx]?.notes === "string" ? todos[tidx].notes : "";
      }
      return true;
    }
    if (reason === "hw" && ["battery_ring", "hybrid_clock", "glass_strip"].includes(w.type)) {
      const pct = Math.max(0, Math.min(100, Number(ctx.hw?.battery_pct) || 0));
      const chg = !!ctx.hw?.is_charging;
      const arc = body.querySelector("[data-lg-bat-arc]");
      const val = body.querySelector("[data-lg-bat-val]");
      const sub = body.querySelector("[data-lg-bat-sub]");
      if (arc && val) {
        const r = 24;
        const c = 2 * Math.PI * r;
        arc.style.strokeDashoffset = (c * (1 - pct / 100)).toFixed(1);
        const root = arc.closest(".lg-batring");
        if (root) {
          root.classList.remove("is-low", "is-mid", "is-good");
          root.classList.add(pct <= 20 ? "is-low" : (pct <= 45 ? "is-mid" : "is-good"));
        }
        val.textContent = w.type === "battery_ring" ? `${pct}%` : String(pct);
        if (sub) sub.innerHTML = chg ? `${SVGS.bolt} Đang sạc` : "Không sạc";
      }
      const hbat = body.querySelector("[data-lg-hbat]");
      if (hbat) {
        hbat.innerHTML = `<span class="lg-hbat-pill"><i style="width:${pct}%"></i></span><span>${pct}%${chg ? " · Sạc" : ""}</span>`;
      }
      if (w.type !== "glass_strip") return true;
    }
    if (reason === "timer") {
      if (w.type === "led_clock" || w.type === "glass_strip") {
        const cell = w.type === "glass_strip" ? body.querySelector(".lg-strip-clock") : body.querySelector(".lg-led-card");
        if (cell) cell.innerHTML = renderLedTimeSvg(ctx.now, opts);
      }
      if (w.type === "hybrid_clock" || w.type === "minimal_clock") {
        const hm = body.querySelector("[data-lg-hm]");
        const dt = body.querySelector("[data-lg-date]");
        const use12 = !!opts.hour12;
        const rawHr = ctx.now.getHours();
        const dispHr = use12 ? (rawHr % 12 || 12) : rawHr;
        const showSec = w.type === "hybrid_clock" && !!opts.showSeconds;
        if (hm) hm.textContent = `${ctx.pad(dispHr)}:${ctx.pad(ctx.now.getMinutes())}${showSec ? `:${ctx.pad(ctx.now.getSeconds())}` : ""}`;
        if (dt && w.type === "minimal_clock") {
          dt.textContent = `${ctx.DAYS_VI[ctx.now.getDay()]}, ${ctx.now.getDate()} Tháng ${ctx.now.getMonth() + 1}`;
        }
      }
      if (["media_strip", "vinyl_media", "glass_strip"].includes(w.type)) {
        const m = ctx.media;
        if (!ctx.paused && m?.has_session && m?.playing) {
          const dur = Number(m.duration_secs) || 0;
          const pos = Math.max(0, Math.min(dur || 99999, Number(ctx.mediaPosSecs) || 0));
          const pct = dur > 0 ? Math.max(0, Math.min(100, (pos / dur) * 100)) : 0;
          const fill = body.querySelector(".lg-prog-fill");
          const posEl = body.querySelector("[data-lg-pos]");
          if (fill) fill.style.width = `${pct.toFixed(1)}%`;
          if (posEl && dur > 0) posEl.textContent = ctx.fmtMmSs(pos);
        }
      }
      if (["led_clock", "media_strip", "vinyl_media", "minimal_clock"].includes(w.type)) {
        return true;
      }
    }
    return false;
  }

  function buildEditorFields(w, bodyEl, commit, helpers) {
    if (!w || !bodyEl) return;
    const opts = w.opts || {};
    if (w.type === "glass_strip") {
      if (!opts.parts || typeof opts.parts !== "object") opts.parts = { ...DEFAULT_PARTS };
      [
        ["clock", "Hiện đồng hồ LED"],
        ["media", "Hiện trình phát nhạc ngang"],
        ["weather", "Hiện thời tiết mini"],
        ["battery", "Hiện vòng pin"]
      ].forEach(([k, lbl]) => {
        helpers.addToggle(lbl, opts.parts[k] !== false, (v) => {
          opts.parts[k] = v;
        });
      });
      helpers.addToggle("Định dạng 12 giờ (AM/PM)", !!opts.hour12, (v) => { opts.hour12 = v; });
      helpers.addToggle("Hiện giây trên đồng hồ LED", !!opts.showSeconds, (v) => { opts.showSeconds = v; });
      return;
    }
    if (w.type === "led_clock" || w.type === "hybrid_clock") {
      helpers.addToggle("Định dạng 12 giờ (AM/PM)", !!opts.hour12, (v) => { opts.hour12 = v; });
      helpers.addToggle("Hiển thị giây", !!opts.showSeconds, (v) => { opts.showSeconds = v; });
      return;
    }
    if (w.type === "minimal_clock") {
      helpers.addToggle("Định dạng 12 giờ (AM/PM)", !!opts.hour12, (v) => { opts.hour12 = v; });
      return;
    }
    if (w.type === "water_ring") {
      const f = document.createElement("div");
      f.className = "dwe-field";
      f.innerHTML = `<span class="dwe-lbl">Lượng nước thêm mỗi lần bấm</span>`;
      const sel = document.createElement("select");
      sel.className = "dwe-select";
      [100, 150, 200, 250, 300].forEach((ml) => {
        const opt = document.createElement("option");
        opt.value = String(ml);
        opt.textContent = `+${ml} ml`;
        sel.appendChild(opt);
      });
      sel.value = String(Number(opts.waterStepMl) || 100);
      sel.addEventListener("change", () => {
        opts.waterStepMl = Number(sel.value) || 100;
        commit();
      });
      f.appendChild(sel);
      bodyEl.appendChild(f);
      return;
    }
    if (w.type === "memo_checklist" || w.type === "notes_glass") {
      if (!w.opts || typeof w.opts !== "object") w.opts = {};
      const infoBox = document.createElement("div");
      infoBox.className = "dwe-tasks-link-info";
      infoBox.dataset.dweGtasksInfo = w.type;
      infoBox.hidden = !opts.linkTasks;
      const renderInfoBox = (gtStatus) => {
        infoBox.innerHTML = buildGoogleTasksLinkInfoHtml(gtStatus, w.type);
        infoBox.querySelector("[data-dwe-open-tasks-settings]")?.addEventListener("click", () => {
          helpers.openTasksSettings?.();
        });
      };
      infoBox._refreshGtasksInfo = renderInfoBox;
      renderInfoBox(helpers.googleTasks);
      helpers.addToggle("Liên kết với Công việc & Google Tasks", !!opts.linkTasks, (v) => {
        w.opts.linkTasks = v;
        infoBox.hidden = !v;
        helpers.onToggleLinkTasks?.(w, v);
      });
      bodyEl.appendChild(infoBox);
      return;
    }
    if (w.type === "prayer_times") {
      const cf = document.createElement("div");
      cf.className = "dwe-field";
      cf.innerHTML = `<span class="dwe-lbl">Địa điểm tính giờ cầu nguyện</span>`;
      const csel = document.createElement("select");
      csel.className = "dwe-select";
      PRAYER_CITIES.forEach((c) => {
        const opt = document.createElement("option");
        opt.value = c.id;
        opt.textContent = c.name;
        csel.appendChild(opt);
      });
      csel.value = opts.prayerCity || "auto";
      csel.addEventListener("change", () => {
        opts.prayerCity = csel.value;
        commit();
      });
      cf.appendChild(csel);

      const mf = document.createElement("div");
      mf.className = "dwe-field";
      mf.innerHTML = `<span class="dwe-lbl">Phương pháp tính thiên văn</span>`;
      const msel = document.createElement("select");
      msel.className = "dwe-select";
      Object.entries(PRAYER_METHODS).forEach(([k, info]) => {
        const opt = document.createElement("option");
        opt.value = k;
        opt.textContent = info.label;
        msel.appendChild(opt);
      });
      msel.value = opts.prayerMethod || "singapore";
      msel.addEventListener("change", () => {
        opts.prayerMethod = msel.value;
        commit();
      });
      mf.appendChild(msel);
      bodyEl.append(cf, mf);
    }
  }

  function buildPresetWidgets(presetId, vw, vh, normalizeWidget) {
    const snap = (n) => Math.round(n / 16) * 16;
    const stamp = Date.now();
    const mk = (idx, spec) => normalizeWidget({ id: `p_${presetId}_${stamp}_${idx}`, style: "liquid_glass", opacity: 100, ...spec }, idx);

    if (presetId === "liquid_strip_bar") {
      const sz = vw < 920 ? "sm" : (vw >= 1600 ? "lg" : "md");
      const wPx = sz === "lg" ? 880 : (sz === "sm" ? 680 : 780);
      return [
        mk(0, {
          type: "glass_strip",
          size: sz,
          x: Math.max(16, snap((vw - wPx) / 2)),
          y: Math.max(64, snap(vh * 0.22)),
          opts: { parts: { ...DEFAULT_PARTS }, hour12: false, showSeconds: false }
        })
      ];
    }

    if (presetId === "liquid_bento_board") {
      const sz = vw < 1160 ? "sm" : "md";
      const wHero = sz === "sm" ? 280 : 320;
      const wWide = sz === "sm" ? 316 : 364;
      const wHybrid = sz === "sm" ? 256 : 300;
      const wSmall = sz === "sm" ? 162 : 184;
      const gap = 16;
      const topW = wHero + gap + wWide + gap + wSmall;
      const botW = wHybrid + gap + (wSmall + gap) * 3 - gap;
      const totalW = Math.max(topW, botW);
      const x0 = Math.max(16, snap((vw - totalW) / 2));
      const c2 = x0 + wHero + gap;
      const c3 = c2 + wWide + gap;
      const y1 = Math.max(36, snap(vh * 0.06));
      const row1H = sz === "sm" ? 166 : 182;
      const y2 = y1 + row1H + gap;
      const y3 = y1 + (sz === "sm" ? 344 : 374);
      const xB2 = x0 + wHybrid + gap;
      const xB3 = xB2 + wSmall + gap;
      const xB4 = xB3 + wSmall + gap;
      return [
        mk(0, { type: "weather_hero", size: sz, x: x0, y: y1 }),
        mk(1, { type: "prayer_times", size: sz, x: c2, y: y1 }),
        mk(2, { type: "tasks_today", size: sz, x: c3, y: y1 }),
        mk(3, { type: "vinyl_media", size: sz, x: c2, y: y2 }),
        mk(4, { type: "notes_glass", size: sz, x: c3, y: y2 }),
        mk(5, { type: "hybrid_clock", size: sz, x: x0, y: y3 }),
        mk(6, { type: "day_card", size: sz, x: xB2, y: y3 }),
        mk(7, { type: "battery_ring", size: sz, x: xB3, y: y3 }),
        mk(8, { type: "water_ring", size: sz, x: Math.min(vw - wSmall - 16, xB4), y: y3 })
      ];
    }

    if (presetId === "liquid_desktop_trio") {
      const sz = vw < 1180 ? "sm" : "md";
      const calW = sz === "sm" ? 316 : 364;
      const minW = sz === "sm" ? 240 : 300;
      const memoW = sz === "sm" ? 316 : 364;
      const yTop = 56;
      return [
        mk(0, { type: "calendar_agenda", size: sz, x: 24, y: yTop }),
        mk(1, { type: "minimal_clock", style: "frameless", size: sz, x: Math.max(calW + 40, snap((vw - minW) / 2)), y: yTop + 16 }),
        mk(2, { type: "memo_checklist", size: sz, x: Math.max(calW + minW + 56, snap(vw - memoW - 24)), y: yTop })
      ];
    }

    return null;
  }

  function renderGalleryPreview(type) {
    switch (type) {
      case "glass_strip":
        return '<div class="lg-pv lg-pv-strip"><i></i><i></i><i></i><i></i></div>';
      case "led_clock":
        return '<div class="lg-pv lg-pv-led">14:24</div>';
      case "media_strip":
      case "vinyl_media":
        return '<div class="lg-pv lg-pv-disc"><i></i><span></span></div>';
      case "weather_mini":
      case "weather_hero":
        return '<div class="lg-pv lg-pv-w"><i></i><span>29°</span></div>';
      case "prayer_times":
        return '<div class="lg-pv lg-pv-rows"><i></i><i></i><i></i></div>';
      case "battery_ring":
      case "water_ring":
        return '<div class="lg-pv lg-pv-ring"><i></i></div>';
      case "calendar_agenda":
        return '<div class="lg-pv lg-pv-split"><i></i><span></span></div>';
      default:
        return '<div class="lg-pv lg-pv-card"><i></i><span></span></div>';
    }
  }

  window.LiquidWidgets = {
    TYPES,
    PRESETS,
    LIQUID_TYPES_SET,
    PRAYER_CITIES,
    PRAYER_METHODS,
    renderLedTimeSvg,
    computePrayerTimes,
    getLinkedNoteTaskTitle,
    findLinkedNoteTaskIndex,
    buildGoogleTasksLinkInfoHtml,
    getBounds,
    buildInnerHtml,
    hydrateImages,
    updateInPlace,
    buildEditorFields,
    buildPresetWidgets,
    renderGalleryPreview
  };
})();
