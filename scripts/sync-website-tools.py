#!/usr/bin/env python3
"""Publish the implemented Studio registry as readable HTML and catalogue metadata.

The engine-generated registry remains authoritative. Planned catalogue rows are
kept separate; this does not upgrade source capabilities into released features.
"""
import html,json,re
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
    if tool['id'].startswith('pdf-'):
        return 'A folder of new PDFs' if tool['id']=='pdf-split' else 'A new PDF'
    return {'convert':'PNG, JPEG, WebP, TIFF, BMP, ICO, GIF', 'compress':'JPEG, WebP or PNG (mode dependent)', 'icons':'ICO', 'images-pdf':'PDF', 'animation':'PNG frames'}.get(tool['id'],'New image copies or an on-screen report')
data['studio_tools']=[dict(t,icon_svg=svg_for(t['icon'],t['id']),output=output_for(t)) for t in registry]
path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
rows=[]
for tool in registry:
    formats=', '.join(tool['input_formats']).upper()
    rows.append(f'<li class="tool-row" data-tool="{tool["id"]}" data-availability="source"><span class="tool-operation-icon">{svg_for(tool["icon"],tool["id"])}</span><div><h3>{html.escape(tool["title"])}</h3><p>{html.escape(tool["description"])}</p><small class="tool-formats">Inputs: {html.escape(formats)}. Output: {html.escape(output_for(tool))}. Current source build.</small></div></li>')
p=root/'website/features.html'
s=p.read_text()
s=re.sub(r'\s*<!-- implemented:start -->.*?<!-- implemented:end -->','',s,flags=re.S)
s=re.sub(r'<div id="tool-directory">.*?</div>\s*<!-- directory:end -->','<div id="tool-directory"></div>',s,flags=re.S)
block='<div id="tool-directory"><section class="tool-group" aria-labelledby="implemented-title"><div class="tool-group-heading"><h2 id="implemented-title">Current source tools</h2></div><ul class="tool-list">'+''.join(rows)+'</ul></section></div><!-- directory:end -->'
s=s.replace('<div id="tool-directory"></div>',block)
s=s.replace('The searchable catalogue needs JavaScript.','Search and filters need JavaScript. The current source tools are listed above.')
# Reserve the initial catalogue layout before the enhancement script loads.
path_data='M12 1h28l31 31v43a12 12 0 0 1-12 12H12A11 11 0 0 1 1 76V12A11 11 0 0 1 12 1Zm28 0v20a11 11 0 0 0 11 11h20'
formats=''.join(f'<button type="button" class="format-choice" data-category="{c["id"]}" aria-label="Browse {html.escape(c["name"])}" aria-pressed="false"><span class="format-file"><svg viewBox="0 0 72 88" aria-hidden="true"><path d="{path_data}"/></svg><b>{html.escape(c["format"])}</b></span><span>{html.escape(c["name"])}</span></button>' for c in data['categories'])
s=re.sub(r'(<div\s+class="format-browser"[\s\S]*?aria-label="Browse file types"\s*>)[\s\S]*?</div>',lambda m:m[1]+formats+'</div>',s,count=1)
s=re.sub(r'(<p class="availability-note" data-availability>)[\s\S]*?</p>',lambda m:m[1]+html.escape(data['availability'])+'</p>',s,count=1)
p.write_text(s)
print(f'Website references {len(registry)} implemented engine tools.')
