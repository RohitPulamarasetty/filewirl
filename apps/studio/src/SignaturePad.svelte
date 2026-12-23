<!--
  Makes the picture of a signature or initials: drawn, typed or uploaded. It is
  a visual mark only; nothing here makes a certificate signature.
-->
<script lang="ts">
  import Segmented from "./controls/Segmented.svelte";
  import TextField from "./controls/TextField.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import { readPicture, trimmed } from "./picture";
  import { signatureFonts } from "./signatureFonts";
  let { kind, ink, onmake }: { kind: "signature" | "initials"; ink: string; onmake: (picture: string, uploaded: boolean, keep: boolean) => void } = $props();

  type Stroke = { points: [number, number][]; width: number };
  let method = $state<"draw" | "type" | "upload">("draw");
  let pad = $state<HTMLCanvasElement>();
  let strokes = $state<Stroke[]>([]);
  let thickness = $state(8);
  let typed = $state("");
  let keep = $state(false);
  let error = $state("");
  let pen = false;
  const fonts = signatureFonts();
  let font = $state(fonts[0].id);
  const face = $derived(fonts.find((f) => f.id === font) ?? fonts[0]);

  // Strokes are kept as points, so one can be undone and the ink can change.
  function paint() {
    const ctx = pad?.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, pad!.width, pad!.height);
    ctx.strokeStyle = ctx.fillStyle = ink;
    ctx.lineCap = ctx.lineJoin = "round";
    for (const { points, width } of strokes) {
      ctx.lineWidth = width;
      ctx.beginPath();
      if (points.length < 3) {
        ctx.arc(points[0][0], points[0][1], width / 2, 0, 7);
        ctx.fill();
        ctx.beginPath();
      }
      ctx.moveTo(...points[0]);
      // Curves through the midpoints smooth out the pointer's corners.
      for (let i = 1; i < points.length - 1; i++) {
        const [a, b] = [points[i], points[i + 1]];
        ctx.quadraticCurveTo(a[0], a[1], (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
      }
      ctx.lineTo(...points[points.length - 1]);
      ctx.stroke();
    }
  }
  $effect(() => {
    void [ink, strokes.length, pad];
    paint();
  });
  const point = (e: PointerEvent): [number, number] => {
    const box = pad!.getBoundingClientRect();
    return [((e.clientX - box.left) * pad!.width) / box.width, ((e.clientY - box.top) * pad!.height) / box.height];
  };
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    strokes.push({ points: [point(e)], width: thickness });
    pen = true;
    pad!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (!pen) return;
    strokes[strokes.length - 1].points.push(point(e));
    paint();
  }
  function make() {
    error = "";
    if (method === "draw") {
      const made = pad && trimmed(pad);
      if (!made) return void (error = "Draw in the box first.");
      onmake(made, false, keep);
      strokes = [];
    } else {
      const canvas = document.createElement("canvas");
      const style = `${face.style} 160px ${face.family}`;
      const measure = canvas.getContext("2d")!;
      measure.font = style;
      canvas.width = Math.min(2400, Math.ceil(measure.measureText(typed.trim()).width) + 160);
      canvas.height = 320;
      const ctx = canvas.getContext("2d")!;
      ctx.font = style;
      ctx.fillStyle = ink;
      ctx.textBaseline = "middle";
      ctx.fillText(typed.trim(), 80, 160, canvas.width - 160);
      const made = trimmed(canvas);
      if (!made) return void (error = "Type your name first.");
      onmake(made, false, keep);
    }
  }
  async function upload(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = "";
    if (!file) return;
    error = "";
    try {
      onmake(await readPicture(file), true, keep);
    } catch (problem) {
      error = String((problem as Error).message);
    }
  }
</script>

<div class="signature-pad">
  <Segmented label={kind === "signature" ? "Make a signature" : "Make initials"} bind:value={method} options={[{ value: "draw", label: "Draw" }, { value: "type", label: "Type" }, { value: "upload", label: "Upload" }]} />
  {#if method === "draw"}
    <div class="pad-paper">
      <canvas bind:this={pad} width="1200" height="400" aria-label={`Drawing area for your ${kind}. Use Type or Upload without a pointer.`} onpointerdown={down} onpointermove={move} onpointerup={() => (pen = false)} onpointercancel={() => (pen = false)}></canvas>
      {#if !strokes.length}<span aria-hidden="true">Sign here</span>{/if}
    </div>
    <Segmented label="Pen" bind:value={thickness} options={[{ value: 5, label: "Fine" }, { value: 8, label: "Medium" }, { value: 13, label: "Bold" }]} />
    <div class="pad-actions">
      <button type="button" onclick={() => strokes.pop()} disabled={!strokes.length}>Undo stroke</button>
      <button type="button" onclick={() => (strokes = [])} disabled={!strokes.length}>Clear drawing</button>
    </div>
  {:else if method === "type"}
    <TextField label={kind === "signature" ? "Your name" : "Your initials"} bind:value={typed} maxlength={kind === "signature" ? 60 : 8} />
    <div class="pad-faces" role="radiogroup" aria-label="Lettering">
      {#each fonts as option (option.id)}
        <label class:chosen={font === option.id}>
          <input type="radio" name={`lettering-${kind}`} value={option.id} bind:group={font} aria-label={option.name} />
          <span style:font={`${option.style} 26px ${option.family}`} style:color={ink} aria-hidden="true">{typed.trim() || (kind === "signature" ? "Your name" : "AB")}</span>
        </label>
      {/each}
    </div>
  {:else}
    <label class="file-pick">PNG, JPEG or WebP picture<input type="file" accept="image/png,image/jpeg,image/webp" onchange={upload} /></label>
    <p class="help">A photo of a signature on white paper works: its background is removed.</p>
  {/if}
  <Toggle label="Keep it on this computer to use again" bind:checked={keep} />
  {#if method !== "upload"}<button type="button" class="choose secondary" onclick={make} disabled={method === "draw" ? !strokes.length : !typed.trim()}>Add to page</button>{/if}
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
</div>
