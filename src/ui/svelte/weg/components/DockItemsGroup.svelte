<script lang="ts">
  import type { Snippet } from "svelte";
  import type { SwItem } from "../types.ts";
  import DraggableItem from "./DraggableItem.svelte";
  import WegItemSwitch from "./WegItemSwitch.svelte";

  interface Props {
    id: string;
    items: SwItem[];
    itemIndexById: Map<string, number>;
    /** shown after the items */
    children?: Snippet;
  }

  let { id, items, itemIndexById, children }: Props = $props();
</script>

<div class="weg-items-{id}">
  {#each items as item (item.id)}
    <DraggableItem {item} index={itemIndexById.get(item.id) ?? 0}>
      <WegItemSwitch {item} />
    </DraggableItem>
  {/each}
  {@render children?.()}
</div>
