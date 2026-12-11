<script lang="ts">
  import { imageInputs } from "./files";
  import { isMac } from "./interfaceScale";
  import { formatBytes } from "./pdfPages";
  import DropStart from "./DropStart.svelte";
  import { explain } from "./errors";
  import OperationIcon from "./OperationIcon.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import ImageThumbnail from "./ImageThumbnail.svelte";
  import { requestPreview } from "./previewClient";
  import { untrack, tick } from "svelte";
  type FileItem={id:string;name:string;info:{width:number;height:number;editable:boolean;format:string}};
  type Placement={input_index:number;x:number;y:number;width:number;height:number;clip:number[]};
  type Page={width:number;height:number;placements:Placement[]};
  type Saved={id:string;name:string;pages:number;images:number;bytes:number;files:number;directory:boolean};
  let {files,onchoose,onclear,onsaved,busy=$bindable(false),smoke=false,hovering=false}=$props<{hovering?:boolean;files:FileItem[];onchoose:(append?:boolean)=>void;onclear?:()=>void;onsaved?:(saved:Saved)=>void;busy?:boolean;smoke?:boolean}>();
  let order=$state<string[]>([]), rotations=$state<Record<string,number>>({}), removed=$state<string[]>([]);
  let paper=$state("a4"),orientation=$state("auto"),margin=$state(10),fit=$state("fit"),columns=$state(1),rows=$state(1),gap=$state(5);
  let customWidth=$state(210),customHeight=$state(297),dpi=$state(96),alignment=$state("center"),background=$state("#ffffff");
  let separate=$state(false),lossy=$state(false),quality=$state(85),pageNumbers=$state(false),title=$state(""),author=$state("");
  let directory=$state<{id:string;name:string}|null>(null),mode=$state("originals");
  let pages=$state<Page[]>([]),layoutError=$state(""),error=$state(""),status=$state(""),saved=$state<Saved|null>(null),stage=$state("");
  let completed=$state(0),total=$state(0),planning=$state(false),dragged=$state<string|null>(null),pageIndex=$state(0);
  let previews=$state<Record<string,string>>({});let ticket=0;let plannedSignature=$state("");
  let makeButton=$state<HTMLButtonElement>();let smokeStarted=false;let savedSignature=$state("");
  $effect(()=>{const ids=files.map((f:FileItem)=>f.id);untrack(()=>{order=[...order.filter(id=>ids.includes(id)),...ids.filter((id:string)=>!order.includes(id))];removed=removed.filter(id=>ids.includes(id));});});
  const ordered:FileItem[]=$derived(order.filter(id=>!removed.includes(id)).map(id=>files.find((f:FileItem)=>f.id===id)).filter((f):f is FileItem=>!!f));
  const items=$derived(ordered.map(f=>({id:f.id,rotate:rotations[f.id]??0})));
  const options=$derived({paper:paper==="custom"?{kind:paper,width_mm:customWidth,height_mm:customHeight}:{kind:paper},orientation,margin_mm:margin,fit,alignment,background:[1,3,5].map(i=>parseInt(background.slice(i,i+2),16)),columns:separate||paper==="image"?1:columns,rows:separate||paper==="image"?1:rows,gap_mm:gap,dpi,jpeg_quality:lossy?quality:null,page_numbers:pageNumbers,title:title.trim()||null,author:author.trim()||null,separate});
  const signature=$derived(JSON.stringify({items,options}));
  const formValid=$derived(Number.isFinite(margin)&&margin>=0&&Number.isFinite(gap)&&gap>=0&&Number.isInteger(options.columns)&&options.columns>0&&Number.isInteger(options.rows)&&options.rows>0&&(paper!=="custom"||(Number.isFinite(customWidth)&&customWidth>0&&Number.isFinite(customHeight)&&customHeight>0))&&(paper!=="image"||(Number.isInteger(dpi)&&dpi>0))&&(!lossy||(Number.isInteger(quality)&&quality>=1&&quality<=100)));
  const valid=$derived(formValid&&ordered.length>0&&!planning&&!layoutError&&plannedSignature===signature&&(mode!=="folder"||!!directory));
  const page=$derived(pages[Math.min(pageIndex,Math.max(0,pages.length-1))]);
  $effect(()=>{const input=items,settings=options,sig=signature;const run=++ticket;planning=true;layoutError="";pageIndex=0;
    if(!input.length||!formValid){pages=[];planning=false;plannedSignature=sig;return;}
    // Debounce numeric editing; stale geometry can never enable Save.
    const timer=setTimeout(()=>{void invoke<Page[]>("image_pdf_layout",{items:input,options:settings}).then(result=>{if(run===ticket){pages=result;plannedSignature=sig;}}).catch(e=>{if(run===ticket){layoutError=explain(e);pages=[];}}).finally(()=>{if(run===ticket)planning=false;});},120);
    return()=>clearTimeout(timer);
  });
  $effect(()=>{const current=page;const selected=ordered;if(!current){previews={};return;}const controller=new AbortController();
    // Retain only the visible page. Grid thumbnails share a bounded pixel budget.
    const ids=new Set(current.placements.map(p=>selected[p.input_index]?.id).filter(Boolean));
    untrack(()=>{previews=Object.fromEntries(Object.entries(previews).filter(([id])=>ids.has(id)));});
    const edge=Math.max(32,Math.min(640,Math.floor(Math.sqrt(2_000_000/Math.max(1,ids.size)))));
    void (async()=>{for(const id of ids){if(controller.signal.aborted)break;try{const src=await requestPreview(id,edge,controller.signal);if(src&&!controller.signal.aborted)previews={...previews,[id]:src};}catch{}}})();
    return()=>controller.abort();
  });
  $effect(()=>{if(smoke&&valid&&!smokeStarted){smokeStarted=true;void tick().then(()=>makeButton?.click());}});
  function move(id:string,offset:number){if(busy)return;const list=[...order],index=list.indexOf(id),next=index+offset;if(next<0||next>=list.length)return;[list[index],list[next]]=[list[next],list[index]];order=list;status="Image order updated.";}
  function drop(id:string){if(!dragged||busy)return;const list=order.filter(x=>x!==dragged),target=list.indexOf(id);list.splice(target,0,dragged);order=list;dragged=null;status="Image order updated.";}
  async function folder(){try{directory=await invoke("choose_output_directory");}catch(e){error=explain(e);}}
  async function make(){if(!valid||busy)return;const exportingSignature=signature;busy=true;error="";status="Preparing your PDF…";stage="waiting";completed=0;total=ordered.length;const progress=new Channel<{stage:string;completed?:number;total?:number}>();progress.onmessage=p=>{stage=p.stage;completed=p.completed??completed;total=p.total??total;status=stage==="validating"?"Checking the PDF and its images…":stage==="committing"?"Saving the verified result…":stage==="waiting"?"Waiting for another job…":`Preparing images · ${completed} of ${total}`;};try{saved=await invoke<Saved>("create_image_pdf",{items,options,outputDirectoryId:mode==="folder"?directory?.id:null,progress});savedSignature=exportingSignature;onsaved?.(saved);status=`${saved.pages} page${saved.pages===1?"":"s"} ready. Originals unchanged.`;}catch(e){error=explain(e);status="No new result was published. Your originals are unchanged.";}finally{busy=false;stage="";}}
  async function cancel(){status="Stopping at a safe checkpoint…";await invoke("cancel_job");}
  async function access(action:string){if(!saved)return;try{await invoke(action,{id:saved.id});}catch(e){error=explain(e);}}
