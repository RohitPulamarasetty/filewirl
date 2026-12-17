<!--
  Makes the picture of a signature or initials: drawn, typed or uploaded. It is
  a visual mark only; nothing here makes a certificate signature.
-->
<script lang="ts">
  import Segmented from "./controls/Segmented.svelte";
  import TextField from "./controls/TextField.svelte";
  import { readPicture, trimmed } from "./picture";
  let { kind, ink, onmake }: { kind: "signature" | "initials"; ink: string; onmake: (picture: string, uploaded: boolean) => void } = $props();

  let method = $state<"draw" | "type" | "upload">("draw");
  let pad = $state<HTMLCanvasElement>();
  let strokes = $state(0);
  let typed = $state("");
  let error = $state("");
  let pen = false;
  const script = '"Snell Roundhand", "Segoe Script", "Lucida Handwriting", "URW Chancery L", cursive';

  const point = (e: PointerEvent) => {
    const box = pad!.getBoundingClientRect();
    return [((e.clientX - box.left) * pad!.width) / box.width, ((e.clientY - box.top) * pad!.height) / box.height] as const;
  };
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    const ctx = pad!.getContext("2d")!;
    ctx.strokeStyle = ink;
    ctx.fillStyle = ink;
    ctx.lineWidth = 4;
    ctx.lineCap = ctx.lineJoin = "round";
    const [x, y] = point(e);
    ctx.beginPath();
    ctx.arc(x, y, 2, 0, 7);
    ctx.fill();
    ctx.beginPath();
    ctx.moveTo(x, y);
    pen = true;
    strokes++;
    pad!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (!pen) return;
    const ctx = pad!.getContext("2d")!;
    ctx.lineTo(...point(e));
    ctx.stroke();
  }
  function clear() {
    pad?.getContext("2d")!.clearRect(0, 0, pad.width, pad.height);
    strokes = 0;
  }
  function make() {
    error = "";
    if (method === "draw") {
      const made = pad && trimmed(pad);
      if (!made) return void (error = "Draw in the box first.");
      onmake(made, false);
      clear();
    } else {
      const canvas = document.createElement("canvas");
      const font = `96px ${script}`;
      const measure = canvas.getContext("2d")!;
      measure.font = font;
      canvas.width = Math.min(1600, Math.ceil(measure.measureText(typed.trim()).width) + 60);
      canvas.height = 180;
      const ctx = canvas.getContext("2d")!;
      ctx.font = font;
      ctx.fillStyle = ink;
      ctx.textBaseline = "middle";
      ctx.fillText(typed.trim(), 30, 90, canvas.width - 60);
      const made = trimmed(canvas);
      if (!made) return void (error = "Type your name first.");
      onmake(made, false);
    }
  }
  async function upload(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = "";
    if (!file) return;
    error = "";
    try {
      onmake(await readPicture(file), true);
    } catch (problem) {
      error = String((problem as Error).message);
    }
  }
</script>

<div class="signature-pad">
  <Segmented label={kind === "signature" ? "Make a signature" : "Make initials"} bind:value={method} options={[{ value: "draw", label: "Draw" }, { value: "type", label: "Type" }, { value: "upload", label: "Upload" }]} />
  {#if method === "draw"}
    <canvas bind:this={pad} width="600" height="200" aria-label={`Drawing area for your ${kind}. Use Type or Upload without a pointer.`} onpointerdown={down} onpointermove={move} onpointerup={() => (pen = false)} onpointercancel={() => (pen = false)}></canvas>
    <div class="pad-actions">
      <button type="button" onclick={clear} disabled={!strokes}>Clear drawing</button>
      <button type="button" class="choose secondary" onclick={make} disabled={!strokes}>Add to page</button>
    </div>
  {:else if method === "type"}
    <TextField label={kind === "signature" ? "Your name" : "Your initials"} bind:value={typed} maxlength={kind === "signature" ? 60 : 8} />
    {#if typed.trim()}<p class="pad-typed" style:font-family={script} style:color={ink} aria-hidden="true">{typed}</p>{/if}
    <div class="pad-actions"><button type="button" class="choose secondary" onclick={make} disabled={!typed.trim()}>Add to page</button></div>
  {:else}
    <label class="file-pick">PNG or JPEG picture<input type="file" accept="image/png,image/jpeg" onchange={upload} /></label>
  {/if}
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
</div>
