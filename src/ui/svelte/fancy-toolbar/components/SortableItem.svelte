<script lang="ts">
  import type { ToolbarItem } from "@seelen-ui/lib/types";
  import { createSortable } from "@dnd-kit/svelte/sortable";
  import { RestrictToHorizontalAxis } from "@dnd-kit/abstract/modifiers";
  import { toolbarState } from "../state/items.svelte.ts";
  import { BarItem } from "libs/ui/svelte/components/BarItem";

  interface Props {
    module: ToolbarItem;
    index: number;
    pluginId?: string;
    placement: string;
  }

  let { module, index, pluginId, placement }: Props = $props();

  const sortable = createSortable({
    get id() {
      return module.id;
    },
    get index() {
      return index;
    },
    get disabled() {
      return toolbarState.isReorderDisabled;
    },
    modifiers: [RestrictToHorizontalAxis],
  });
</script>

<BarItem {module} {sortable} {pluginId} {placement} />
