<script lang="ts">
  import { styleToString } from "../style.ts";
  import type { EvaluatedButtonProps } from "./definitions";
  import { compileSandboxed } from "libs/ui/svelte/utils/sandbox";
  import { evalActionSanboxed } from "./actionEvaluator";
  import Unknown from "./Unknown.svelte";
  import { getBarItemHost } from "../host.ts";

  let {
    parentId,
    style,
    content,
    tooltip,
    onClick,
    onDoubleClick,
    onAuxClick,
    onContextMenu,
    blinking,
  }: EvaluatedButtonProps & { parentId: string } = $props();

  const host = getBarItemHost();

  let styleString = $derived(styleToString(style));

  const onClickExec = $derived(compileSandboxed(onClick));
  const onDoubleClickExec = $derived(compileSandboxed(onDoubleClick));
  const onAuxClickExec = $derived(compileSandboxed(onAuxClick));
  const onContextMenuExec = $derived(compileSandboxed(onContextMenu));
</script>

<button
  data-skin="transparent"
  data-blinking={!!blinking}
  data-tooltip={tooltip}
  data-tooltip-align-x="Center"
  data-tooltip-align-y={host.popupAlignY}
  data-tooltip-origin-y={host.tooltipY}
  style={styleString}
  onclick={(e) => {
    // the second click of a double click is handled by `onDoubleClick`
    if (onDoubleClickExec && e.detail === 2) {
      return;
    }
    if (onClickExec) {
      evalActionSanboxed(host, parentId, onClickExec, {});
    }
  }}
  ondblclick={() => {
    if (onDoubleClickExec) {
      evalActionSanboxed(host, parentId, onDoubleClickExec, {});
    }
  }}
  onauxclick={(e) => {
    if (e.button !== 1) {
      return;
    }
    if (onAuxClickExec) {
      evalActionSanboxed(host, parentId, onAuxClickExec, {});
    }
  }}
  oncontextmenu={(e) => {
    if (onContextMenuExec) {
      e.stopPropagation(); // avoid opening the context menu of the module/item
      evalActionSanboxed(host, parentId, onContextMenuExec, {});
    }
  }}
>
  <Unknown {parentId} {content} />
</button>
