<script lang="ts">
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import { SeelenWegSide } from "@seelen-ui/lib/types";
  import type { IconName } from "libs/ui/icons";
  import { Icon } from "libs/ui/svelte/components/Icon";
  import { t } from "../i18n/index.ts";
  import { dockHandle } from "../state/hidden.svelte.ts";
  import { settingsState } from "../state/settings.svelte.ts";
  import { onDestroy } from "svelte";

  /** pointing to where the dock comes from */
  const ICONS: Record<SeelenWegSide, IconName> = {
    [SeelenWegSide.Bottom]: "LuChevronUp",
    [SeelenWegSide.Top]: "LuChevronDown",
    [SeelenWegSide.Left]: "LuChevronRight",
    [SeelenWegSide.Right]: "LuChevronLeft",
  };

  onDestroy(() => {
    dockHandle.isMouseOver = false;
  });
</script>

<button
  class="weg-handle {settingsState.position.toLowerCase()}"
  aria-label={$t("dock.show")}
  data-tooltip={$t("dock.show")}
  data-tooltip-align-x={settingsState.popupAlignX}
  data-tooltip-align-y={settingsState.popupAlignY}
  onmouseenter={() => (dockHandle.isMouseOver = true)}
  onmouseleave={() => (dockHandle.isMouseOver = false)}
  onclick={() => invoke(SeelenCommand.WegSetBehavior, { hidden: false })}
>
  <Icon iconName={ICONS[settingsState.position]} />
</button>
