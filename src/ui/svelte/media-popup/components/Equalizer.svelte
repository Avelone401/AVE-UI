<script lang="ts">
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import type { Equalizer } from "@seelen-ui/lib/types";
  import { throttle } from "lodash";
  import { bandLabel, gainLabel, isAttached, type PresetId, presetOf, PRESETS, withGain } from "../equalizer";
  import { t } from "../i18n";

  interface Props {
    deviceId: string;
  }

  let { deviceId }: Props = $props();

  // asked every time the view opens: Equalizer APO is a separate program, it can be installed or
  // attached to other devices meanwhile
  let equalizer = $state<Equalizer | null>(null);
  invoke(SeelenCommand.GetEqualizer)
    .then((value) => (equalizer = value))
    .catch(console.error);

  let failed = $state(false);

  const preset = $derived(presetOf(equalizer?.gains ?? []));

  // Equalizer APO reads its files again on every change
  const save = throttle((enabled: boolean, gains: number[]) => {
    invoke(SeelenCommand.SetEqualizer, { enabled, gains })
      .then(() => (failed = false))
      .catch((error) => {
        console.error(error);
        failed = true;
      });
  }, 120);

  function change(enabled: boolean, gains: number[]) {
    if (!equalizer) return;
    equalizer.enabled = enabled;
    equalizer.gains = gains;
    save(enabled, [...gains]);
  }
</script>

{#if equalizer}
  <div class="media-equalizer">
    <div class="media-equalizer-header">
      <span class="media-control-label">{$t("equalizer.title")}</span>

      {#if equalizer.installed}
        <select
          data-skin="default"
          aria-label={$t("equalizer.preset")}
          value={preset}
          onchange={(e) => change(true, [...PRESETS[e.currentTarget.value as PresetId]])}
        >
          {#each Object.keys(PRESETS) as id (id)}
            <option value={id}>{$t(`equalizer.presets.${id}`)}</option>
          {/each}
          {#if preset === "custom"}
            <option value="custom">{$t("equalizer.presets.custom")}</option>
          {/if}
        </select>

        <input
          type="checkbox"
          data-skin="switch"
          aria-label={$t("equalizer.title")}
          checked={equalizer.enabled}
          onchange={(e) => change(e.currentTarget.checked, equalizer!.gains)}
        />
      {/if}
    </div>

    {#if !equalizer.installed}
      <span class="media-control-hint">{$t("equalizer.not_installed")}</span>
      <button
        data-skin="default"
        onclick={() => invoke(SeelenCommand.OpenFile, { path: "https://sourceforge.net/projects/equalizerapo/" })}
      >
        {$t("equalizer.get")}
      </button>
    {:else}
      {#if !isAttached(deviceId, equalizer.devices)}
        <span class="media-control-hint">{$t("equalizer.not_attached")}</span>
        <button data-skin="default" onclick={() => invoke(SeelenCommand.OpenEqualizerDevices)}>
          {$t("equalizer.choose_devices")}
        </button>
      {/if}

      {#if failed}
        <span class="media-control-hint">{$t("equalizer.failed")}</span>
      {/if}

      <div class="media-equalizer-bands" data-enabled={equalizer.enabled}>
        {#each equalizer.bands as hz, band (hz)}
          {@const gain = equalizer.gains[band] ?? 0}
          <label class="media-equalizer-band">
            <span>{gainLabel(gain)}</span>
            <!-- moving it turns the equalizer on, otherwise nothing would be heard -->
            <input
              type="range"
              data-skin="flat"
              data-orientation="vertical"
              aria-label={`${hz} Hz`}
              min={-equalizer.maxGain}
              max={equalizer.maxGain}
              step={1}
              value={gain}
              oninput={(e) => change(true, withGain(equalizer!.gains, band, Number(e.currentTarget.value)))}
              ondblclick={() => change(true, withGain(equalizer!.gains, band, 0))}
            />
            <span>{bandLabel(hz)}</span>
          </label>
        {/each}
      </div>
    {/if}
  </div>
{/if}
