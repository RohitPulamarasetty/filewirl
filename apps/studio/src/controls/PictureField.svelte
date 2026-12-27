<!-- Chooses a picture from disk. The browser's own file control stays underneath, so
     the keyboard, screen readers and dropping a file on it work as usual. -->
<script lang="ts">
  let {
    label,
    button = "Choose picture…",
    onpick,
  }: {
    label: string;
    button?: string;
    onpick: (e: Event & { currentTarget: HTMLInputElement }) => void;
  } = $props();
</script>

<label class="picture-field">
  <span class="field-label">{label}</span>
  <span class="picture-button" aria-hidden="true">{button}</span>
  <input type="file" accept="image/png,image/jpeg,image/webp" aria-label={`${button.replace("…", "")}. ${label}`} onchange={onpick} />
</label>
