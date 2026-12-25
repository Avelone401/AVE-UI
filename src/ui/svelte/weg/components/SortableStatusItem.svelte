<script lang="ts">
  import type { ToolbarItem } from "@seelen-ui/lib/types";
  import { createSortable } from "@dnd-kit/svelte/sortable";
  import { RestrictToHorizontalAxis } from "@dnd-kit/abstract/modifiers";
  import { BarItem } from "libs/ui/svelte/components/BarItem";
  import { dockState } from "../state/items.svelte.ts";

  interface Props {
    module: ToolbarItem;
    index: number;
    pluginId?: string;
  }

  let { module, index, pluginId }: Props = $props();

  const sortable = createSortable({
    get id() {
      return module.id;
    },
    get index() {
      return index;
    },
    get disabled() {
      return dockState.isReorderDisabled;
    },
    modifiers: [RestrictToHorizontalAxis],
  });
</script>

<BarItem {module} {sortable} {pluginId} placement="right" />
