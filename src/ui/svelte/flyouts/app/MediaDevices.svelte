<script lang="ts">
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import { FileIcon, Icon } from "libs/ui/svelte/components/Icon";
  import { percent } from "libs/ui/svelte/utils/i18n";
  import { outputVolumeIcon } from "libs/ui/utils";
  import { throttle } from "lodash";
  import type { MediaDevice, MediaDeviceSession } from "@seelen-ui/lib/types";

  interface Props {
    output: MediaDevice;
    /** Shows the volume of an app instead of the one of the output. */
    session?: MediaDeviceSession;
    orientation: string;
  }

  let { output, session, orientation }: Props = $props();

  const source = $derived(session ?? output);
  const target = $derived({ deviceId: output.id, sessionId: session?.instanceId ?? null });

  // svelte-ignore state_referenced_locally
  let currentVolume = $state(source.volume * 100);
  let isDragging = $state(false);

  $effect(() => {
    if (!isDragging) currentVolume = source.volume * 100;
  });

  const setVolumeThrottled = throttle((level: number) => {
    invoke(SeelenCommand.SetVolumeLevel, { ...target, level: level / 100 });
  }, 100);

  function toggleMute() {
    invoke(SeelenCommand.MediaToggleMute, target);
  }
</script>

<div class="volume">
  {#if session && !session.isSystem}
    <FileIcon class="volume-app-icon" path={session.iconPath} />
  {/if}
  <Icon iconName={outputVolumeIcon(source.muted, source.volume)} onclick={toggleMute} />
  <input
    type="range"
    data-skin="flat"
    data-orientation={orientation}
    value={currentVolume}
    onpointerdown={() => (isDragging = true)}
    onpointerup={() => (isDragging = false)}
    oninput={(e) => {
      currentVolume = Number(e.currentTarget.value);
      setVolumeThrottled(currentVolume);
    }}
    min={0}
    max={100}
    step={1}
  />
  <span class="flyout-value-label">{$percent(currentVolume)}</span>
</div>
