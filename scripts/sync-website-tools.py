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
icons_source=(root/'apps/studio/src/ToolIcon.svelte').read_text()
icons=dict(re.findall(r'(?:#if|:else if) kind==="([^"]+)"}(.*?)\n',icons_source))
def svg_for(kind):
    body=icons.get(kind,'<path d="M4 8h14l-3-3m5 11H6l3 3M3 3v18M21 3v18"/>')
    return '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'+body+'</svg>'
def output_for(tool):
    return {'convert':'PNG, JPEG, WebP, TIFF, BMP, ICO, GIF', 'compress':'JPEG, WebP or PNG (mode dependent)', 'icons':'ICO', 'images-pdf':'PDF', 'animation':'PNG frames'}.get(tool['id'],'New image copies or an on-screen report')
data['studio_tools']=[dict(t,icon_svg=svg_for(t['icon']),output=output_for(t)) for t in registry]
path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
rows=[]
for tool in registry:
    formats=', '.join(tool['input_formats']).upper()
    rows.append(f'<li class="tool-row" data-tool="{tool["id"]}" data-availability="source"><span class="tool-operation-icon">{svg_for(tool["icon"])}</span><div><h3>{html.escape(tool["title"])}</h3><p>{html.escape(tool["description"])}</p><small class="tool-formats">Inputs: {html.escape(formats)}. Output: {html.escape(output_for(tool))}. Current source build.</small></div></li>')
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
