<script lang="ts">
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import type { ContextMenu, ContextMenuItem, PluginId, WidgetId } from "@seelen-ui/lib/types";
  import { Alignment, FancyToolbarSide, SeelenWegSide } from "@seelen-ui/lib/types";
  import { DragDropProvider, DragOverlay } from "@dnd-kit/svelte";
  import { move } from "@dnd-kit/helpers";
  import { onDestroy, onMount } from "svelte";
  import { BackgroundByLayers } from "libs/ui/svelte/components/BackgroundByLayers";
  import { BarItem, resolveBarItem, setBarItemHost } from "libs/ui/svelte/components/BarItem";
  import { isDockOnMonitor } from "libs/ui/dockLayout.ts";
  import { getResourceText } from "libs/ui/react/utils/index.ts";
  import { createDragDropManager } from "libs/ui/dnd.ts";
  import { buildHelpersMenu, listenHelpersMenu } from "libs/ui/svelte/utils/helperPrograms.ts";
  import { locale, t } from "../i18n/index.ts";
  import { listToGroups, plugins, restoreStateToDefault, toolbarActions, toolbarState } from "../state/items.svelte.ts";
  import { currentMonitorId, settings } from "../state/getters.svelte.ts";
  import { settingsState } from "../state/settings.svelte.ts";
  import { hiddenByAutohide, setToolbarIsDraggingItem } from "../state/hidden.svelte.ts";
  import { windowsState } from "../state/windows.svelte.ts";
  import { itemHost } from "../itemHost.ts";
  import { matchIds } from "../utils.ts";
  import ItemsGroup from "./ItemsGroup.svelte";
  import CornerAction from "./CornerAction.svelte";

  setBarItemHost(itemHost);
  listenHelpersMenu(() => settings.value.helperPrograms);

  // Workaround for https://github.com/clauderic/dnd-kit/issues/2112
  const manager = createDragDropManager();
  onDestroy(() => manager.destroy());

  // ── Derived splits ───────────────────────────────────────────────────────

  const groups = $derived(listToGroups(toolbarState.items, true));

  // dnd-kit's `move()` reorders by index within the full, unfiltered items
  // array, so sortables must report their true index there, not their
  // position within the (possibly filtered) rendered group.
  const itemIndexById = $derived.by(() => {
    const map = new Map<string, number>();
    toolbarState.items.forEach((item, i) => {
      map.set(typeof item === "string" ? item : item.id, i);
    });
    return map;
  });

  // ── Context menu ─────────────────────────────────────────────────────────

  const identifier = crypto.randomUUID();
  const modulesIdentifier = crypto.randomUUID();
  const onContextMenuClickEvent = "onContextMenuClick";
  const onTogglePluginEvent = "onTogglePlugin";

  let unlistenContextMenuClick: (() => void) | undefined;
  let unlistenTogglePlugin: (() => void) | undefined;

  onMount(() => {
    Widget.self.webview
      .listen(onContextMenuClickEvent, ({ payload }) => {
        const { key, value } = payload as any;
        if (key === "dock_hidden") {
          invoke(SeelenCommand.WegSetBehavior, { hidden: value });
        }
        if (key === "dock_merge") {
          invoke(SeelenCommand.WegSetBehavior, { replaceToolbar: true });
        }
        if (key === "reoder") {
          toolbarState.state = {
            ...toolbarState.state,
            isReorderDisabled: !toolbarState.isReorderDisabled,
          };
        }
        if (key === "task_manager") {
          invoke(SeelenCommand.OpenFile, { path: "Taskmgr.exe" });
        }
        if (key === "settings") {
          invoke(SeelenCommand.TriggerWidget, {
            payload: { id: "@seelen/settings" as WidgetId },
          });
        }
        if (key === "restore") {
          restoreStateToDefault();
        }
      })
      .then((fn) => {
        unlistenContextMenuClick = fn;
      });

    Widget.self.webview
      .listen(onTogglePluginEvent, ({ payload }) => {
        const { key: pluginId, checked } = payload as any;
        if (checked) {
          // the menu would still show the check of the item that left
          if (toolbarActions.addItem(pluginId)) closeContextMenu();
        } else {
          toolbarActions.removeItem(pluginId);
        }
      })
      .then((fn) => {
        unlistenTogglePlugin = fn;
      });
  });

  onDestroy(() => {
    unlistenContextMenuClick?.();
    unlistenTogglePlugin?.();
  });

  function closeContextMenu() {
    for (const instanceId of [modulesIdentifier, identifier]) {
      invoke(SeelenCommand.DismissWidget, { id: "@seelen/context-menu" as WidgetId, instanceId });
    }
  }

  function getDockItems(): ContextMenuItem[] {
    if (!isDockOnMonitor(settings.value, currentMonitorId)) return [];

    const dock = settings.value.byWidget["@seelen/weg"];
    const items: ContextMenuItem[] = [
      {
        type: "Item",
        key: "dock_hidden",
        value: !dock.hidden,
        icon: dock.hidden ? "LuEye" : "LuEyeOff",
        label: $t(dock.hidden ? "context_menu.dock_show" : "context_menu.dock_hide"),
        callbackEvent: onContextMenuClickEvent,
      },
    ];
    if (dock.position === SeelenWegSide.Top || dock.position === SeelenWegSide.Bottom) {
      items.push({
        type: "Item",
        key: "dock_merge",
        icon: "LuPanelBottom",
        label: $t("context_menu.dock_merge"),
        callbackEvent: onContextMenuClickEvent,
      });
    }
    return [...items, { type: "Separator" }];
  }

  function buildContextMenu(): ContextMenu {
    const language = locale.value;

    function isAlreadyAdded(id: PluginId): boolean {
      return toolbarState.items.some((item) => item === id);
    }

    return {
      identifier,
      items: [
        {
          type: "Submenu",
          icon: "CgExtensionAdd",
          label: $t("context_menu.modules"),
          identifier: modulesIdentifier,
          items: [
            {
              type: "Item",
              key: "restore",
              icon: "TbRestore",
              label: $t("context_menu.restore"),
              callbackEvent: onContextMenuClickEvent,
            },
            { type: "Separator" },
            ...plugins.value
              .map<Extract<ContextMenuItem, { type: "Item" }>>((plugin) => ({
                type: "Item",
                key: plugin.id,
                label: getResourceText(plugin.metadata.displayName, language),
                icon: plugin.icon,
                callbackEvent: onTogglePluginEvent,
                checked: isAlreadyAdded(plugin.id),
              }))
              .toSorted((p1, p2) => p1.label.localeCompare(p2.label)),
          ],
        },
        { type: "Separator" },
        ...getDockItems(),
        buildHelpersMenu(settings.value.helperPrograms, $t),
        {
          type: "Item",
          key: "reoder",
          icon: toolbarState.isReorderDisabled ? "VscUnlock" : "VscLock",
          label: $t(
            toolbarState.isReorderDisabled ? "context_menu.reorder_enable" : "context_menu.reorder_disable",
          ),
          callbackEvent: onContextMenuClickEvent,
        },
        {
          type: "Item",
          key: "task_manager",
          icon: "PiChartLineFill",
          label: $t("context_menu.task_manager"),
          callbackEvent: onContextMenuClickEvent,
          checked: null,
          disabled: false,
        },
        {
          type: "Item",
          key: "settings",
          icon: "RiSettings4Fill",
          label: $t("context_menu.settings"),
          callbackEvent: onContextMenuClickEvent,
        },
      ],
    };
  }

  function handleContextMenu() {
    const alignY = settingsState.position === FancyToolbarSide.Bottom ? Alignment.End : Alignment.Start;
    invoke(SeelenCommand.TriggerContextMenu, {
      menu: { ...buildContextMenu(), alignX: Alignment.Center, alignY },
      forwardTo: null,
    });
  }

  // ── DnD ──────────────────────────────────────────────────────────────────

  function handleDragOver(event: any) {
    const temp = toolbarState.items.map((item) => (typeof item === "string" ? item : item.id));
    const newIds = move(temp, event);
    toolbarState.items = newIds.map((id) => toolbarState.items.find((i) => matchIds(i, id))!);
  }

  function handleDragStart() {
    setToolbarIsDraggingItem(true);
  }

  function handleDragEnd() {
    setToolbarIsDraggingItem(false);
  }

  // ── Resolve overlay item ──────────────────────────────────────────────────

  function resolveOverlayModule(sourceId: string) {
    const entry = toolbarState.items.find((i) => matchIds(i, sourceId));
    return entry ? resolveBarItem(entry, plugins.value)?.module : null;
  }

  function resolveOverlayPlacement(sourceId: string) {
    for (const placement of ["left", "center", "right"] as const) {
      if (groups[placement].some((i) => matchIds(i, sourceId))) return placement;
    }
    return "center";
  }
</script>

<div
  role="toolbar"
  tabindex="0"
  class="ft-bar {settingsState.position.toLowerCase()}"
  class:ft-bar-hidden={hiddenByAutohide.value}
  data-has-margin={!!settingsState.margin}
  data-there-is-maximized-on-background={windowsState.thereIsMaximizedOnBg}
  oncontextmenu={handleContextMenu}
>
  <CornerAction />
  <BackgroundByLayers />

  <DragDropProvider
    {manager}
    onDragStart={handleDragStart}
    onDragOver={handleDragOver}
    onDragEnd={handleDragEnd}
  >
    <ItemsGroup placement="left" items={groups.left} {itemIndexById} />
    <ItemsGroup placement="center" items={groups.center} {itemIndexById} />
    <ItemsGroup placement="right" items={groups.right} {itemIndexById} />

    <DragOverlay>
      {#snippet children(source)}
        {@const module = resolveOverlayModule(source.id as string)}
        {#if module}
          <BarItem {module} placement={resolveOverlayPlacement(source.id as string)} />
        {/if}
      {/snippet}
    </DragOverlay>
  </DragDropProvider>

  <CornerAction />
</div>
