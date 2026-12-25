if (!batteries.length) {
  return t("power.plugged");
}

const batteriesText = batteries
  .map((battery, index) => {
    let content = batteries.length > 1 ? `${index + 1}. ` : "";
    content += formatPercent(battery.percentage);
    if (battery.state === "charging") {
      content += ` - ${t("power.charging")}`;
    }
    if (battery.smartCharging) {
      content += ` - ${t("power.smart_charge")}`;
    }
    return content;
  })
  .join("\n");

return batteriesText;
