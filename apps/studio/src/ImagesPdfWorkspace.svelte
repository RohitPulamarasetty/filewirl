<script lang="ts">
  import MarkIcon from "./MarkIcon.svelte";
  import { intoView } from "./intoView";
  import { outputDefault, startDestination } from "./outputDefault.svelte";
  import { imageInputs } from "./files";
  import { isMac } from "./interfaceScale";
  import { formatBytes } from "./pdfPages";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ResultView from "./workspace/ResultView.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import FileTray from "./workspace/FileTray.svelte";
  import type { ManagerItem } from "./FileManager.svelte";
  import DropStart from "./DropStart.svelte";
  import { explain } from "./errors";
  import OperationIcon from "./OperationIcon.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import Stepper from "./controls/Stepper.svelte";
  import SliderField from "./SliderField.svelte";
  import ColorField from "./controls/ColorField.svelte";
  import Advanced from "./controls/Advanced.svelte";
  import AnchorPicker from "./AnchorPicker.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import ImageThumbnail from "./ImageThumbnail.svelte";
  import { requestPreview } from "./previewClient";
  import ToolActionBar from "./ToolActionBar.svelte";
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
  let directory=$state<{id:string;name:string}|null>(outputDefault.folder),mode=$state<string>(startDestination());
  let pages=$state<Page[]>([]),layoutError=$state(""),error=$state(""),status=$state(""),saved=$state<Saved|null>(null),stage=$state("");
  let completed=$state(0),total=$state(0),planning=$state(false),dragged=$state<string|null>(null),pageIndex=$state(0);
  let previews=$state<Record<string,string>>({});let ticket=0;let plannedSignature=$state("");
  let smokeStarted=false;let savedSignature=$state("");
  $effect(()=>{const ids=files.map((f:FileItem)=>f.id);untrack(()=>{order=[...order.filter(id=>ids.includes(id)),...ids.filter((id:string)=>!order.includes(id))];removed=removed.filter(id=>ids.includes(id));});});
  const ordered:FileItem[]=$derived(order.filter(id=>!removed.includes(id)).map(id=>files.find((f:FileItem)=>f.id===id)).filter((f):f is FileItem=>!!f));
  const items=$derived(ordered.map(f=>({id:f.id,rotate:rotations[f.id]??0})));
  const options=$derived({paper:paper==="custom"?{kind:paper,width_mm:customWidth,height_mm:customHeight}:{kind:paper},orientation,margin_mm:margin,fit,alignment,background:[1,3,5].map(i=>parseInt(background.slice(i,i+2),16)),columns:separate||paper==="image"?1:columns,rows:separate||paper==="image"?1:rows,gap_mm:gap,dpi,jpeg_quality:lossy?quality:null,page_numbers:pageNumbers,title:title.trim()||null,author:author.trim()||null,separate});
  const signature=$derived(JSON.stringify({items,options}));
  const formValid=$derived(Number.isFinite(margin)&&margin>=0&&Number.isFinite(gap)&&gap>=0&&Number.isInteger(options.columns)&&options.columns>0&&Number.isInteger(options.rows)&&options.rows>0&&(paper!=="custom"||(Number.isFinite(customWidth)&&customWidth>0&&Number.isFinite(customHeight)&&customHeight>0))&&(paper!=="image"||(Number.isInteger(dpi)&&dpi>0))&&(!lossy||(Number.isInteger(quality)&&quality>=1&&quality<=100)));
  const valid=$derived(formValid&&ordered.length>0&&!planning&&!layoutError&&plannedSignature===signature&&(mode!=="folder"||!!directory));
  /** The result stands in for the settings until something is changed. */
  const showResult=$derived(!!saved&&savedSignature===signature);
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
  $effect(()=>{if(smoke&&valid&&!smokeStarted){smokeStarted=true;void tick().then(()=>make());}});
  function move(id:string,offset:number){if(busy)return;const list=[...order],index=list.indexOf(id),next=index+offset;if(next<0||next>=list.length)return;[list[index],list[next]]=[list[next],list[index]];order=list;status="Image order updated.";}
  function drop(id:string){if(!dragged||busy)return;const list=order.filter(x=>x!==dragged),target=list.indexOf(id);list.splice(target,0,dragged);order=list;dragged=null;status="Image order updated.";}
  function resetSettings(){paper="a4";orientation="auto";margin=10;fit="fit";columns=1;rows=1;gap=5;customWidth=210;customHeight=297;dpi=96;alignment="center";background="#ffffff";separate=false;lossy=false;quality=85;pageNumbers=false;title="";author="";mode=startDestination();directory=outputDefault.folder??directory;}
  async function folder(){try{directory=(await invoke<typeof directory>("choose_output_directory"))??directory;}catch(e){error=explain(e);}}
  async function make(){if(!valid||busy)return;const exportingSignature=signature;busy=true;error="";status="Preparing your PDF…";stage="waiting";completed=0;total=ordered.length;const progress=new Channel<{stage:string;completed?:number;total?:number}>();progress.onmessage=p=>{stage=p.stage;completed=p.completed??completed;total=p.total??total;status=stage==="validating"?"Checking the PDF and its images…":stage==="committing"?"Saving the verified result…":stage==="waiting"?"Waiting for another job…":`Preparing images · ${completed} of ${total}`;};try{saved=await invoke<Saved>("create_image_pdf",{items,options,outputDirectoryId:mode==="folder"?directory?.id:null,progress});savedSignature=exportingSignature;onsaved?.(saved);status=`${saved.pages} page${saved.pages===1?"":"s"} ready. Originals unchanged.`;}catch(e){error=explain(e);status="No new result was published. Your originals are unchanged.";}finally{busy=false;stage="";}}
  async function cancel(){status="Stopping at a safe checkpoint…";await invoke("cancel_job");}
  async function access(action:string){if(!saved)return;try{await invoke(action,{id:saved.id});}catch(e){error=explain(e);}}
  let trayOpen=$state(false);
  const trayItems=$derived<ManagerItem[]>(ordered.map((f:FileItem)=>({id:f.id,name:f.name,kind:f.info.format.toUpperCase(),meta:`${f.info.width} × ${f.info.height}${rotations[f.id]?` · turned ${rotations[f.id]}°`:""}`,thumb:previews[f.id]})));
  function moveTo(id:string,to:number){if(busy)return;const shown=ordered.map((f:FileItem)=>f.id);const from=shown.indexOf(id);if(from<0||to<0||to>=shown.length)return;const target=shown[to];const list=[...order];list.splice(list.indexOf(target)+(from<to?1:0)-0,0,...list.splice(list.indexOf(id),1));order=list;status="Image order updated.";}
