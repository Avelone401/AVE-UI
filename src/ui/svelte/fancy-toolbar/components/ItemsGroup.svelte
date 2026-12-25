<script lang="ts">
  import type { ToolbarItem2 } from "@seelen-ui/lib/types";
  import { resolveBarItem } from "libs/ui/svelte/components/BarItem";
  import { plugins } from "../state/items.svelte.ts";
  import SortableItem from "./SortableItem.svelte";

  interface Props {
    placement: string;
    items: ToolbarItem2[];
    itemIndexById: Map<string, number>;
  }

  let { placement, items, itemIndexById }: Props = $props();

  let entries = $derived(
    items.map((entry) => resolveBarItem(entry, plugins.value)).filter((entry) => entry !== null),
  );
</script>

<div class="ft-bar-container ft-bar-{placement}">
  {#each entries as { module, pluginId } (module.id)}
    <SortableItem {module} index={itemIndexById.get(module.id) ?? 0} {pluginId} {placement} />
  {/each}
</div>
