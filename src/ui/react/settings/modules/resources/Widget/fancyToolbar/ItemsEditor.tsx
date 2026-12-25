import { DragDropProvider, DragOverlay } from "@dnd-kit/react";
import { useSortable } from "@dnd-kit/react/sortable";
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { Plugin, PluginId, ToolbarItem2, ToolbarState, WidgetId } from "@seelen-ui/lib/types";
import { listen } from "@tauri-apps/api/event";
import { Button, Input, Select, Tooltip } from "antd";
import { createDragDropManager } from "libs/ui/dnd.ts";
import type { IconName } from "libs/ui/icons.ts";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import {
  addPluginToToolbar,
  defaultToolbarState,
  getOtherVariant,
  isCompactVariant,
  removeItemFromToolbar,
  replaceVariantInToolbar,
  toolbarItemId,
  type ToolbarZone,
} from "libs/ui/toolbarVariants.ts";
import { useEffect, useMemo, useState } from "preact/hooks";
import { useTranslation } from "react-i18next";
import { getStatusItems } from "../../../../../../svelte/weg/state/statusItems.ts";
import { SettingsGroup, SettingsSubGroup } from "../../../../components/SettingsBox/index.tsx";
import { language } from "../../../../state/mod.ts";
import { plugins as allPlugins } from "../../../../state/resources.ts";
import { availableToolbarPlugins, moveItemInZone, moveItemToZone, moveStatusItem } from "./itemsDomain.ts";
import cs from "./ItemsEditor.module.css";

const TOOLBAR_WIDGET_ID = "@seelen/fancy-toolbar" as WidgetId;
const ZONES: ToolbarZone[] = ["left", "center", "right"];

interface Props {
  merged: boolean;
}

