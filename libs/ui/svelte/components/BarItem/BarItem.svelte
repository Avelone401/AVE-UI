<script lang="ts">
  import type { ToolbarItem } from "@seelen-ui/lib/types";
  import type { createSortable } from "@dnd-kit/svelte/sortable";
  import { evalActionSanboxed } from "./Evaluated/actionEvaluator.ts";
  import { getBarItemHost } from "./host.ts";
  import { styleToString } from "./style.ts";
  import { createRemoteDataResolver } from "./remoteData.svelte.ts";
  import { percent } from "libs/ui/svelte/utils/i18n.ts";
  import { resolveScopes } from "libs/ui/svelte/utils/scopes.svelte.ts";
  import {
    compileSandboxed,
    evalSanboxed,
    evalToStr,
    getSystemTokens,
    getThemeTokens,
  } from "libs/ui/svelte/utils/sandbox.ts";
  import { prefersDarkColorScheme } from "libs/ui/svelte/runes/DarkMode.svelte.ts";
  import { dateState } from "libs/ui/svelte/runes/date.svelte.ts";
  import { CssHandled } from "libs/ui/svelte/utils/animations.ts";
  import { evalComponentSandboxed } from "./Evaluated/definitions.ts";
  import UnknownEvaluatedComponent from "./Evaluated/Unknown.svelte";

  interface Props {
    module: ToolbarItem;
    sortable?: ReturnType<typeof createSortable> | null;
    pluginId?: string;
    placement: string;
  }

  let { module: self, sortable = null, pluginId, placement }: Props = $props();

  const host = getBarItemHost();
  const noopAttach = () => {};

  // ── Scope computation ────────────────────────────────────────────────────

  let fetchedData = createRemoteDataResolver(() => self.remoteData ?? {});

  const _scopeResult = $derived(resolveScopes(self.scopes, { userSourceName: host.userSourceName }));
  const fetching = $derived(_scopeResult.fetching);
  const scope = $derived.by(() => ({
    ..._scopeResult.data,
    ...fetchedData,
    self: { id: self.id, placement },
    position: host.position, // @deprecated remove after v3
    toolbar: { position: host.position },
    t: host.t,
    formatPercent: (value: number) => $percent(value),
  }));

  // ── Sandboxed code evaluation ────────────────────────────────────────────

  let canvas = $state<HTMLCanvasElement | null>(null);

  const contentExec = $derived(compileSandboxed(self.template));
  const renderExec = $derived(compileSandboxed(self.render));
  const tooltipExec = $derived(compileSandboxed(self.tooltip));
  const badgeExec = $derived(compileSandboxed(self.badge));

  const onClickExec = $derived(compileSandboxed(self.onClick));
  const onWheelUpExec = $derived(compileSandboxed(self.onWheelUp));
  const onWheelDownExec = $derived(compileSandboxed(self.onWheelDown));

  const content = $derived(self.render ? null : evalComponentSandboxed(contentExec, scope));
  const tooltip = $derived(evalToStr(evalComponentSandboxed(tooltipExec, scope)));
  const badge = $derived(evalToStr(evalComponentSandboxed(badgeExec, scope)));

  const canvasWidth = $derived(
    self.canvasSize ? `${self.canvasSize}px` : "var(--config-item-size)",
  );

  // ── Others derives ───────────────────────────────────────────────────────

  const isClock = $derived(self.scopes.some((scope) => scope.toLowerCase() === "date"));
  const showsSecondsOnHover = $derived(isClock && placement !== "right");

  const itemStyle = $derived(
    styleToString({
      ...self.style,
      ...(sortable?.isDragging ? { opacity: 0.2 } : {}),
    }),
  );

  // ── Event handlers ───────────────────────────────────────────────────────

  function handleClick() {
    evalActionSanboxed(host, self.id, onClickExec, scope);
  }

  function handleContextMenu(e: MouseEvent) {
    if (!host.openItemMenu) return;
    e.stopPropagation();
    host.openItemMenu(self.id);
  }

  function handleWheel(e: WheelEvent) {
    evalActionSanboxed(host, self.id, e.deltaY < 0 ? onWheelUpExec : onWheelDownExec, scope);
  }

  // a clock that is taken out of the bar doesn't say that the mouse left it
  $effect(() => (showsSecondsOnHover ? () => dateState.setHovered(false) : undefined));

  $effect(() => {
    if (!self.render || !renderExec || !canvas) return;

    canvas.width = canvas.clientWidth * window.devicePixelRatio;
    canvas.height = canvas.clientHeight * window.devicePixelRatio;

    const computed = getComputedStyle(canvas);
    evalSanboxed(renderExec, {
      ...scope,
      isDarkMode: prefersDarkColorScheme.value,
      systemTokens: getSystemTokens(computed),
      themeTokens: getThemeTokens(computed),
      canvas: {
        getContext: (contextId: string) => canvas!.getContext(contextId),
        width: canvas.width,
        height: canvas.height,
      },
    });
  });
</script>

{#if !fetching && (content || self.render)}
  {#if self.id.startsWith("hardcoded-separator")}
    <div {@attach sortable?.attach ?? noopAttach} class="ft-bar-separator"></div>
  {:else}
    <div
      id={self.id}
      {@attach sortable?.attach ?? noopAttach}
      role="button"
      tabindex="0"
      data-plugin-id={pluginId}
      data-dragging={sortable?.isDragging}
      data-tooltip={tooltip}
      data-tooltip-align-x="Center"
      data-tooltip-align-y={host.popupAlignY}
      data-tooltip-origin-y={host.tooltipY}
      style={itemStyle}
      class="ft-bar-item"
      class:ft-bar-item-clickable={!!self.onClick}
      onclick={handleClick}
      onwheel={self.onWheelUp || self.onWheelDown ? handleWheel : undefined}
      onpointermove={showsSecondsOnHover ? () => dateState.setHovered(true) : undefined}
      onpointerleave={showsSecondsOnHover ? () => dateState.setHovered(false) : undefined}
      oncontextmenu={handleContextMenu}
      onkeypress={() => {}}
      transition:CssHandled|global={{
        enabled() {
          return !!sortable && !sortable.isDragging;
        },
      }}
    >
      <div class="ft-bar-item-content">
        {#if self.render}
          <canvas bind:this={canvas} class="ft-bar-item-canvas" style:width={canvasWidth}></canvas>
        {:else}
          <UnknownEvaluatedComponent parentId={self.id} {content} />
        {/if}
      </div>

      {#if badge}
        <div class="ft-bar-item-badge" transition:CssHandled>{badge}</div>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .ft-bar-item-canvas {
    display: block;
    height: var(--config-item-size);
  }
</style>
