<script lang="ts">
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import type { SoundChannel } from "@seelen-ui/lib/types";
  import { Icon } from "libs/ui/svelte/components/Icon";
  import { t } from "../i18n";
  import { globalState } from "../state.svelte";

  interface Props {
    /** `null` for the volume of the computer, the one that the keys control by default. */
    channel: SoundChannel | null;
  }

  let { channel }: Props = $props();

  const isPrimary = $derived(globalState.primaryChannel?.id === channel?.id);

  function setPrimary() {
    // pressing the star of the primary app gives the keys back to the computer
    invoke(SeelenCommand.MediaSetPrimaryChannel, { channel: isPrimary ? null : channel });
  }
</script>

<button
  class="media-primary-channel"
  data-skin="transparent"
  aria-pressed={isPrimary}
  title={$t("channels.make_primary")}
  onclick={setPrimary}
>
  <Icon iconName={isPrimary ? "IoStar" : "IoStarOutline"} />
</button>
