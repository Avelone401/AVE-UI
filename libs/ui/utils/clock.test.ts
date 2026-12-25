import assert from "node:assert/strict";
import { test } from "node:test";

import { clockOf, showsSeconds, timeOnly, withClock, withSeconds } from "./clock.ts";

test("reads the clock of a date format", () => {
  assert.equal(clockOf("D MMM ddd, HH:mm"), "24h");
  assert.equal(clockOf("H.mm"), "24h");
  assert.equal(clockOf("ddd D MMM, hh:mm A"), "12h");
  assert.equal(clockOf("h:mm"), "12h");
});

test("a format without hours has no clock", () => {
  assert.equal(clockOf("DD.MM.YYYY"), null);
  assert.equal(clockOf("[Hour] D MMM"), null);
  assert.equal(clockOf(""), null);
});

test("changes only the time", () => {
  assert.equal(withClock("D MMM ddd, HH:mm", "12h"), "D MMM ddd, hh:mm A");
  assert.equal(withClock("ddd D MMM, hh:mm A", "24h"), "ddd D MMM, HH:mm");
  assert.equal(withClock("H:mm:ss - D MMMM", "12h"), "h:mm:ss A - D MMMM");
  assert.equal(withClock("h:mma D/M", "24h"), "H:mm D/M");
});

test("the texts between brackets stay as they are", () => {
  assert.equal(withClock("[Hah A] HH:mm", "12h"), "[Hah A] hh:mm A");
  assert.equal(withClock("[Hah A] hh:mm A", "24h"), "[Hah A] HH:mm");
  assert.equal(withClock("HH[h]mm", "12h"), "hh[h]mm A");
});

test("choosing the clock that is already there changes nothing", () => {
  for (const format of ["D MMM ddd, HH:mm", "DD.MM.YYYY"]) {
    assert.equal(withClock(format, "24h"), format);
  }
  for (const format of ["A hh:mm", "h:mm", "DD.MM.YYYY"]) {
    assert.equal(withClock(format, "12h"), format);
  }
});

test("going to the other clock and back gives the same format", () => {
  for (const format of ["D MMM ddd, HH:mm", "HH:mm:ss", "ddd D MMM YYYY [saat] H.mm"]) {
    assert.equal(withClock(withClock(format, "12h"), "24h"), format);
  }
});

test("the seconds go after the minutes, written as them", () => {
  assert.equal(withSeconds("D MMM ddd, HH:mm"), "D MMM ddd, HH:mm:ss");
  assert.equal(withSeconds("ddd D MMM, hh:mm A"), "ddd D MMM, hh:mm:ss A");
  assert.equal(withSeconds("dddd H.mm D MMMM"), "dddd H.mm.ss D MMMM");
  assert.equal(withSeconds("HHmm"), "HHmm:ss");
  assert.equal(withSeconds("HH[h]mm [min]"), "HH[h]mm:ss [min]");
});

test("the short names of the time have the seconds too", () => {
  assert.equal(withSeconds("dddd LT"), "dddd LTS");
});

test("without minutes, or with the seconds already there, nothing changes", () => {
  for (const format of ["DD.MM.YYYY", "HH", "[mm] D MMM", "", "HH:mm:ss", "H:mm:s", "LTS", "ss mm"]) {
    assert.equal(withSeconds(format), format);
  }
});

test("knows the formats that change every second", () => {
  for (const format of ["HH:mm:ss", "H:mm:s", "dddd LTS"]) {
    assert.equal(showsSeconds(format), true, format);
  }
  for (const format of ["HH:mm", "dddd LT", "[ss] HH:mm", "D MMM", ""]) {
    assert.equal(showsSeconds(format), false, format);
  }
});

test("extracts only the time portion from a date format", () => {
  assert.equal(timeOnly("D MMM ddd, HH:mm"), "HH:mm");
  assert.equal(timeOnly("ddd D MMM, hh:mm A"), "hh:mm A");
  assert.equal(timeOnly("dddd H.mm D MMMM"), "H.mm");
  assert.equal(timeOnly("dddd LT"), "LT");
  assert.equal(timeOnly("dddd LTS"), "LTS");
  assert.equal(timeOnly("YYYY-MM-DD"), "HH:mm");
});