</script>

{#if !files.length}
  <section class="heading"><div><span class="heading-icon"><OperationIcon kind="pdf" size={36} /></span><h1 tabindex="-1">Images to PDF</h1><p>Arrange your images. Choose a page style. Save a new document.</p></div></section>
  <DropStart icon="pdf" title="Drop images here" label="Choose images" {hovering} note={`One document from any mix of ${imageInputs(isMac).join(", ")}.`}>
    {#snippet actions()}<button class="choose" onclick={()=>onchoose(false)}>Choose images</button>{/snippet}
  </DropStart>
{:else}
  <ToolWorkspace hasStage={true} hovering={hovering} settingsTitle="Page layout">
    {#snippet wsHeader()}<ToolHeader icon="pdf" title="Images to PDF" description="Arrange your images. Choose a page style. Save a new document." />{/snippet}
    {#snippet wsNotices()}{#if busy&&["reading","encoding"].includes(stage)&&total>0}<progress class="pdf-progress" value={completed} max={total} aria-label="Images prepared"></progress>{/if}{#if error}<p class="error" role="alert" use:intoView>{error}</p>{/if}{/snippet}
    {#snippet wsTray()}
      <FileTray items={trayItems} activeId="" bind:expanded={trayOpen} total={`${ordered.length} ${ordered.length===1?"image":"images"}`} ordered={true} busy={busy} selectable={false} canReplace={false}
        note="The first image becomes the first page."
        onmove={moveTo} onremove={(ids)=>{removed=[...removed,...ids];}} onadd={()=>onchoose(true)} onclear={onclear}>
        {#snippet extra()}
          <div class="pdf-turn" role="group" aria-label="Turn images">
            <span>Turn an image</span>
            {#each ordered as file (file.id)}
              <button type="button" disabled={busy} title={`Rotate ${file.name} clockwise`} aria-label={`Rotate ${file.name}`} onclick={()=>rotations={...rotations,[file.id]:((rotations[file.id]??0)+90)%360}}>
                <ImageThumbnail id={file.id} available={file.info.editable}/><b><MarkIcon kind="turn-right" size={12} /> {rotations[file.id]??0}°</b>
              </button>
            {/each}
            {#if removed.length}<button type="button" class="pdf-restore" onclick={()=>removed=[]} disabled={busy}>Restore {removed.length} removed</button>{/if}
          </div>
        {/snippet}
      </FileTray>
    {/snippet}
    {#snippet wsBody()}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex: the preview scrolls, so it needs a keyboard stop -->
    <section class="pdf-preview" tabindex="0" aria-label="PDF layout preview">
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
    <!-- svelte-ignore a11y_no_noninteractive_tabindex: the settings pane scrolls, so it needs a keyboard stop -->
    <section class="pdf-settings" tabindex="0" aria-label="PDF settings"><fieldset disabled={busy} hidden={showResult}>
      <div class="settings-head"><h2 class="inspector-title">Settings</h2><button class="text-link" type="button" onclick={resetSettings}>Reset</button></div>
      <Segmented label="Export" bind:value={separate} options={[{ value: false, label: "One combined PDF" }, { value: true, label: "Individual PDFs in a folder" }]} />
      <div class="input-row"><span aria-hidden="true">Page size</span><ChoiceSelect label="Page size" bind:value={paper} options={[{ value: "a4", label: "A4" }, { value: "a3", label: "A3" }, { value: "a5", label: "A5" }, { value: "letter", label: "Letter" }, { value: "legal", label: "Legal" }, { value: "image", label: "Original image dimensions" }, { value: "custom", label: "Custom size" }]} /></div>
      {#if paper==="custom"}<div class="field-grid"><Stepper compact label="Page width (mm)" min={1} max={5080} step={0.1} bind:value={customWidth}/><Stepper compact label="Page height (mm)" min={1} max={5080} step={0.1} bind:value={customHeight}/></div>{/if}
      <Segmented label="Orientation" bind:value={orientation} options={[{ value: "auto", label: "Automatic" }, { value: "portrait", label: "Portrait" }, { value: "landscape", label: "Landscape" }]} />
      <Stepper label="Margins (mm)" min={0} max={5080} step={0.5} defaultValue={10} bind:value={margin}/>
      <Segmented label="Image fit" bind:value={fit} options={[{ value: "fit", label: "Fit entire image" }, { value: "fill", label: "Fill (crop edges)" }, { value: "stretch", label: "Stretch to fit" }]} />
      <Advanced label="More page options">
        {#if !separate&&paper!=="image"}<div class="field-grid"><Stepper compact label="Images across" min={1} max={65535} defaultValue={1} bind:value={columns}/><Stepper compact label="Images down" min={1} max={65535} defaultValue={1} bind:value={rows}/></div><Stepper label="Spacing (mm)" min={0} max={5080} step={0.5} defaultValue={5} bind:value={gap}/>{/if}
        <AnchorPicker label="Alignment" bind:value={alignment} />
        <ColorField label="Page background" bind:value={background} defaultValue="#ffffff" />
        {#if paper==="image"}<Stepper label="Page scale (DPI)" min={1} max={65535} defaultValue={96} bind:value={dpi} help="DPI changes the physical page size, not image resolution." />{/if}
        <Toggle label="Add page numbers" bind:checked={pageNumbers}/>
        <Toggle label="Use JPEG compression for smaller PDFs" bind:checked={lossy}/>
        {#if lossy}<SliderField label="JPEG quality" min={1} max={100} bind:value={quality} defaultValue={85}/><p class="help">Image colours may change. Transparency stays lossless.</p>{:else}<p class="help">Lossless image storage keeps the decoded pixels. Images with supported colour profiles are converted to sRGB.</p>{/if}
        <label class="input-row">PDF title<input maxlength="1000" bind:value={title}/></label><label class="input-row">PDF author<input maxlength="1000" bind:value={author}/></label>
      </Advanced>
      <Segmented label="Save PDF" bind:value={mode} options={[{ value: "originals", label: "Beside the first image" }, { value: "folder", label: "Selected folder" }]} />
      {#if mode==="folder"}<button class="crop-reset" onclick={folder}>{directory?`Change ${directory.name}`:"Choose output folder"}</button>{/if}
      <p class="help">Originals and existing files are never replaced. Source EXIF/GPS data is omitted. SVG text uses Filewirl Sans; outline text before import to keep exact lettering.</p>
    </fieldset>
      {#if saved&&showResult}<ResultView outputs={[saved]} openLabel="Open PDF" size={`${saved.pages} page${saved.pages===1?"":"s"}${saved.files>1?` · ${saved.files} PDFs`:""} · ${formatBytes(saved.bytes)}`} onopen={()=>access("open_result")} onreveal={()=>access("reveal_result")} onagain={()=>(saved=null)}/>{/if}
    </section>
    {/snippet}
    {#snippet wsFooter()}
  <ToolActionBar failure={error} primaryLabel={separate ? "Create individual PDFs" : "Create PDF"} primaryDisabled={!valid} {busy} count={ordered.length} outputSummary={`${separate ? "Individual PDFs" : "One PDF"} · ${mode === "folder" ? "Chosen folder" : "Original folder"}`} {status} problem={!formValid ? "Enter valid page dimensions, spacing and quality values." : layoutError || error} progress={completed} progressMax={total} progressLabel="Images prepared" onprimary={make} oncancel={cancel} cancelAriaLabel="Cancel operation" />
    {/snippet}
  </ToolWorkspace>
{/if}
{#if !files.length&&error}<p class="error" role="alert" use:intoView>{error}</p>{/if}<p class="sr-only" role="status" aria-live="polite">{status}</p>
