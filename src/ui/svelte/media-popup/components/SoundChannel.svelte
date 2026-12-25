<script lang="ts">
  import { FileIcon, Icon } from "libs/ui/svelte/components/Icon";
  import { t } from "../i18n";
  import type { MixerApp } from "../mixer";
  import PrimaryChannelButton from "./PrimaryChannelButton.svelte";
  import VolumeControl from "./VolumeControl.svelte";

  interface Props {
    deviceId: string;
    channel: MixerApp;
  }

  let { deviceId, channel }: Props = $props();

  const name = $derived(channel.isSystem ? $t("device.channel.system") : channel.name);
</script>

<div class="media-device-mixer-entry">
  <div class="media-device-mixer-entry-icon">
    {#if channel.isSystem}
      <Icon iconName="BsSpeaker" />
    {:else}
      <FileIcon path={channel.iconPath} />
    {/if}
  </div>

  <div class="media-device-mixer-entry-volume">
    <span class="media-device-mixer-entry-name">{name}</span>
    <VolumeControl
      value={channel.volume}
      {deviceId}
      sessionName={name}
      sessionId={channel.sessionId}
      icon="IoVolumeHighOutline"
      mutedIcon="IoVolumeMuteOutline"
      muted={channel.muted}
    />
  </div>

  <PrimaryChannelButton channel={{ id: channel.channelId, name }} />
</div>
