<script lang="ts">
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import FileIcon from "libs/ui/svelte/components/Icon/FileIcon.svelte";
  import { hasPreview } from "../state/filePreviews.ts";

  interface Props {
    path: string;
    displayName: string;
    /** Leaves the space of the preview, so all the files of a list are aligned. */
    withPreview: boolean;
  }

  let { path, displayName, withPreview }: Props = $props();

  let preview = $state<string | null>(null);

  function selectFileOnExplorer() {
    invoke(SeelenCommand.SelectFileOnExplorer, { path });
  }

  /** The preview is requested when the file is about to be seen, there can be thousands of them. */
  function loadPreviewOnceVisible(box: HTMLElement) {
    if (!hasPreview(path)) return;

    const observer = new IntersectionObserver(async (entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      const size = Math.ceil(Math.max(box.clientWidth, box.clientHeight) * devicePixelRatio);
      preview = await invoke(SeelenCommand.GetFileThumbnail, { path, size });
    });
    observer.observe(box);
    return () => observer.disconnect();
  }
</script>

<button class="user-file" onclick={selectFileOnExplorer} title={path}>
  {#if withPreview}
    <span class="user-file-preview" {@attach loadPreviewOnceVisible}>
      {#if preview}
        <img src="data:image/webp;base64,{preview}" alt="" />
      {:else}
        <FileIcon class="user-file-icon" {path} lazy />
      {/if}
    </span>
  {:else}
    <FileIcon class="user-file-icon" {path} lazy />
  {/if}
  <div class="user-file-label">{displayName}</div>
  <!-- <div class="user-file-date">{lastAccessTime}</div> -->
</button>
