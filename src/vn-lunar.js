/* Nimovay Vietnamese Astronomical Lunar Calendar (UTC+7 / Asia/Ho_Chi_Minh)
 * SPDX-License-Identifier: GPL-3.0-only
 *
 * Clean-room implementation from public astronomical algorithms:
 * - Julian Day / Gregorian calendar conversion (Fliegel-Van Flandern / Meeus Ch. 7)
 * - Mean & true solar ecliptic longitude with nutation/aberration correction (Meeus Ch. 25)
 * - Lunar phases / new moon instants JDE (Meeus Ch. 49) & Delta-T polynomials
 * - Standard Vietnamese lunisolar calendar rules anchored at UTC+7 meridian
 */
(function (root) {
  "use strict";

  const DEFAULT_TZ = 7;
  const DEG_TO_RAD = Math.PI / 180;
  const J2000_JD = 2451545.0;
  const J1900_NM_EPOCH = 2415021.076998695;
  const SYNODIC_MONTH = 29.530588853;
  const DAYS_PER_CENTURY = 36525.0;

  const STEMS = ["Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý"];
  const BRANCHES = ["Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"];

  function sinDeg(deg) {
    return Math.sin(deg * DEG_TO_RAD);
  }

  function normAngleDeg(deg) {
    const r = deg % 360;
    return r < 0 ? r + 360 : r;
  }

  function julianCenturyFromJ2000(jde) {
    return (jde - J2000_JD) / DAYS_PER_CENTURY;
  }

  function jdFromDate(day, month, year) {
    const adj = Math.floor((14 - month) / 12);
    const y = year + 4800 - adj;
    const m = month + 12 * adj - 3;
    let jdn =
      day +
      Math.floor((153 * m + 2) / 5) +
      365 * y +
      Math.floor(y / 4) -
      Math.floor(y / 100) +
      Math.floor(y / 400) -
      32045;
    if (jdn < 2299161) {
      jdn =
        day +
        Math.floor((153 * m + 2) / 5) +
        365 * y +
        Math.floor(y / 4) -
        32083;
    }
    return jdn;
  }

  function jdToDate(jdn) {
    let a, b, c;
    if (jdn > 2299160) {
      a = jdn + 32044;
      b = Math.floor((4 * a + 3) / 146097);
      c = a - Math.floor((b * 146097) / 4);
    } else {
      b = 0;
      c = jdn + 32082;
    }
    const d = Math.floor((4 * c + 3) / 1461);
    const e = c - Math.floor((1461 * d) / 4);
    const m = Math.floor((5 * e + 2) / 153);
    const day = e - Math.floor((153 * m + 2) / 5) + 1;
    const month = m + 3 - 12 * Math.floor(m / 10);
    const year = b * 100 + d - 4800 + Math.floor(m / 10);
    return [day, month, year];
  }

  // Meeus Ch. 49 Eq. (49.1)-(49.3): Julian Ephemeris Day of k-th New Moon since J1900.0
  function newMoonJde(lunationIdx) {
    const T = lunationIdx / 1236.85;
    const T2 = T * T;
    const T3 = T2 * T;
    const jdeMean =
      2415020.75933 +
      29.53058868 * lunationIdx +
      0.0001178 * T2 -
      0.000000155 * T3 +
      0.00033 * sinDeg(166.56 + 132.87 * T - 0.009173 * T2);

    const sunAnomaly = 359.2242 + 29.10535608 * lunationIdx - 0.0000333 * T2 - 0.00000347 * T3;
    const moonAnomaly = 306.0253 + 385.81691806 * lunationIdx + 0.0107306 * T2 + 0.00001236 * T3;
    const argLat = 21.2964 + 390.67050646 * lunationIdx - 0.0016528 * T2 - 0.00000239 * T3;

    const correction =
      (0.1734 - 0.000393 * T) * sinDeg(sunAnomaly) +
      0.0021 * sinDeg(2 * sunAnomaly) -
      0.4068 * sinDeg(moonAnomaly) +
      0.0161 * sinDeg(2 * moonAnomaly) -
      0.0004 * sinDeg(3 * moonAnomaly) +
      0.0104 * sinDeg(2 * argLat) -
      0.0051 * sinDeg(sunAnomaly + moonAnomaly) -
      0.0074 * sinDeg(sunAnomaly - moonAnomaly) +
      0.0004 * sinDeg(2 * argLat + sunAnomaly) -
      0.0004 * sinDeg(2 * argLat - sunAnomaly) -
      0.0006 * sinDeg(2 * argLat + moonAnomaly) +
      0.001 * sinDeg(2 * argLat - moonAnomaly) +
      0.0005 * sinDeg(2 * moonAnomaly + sunAnomaly);

    const deltaT =
      T < -11
        ? 0.001 + 0.000839 * T + 0.0002261 * T2 - 0.00000845 * T3 - 0.000000081 * T * T3
        : -0.000278 + 0.000265 * T + 0.000262 * T2;

    return jdeMean + correction - deltaT;
  }

  function getNewMoonDay(lunationIdx, tzHours = DEFAULT_TZ) {
    return Math.floor(newMoonJde(lunationIdx) + 0.5 + tzHours / 24.0);
  }

  // Meeus Ch. 25: Apparent solar ecliptic longitude in radians [0, 2*PI)
  function apparentSolarLongitudeRad(jde) {
    const T = julianCenturyFromJ2000(jde);
    const T2 = T * T;
    const meanAnomaly = 357.5291 + 35999.0503 * T - 0.0001559 * T2 - 0.00000048 * T * T2;
    const meanLon = 280.46645 + 36000.76983 * T + 0.0003032 * T2;
    const eqCenter =
      (1.9146 - 0.004817 * T - 0.000014 * T2) * sinDeg(meanAnomaly) +
      (0.019993 - 0.000101 * T) * sinDeg(2 * meanAnomaly) +
      0.00029 * sinDeg(3 * meanAnomaly);
    const trueLon = meanLon + eqCenter;
    const omega = 125.04 - 1934.136 * T;
    const apparentDeg = normAngleDeg(trueLon - 0.00569 - 0.00478 * sinDeg(omega));
    return apparentDeg * DEG_TO_RAD;
  }

  // Major solar term index (0..11, 30-deg sectors) at 00:00 local time of dayNumber
  function getSunLongitude(dayNumber, tzHours = DEFAULT_TZ) {
    const rad = apparentSolarLongitudeRad(dayNumber - 0.5 - tzHours / 24.0);
    return Math.floor((rad / Math.PI) * 6);
  }

  // First day of Lunar Month 11 (contains Winter Solstice / 270 deg)
  function getLunarMonth11(year, tzHours = DEFAULT_TZ) {
    const daysSince1900 = jdFromDate(31, 12, year) - 2415021;
    const k = Math.floor(daysSince1900 / SYNODIC_MONTH);
    let nmDay = getNewMoonDay(k, tzHours);
    if (getSunLongitude(nmDay, tzHours) >= 9) {
      nmDay = getNewMoonDay(k - 1, tzHours);
    }
    return nmDay;
  }

  // Index of first lunation after month 11 that lacks a major solar term
  function getLeapMonthOffset(m11Start, tzHours = DEFAULT_TZ) {
    const k = Math.floor((m11Start - J1900_NM_EPOCH) / SYNODIC_MONTH + 0.5);
    let prevTerm = 0;
    let offset = 1;
    let term = getSunLongitude(getNewMoonDay(k + offset, tzHours), tzHours);
    while (term !== prevTerm && offset < 14) {
      prevTerm = term;
      offset += 1;
      term = getSunLongitude(getNewMoonDay(k + offset, tzHours), tzHours);
    }
    return offset - 1;
  }

  function solarToLunar(day, month, year, tzHours = DEFAULT_TZ) {
    const jdn = jdFromDate(day, month, year);
    const k = Math.floor((jdn - J1900_NM_EPOCH) / SYNODIC_MONTH);
    let monthStart = getNewMoonDay(k + 1, tzHours);
    if (monthStart > jdn) {
      monthStart = getNewMoonDay(k, tzHours);
    }

    let m11Curr = getLunarMonth11(year, tzHours);
    let m11Next = m11Curr;
    let lunarYear;
    if (m11Curr >= monthStart) {
      lunarYear = year;
      m11Curr = getLunarMonth11(year - 1, tzHours);
    } else {
      lunarYear = year + 1;
      m11Next = getLunarMonth11(year + 1, tzHours);
    }

    const lunarDay = jdn - monthStart + 1;
    const monthsAfter11 = Math.floor((monthStart - m11Curr) / 29);
    let leap = false;
    let lunarMonth = monthsAfter11 + 11;

    if (m11Next - m11Curr > 365) {
      const leapOff = getLeapMonthOffset(m11Curr, tzHours);
      if (monthsAfter11 >= leapOff) {
        lunarMonth = monthsAfter11 + 10;
        if (monthsAfter11 === leapOff) {
          leap = true;
        }
      }
    }

    if (lunarMonth > 12) {
      lunarMonth -= 12;
    }
    if (lunarMonth >= 11 && monthsAfter11 < 4) {
      lunarYear -= 1;
    }

    return { day: lunarDay, month: lunarMonth, year: lunarYear, leap, jd: jdn };
  }

  function lunarToSolar(lunarDay, lunarMonth, lunarYear, lunarLeap = false, tzHours = DEFAULT_TZ) {
    let m11Start, m11End;
    if (lunarMonth < 11) {
      m11Start = getLunarMonth11(lunarYear - 1, tzHours);
      m11End = getLunarMonth11(lunarYear, tzHours);
    } else {
      m11Start = getLunarMonth11(lunarYear, tzHours);
      m11End = getLunarMonth11(lunarYear + 1, tzHours);
    }

    const k = Math.floor(0.5 + (m11Start - J1900_NM_EPOCH) / SYNODIC_MONTH);
    let offset = lunarMonth - 11;
    if (offset < 0) offset += 12;

    if (m11End - m11Start > 365) {
      const leapOff = getLeapMonthOffset(m11Start, tzHours);
      let leapMonth = leapOff - 2;
      if (leapMonth < 0) leapMonth += 12;
      if (lunarLeap && lunarMonth !== leapMonth) {
        return null;
      }
      if (lunarLeap || offset >= leapOff) {
        offset += 1;
      }
    }

    const monthStart = getNewMoonDay(k + offset, tzHours);
    const [day, month, year] = jdToDate(monthStart + lunarDay - 1);
    return { day, month, year };
  }

  function getCanChiYear(lunarYear) {
    const stemIdx = ((lunarYear + 6) % 10 + 10) % 10;
    const branchIdx = ((lunarYear + 8) % 12 + 12) % 12;
    return `${STEMS[stemIdx]} ${BRANCHES[branchIdx]}`;
  }

  function formatLunarShort(lunar) {
    if (!lunar) return "";
    const leapTag = lunar.leap ? "N" : "";
    if (lunar.day === 1) {
      return `${lunar.day}/${lunar.month}${leapTag}`;
    }
    return String(lunar.day);
  }

  function formatLunarFull(lunar) {
    if (!lunar) return "";
    const leapTag = lunar.leap ? " nhuận" : "";
    const dayPrefix = lunar.day <= 10 ? `Mùng ${lunar.day}` : `Ngày ${lunar.day}`;
    return `${dayPrefix} tháng ${lunar.month}${leapTag} (${getCanChiYear(lunar.year)})`;
  }

  const api = {
    DEFAULT_TZ,
    jdFromDate,
    jdToDate,
    getNewMoonDay,
    getSunLongitude,
    getLunarMonth11,
    getLeapMonthOffset,
    solarToLunar,
    lunarToSolar,
    getCanChiYear,
    formatLunarShort,
    formatLunarFull,
  };

  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
  if (root) {
    root.VnLunar = api;
  }
})(typeof window !== "undefined" ? window : globalThis);
