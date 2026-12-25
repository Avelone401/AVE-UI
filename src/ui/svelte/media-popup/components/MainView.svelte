<script lang="ts">
  import { globalState } from "../state.svelte";
  import { t } from "../i18n";
  import { groupSessionsByApp, isChannelPlaying } from "../mixer";
  import { Spectrum } from "libs/ui/svelte/components/Spectrum";
  import VolumeControl from "./VolumeControl.svelte";
  import MediaDevice from "./MediaDevice.svelte";
  import MediaPlayer from "./MediaPlayer.svelte";
  import PrimaryChannelButton from "./PrimaryChannelButton.svelte";
  import SoundChannel from "./SoundChannel.svelte";

  const channels = $derived(groupSessionsByApp(globalState.defaultOutput?.sessions ?? []));

  const missingPrimary = $derived.by(() => {
    const primary = globalState.primaryChannel;
    return primary && !isChannelPlaying(globalState.outputs, primary.id) ? primary : null;
  });

  function setViewDeviceId(id: string) {
    globalState.selectedDeviceId = id;
    globalState.view = "mixer";
  }
</script>

<div class="media-main-view">
  {#if globalState.defaultOutput}
    <div class="media-spectrum">
      <Spectrum bar={3} gap={2} />
    </div>
  {/if}

  {#if globalState.defaultOutput || globalState.defaultInput}
    <span class="media-control-label">
      {$t("default_multimedia_volume")}
    </span>

    {#if globalState.defaultOutput}
      <VolumeControl
        value={globalState.defaultOutput.volume}
        deviceId={globalState.defaultOutput.id}
        icon="IoVolumeHighOutline"
        mutedIcon="IoVolumeMuteOutline"
        muted={globalState.defaultOutput.muted}
        onRightAction={() => setViewDeviceId(globalState.defaultOutput!.id)}
      >
        <PrimaryChannelButton channel={null} />
      </VolumeControl>
    {/if}

    {#if globalState.defaultInput}
      <VolumeControl
        value={globalState.defaultInput.volume}
        deviceId={globalState.defaultInput.id}
        icon="IoMicOutline"
        mutedIcon="IoMicOffOutline"
        muted={globalState.defaultInput.muted}
        onRightAction={() => setViewDeviceId(globalState.defaultInput!.id)}
      />
    {/if}
  {/if}

  {#if globalState.defaultOutput && (channels.length > 0 || missingPrimary)}
    <span class="media-control-label">{$t("channels.title")}</span>
    <span class="media-control-hint">
      {missingPrimary ? $t("channels.primary_not_playing", { name: missingPrimary.name }) : $t("channels.hint")}
    </span>
    <div class="media-device-mixer">
      {#each channels as channel (channel.appId)}
        <SoundChannel deviceId={globalState.defaultOutput.id} {channel} />
      {/each}
    </div>
  {/if}

  {#if globalState.devices.length > 0}
    <span class="media-control-label">
      {$t("devices")}
    </span>
    <div class="media-device-group">
      {#each globalState.devices as device (device.id)}
        <MediaDevice {device} {setViewDeviceId} />
      {/each}
    </div>
  {/if}

  {#if globalState.sessions.length > 0}
    <span class="media-control-label">{$t("players")}</span>
    <div class="media-control-session-list">
      {#each globalState.sessions as session (session.umid)}
        <MediaPlayer {session} />
      {/each}
    </div>
  {/if}
</div>
