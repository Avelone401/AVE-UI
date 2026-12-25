<script lang="ts">
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import Icon from "libs/ui/svelte/components/Icon/Icon.svelte";
  import { type DeviceUse, getDeviceUses, type SoundDevice } from "../devices.ts";
  import { t } from "../i18n";

  interface Props {
    device: SoundDevice;
    setViewDeviceId: (id: string) => void;
  }

  let { device, setViewDeviceId }: Props = $props();

  const uses = $derived(getDeviceUses(device));

  const looks = {
    media: { icon: "IoMusicalNotes", label: "device.multimedia", missing: "device.no_output" },
    calls: { icon: "IoCall", label: "device.comunications", missing: "device.no_output" },
    microphone: { icon: "IoMicOutline", label: "device.microphone", missing: "device.no_input" },
  } as const;

  async function setDefault({ id, roles }: DeviceUse) {
    try {
      for (const role of roles) {
        await invoke(SeelenCommand.MediaSetDefaultDevice, { id: id!, role });
      }
    } catch (e) {
      console.error(e);
    }
  }
</script>

{#snippet icon(use: DeviceUse["use"])}
  <Icon iconName={looks[use].icon} style={use === "calls" ? "transform: scaleX(-1)" : undefined} />
{/snippet}

<div class="media-device">
  <div data-behavior="group">
    {#each uses as entry (entry.use)}
      {#if entry.id}
        <button
          data-skin={entry.isActive ? "solid" : "default"}
          aria-pressed={entry.isActive}
          onclick={() => setDefault(entry)}
          title={$t(looks[entry.use].label)}
        >
          {@render icon(entry.use)}
        </button>
      {:else}
        <span class="media-device-missing" title={$t(looks[entry.use].missing)}>
          {@render icon(entry.use)}
        </span>
      {/if}
    {/each}
  </div>
  <span class="media-device-name" title={device.fullName}>{device.name}</span>
  <button data-skin="transparent" onclick={() => setViewDeviceId(device.id)}>
    <Icon iconName="RiEqualizerLine" />
  </button>
</div>