export function ToolbarItemsEditor({ merged }: Props) {
  const { t } = useTranslation();
  const [toolbar, setToolbar] = useState<ToolbarState | null>(null);
  const [dockPlugins, setDockPlugins] = useState<PluginId[]>([]);
  const [search, setSearch] = useState("");

  const toolbarPlugins = useMemo(
    () => allPlugins.value.filter((plugin) => plugin.target === TOOLBAR_WIDGET_ID),
    [allPlugins.value],
  );

  const pluginById = useMemo(() => {
    const map = new Map<string, Plugin>();
    for (const plugin of toolbarPlugins) {
      map.set(plugin.id, plugin);
    }
    return map;
  }, [toolbarPlugins]);

  useEffect(() => {
    let active = true;
    invoke(SeelenCommand.StateGetToolbarItems).then((state) => {
      if (active) setToolbar(state);
    });
    invoke(SeelenCommand.StateGetWegItems).then((weg) => {
      if (!active) return;
      const ids = [...weg.left, ...weg.center, ...weg.right]
        .filter((item): item is Extract<typeof item, { type: "Plugin" }> => item.type === "Plugin")
        .map((item) => item.plugin);
      setDockPlugins(ids);
    });

    const unlisten = listen<ToolbarState>("toolbar::items-changed", ({ payload }) => {
      if (active) setToolbar(payload);
    });
    return () => {
      active = false;
      unlisten.then((fn) => fn());
    };
  }, []);

  function commit(next: ToolbarState) {
    setToolbar(next);
    invoke(SeelenCommand.StateWriteToolbarItems, { items: next });
  }

  function itemLabel(item: ToolbarItem2): string {
    const id = toolbarItemId(item);
    const plugin = pluginById.get(id);
    if (plugin) {
      return getResourceText(plugin.metadata.displayName, language.value);
    }
    if (typeof item === "string") {
      return id;
    }
    return t("toolbar.items.custom_item");
  }

  function itemIcon(item: ToolbarItem2): IconName | null {
    const id = toolbarItemId(item);
    return (pluginById.get(id)?.icon as IconName | undefined) ?? null;
  }

  if (!toolbar) return null;

  const available = availableToolbarPlugins(toolbar, toolbarPlugins);
  const needle = search.trim().toLocaleLowerCase(language.value);
  const filteredAvailable = needle
    ? available.filter((plugin) =>
      getResourceText(plugin.metadata.displayName, language.value).toLocaleLowerCase(language.value).includes(needle)
    )
    : available;

  function dynamicHint(id: string): string | null {
    if (id === "@default/media-spectrum") return t("toolbar.items.hint_when_playing");
    if (id === "@default/discord-voice" || id === "@default/discord-voice-compact") {
      return t("toolbar.items.hint_when_discord");
    }
    return null;
  }

  function handleAdd(id: PluginId) {
    if (!toolbar) return;
    const { state } = addPluginToToolbar(toolbar, id, "right");
    commit(state);
  }

  function handleSwitchVariant(id: string) {
    if (!toolbar) return;
    const other = getOtherVariant(id);
    if (!other) return;
    commit(replaceVariantInToolbar(toolbar, id, other));
  }

  function handleRemove(id: string) {
    if (!toolbar) return;
    commit(removeItemFromToolbar(toolbar, id));
  }

  function handleRestore() {
    commit(defaultToolbarState());
  }

  const headerActions = (
    <Button size="small" icon={<Icon iconName="TbRestore" />} onClick={handleRestore}>
      {t("toolbar.items.restore")}
    </Button>
  );

  return (
    <SettingsGroup>
      <SettingsSubGroup
        label={
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", width: "100%" }}>
            <span>{t(merged ? "toolbar.items.status_title" : "toolbar.items.title")}</span>
            {headerActions}
          </div>
        }
      >
        {merged
          ? (
            <SortableZoneList
              items={getStatusItems(toolbar, dockPlugins)}
              itemLabel={itemLabel}
              itemIcon={itemIcon}
              dynamicHint={dynamicHint}
              onReorder={(from, to) => commit(moveStatusItem(toolbar, dockPlugins, from, to))}
              onSwitchVariant={handleSwitchVariant}
              onRemove={handleRemove}
            />
          )
          : (
            ZONES.map((zone) => (
              <SettingsSubGroup key={zone} label={t(`toolbar.items.zone.${zone}`)}>
                <SortableZoneList
                  zone={zone}
                  items={toolbar[zone]}
                  itemLabel={itemLabel}
                  itemIcon={itemIcon}
                  dynamicHint={dynamicHint}
                  onReorder={(from, to) => commit(moveItemInZone(toolbar, zone, from, to))}
                  onMoveZone={(id, toZone) => commit(moveItemToZone(toolbar, zone, id, toZone))}
                  onSwitchVariant={handleSwitchVariant}
                  onRemove={handleRemove}
                />
              </SettingsSubGroup>
            ))
          )}

        <SettingsSubGroup label={t("toolbar.items.available_title")}>
          <Input
            placeholder={t("toolbar.items.search_placeholder")}
            value={search}
            onChange={(e) => setSearch((e.target as HTMLInputElement).value)}
            allowClear
          />
          {filteredAvailable.length === 0
            ? <div className={cs.empty}>{t("toolbar.items.empty")}</div>
            : (
              <div className={cs.availableGrid}>
                {filteredAvailable.map((plugin) => {
                  const hint = dynamicHint(plugin.id);
                  return (
                    <div key={plugin.id} className={cs.availableCard}>
                      <span className={cs.icon}>
                        <Icon iconName={plugin.icon as IconName} size={16} />
                      </span>
                      <span className={cs.labelWrap}>
                        <span className={cs.label}>
                          {getResourceText(plugin.metadata.displayName, language.value)}
                        </span>
                        {hint && <span className={cs.hint}>{hint}</span>}
                      </span>
                      <Button
                        size="small"
                        type="primary"
                        icon={<Icon iconName="LuPlus" size={14} />}
                        onClick={() => handleAdd(plugin.id)}
                      >
                        {t("toolbar.items.add")}
                      </Button>
                    </div>
                  );
                })}
              </div>
            )}
        </SettingsSubGroup>
      </SettingsSubGroup>
    </SettingsGroup>
  );
}

interface ListProps {
  zone?: ToolbarZone;
  items: ToolbarItem2[];
  itemLabel: (item: ToolbarItem2) => string;
  itemIcon: (item: ToolbarItem2) => IconName | null;
  dynamicHint: (id: string) => string | null;
  onReorder: (fromIndex: number, toIndex: number) => void;
  onMoveZone?: (id: string, toZone: ToolbarZone) => void;
  onSwitchVariant: (id: string) => void;
  onRemove: (id: string) => void;
}

