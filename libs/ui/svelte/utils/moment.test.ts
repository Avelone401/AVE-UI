import assert from "node:assert/strict";
import { test } from "node:test";
import moment from "moment";

import { toMomentLocale } from "./moment.ts";

const show = (time: string, lang: string, format: string) =>
  moment(`2026-12-24T${time}`).locale(toMomentLocale(lang)).format(format);

test("the 12 hours clock says AM and PM in Turkish too", () => {
  assert.equal(show("09:05", "tr", "D MMM ddd, hh:mm A"), "24 Ara Per, 09:05 AM");
  assert.equal(show("15:04", "tr", "hh:mm A"), "03:04 PM");
  assert.equal(show("00:30", "tr", "hh:mm a"), "12:30 am");
});

test("the other languages keep their own words", () => {
  assert.equal(show("15:04", "en", "hh:mm A"), "03:04 PM");
  assert.equal(show("15:04", "ja", "hh:mm A"), "03:04 午後");
});

test("a date without a language stays in English", () => {
  assert.equal(moment("2026-12-24").format("MMMM"), "December");
});