</script>
<section class="heading"><div><span class="heading-icon"><OperationIcon kind="pdf" size={36} /></span><h1 tabindex="-1">Images to PDF</h1><p>Arrange your images. Choose a page style. Save a new document.</p></div>{#if files.length}<div class="selection-bar"><span class="selection-count">{files.length} {files.length===1?"image":"images"} selected</span>{#if onclear}<button class="text-link" onclick={onclear} disabled={busy}>Clear</button>{/if}<button class="choose" onclick={()=>onchoose(true)} disabled={busy}>+ Add images</button></div>{/if}</section>
{#if !files.length}
  <DropStart icon="pdf" title="Drop images here" label="Choose images" {hovering} note={`One document from any mix of ${imageInputs(isMac).join(", ")}.`}>
    {#snippet actions()}<button class="choose" onclick={()=>onchoose(false)}>Choose images</button>{/snippet}
  </DropStart>
{:else}
  <div class="pdf-workspace">
    <section class="pdf-order" aria-label="PDF image order"><div class="section-title">IMAGES · {ordered.length}</div><p class="help">Drag to reorder, or use the arrow buttons.</p>
      {#each ordered as file,i (file.id)}<div class="pdf-order-item" draggable={!busy} ondragstart={e=>{dragged=file.id;if(e.dataTransfer){e.dataTransfer.effectAllowed="move";e.dataTransfer.setData("text/plain",file.id);}}} ondragend={()=>dragged=null} ondragover={e=>{e.preventDefault();if(e.dataTransfer)e.dataTransfer.dropEffect="move";}} ondrop={e=>{e.preventDefault();drop(file.id);}} role="group" aria-label={`Image ${i+1}: ${file.name}`}>
        <ImageThumbnail id={file.id} available={file.info.editable}/><span class="pdf-file-name">{file.name}<small>{file.info.width} × {file.info.height}</small></span>
        <div class="pdf-order-actions"><button title="Move earlier" aria-label={`Move ${file.name} earlier`} disabled={busy||i===0} onclick={()=>move(file.id,-1)}>↑</button><button title="Move later" aria-label={`Move ${file.name} later`} disabled={busy||i===ordered.length-1} onclick={()=>move(file.id,1)}>↓</button><button title="Rotate clockwise" aria-label={`Rotate ${file.name}`} disabled={busy} onclick={()=>rotations={...rotations,[file.id]:((rotations[file.id]??0)+90)%360}}>↻</button><button title="Remove from PDF" aria-label={`Remove ${file.name} from PDF`} disabled={busy} onclick={()=>{removed=[...removed,file.id];}}>×</button></div>
      </div>{/each}
      {#if removed.length}<button class="crop-reset" onclick={()=>removed=[]} disabled={busy}>Restore removed images</button>{/if}
    </section>
    <section class="pdf-preview" aria-label="PDF layout preview">
      <div class="preview-toolbar"><span>LAYOUT PREVIEW</span><span>{pages.length} page{pages.length===1?"":"s"}</span></div>
      {#if page}<div class="pdf-page" style:aspect-ratio={`${page.width}/${page.height}`} style:max-width={`min(520px, calc(65vh * ${page.width/page.height}))`} style:background={background}>
        {#each page.placements as p}{@const file=ordered[p.input_index]}{@const rotate=rotations[file?.id]??0}
          <div class="pdf-clip" style:left={`${p.clip[0]/page.width*100}%`} style:top={`${(page.height-p.clip[1]-p.clip[3])/page.height*100}%`} style:width={`${p.clip[2]/page.width*100}%`} style:height={`${p.clip[3]/page.height*100}%`}>
            {#if file&&previews[file.id]}<div class="pdf-image-box" style:left={`${(p.x-p.clip[0])/p.clip[2]*100}%`} style:top={`${(p.clip[1]+p.clip[3]-p.y-p.height)/p.clip[3]*100}%`} style:width={`${p.width/p.clip[2]*100}%`} style:height={`${p.height/p.clip[3]*100}%`}>
              <img src={previews[file.id]} alt={file.name} style:transform={`rotate(${rotate}deg)`} style:width={rotate%180?`${p.height/p.width*100}%`:"100%"} style:height={rotate%180?`${p.width/p.height*100}%`:"100%"}/>
            </div>{:else}<span class="pdf-thumbnail-pending">{file?.name??"Preparing image"}</span>{/if}
          </div>
        {/each}
        {#if pageNumbers}<svg class="pdf-number-layer" viewBox={`0 0 ${page.width} ${page.height}`} aria-hidden="true"><text x={page.width/2} y={page.height-margin*72/25.4/2+3} text-anchor="middle" font-family="Helvetica, Arial, sans-serif" font-size="10" fill="black">{separate?1:pageIndex+1}</text></svg>{/if}
      </div>{:else}<p class="help">{planning?"Updating layout…":"Choose a valid page layout to preview it."}</p>{/if}
      {#if pages.length>1}<div class="pdf-page-controls"><button disabled={pageIndex===0} aria-label="Previous page" onclick={()=>pageIndex--}>←</button><span>Page {pageIndex+1} of {pages.length}</span><button disabled={pageIndex>=pages.length-1} aria-label="Next page" onclick={()=>pageIndex++}>→</button></div>{/if}
      <p class="help">Layout preview uses scaled images. Export embeds the full-resolution originals, converted to sRGB.</p>
    </section>
    <section class="pdf-settings" aria-label="PDF settings"><fieldset disabled={busy}>
      <legend>Page layout</legend>
      <div class="input-row"><span aria-hidden="true">Export</span><ChoiceSelect label="Export" bind:value={separate} options={[{ value: false, label: "One combined PDF" }, { value: true, label: "Individual PDFs in a folder" }]} /></div>
      <div class="input-row"><span aria-hidden="true">Page size</span><ChoiceSelect label="Page size" bind:value={paper} options={[{ value: "a4", label: "A4" }, { value: "a3", label: "A3" }, { value: "a5", label: "A5" }, { value: "letter", label: "Letter" }, { value: "legal", label: "Legal" }, { value: "image", label: "Original image dimensions" }, { value: "custom", label: "Custom size" }]} /></div>
      {#if paper==="custom"}<label class="input-row">Page width (mm)<input type="number" min="1" max="5080" bind:value={customWidth}/></label><label class="input-row">Page height (mm)<input type="number" min="1" max="5080" bind:value={customHeight}/></label>{/if}
      <div class="input-row"><span aria-hidden="true">Orientation</span><ChoiceSelect label="Orientation" bind:value={orientation} options={[{ value: "auto", label: "Automatic" }, { value: "portrait", label: "Portrait" }, { value: "landscape", label: "Landscape" }]} /></div>
      <label class="input-row">Margins (mm)<input type="number" min="0" max="5080" step="0.5" bind:value={margin}/></label>
      <div class="input-row"><span aria-hidden="true">Image fit</span><ChoiceSelect label="Image fit" bind:value={fit} options={[{ value: "fit", label: "Fit entire image" }, { value: "fill", label: "Fill (crop edges)" }, { value: "stretch", label: "Stretch to fit" }]} /></div>
      <details class="edit-disclosure"><summary>More page options</summary>
        {#if !separate&&paper!=="image"}<label class="input-row">Images across<input type="number" min="1" max="65535" bind:value={columns}/></label><label class="input-row">Images down<input type="number" min="1" max="65535" bind:value={rows}/></label><label class="input-row">Spacing (mm)<input type="number" min="0" step="0.5" bind:value={gap}/></label>{/if}
        <div class="input-row"><span aria-hidden="true">Alignment</span><ChoiceSelect label="Alignment" bind:value={alignment} options={[{ value: "center", label: "Centre" }, { value: "top_left", label: "Top left" }, { value: "top", label: "Top" }, { value: "top_right", label: "Top right" }, { value: "left", label: "Left" }, { value: "right", label: "Right" }, { value: "bottom_left", label: "Bottom left" }, { value: "bottom", label: "Bottom" }, { value: "bottom_right", label: "Bottom right" }]} /></div>
        <label class="input-row">Page background<input type="color" bind:value={background}/></label>
        {#if paper==="image"}<label class="input-row">Page scale (DPI)<input type="number" min="1" max="65535" bind:value={dpi}/></label><p class="help">DPI changes the physical page size, not image resolution.</p>{/if}
        <label class="check"><input type="checkbox" bind:checked={pageNumbers}/> Add page numbers</label>
        <label class="check"><input type="checkbox" bind:checked={lossy}/> Use JPEG compression for smaller PDFs</label>
        {#if lossy}<label class="input-row">JPEG quality<input type="number" min="1" max="100" bind:value={quality}/></label><p class="help">Image colours may change. Transparency stays lossless.</p>{:else}<p class="help">Lossless image storage keeps the decoded pixels. Images with supported colour profiles are converted to sRGB.</p>{/if}
        <label class="input-row">PDF title<input maxlength="1000" bind:value={title}/></label><label class="input-row">PDF author<input maxlength="1000" bind:value={author}/></label>
      </details>
      <div class="input-row"><span aria-hidden="true">Save PDF</span><ChoiceSelect label="Save PDF" bind:value={mode} options={[{ value: "originals", label: "Beside the first image" }, { value: "folder", label: "Selected folder" }]} /></div>
      {#if mode==="folder"}<button class="crop-reset" onclick={folder}>{directory?`Change ${directory.name}`:"Choose output folder"}</button>{/if}
      <p class="help">Originals and existing files are never replaced. Source EXIF/GPS data is omitted. SVG text uses Filewirl Sans; outline text before import to keep exact lettering.</p>
    </fieldset>
      {#if !formValid}<p class="error" role="alert">Enter valid page dimensions, spacing and quality values.</p>{/if}
      {#if layoutError}<p class="error" role="alert">{layoutError}</p>{/if}
      <button class="run" bind:this={makeButton} disabled={!valid||busy} onclick={make}>{busy?"Creating PDF…":separate?"Create individual PDFs":"Create PDF"}</button>
      {#if busy}<button class="cancel" onclick={cancel}>Cancel operation</button>{/if}
      {#if saved}<div class="pdf-saved"><strong>{saved.name}</strong>{#if savedSignature!==signature}<p>Saved with earlier settings. Create another PDF to apply your changes.</p>{/if}<p>{saved.pages} page{saved.pages===1?"":"s"} · {formatBytes(saved.bytes)} · {saved.files} PDF{saved.files===1?"":"s"}</p><button onclick={()=>access("open_result")}>{saved.directory?"Open folder":"Open PDF"}</button><button onclick={()=>access("reveal_result")}>Show in folder</button></div>{/if}
    </section>
  </div>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}<p class="pdf-status" role="status" aria-live="polite">{status}</p>
{#if busy&&["reading","encoding"].includes(stage)&&total>0}<progress class="pdf-progress" value={completed} max={total} aria-label="Images prepared"></progress>{/if}