function SortableZoneList({
  zone,
  items,
  itemLabel,
  itemIcon,
  dynamicHint,
  onReorder,
  onMoveZone,
  onSwitchVariant,
  onRemove,
}: ListProps) {
  const { t } = useTranslation();
  // Workaround for https://github.com/clauderic/dnd-kit/issues/2112
  const manager = useMemo(() => createDragDropManager(), []);
  useEffect(() => () => manager.destroy(), [manager]);

  function handleDragEnd(event: any) {
    const { source, target } = event.operation;
    if (!target || source.id === target.id || event.canceled) return;

    const fromIndex = items.findIndex((item) => toolbarItemId(item) === String(source.id));
    const toIndex = items.findIndex((item) => toolbarItemId(item) === String(target.id));
    if (fromIndex !== -1 && toIndex !== -1 && fromIndex !== toIndex) {
      onReorder(fromIndex, toIndex);
    }
  }

  if (items.length === 0) {
    return <div className={cs.empty}>{t("toolbar.items.empty")}</div>;
  }

  return (
    <DragDropProvider manager={manager} onDragEnd={handleDragEnd}>
      <div className={cs.list}>
        {items.map((item, index) => (
          <SortableRow
            key={toolbarItemId(item)}
            item={item}
            index={index}
            total={items.length}
            zone={zone}
            label={itemLabel(item)}
            icon={itemIcon(item)}
            hint={dynamicHint(toolbarItemId(item))}
            onMoveUp={() => onReorder(index, index - 1)}
            onMoveDown={() => onReorder(index, index + 1)}
            onMoveZone={onMoveZone}
            onSwitchVariant={onSwitchVariant}
            onRemove={onRemove}
          />
        ))}
      </div>
      <DragOverlay>
        {(source) => {
          const item = items.find((entry) => toolbarItemId(entry) === String(source.id));
          if (!item) return null;
          const icon = itemIcon(item);
          return (
            <div className={cs.row}>
              <span className={cs.icon}>{icon && <Icon iconName={icon} size={16} />}</span>
              <span className={cs.label}>{itemLabel(item)}</span>
            </div>
          );
        }}
      </DragOverlay>
    </DragDropProvider>
  );
}

interface RowProps {
  item: ToolbarItem2;
  index: number;
  total: number;
  zone?: ToolbarZone;
  label: string;
  icon: IconName | null;
  hint: string | null;
  onMoveUp: () => void;
  onMoveDown: () => void;
  onMoveZone?: (id: string, toZone: ToolbarZone) => void;
  onSwitchVariant: (id: string) => void;
  onRemove: (id: string) => void;
}

function SortableRow({
  item,
  index,
  total,
  zone,
  label,
  icon,
  hint,
  onMoveUp,
  onMoveDown,
  onMoveZone,
  onSwitchVariant,
  onRemove,
}: RowProps) {
  const { t } = useTranslation();
  const id = toolbarItemId(item);
  const other = getOtherVariant(id);
  const sortable = useSortable({ id, index });

  return (
    <div
      ref={sortable.ref}
      className={cs.row}
      style={{ opacity: sortable.isDragging ? 0.35 : 1 }}
    >
      <span ref={sortable.handleRef} className={cs.dragHandle} aria-hidden="true">
        <Icon iconName="LuGripVertical" size={14} />
      </span>
      <span className={cs.icon}>{icon && <Icon iconName={icon} size={16} />}</span>
      <span className={cs.labelWrap}>
        <span className={cs.label}>{label}</span>
        {hint && <span className={cs.hint}>{hint}</span>}
      </span>
      <div className={cs.actions}>
        {other && (
          <Tooltip title={t(isCompactVariant(id) ? "toolbar.items.use_full" : "toolbar.items.use_compact")}>
            <Button size="small" onClick={() => onSwitchVariant(id)}>
              {t(isCompactVariant(id) ? "toolbar.items.full_short" : "toolbar.items.compact_short")}
            </Button>
          </Tooltip>
        )}
        {zone && onMoveZone && (
          <Select
            size="small"
            value={zone}
            style={{ width: 88 }}
            options={ZONES.map((z) => ({ value: z, label: t(`toolbar.items.zone.${z}`) }))}
            onChange={(nextZone) => onMoveZone(id, nextZone)}
          />
        )}
        <Button
          size="small"
          disabled={index === 0}
          icon={<Icon iconName="LuArrowUp" size={14} />}
          onClick={onMoveUp}
          aria-label={t("toolbar.items.move_up")}
        />
        <Button
          size="small"
          disabled={index === total - 1}
          icon={<Icon iconName="LuArrowDown" size={14} />}
          onClick={onMoveDown}
          aria-label={t("toolbar.items.move_down")}
        />
        <Button
          size="small"
          danger
          icon={<Icon iconName="LuX" size={14} />}
          onClick={() => onRemove(id)}
          aria-label={t("toolbar.items.remove")}
        />
      </div>
    </div>
  );
}
