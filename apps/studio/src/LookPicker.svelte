<!-- Ready-made and saved colour looks. Choosing one sets the sliders below it. -->
<script lang="ts">
  import { LOOKS, MOST_LOOKS, NEUTRAL, keepLooks, sameTone, savedLooks, type Look, type Tone } from "./imageLooks";
  let { tone, onpick }: { tone: Tone; onpick: (tone: Tone) => void } = $props();
  let own = $state<Look[]>(savedLooks());
  let naming = $state(false);
  let name = $state("");
  let problem = $state("");
  let field = $state<HTMLInputElement>();
  const plain = $derived(sameTone(tone, NEUTRAL));
  const known = $derived([...LOOKS, ...own].some((l) => sameTone(l.tone, tone)));
  function start() { naming = true; name = ""; problem = ""; requestAnimationFrame(() => field?.focus()); }
  function save(event: Event) {
    event.preventDefault();
    const wanted = name.trim();
    if (!wanted) return void (problem = "Give the look a name.");
    if ([...LOOKS, ...own].some((l) => l.name.toLowerCase() === wanted.toLowerCase())) return void (problem = "That name is taken.");
    const next = [...own, { name: wanted, tone: { ...tone } }];
    if (!keepLooks(next)) return void (problem = "This look could not be saved on this computer.");
    own = next;
    naming = false;
  }
  function remove(look: Look) {
    const next = own.filter((l) => l !== look);
    if (keepLooks(next)) own = next;
  }
</script>

<div class="looks" role="group" aria-label="Looks">
  <button type="button" aria-pressed={plain} onclick={() => onpick({ ...NEUTRAL })}>Original</button>
  {#each LOOKS as look (look.name)}
    <button type="button" aria-pressed={sameTone(look.tone, tone)} onclick={() => onpick({ ...look.tone })}>{look.name}</button>
  {/each}
  {#each own as look (look.name)}
    <span class="own">
      <button type="button" aria-pressed={sameTone(look.tone, tone)} onclick={() => onpick({ ...look.tone })}>{look.name}</button>
      <button type="button" class="drop" aria-label={`Delete the look ${look.name}`} title="Delete this look" onclick={() => remove(look)}>×</button>
    </span>
  {/each}
</div>
{#if naming}
  <form class="look-name" onsubmit={save}>
    <input bind:this={field} bind:value={name} maxlength="40" aria-label="Name of the look" aria-invalid={!!problem} aria-describedby="look-problem" placeholder="Such as Product photos" onkeydown={(e) => { if (e.key === "Escape") { e.stopPropagation(); naming = false; } }} />
    <button type="submit">Save</button>
    <button type="button" onclick={() => (naming = false)}>Cancel</button>
  </form>
  {#if problem}<p class="error" id="look-problem" role="alert">{problem}</p>{/if}
{:else if !plain && !known && own.length < MOST_LOOKS}
  <button type="button" class="crop-reset" onclick={start}>Save these settings as a look</button>
{/if}

<style>
  .looks { display: flex; flex-wrap: wrap; gap: 6px; }
  .looks button, .look-name button { min-height: 30px; padding: 0 12px; border: 0; border-radius: var(--r-sm); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); color: var(--fw-ink); font: inherit; font-size: var(--t-xs, 12px); font-weight: 560; cursor: pointer; }
  .looks button:hover { background: var(--hover); }
  .looks button[aria-pressed="true"] { background: color-mix(in srgb, var(--fw-accent) 12%, var(--fw-panel)); box-shadow: inset 0 0 0 1.5px var(--fw-accent); }
  .own { display: inline-flex; }
  .own > button:first-child { border-radius: var(--r-sm) 0 0 var(--r-sm); padding-right: 8px; }
  .own .drop { min-width: 28px; padding: 0 8px 0 6px; border-radius: 0 var(--r-sm) var(--r-sm) 0; color: var(--fw-muted); }
  .look-name { display: flex; gap: 6px; }
  .look-name input { flex: 1; min-width: 0; min-height: 34px; padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--fw-panel); color: var(--fw-ink); font: inherit; }
  .look-name button { min-height: 34px; border-radius: var(--r-md); }
</style>
