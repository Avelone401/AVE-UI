import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { dialog } from "@seelen-ui/lib/tauri";
import type { HelperProgram, StartMenuItem } from "@seelen-ui/lib/types";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, Input, Switch } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { SettingsGroup, SettingsOption, SettingsSubGroup } from "../../components/SettingsBox/index.tsx";
import { addProgram, changeProgram, freeMemory, getPrograms, launch, removeProgram } from "./application.ts";
import { DiscordOptions } from "./Discord.tsx";
import { createProgram, findInstalled, isAdded, KNOWN_PROGRAMS, type KnownProgram } from "./domain.ts";

export function HelperPrograms() {
  const [installed, setInstalled] = useState<StartMenuItem[]>([]);
  useEffect(() => {
    invoke(SeelenCommand.GetStartMenuItems).then(setInstalled);
  }, []);

  const { t } = useTranslation();

  return (
    <>
      <SettingsGroup>
        <MemoryOption />
      </SettingsGroup>

      <SettingsGroup>
        <DiscordOptions />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsSubGroup label={t("helpers.added")}>
          <SettingsOption
            label={t("helpers.add")}
            description={t("helpers.add_description")}
            action={<Button onClick={pickProgram}>{t("helpers.pick_file")}</Button>}
          />
          {getPrograms().map((program) => <AddedProgram key={program.id} program={program} />)}
        </SettingsSubGroup>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsSubGroup label={t("helpers.suggested")}>
          {KNOWN_PROGRAMS.map((program) => (
            <SuggestedProgram key={program.name} program={program} path={findInstalled(program, installed)} />
          ))}
        </SettingsSubGroup>
      </SettingsGroup>
    </>
  );
}

function MemoryOption() {
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<string | null>(null);

  const { t, i18n } = useTranslation();

  async function onFree() {
    setRunning(true);
    try {
      const gigabytes = (await freeMemory()) / 1024 ** 3;
      const amount = gigabytes.toLocaleString(i18n.language, { maximumFractionDigits: 1 });
      setResult(t("helpers.memory_freed", { amount }));
    } catch (error) {
      setResult(t("helpers.memory_failed", { error: String(error) }));
    }
    setRunning(false);
  }

  return (
    <SettingsOption
      label={t("helpers.memory")}
      description={result ?? t("helpers.memory_description")}
      action={<Button loading={running} onClick={onFree}>{t("helpers.memory_free")}</Button>}
    />
  );
}

function AddedProgram({ program }: { program: HelperProgram }) {
  const { t } = useTranslation();

  return (
    <SettingsSubGroup
      label={
        <SettingsOption
          label={
            <Input
              value={program.name}
              aria-label={t("helpers.name")}
              style={{ maxWidth: 260 }}
              onChange={(e) => changeProgram(program.id, { name: e.currentTarget.value })}
            />
          }
          description={program.path}
          action={
            <>
              <Button onClick={() => launch(program)}>{t("helpers.try")}</Button>
              <Button danger title={t("remove")} onClick={() => removeProgram(program.id)}>
                <Icon iconName="LuTrash2" />
              </Button>
            </>
          }
        />
      }
    >
      <SettingsOption
        label={t("helpers.args")}
        description={t("helpers.args_description")}
        action={
          <Input
            value={program.args}
            spellcheck={false}
            onChange={(e) => changeProgram(program.id, { args: e.currentTarget.value })}
          />
        }
      />
      <SettingsOption
        label={t("helpers.elevated")}
        description={t("helpers.elevated_description")}
        action={<Switch value={program.elevated} onChange={(elevated) => changeProgram(program.id, { elevated })} />}
      />
    </SettingsSubGroup>
  );
}

function SuggestedProgram({ program, path }: { program: KnownProgram; path: string | null }) {
  const { t } = useTranslation();

  return (
    <SettingsOption
      label={program.name}
      description={t(program.description)}
      action={path
        ? program.actions.map(({ label, args }) => {
          const text = t(label);
          return (
            <Button
              key={args}
              disabled={isAdded(getPrograms(), path, args)}
              title={t("helpers.add_to_menu")}
              onClick={() =>
                addProgram(createProgram({ name: args ? `${program.name}: ${text}` : program.name, path, args }))}
            >
              <Icon iconName="LuPlus" /> {text}
            </Button>
          );
        })
        : <Button type="link" href={program.site} target="_blank">{t("helpers.open_site")}</Button>}
    />
  );
}

async function pickProgram() {
  const path = await dialog.open({
    filters: [{ name: "exe, lnk, bat, cmd", extensions: ["exe", "lnk", "bat", "cmd"] }],
  });
  if (path) addProgram(createProgram({ path }));
}
