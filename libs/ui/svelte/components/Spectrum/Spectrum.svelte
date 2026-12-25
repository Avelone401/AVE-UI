<script lang="ts">
  import { invoke, SeelenCommand, SeelenEvent, subscribe, Widget } from "@seelen-ui/lib";
  import type { AudioSpectrum } from "@seelen-ui/lib/types";
  import { whileVisible } from "libs/ui/svelte/utils/whileVisible.ts";
  import { follow } from "libs/ui/utils/follow.ts";
  import { layoutBars, toBars } from "./bars.ts";

  interface Props {
    /** Width of each bar, in CSS pixels. */
    bar?: number;
    /** Space between the bars, in CSS pixels. */
    gap?: number;
  }

  /** The sound that the computer is playing, as bars that go from the low to the high tones. */
  let { bar = 2, gap = 1 }: Props = $props();

  let canvas: HTMLCanvasElement;
  let bands: number[] = [];

  function draw() {
    const context = canvas?.getContext("2d");
    if (!context) return;

    const { width, height } = canvas;
    const toPixels = (size: number) => Math.max(Math.round(size * window.devicePixelRatio), 1);
    const [barWidth, gapWidth, minHeight] = [toPixels(bar), toPixels(gap), toPixels(1)];
    const { count, start } = layoutBars(width, barWidth, gapWidth);

    context.clearRect(0, 0, width, height);
    context.fillStyle = getComputedStyle(canvas).color;
    toBars(bands, count).forEach((level, index) => {
      const barHeight = Math.max(Math.round((level * height) / 100), minHeight);
      context.fillRect(start + index * (barWidth + gapWidth), height - barHeight, barWidth, barHeight);
    });
  }

  // drawn on the real pixels, so every bar is sharp and has the same size
  $effect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const size = entry?.devicePixelContentBoxSize[0];
      if (!size) return;
      canvas.width = size.inlineSize;
      canvas.height = size.blockSize;
      draw();
    });
    observer.observe(canvas, { box: "device-pixel-content-box" });
    return () => observer.disconnect();
  });

  // the sound is only analyzed while someone can see it
  $effect(() =>
    whileVisible(Widget.self, () =>
      follow<AudioSpectrum>({
        subscribe: (cb) => subscribe(SeelenEvent.MediaSpectrum, ({ payload }) => cb(payload)),
        load: () => invoke(SeelenCommand.GetMediaSpectrum),
        onValue: (spectrum) => {
          bands = spectrum.bands;
          draw();
        },
        onError: console.error,
      }))
  );
</script>

<canvas bind:this={canvas} class="spectrum" aria-hidden="true"></canvas>

<style>
  .spectrum {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>
