<script lang="ts">
  import { globalState } from "../state.svelte";
  import { t } from "../i18n";
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import { Icon } from "libs/ui/svelte/components/Icon";
  import Equalizer from "./Equalizer.svelte";
  import SoundChannel from "./SoundChannel.svelte";
  import VolumeControl from "./VolumeControl.svelte";
  import { groupSessionsByApp } from "../mixer";

  interface Props {
    onBack: () => void;
  }

  let { onBack }: Props = $props();

  const device = $derived(globalState.selectedDevice);

  const output = $derived(device?.output);
  const input = $derived(device?.input);

  const sessions = $derived(groupSessionsByApp(output?.sessions ?? []));

  function openSettings(endpointId: string) {
    invoke(SeelenCommand.OpenFile, {
      path: `ms-settings:sound-properties?endpointId=${endpointId}`,
    });
  }
</script>

<div class="media-device-view">
  <div class="media-device-header">
    <button data-skin="transparent" onclick={onBack}>
      <Icon iconName="IoArrowBack" />
    </button>
    <span class="media-device-title" title={device?.fullName}>{device ? device.name : $t("device.missing")}</span>
  </div>

  {#if !!device}
    <span class="media-control-label">{$t("device.volume")}</span>
    {#if output}
      <VolumeControl
        deviceId={output.id}
        value={output.volume}
        icon="IoVolumeHighOutline"
        mutedIcon="IoVolumeMuteOutline"
        muted={output.muted}
      />
    {/if}
    {#if input}
      <VolumeControl
        deviceId={input.id}
        value={input.volume}
        icon="IoMicOutline"
        mutedIcon="IoMicOffOutline"
        muted={input.muted}
      />
    {/if}

    {#if output}
      <Equalizer deviceId={output.id} />
    {/if}

    {#if output && sessions.length > 0}
      <span class="media-control-label">{$t("device.mixer")}</span>
      <div class="media-device-mixer">
        {#each sessions as channel (channel.appId)}
          <SoundChannel deviceId={output.id} {channel} />
        {/each}
      </div>
    {/if}

    <div class="media-device-footer">
      {#if output}
        <button data-skin="transparent" onclick={() => openSettings(output.id)}>
          {$t(input ? "device.output_settings" : "device.settings")}
        </button>
      {/if}
      {#if input}
        <button data-skin="transparent" onclick={() => openSettings(input.id)}>
          {$t(output ? "device.input_settings" : "device.settings")}
        </button>
      {/if}
    </div>
  {/if}
</div>
