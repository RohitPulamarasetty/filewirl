<script lang="ts">
  import { onMount } from "svelte";
  import NavIcon from "./NavIcon.svelte";
  import { requestPreview } from "./previewClient";
  let { id, available = true }: { id: string; available?: boolean } = $props();
  let element: HTMLSpanElement;
  let uri = $state<string | null>(null);
  onMount(() => {
    const controller = new AbortController();
    const observer = new IntersectionObserver((entries) => {
      if (available && entries.some((entry) => entry.isIntersecting)) {
        observer.disconnect();
        void requestPreview(id, 96, controller.signal, true).then((value) => {
          uri = value;
        });
      }
    });
    observer.observe(element);
    return () => {
      controller.abort();
      observer.disconnect();
    };
  });
</script>

<span bind:this={element} class="file-glyph" aria-hidden="true">
  {#if uri}<img src={uri} alt="" draggable="false" />{:else}<NavIcon
      kind="image"
    />{/if}
</span>

<style>
  .file-glyph {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    border-radius: 3px;
  }
</style>
