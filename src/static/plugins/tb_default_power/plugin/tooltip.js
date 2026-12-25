if (!batteries.length) {
  return t("plugged");
}

const batteriesText = batteries
  .map((battery, index) => {
    let content = "";

    if (batteries.length > 1) {
      content += `${index + 1}. ${battery.model}: `;
    }

    content += t("battery.remaining", { 0: battery.percentage });
    if (battery.smartCharging) {
      content += ` - ${t("battery.smart_charge")}`;
    }
    return content;
  })
  .join("\n");

return batteriesText + "\n\n" + t("power_mode.label", { 0: t("power_mode." + powerMode) });
