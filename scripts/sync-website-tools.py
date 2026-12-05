#!/usr/bin/env python3
"""Publish the implemented Studio registry as readable HTML and catalogue metadata.

The engine-generated registry remains authoritative. Planned catalogue rows are
kept separate; this does not upgrade source capabilities into released features.
"""
import html,json,re
# Display names; platform-codec formats say where they open today.
FORMAT_LABELS={'webp':'WebP','jxl':'JPEG XL','jp2':'JPEG 2000','heic':'HEIC (macOS)','any_regular_file':'Any file','alac':'Apple Lossless','m4a':'M4A (AAC)','tar.gz':'TAR.GZ','md':'Markdown','txt':'Text'}
from pathlib import Path
root=Path(__file__).resolve().parent.parent
registry=json.loads((root/'apps/studio/src/toolRegistry.json').read_text())
path=root/'website/features.json'
data=json.loads(path.read_text())
# Operation icons come from Studio's OperationIcon component, so the app and
# website always show the same colour tile and glyph for an operation.
icons_source=(root/'apps/studio/src/OperationIcon.svelte').read_text()
hues=dict(re.findall(r'^\s+"?([a-z-]+)"?: "(#[0-9a-f]{6})",$',icons_source,flags=re.M))
glyph_block=icons_source[icons_source.index('<g fill="none"'):]
glyph_block=glyph_block[glyph_block.index('>')+1:glyph_block.index('</g>')]
parts=re.split(r'\{(?:#if|:else if) kind === "([a-z-]+)"\}|\{:else\}|\{/if\}',glyph_block)
glyphs={parts[i]:re.sub(r'\s+',' ',parts[i+1]).strip() for i in range(1,len(parts)-1,2) if parts[i]}
def svg_for(kind,uid=None):
    uid=uid or kind
    hue=hues.get(kind,hues['convert'])
    body=glyphs.get(kind,glyphs['convert']).replace('var(--op)',hue)
    fill=hue
    defs=f'<linearGradient id="op-sheen-{uid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".26"/><stop offset=".55" stop-color="#fff" stop-opacity="0"/></linearGradient>'
    if kind=='palette':
        defs+=f'<linearGradient id="op-spectrum-{uid}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6a531"/><stop offset=".5" stop-color="#e5487a"/><stop offset="1" stop-color="#6a5cf2"/></linearGradient>'
        fill=f'url(#op-spectrum-{uid})'
    return (f'<svg class="op-icon" width="32" height="32" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><defs>{defs}</defs>'
            f'<rect width="24" height="24" rx="6.5" fill="{fill}"/><rect width="24" height="24" rx="6.5" fill="url(#op-sheen-{uid})"/>'
            f'<rect x=".5" y=".5" width="23" height="23" rx="6" fill="none" stroke="#fff" stroke-opacity=".16"/>'
            f'<g fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>')
def output_for(tool):
    if tool.get('output_formats'):
        return ', '.join(FORMAT_LABELS.get(f,f.upper()) for f in tool['output_formats'])
    if tool['id'] in ('archive-extract','office-media'): return 'A new folder'
    if tool['id'] in ('data-format','text-encoding','base64'): return 'A new text file in the same format' if tool['id']!='base64' else 'Base64 text, or the decoded file'
    if tool['id'].startswith('pdf-'):
        if tool['id']=='pdf-images': return 'PNG or JPEG images (a folder for several pages)'
        return 'A folder of new PDFs' if tool['id']=='pdf-split' else 'A new PDF'
    return {'convert':'PNG, JPEG, WebP, AVIF, JPEG XL, HEIC (macOS), TIFF, BMP, ICO, GIF', 'compress':'JPEG, WebP or PNG (mode dependent)', 'icons':'ICO', 'images-pdf':'PDF', 'combine':'PNG, JPEG or WebP', 'split':'A folder of PNG, JPEG or WebP tiles', 'animation':'PNG frames'}.get(tool['id'],'New image copies or an on-screen report')
