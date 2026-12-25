import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, Switch, Tooltip } from "antd";
import { useTranslation } from "react-i18next";

import { EnvConfig } from "../shared/config/infra.ts";
import cs from "./infra.module.css";

import { getStreamingMode, setStreamingMode } from "./application.ts";

import { SettingsGroup, SettingsOption, SettingsSubGroup } from "../../components/SettingsBox/index.tsx";

const installInfo = await invoke(SeelenCommand.GetInstallationInformation);
const isDevMode = installInfo.isDev;
const isFixed = installInfo.isFixedRuntime;

const BASE_PROJECT_URL = "https://github.com/eythaann/Seelen-UI";

export function Information() {
  const streamingMode = getStreamingMode();

  const { t } = useTranslation();

  return (
    <div className={cs.info}>
      <SettingsGroup>
        <SettingsSubGroup label="AVE UI">
          <SettingsOption
            label={t("extras.version")}
            description={isFixed ? t("extras.version_fixed") : false}
            action={
              <span className={cs.version}>
                v{EnvConfig.version} {isDevMode && "(dev)"} ({installInfo.bundledUsing.toLowerCase()})
                {isFixed && " (fixed)"}
              </span>
            }
          />
          <SettingsOption
            label={t("extras.based_on", { name: `Seelen UI ${EnvConfig.compatibleVersion}` })}
            description={t("extras.license", { license: "AGPL-3.0" })}
            action={
              <Button type="link" href={BASE_PROJECT_URL} target="_blank">
                GitHub
              </Button>
            }
          />
        </SettingsSubGroup>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption
          label={t("extras.streaming_mode")}
          description={t("extras.streaming_mode_description")}
          action={<Switch value={streamingMode} onChange={setStreamingMode} />}
        />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption>
          <b style={{ display: "flex", alignItems: "center", gap: "4px" }}>
            {t("extras.clear_icons")}
            <Tooltip title={t("extras.clear_icons_tooltip")}>
              <Icon iconName="LuCircleHelp" />
            </Tooltip>
          </b>
          <Button
            type="dashed"
            danger
            onClick={() => invoke(SeelenCommand.StateDeleteCachedIcons)}
            style={{ width: "50px" }}
          >
            <Icon iconName="IoReload" size={12} />
          </Button>
        </SettingsOption>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsOption>
          <b>{t("extras.relaunch")}</b>
          <Button type="dashed" onClick={() => invoke(SeelenCommand.AppRestart)} style={{ width: "50px" }}>
            <Icon iconName="IoReload" size={12} />
          </Button>
        </SettingsOption>
        <SettingsOption>
          <b>{t("extras.exit")}</b>
          <Button type="dashed" danger onClick={() => invoke(SeelenCommand.AppExit)} style={{ width: "50px" }}>
            <Icon iconName="IoClose" />
          </Button>
        </SettingsOption>
      </SettingsGroup>
    </div>
  );
}
