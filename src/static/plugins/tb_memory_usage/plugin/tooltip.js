const units = ["KB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];

let total = memory.total;
let used = memory.total - memory.free;
let unit = "B";

units.forEach((unitSize) => {
  if (total >= 1024) {
    total /= 1024;
    used /= 1024;
    unit = unitSize;
  }
});

const pct = memory.total > 0 ? Math.round(((memory.total - memory.free) / memory.total) * 100) : 0;
const usage = `${used.toFixed(1)} ${unit} / ${total.toFixed(1)} ${unit} (${formatPercent(pct)})`;
return `${usage}\n${t("placeholder.memory")}`;
