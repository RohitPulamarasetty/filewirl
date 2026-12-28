<script lang="ts">
  /*
   * Rendered with a finished result. Results share the settings panel, which is
   * a closed drawer on a narrow window and may be collapsed on a wide one, so
   * the workspace is told to bring the panel into view.
   */
  import { getContext, onMount } from "svelte";
  const show = getContext<(() => () => void) | undefined>("show-result");
  onMount(() => show?.());
</script>
