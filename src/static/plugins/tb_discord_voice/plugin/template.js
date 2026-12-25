const GREEN = "#23a55a";
const YELLOW = "#f0b232";
const RED = "#f23f43";

const status = discord.status;
if (status === "Closed") {
  return null;
}

if (status !== "Connected") {
  const reason = discord.error ? " (" + discord.error + ")" : "";
  return Button({
    content: Icon({ name: "FaDiscord" }),
    tooltip: status === "AskingPermission" ? t("discord.allow") : t("discord.connect") + reason,
    onClick: "invoke(SeelenCommand.DiscordConnect)",
  });
}

// this file is shared with the version of the item that doesn't show the name
const showsName = !self.id.endsWith("-compact");
const isInChannel = discord.channel !== null;
// Discord doesn't let to speak without listening
const isMicOff = discord.muted || discord.deafened;

const place = isInChannel
  ? [
    Group({
      style: {
        flex: "none",
        width: "round(0.6rem, 1px)",
        height: "round(0.6rem, 1px)",
        marginRight: showsName ? "0.4rem" : "0.2rem",
        borderRadius: "var(--radius-full)",
        background: isMicOff ? RED : discord.speaking ? GREEN : YELLOW,
      },
    }),
    showsName
      ? Group({
        style: {
          maxWidth: "10rem",
          marginRight: "0.2rem",
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
        },
        content: discord.channel || t("discord.call"),
      })
      : null,
  ]
  : [Icon({ name: "FaDiscord" }), " "];

const toggle = (icon, text, command, isOff) =>
  Button({
    content: Icon({ name: icon }),
    tooltip: t("discord." + text),
    style: isOff ? { color: RED } : {},
    onClick: "invoke(SeelenCommand." + command + ")",
  });

return [
  place,
  toggle(isMicOff ? "LuMicOff" : "LuMic", isMicOff ? "unmute" : "mute", "DiscordToggleMute", isMicOff),
  toggle(
    discord.deafened ? "LuHeadphoneOff" : "LuHeadphones",
    discord.deafened ? "undeafen" : "deafen",
    "DiscordToggleDeafen",
    discord.deafened,
  ),
];
