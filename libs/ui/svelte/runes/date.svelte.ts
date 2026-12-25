import { SeelenEvent, subscribe } from "@seelen-ui/lib";
import moment from "moment";
import { showsSeconds, timeOnly, withSeconds } from "../../utils/clock.ts";
import { toMomentLocale } from "../utils/moment.ts";

let _date = $state(Date.now());

let _dateLang = $state("en");
let _dateFormat = $state("ddd D MMM, hh:mm A");

let _secondsOnHover = $state(false);
let _isHovered = $state(false);

const _shownFormat = $derived(_secondsOnHover && _isHovered ? withSeconds(_dateFormat) : _dateFormat);
const updatesEverySecond = $derived(showsSeconds(_shownFormat));

// The mouse can leave without telling it, e.g. when a game opens over the bar, and the seconds would
// be counted forever. The next movement over the clock shows them again.
subscribe(SeelenEvent.GlobalFocusChanged, () => {
  _isHovered = false;
});

$effect.root(() => {
  let timeout: ReturnType<typeof setTimeout> | null = null;

  // The delay is recalculated on every tick. A fixed chained delay (`setTimeout(tick, 60000)`)
  // keeps the lateness of each timer, so the clock slowly drifts away from the minute boundary and
  // never recovers. Each monitor has its own webview, so each one drifts by a different amount.
  function scheduleNextTick() {
    const period = updatesEverySecond ? 1000 : 60000;
    timeout = setTimeout(tick, period - (Date.now() % period));
  }

  function tick() {
    _date = Date.now();
    scheduleNextTick();
  }

  $effect(() => {
    scheduleNextTick();

    return () => {
      if (timeout) clearTimeout(timeout);
    };
  });
});

const _formatedDate = $derived(moment(_date).locale(toMomentLocale(_dateLang)).format(_shownFormat));
const _formatedTime = $derived(moment(_date).locale(toMomentLocale(_dateLang)).format(timeOnly(_shownFormat)));
const _formatedFullDate = $derived(moment(_date).locale(toMomentLocale(_dateLang)).format("dddd, LL"));

class DateState {
  get date() {
    return _date;
  }

  get formatedDate() {
    return _formatedDate;
  }

  get formatedTime() {
    return _formatedTime;
  }

  get formatedFullDate() {
    return _formatedFullDate;
  }

  setFormat(format: string) {
    _dateFormat = format;
  }

  setLang(lang: string) {
    _dateLang = lang;
  }

  /** The seconds are only counted while the mouse is over the clock. */
  setSecondsOnHover(enabled: boolean) {
    _secondsOnHover = enabled;
  }

  /** To be called with the movements of the mouse over the clock, and when it leaves. */
  setHovered(hovered: boolean) {
    if (hovered && !_isHovered) {
      _date = Date.now(); // could be from almost a minute ago
    }
    _isHovered = hovered;
  }
}

export const dateState = new DateState();
