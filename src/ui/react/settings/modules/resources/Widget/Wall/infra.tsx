import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { formatPercent } from "libs/ui/utils/percent.ts";
import { Button, InputNumber, Select, Switch } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";

import { getWallConfig, patchWallConfig, setDefaultWallpaperCollection } from "./application.ts";
import { WallpaperCollectionSelector } from "./WallpaperCollectionSelector.tsx";

import { MultimonitorBehaviour } from "@seelen-ui/lib/types";
import { SettingsGroup, SettingsOption, SettingsSubGroup } from "../../../../components/SettingsBox/index.tsx";

/** While the widget is disabled the system shows its own wallpaper or slideshow. */
export function WallManagerOption() {
  const { t } = useTranslation();

  return (
    <SettingsOption
      label={<b>{t("wall.manager")}</b>}
      description={t("wall.manager_description")}
      action={
        <Select
          style={{ width: 200 }}
          value={getWallConfig().enabled ? "app" : "system"}
          onChange={(manager) => patchWallConfig({ enabled: manager === "app" })}
          options={[
            { label: "Windows", value: "system" },
            { label: "AVE UI", value: "app" },
          ]}
        />
      }
    />
  );
}

export function WallSettings() {
  const wall = getWallConfig();
  const { t } = useTranslation();

  return (
    <>
      <SettingsGroup>
        <SettingsOption
          label={<b>{t("wall.change_from_desktop")}</b>}
          description={t("wall.change_from_desktop_description")}
          action={
            <Switch
              value={wall.changeFromDesktop}
              onChange={(changeFromDesktop) => patchWallConfig({ changeFromDesktop })}
            />
          }
        />
        <SettingsOption
          label={<b>{t("wall.use_accent_color")}</b>}
          description={t("wall.use_accent_color_description")}
          action={
            <Switch
              value={wall.useAccentColor}
              onChange={(useAccentColor) => patchWallConfig({ useAccentColor })}
            />
          }
        />
      </SettingsGroup>

      {wall.enabled ? <AppWallSettings /> : <SystemWallSettings />}
    </>
  );
}

function SystemWallSettings() {
  const { t } = useTranslation();

  function openSystemSettings() {
    invoke(SeelenCommand.OpenFile, { path: "ms-settings:personalization-background" });
  }

  return (
    <SettingsGroup>
      <SettingsOption
        label={t("wall.system_settings")}
        description={t("wall.system_settings_description")}
        action={
          <Button type="primary" onClick={openSystemSettings}>
            <Icon iconName="IoArrowForward" />
          </Button>
        }
      />
    </SettingsGroup>
  );
}

function AppWallSettings() {
  const wall = getWallConfig();
  const { interval } = wall;

  const [time, setTime] = useState({
    hours: Math.floor(interval / 3600),
    minutes: Math.floor((interval / 60) % 60),
  });

  const { t, i18n } = useTranslation();

  useEffect(() => {
    setTime({
      hours: Math.floor(interval / 3600),
      minutes: Math.floor((interval / 60) % 60),
    });
  }, [interval]);

  const updateTime = (key: "hours" | "minutes", value: number | null) => {
    if (value === null) return;
    const newTime = { ...time, [key]: Math.floor(value) };
    setTime(newTime);
    const newInterval = Math.max(newTime.hours * 3600 + newTime.minutes * 60, 60);
    patchWallConfig({ interval: newInterval });
  };

  return (
    <>
      <SettingsGroup>
        <SettingsOption
          label={t("wall.wallpapers_and_collections")}
          action={
            <Link to="/resources/wallpaper">
              <Button type="primary">
                <Icon iconName="IoArrowForward" />
              </Button>
            </Link>
          }
        />
        <SettingsOption
          label={t("wall.per_monitor_config")}
          action={
            <Link to="/monitors">
              <Button type="primary">
                <Icon iconName="IoArrowForward" />
              </Button>
            </Link>
          }
        />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption
          label={t("wall.default_collection")}
          description={t("wall.default_collection_description")}
          action={
            <WallpaperCollectionSelector
              style={{ width: 200 }}
              value={wall.defaultCollection}
              onChange={(value) => setDefaultWallpaperCollection(value)}
              placeholder="-"
            />
          }
        />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption
          label={<b>{t("wall.multimonitor_behaviour")}</b>}
          action={
            <Select
              style={{ width: 200 }}
              value={wall.multimonitorBehaviour}
              onChange={(value) => patchWallConfig({ multimonitorBehaviour: value })}
              options={[
                {
                  label: t("wall.per_monitor"),
                  value: MultimonitorBehaviour.PerMonitor,
                },
                {
                  label: t("wall.extend"),
                  value: MultimonitorBehaviour.Extend,
                },
              ]}
            />
          }
        />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption
          label={<b>{t("wall.coverage_pause_threshold")}</b>}
          action={
            <InputNumber
              value={wall.coveragePauseThreshold}
              formatter={(v) => formatPercent((v || 0) * 100, i18n.language)}
              parser={(v) => Number(v?.replace("%", "") || 0) / 100}
              onChange={(value) => {
                if (value === null) return;
                patchWallConfig({ coveragePauseThreshold: Math.min(1.0, Math.max(0.5, value)) });
              }}
              min={0.5}
              max={1.0}
              step={0.05}
              precision={2}
              style={{ width: 80 }}
            />
          }
        />
        <SettingsOption
          label={<b>{t("wall.show_paused_message")}</b>}
          action={
            <Switch
              value={wall.showPausedMessage}
              onChange={(showPausedMessage) => patchWallConfig({ showPausedMessage })}
            />
          }
        />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption
          label={<b>{t("wall.random")}</b>}
          action={
            <Switch
              value={wall.randomize}
              onChange={(randomize) => patchWallConfig({ randomize })}
            />
          }
        />

        <SettingsSubGroup label={t("wall.interval")}>
          <SettingsOption
            label={t("wall.hours")}
            action={
              <InputNumber
                value={time.hours}
                onChange={(value) => updateTime("hours", value)}
                min={0}
                max={168}
                style={{ width: 50 }}
              />
            }
          />
          <SettingsOption
            label={t("wall.minutes")}
            action={
              <InputNumber
                value={time.minutes}
                onChange={(value) => updateTime("minutes", value)}
                min={0}
                max={59}
                style={{ width: 50 }}
              />
            }
          />
        </SettingsSubGroup>
      </SettingsGroup>
    </>
  );
}
