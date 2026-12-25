import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import { DiscordStatus, type DiscordVoice } from "@seelen-ui/lib/types";
import { Button, Input } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { follow } from "libs/ui/utils/follow.ts";

import { SettingsOption, SettingsSubGroup } from "../../components/SettingsBox/index.tsx";
import { settings } from "../../state/mod.ts";
import { describeDiscord, DISCORD_SITE, toApplicationId } from "./domain.ts";

export function DiscordOptions() {
  const voice = useDiscordVoice();
  const { t } = useTranslation();

  if (!voice) return null;

  const { text, reason } = describeDiscord(voice);
  const canConnect = voice.status === DiscordStatus.NoPermission || voice.status === DiscordStatus.Closed;

  return (
    <SettingsSubGroup label={t("helpers.discord.title")}>
      <SettingsOption
        label={t("helpers.discord.connection")}
        description={t(text, { reason })}
        action={
          <Button disabled={!canConnect} onClick={() => invoke(SeelenCommand.DiscordConnect)}>
            {t("helpers.discord.connect")}
          </Button>
        }
      />
      <SettingsOption
        label={t("helpers.discord.application_id")}
        description={
          <>
            {t("helpers.discord.application_id_description")}
            <ol style={{ margin: "4px 0 0", paddingInlineStart: 18, listStyle: "decimal" }}>
              <li>{t("helpers.discord.step_create")}</li>
              <li>{t("helpers.discord.step_oauth")}</li>
              <li>{t("helpers.discord.step_copy")}</li>
            </ol>
          </>
        }
        action={
          <>
            <Button type="link" href={DISCORD_SITE} target="_blank">{t("helpers.open_site")}</Button>
            <Input
              value={settings.value.discordApplicationId}
              aria-label={t("helpers.discord.application_id")}
              spellcheck={false}
              style={{ width: 180 }}
              onChange={(e) => {
                const discordApplicationId = toApplicationId(e.currentTarget.value);
                settings.value = { ...settings.value, discordApplicationId };
              }}
            />
          </>
        }
      />
    </SettingsSubGroup>
  );
}

function useDiscordVoice(): DiscordVoice | null {
  const [voice, setVoice] = useState<DiscordVoice | null>(null);

  useEffect(() => {
    const following = follow<DiscordVoice>({
      subscribe: (cb) => subscribe(SeelenEvent.DiscordVoiceChanged, ({ payload }) => cb(payload)),
      load: () => invoke(SeelenCommand.GetDiscordVoice),
      onValue: setVoice,
      onError: console.error,
    });
    return () => {
      following.then((stop) => stop());
    };
  }, []);

  return voice;
}