data['studio_tools']=[dict(t,icon_svg=svg_for(t['icon'],t['id']),output=output_for(t)) for t in registry]
# Every catalogue row gets an operation tile: planned rows use the glyph of
# the operation they will provide, so the directory reads as one family.
FEATURE_ICONS={
 'image-convert':'convert','image-svg-rasterize':'image','image-compress':'compress','image-target':'compress','image-resize':'resize','image-crop':'crop','image-rotate':'rotate','image-adjustments':'adjust','image-enhance':'enhance','image-canvas':'canvas','image-combine':'combine','image-split':'split','image-watermark':'watermark','image-metadata':'metadata','redact':'redact','image-background':'background','image-optimize':'compress','image-batch':'batch','image-export':'folder','image-palette':'palette','image-exif-inspect':'metadata','image-preview':'preview','image-icons':'icons','image-animation-frames':'frames',
 'pdf-merge':'pdf-merge','pdf-split':'pdf-split','pdf-compress':'compress','pdf-organize':'pdf-pages','pdf-rotate':'rotate','pdf-extract':'pdf-extract','pdf-from-images':'pdf','pdf-to-images':'pdf-images','pdf-protect':'lock','pdf-unlock':'unlock','pdf-properties':'metadata','pdf-ocr':'ocr',
 'video-convert':'video','video-compress':'compress','video-trim':'trim','video-resize':'resize','video-audio':'audio','video-gif':'frames','video-thumbnail':'image',
 'audio-convert':'audio','audio-compress':'compress','audio-trim':'trim','audio-merge':'pdf-merge','audio-normalize':'adjust','audio-transcribe':'transcribe',
 'doc-office':'document','doc-transform':'convert','doc-markdown':'text','doc-text':'text','doc-spreadsheets':'sheet','doc-data':'data','doc-combine':'combine','doc-ebook':'document','doc-slides':'document','doc-media':'image','doc-sheet-merge':'combine','doc-csv-merge':'combine','doc-csv-split':'split','doc-csv-clean':'adjust','doc-data-format':'text',
 'archive-create':'archive','archive-convert':'convert','archive-extract':'folder','archive-compress':'compress','archive-preview':'preview',
 'file-rename':'rename','file-checksum':'checksum','file-duplicates':'duplicates','file-inspect':'preview','file-metadata':'metadata','file-qr':'qr','file-encoding':'text','file-base64':'data','file-developer':'data','file-compare':'duplicates','file-split':'split','file-join':'combine','file-hashes':'checksum','hash-verify':'checksum',
 'flow-batch':'batch','flow-presets':'adjust','flow-reusable':'workflow','flow-watch':'folder','flow-palette':'keyboard','flow-context':'drop','flow-drop':'drop','flow-shortcuts':'keyboard','flow-manager':'folder','flow-tray':'menubar','flow-studio':'studio','flow-custom':'workflow',
}
CATEGORY_ICONS={'images':'image','pdfs':'pdf','video':'video','audio':'audio','documents':'document','archives':'archive','utilities':'checksum','workflows':'workflow'}
for category in data['categories']:
    kind=CATEGORY_ICONS.get(category['id'],'convert')
    category['icon']=kind
    category['hue']=hues.get(kind,hues['convert'])
    category['icon_svg']=svg_for(kind,'category-'+category['id'])
    for tool in category['tools']:
        missing=tool['id'] not in FEATURE_ICONS
        if missing: raise SystemExit(f"No icon for catalogue row {tool['id']}")
        tool['icon']=FEATURE_ICONS[tool['id']]
        tool['icon_svg']=svg_for(tool['icon'],tool['id'])
by_title={t['title'].lower():t for t in data['studio_tools']}
path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
e=html.escape
def card(tool):
    implemented=by_title.get(tool['name'].lower())
    formats=f'<small class="tool-formats">Inputs: {e(", ".join(FORMAT_LABELS.get(f,f.upper()) for f in implemented["input_formats"]))} · Output: {e(implemented["output"])}</small>' if implemented else ''
    # Compact cards: the first sentence shows; the rest and the formats stay in
    # the page (crawlable, searchable) behind a Details disclosure.
    m=re.match(r'(.+?[.!?])\s+(.+)',tool['description'],re.S)
    summary,rest=(m[1],m[2]) if m else (tool['description'],'')
    more=f'<details class="tool-more"><summary>Details</summary>{f"<p>{e(rest)}</p>" if rest else ""}{formats}</details>' if rest or formats else ''
    return (f'<li class="tool-card" data-tool="{tool["id"]}" data-availability="{tool["status"]}">'
            f'<span class="tool-operation-icon" aria-hidden="true">{tool["icon_svg"]}</span>'
            f'<span class="tool-badge status-{tool["status"]}">{e(data["statuses"][tool["status"]])}</span>'
            f'<h3>{e(tool["name"])}</h3><p>{e(summary)}</p>{more}</li>')
groups=[]
for c in data['categories']:
    groups.append(f'<section class="tool-group" aria-labelledby="category-{c["id"]}" style="--group:{c["hue"]}"><div class="tool-group-heading"><span class="group-icon" aria-hidden="true">{c["icon_svg"]}</span><div><h2 id="category-{c["id"]}">{e(c["name"])}</h2><p>{e(c["summary"])}</p></div><span class="group-tool-count">{len(c["tools"])} tools</span></div><ul class="tool-cards">'+''.join(card(t) for t in c['tools'])+'</ul></section>')
p=root/'website/features.html'
s=p.read_text()
s=re.sub(r'\s*<!-- implemented:start -->.*?<!-- implemented:end -->','',s,flags=re.S)
s=re.sub(r'<div id="tool-directory">.*?</div>\s*<!-- directory:end -->','<div id="tool-directory"></div>',s,flags=re.S)
s=s.replace('<div id="tool-directory"></div>','<div id="tool-directory">'+''.join(groups)+'</div><!-- directory:end -->')
s=s.replace('Search and filters need JavaScript. The current source tools are listed above.','Search and filters need JavaScript. Every tool is listed above.')
# Reserve the initial catalogue layout before the enhancement script loads.
path_data='M12 1h28l31 31v43a12 12 0 0 1-12 12H12A11 11 0 0 1 1 76V12A11 11 0 0 1 12 1Zm28 0v20a11 11 0 0 0 11 11h20'
def chip(cid,name,fmt,hue,count):
    return (f'<button type="button" class="format-choice" data-category="{cid}" aria-label="Browse {e(name)}" aria-pressed="{"true" if cid=="all" else "false"}" style="--hue:{hue}">'
            f'<span class="format-file"><svg viewBox="0 0 72 88" aria-hidden="true"><path d="{path_data}"/></svg><b>{e(fmt)}</b></span><span>{e(name)}<small>{count}</small></span></button>')
total=sum(len(c['tools']) for c in data['categories'])
formats=chip('all','All tools','ALL','#5b5bf0',total)+''.join(chip(c['id'],c['name'],c['format'],c['hue'],len(c['tools'])) for c in data['categories'])
s=re.sub(r'(<div\s+class="format-browser"[\s\S]*?aria-label="Browse file types"\s*>)[\s\S]*?</div>',lambda m:m[1]+formats+'</div>',s,count=1)
s=re.sub(r'(<p class="availability-note" data-availability>)[\s\S]*?</p>',lambda m:m[1]+html.escape(data['availability'])+'</p>',s,count=1)
p.write_text(s)
print(f'Website references {len(registry)} implemented engine tools and {total} catalogue rows.')
