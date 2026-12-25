import { FancyToolbarSide, HideMode } from "@seelen-ui/lib/types";
import { isSingleBar } from "libs/ui/dockLayout.ts";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { $is_touch_primary } from "libs/ui/react/utils/signals";
import { Alert, Button, InputNumber, Select, Switch, Tooltip } from "antd";
import { useTranslation } from "react-i18next";

import { OptionsFromEnum } from "../../../shared/utils/app.ts";
import { getWegConfig } from "../seelenweg/application.ts";
import {
  getToolbarConfig,
  setToolbarDelayToHide,
  setToolbarDelayToShow,
  setToolbarHideMode,
  setToolbarItemSize,
  setToolbarMargin,
  setToolbarNative,
  setToolbarPadding,
  setToolbarPosition,
  setToolbarShowOnShellFocus,
} from "./application.ts";

import { SettingsGroup, SettingsOption, SettingsSubGroup } from "../../../../components/SettingsBox/index.tsx";
import Compact from "antd/es/space/Compact";
import { ToolbarItemsEditor } from "./ItemsEditor.tsx";

export function FancyToolbarSettings() {
  const settings = getToolbarConfig();
  const delayToShow = settings.delayToShow;
  const delayToHide = settings.delayToHide;
  const isTouchPrimary = $is_touch_primary.value;

  const { t } = useTranslation();

  const dock = getWegConfig();
  const isMerged = dock.enabled && isSingleBar(dock);

  return (
    <>
      {isMerged && <Alert type="info" showIcon title={t("toolbar.merged")} />}
      {isMerged && <ToolbarItemsEditor merged />}

      <SettingsGroup>
        <SettingsSubGroup label={t("toolbar.label")}>
          <SettingsOption
            label={t("toolbar.native")}
            description={t("toolbar.native_description")}
            action={
              <Switch
                checked={settings.native}
                disabled={isMerged}
                onChange={setToolbarNative}
              />
            }
          />

          <SettingsOption
            label={t("toolbar.item_size")}
            action={
              <InputNumber
                value={settings.itemSize}
                onChange={(value) => setToolbarItemSize(value || 0)}
                min={4}
                max={100}
              />
            }
          />

          <SettingsOption
            label={t("toolbar.padding")}
            action={
              <InputNumber
                value={settings.padding}
                onChange={(value) => setToolbarPadding(value || 0)}
                min={0}
                max={40}
              />
            }
          />

          <SettingsOption
            label={t("toolbar.margin")}
            action={
              <InputNumber
                value={settings.margin}
                onChange={(value) => setToolbarMargin(value || 0)}
                min={0}
                max={40}
              />
            }
          />

          <SettingsOption
            label={t("toolbar.dock_side")}
            action={
              <Compact>
                {Object.values(FancyToolbarSide).map((side) => (
                  <Button
                    key={side}
                    type={side === settings.position ? "primary" : "default"}
                    onClick={() => setToolbarPosition(side)}
                  >
                    <Icon iconName={`CgToolbar${side}`} size={18} />
                  </Button>
                ))}
              </Compact>
            }
          />
        </SettingsSubGroup>
      </SettingsGroup>

      {!isMerged && <ToolbarItemsEditor merged={false} />}

      <SettingsGroup>
        <SettingsSubGroup
          label={
            <SettingsOption>
              <b>{t("toolbar.auto_hide")}</b>
              {/* disabled on touch devices: autohide requires hover/pointer events that touchscreens don't fire */}
              <Tooltip title={isTouchPrimary ? t("toolbar.auto_hide_touch_disabled") : undefined}>
                <Select
                  style={{ width: "120px" }}
                  value={settings.hideMode}
                  options={OptionsFromEnum(t, HideMode, "toolbar.hide_mode")}
                  onChange={(value) => setToolbarHideMode(value)}
                  disabled={isTouchPrimary}
                />
              </Tooltip>
            </SettingsOption>
          }
        >
          <SettingsOption>
            <span>{t("toolbar.delay_to_show")} (ms)</span>
            <InputNumber
              value={delayToShow}
              min={0}
              max={10000}
              disabled={settings.hideMode === HideMode.Never || isTouchPrimary}
              onChange={(value) => setToolbarDelayToShow(value || 0)}
            />
          </SettingsOption>
          <SettingsOption>
            <span>{t("toolbar.delay_to_hide")} (ms)</span>
            <InputNumber
              value={delayToHide}
              min={0}
              max={10000}
              disabled={settings.hideMode === HideMode.Never || isTouchPrimary}
              onChange={(value) => setToolbarDelayToHide(value || 0)}
            />
          </SettingsOption>
          <SettingsOption>
            <span>{t("toolbar.show_on_shell_focus")}</span>
            <Switch
              checked={settings.showOnShellFocus}
              disabled={settings.hideMode !== HideMode.OnOverlap || isTouchPrimary}
              onChange={setToolbarShowOnShellFocus}
            />
          </SettingsOption>
        </SettingsSubGroup>
      </SettingsGroup>
    </>
  );
}
