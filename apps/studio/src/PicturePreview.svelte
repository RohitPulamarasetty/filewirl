<script lang="ts">
  /** One chosen picture, as the tool will read it. */
  import { requestPreview } from "./previewClient";
  import PreviewProblem from "./PreviewProblem.svelte";
  let { id, name }: { id: string; name: string } = $props();
  let picture = $state<string | null>();
  let attempt = $state(0);
  $effect(() => {
    void attempt;
    const wait = new AbortController();
    picture = undefined;
    void requestPreview(id, 1600, wait.signal).then((made) => { if (!wait.signal.aborted) picture = made; });
    return () => wait.abort();
  });
</script>

<div class="picture-preview">
  {#if picture}<img src={picture} alt={`Preview of ${name}`} />
  {:else if picture === null}<PreviewProblem text="This picture could not be shown." onretry={() => attempt++} />
  {:else}<p class="help" role="status">Opening the picture…</p>{/if}
</div>

<style>
  .picture-preview { display: grid; place-items: center; min-height: 160px; }
  .picture-preview img { display: block; max-width: 100%; max-height: min(68vh, 900px); border-radius: var(--r-md); box-shadow: 0 1px 3px rgb(0 0 0 / 0.18); }
</style>
