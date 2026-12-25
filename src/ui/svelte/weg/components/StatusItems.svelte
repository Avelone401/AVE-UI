<script lang="ts">
  import { DragDropProvider, DragOverlay } from "@dnd-kit/svelte";
  import { move } from "@dnd-kit/helpers";
  import { BarItem, resolveBarItem, setBarItemHost } from "libs/ui/svelte/components/BarItem";
  import { createDragDropManager } from "libs/ui/dnd.ts";
  import { toolbarItemId } from "libs/ui/toolbarVariants.ts";
  import { onDestroy, onMount } from "svelte";
  import { setDockIsDraggingItem } from "../state/hidden.svelte.ts";
  import { dockState } from "../state/items.svelte.ts";
  import { settingsState } from "../state/settings.svelte.ts";
  import { getStatusItems } from "../state/statusItems.ts";
  import { ensureStatusToolbarLoaded, statusToolbarActions, statusToolbarState } from "../state/statusItems.svelte.ts";
  import { locale, t } from "../i18n/index.ts";
  import { statusItemHost } from "../statusItemHost.ts";
  import { openStatusAreaMenu } from "../statusMenu.ts";
  import SortableStatusItem from "./SortableStatusItem.svelte";

  setBarItemHost(statusItemHost);

  // Workaround for https://github.com/clauderic/dnd-kit/issues/2112
  const statusManager = createDragDropManager();
  onDestroy(() => statusManager.destroy());

  onMount(() => {
    ensureStatusToolbarLoaded();
  });

  const dockPlugins = $derived(dockState.items.filter((item) => item.type === "Plugin").map((item) => item.plugin));

  const visibleRawEntries = $derived(
    statusToolbarState.toolbar ? getStatusItems(statusToolbarState.toolbar, dockPlugins) : [],
  );

  const entries = $derived(
    visibleRawEntries
      .map((entry) => resolveBarItem(entry, statusToolbarState.plugins))
      .filter((entry) => entry !== null),
  );

  const { itemSize, padding } = $derived(settingsState.allByWidget["@seelen/fancy-toolbar"]);

  function handleDragStart() {
    setDockIsDraggingItem(true);
  }

  function handleDragOver(event: any) {
    const ids = entries.map((entry) => entry.module.id);
    const newIds = move(ids, event);
    statusToolbarActions.reorder(newIds);
  }

  function handleDragEnd() {
    setDockIsDraggingItem(false);
    statusToolbarActions.flushSave();
  }

  function resolveOverlayModule(sourceId: string) {
    const raw = visibleRawEntries.find((entry) => toolbarItemId(entry) === sourceId);
    return raw ? resolveBarItem(raw, statusToolbarState.plugins)?.module : null;
  }
</script>

<div
  class="weg-status-items"
  role="group"
  style:--config-item-size="{itemSize}px"
  style:--item-padding="{padding / 2}px"
  oncontextmenu={(e) => {
    e.stopPropagation();
    openStatusAreaMenu($t, locale.value);
  }}
>
  <DragDropProvider
    manager={statusManager}
    onDragStart={handleDragStart}
    onDragOver={handleDragOver}
    onDragEnd={handleDragEnd}
  >
    {#each entries as { module, pluginId }, index (module.id)}
      <SortableStatusItem {module} {index} {pluginId} />
    {/each}

    <DragOverlay>
      {#snippet children(source)}
        {@const overlayModule = resolveOverlayModule(source.id as string)}
        {#if overlayModule}
          <BarItem module={overlayModule} placement="right" />
        {/if}
      {/snippet}
    </DragOverlay>
  </DragDropProvider>
</div>
