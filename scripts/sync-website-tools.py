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
# Tools no published release has yet are listed as upcoming, never as available
# (see website/upcoming-tools.json).
def version_of(text): return tuple(int(n) for n in text.split('.'))
published=version_of(json.loads((root/'website/downloads.json').read_text())['platforms'][0]['artifacts'][0]['version'])
upcoming=json.loads((root/'website/upcoming-tools.json').read_text())
hidden={i for v,ids in upcoming.items() if published<version_of(v) for i in ids}
everything=registry
registry=[t for t in registry if t['id'] not in hidden]
# From 0.8.0 HEIC and phone video no longer need a Mac.
if published>=(0,8,0): FORMAT_LABELS['heic']='HEIC'
path=root/'website/features.json'
data=json.loads(path.read_text())
# Tool icons come from Studio's OperationIcon component, so the app and the
# website always show the same drawing. The colour is the family's, from palette.css.
icons_source=(root/'apps/studio/src/OperationIcon.svelte').read_text()
family_block=icons_source[icons_source.index('const families'):icons_source.index('};',icons_source.index('const families'))]
families={kind:family for family,kinds in re.findall(r'^\s+([a-z]+): "([a-z -]+)",$',family_block,flags=re.M) for kind in kinds.split()}
glyph_block=icons_source[icons_source.index('<g fill="none"'):]
glyph_block=glyph_block[glyph_block.index('>')+1:glyph_block.index('</g>')]
parts=re.split(r'\{(?:#if|:else if) kind === "([a-z-]+)"\}|\{:else\}|\{/if\}',glyph_block)
glyphs={parts[i]:re.sub(r'\s+',' ',parts[i+1]).strip() for i in range(1,len(parts)-1,2) if parts[i]}
FAMILY={'pdf':'pdf','images':'images','documents':'documents','presentations':'presentations','spreadsheets':'spreadsheets','data':'data','archives':'archives','audio':'audio','video':'video','utilities':'utilities'}
# Studio lists every PDF tool under PDF, whichever workspace runs it (shelves.ts).
def shelf(tool): return 'pdf' if tool['id'].startswith('pdf-') or tool['id']=='ocr' else tool['category']
def svg_for(kind,category=None):
    family=FAMILY.get(category) or families.get(kind,'images')
    return (f'<svg class="op-icon cat-{family}" width="24" height="24" viewBox="3 3 18 18" aria-hidden="true" focusable="false">'
            f'<g fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">{glyphs.get(kind,glyphs["convert"])}</g></svg>')
OUTPUTS={'video-mute':'A silent copy of the video','checksum':'A match or mismatch result','batch-rename':'Renamed copies, or renamed files',
    'file-split':'Numbered parts','file-join':'The rejoined file','resize':'New image copies','crop':'New image copies','rotate':'New image copies',
    'adjust':'New image copies','enhance':'New image copies','watermark':'New image copies','canvas':'New image copies','redact':'New image copies',
    'metadata':'A report, or new copies without metadata','palette':'Colour values on screen','video-add-audio':'A new video','media-strip':'Copies without tags'}
def output_for(tool):
    if tool['id'] in OUTPUTS: return OUTPUTS[tool['id']]
    if tool.get('output_formats'):
        return ', '.join(FORMAT_LABELS.get(f,f.upper()) for f in tool['output_formats'])
    if tool['id'] in ('archive-extract','office-media'): return 'A new folder'
    if tool['id']=='audio-tags': return 'A tagged copy in the same format'
    if tool['id'] in ('data-format','text-encoding','base64'): return 'A new text file in the same format' if tool['id']!='base64' else 'Base64 text, or the decoded file'
    if tool['id'].startswith('pdf-'):
        if tool['id']=='pdf-images': return 'PNG or JPEG images (a folder for several pages)'
        return 'A folder of new PDFs' if tool['id']=='pdf-split' else 'A new PDF'
    return {'convert':f"PNG, JPEG, WebP, AVIF, JPEG XL, {FORMAT_LABELS['heic']}, TIFF, BMP, ICO, GIF", 'compress':'JPEG, WebP or PNG (mode dependent)', 'icons':'ICO', 'images-pdf':'PDF', 'combine':'PNG, JPEG or WebP', 'split':'A folder of PNG, JPEG or WebP tiles', 'animation':'PNG frames'}.get(tool['id'],'New image copies or an on-screen report')
data['studio_tools']=[dict(t,icon_svg=svg_for(t['icon'],shelf(t)),output=output_for(t)) for t in registry]
# The public directory is the app's own tool registry: the same tools, names and
# descriptions, so the site can never count or name a tool that Studio does not
# have. Registry categories are grouped for display; only the notes below are
# website text, for tools that depend on the operating system.
CATEGORIES=[
 ('images','Images','JPG','image','Convert, compress and edit images.',('images',)),
 ('pdfs','PDFs','PDF','pdf','Merge, split, protect and organise PDFs.',('pdf',)),
 ('documents','Documents and slides','DOCX','document','Convert and combine documents, e-books and slides.',('documents','presentations')),
 ('spreadsheets','Spreadsheets','XLSX','sheet','Convert, merge and clean spreadsheets and CSV.',('spreadsheets',)),
 ('data','Data and text','JSON','data','Convert and format data files and text.',('data',)),
 ('archives','Archives','ZIP','archive','Create, open, test and convert archives.',('archives',)),
 ('audio','Audio','MP3','audio','Convert, join, split and tag audio.',('audio',)),
 ('video','Video','MP4','video','Convert, split, join and extract from video.',('video',)),
 ('utilities','File utilities','SHA','checksum','Verify, compare, rename, split and scan files.',('utilities',)),
]
NOTES={
 'document-convert':'Turn Word, ODT, RTF, Markdown, HTML, text or PDF text into another format.',
 'sheet-edit':'Choose columns, filter, sort, replace and remove duplicates in a table.',
 'slides-convert':'Save slides as PDF, Word, Markdown or text, with speaker notes.',
 'convert':'Save images in another format. HEIC needs macOS.',
 'video-convert':'Convert, compress, resize, crop, rotate or trim video, or make a GIF. MP4 and MOV need macOS.',
 'video-audio':'Save the soundtrack of a video as MP3, WAV, FLAC or Opus, or M4A on a Mac.',
}
if published>=(0,8,0):
    NOTES.update({'convert':'Save images in another format, including HEIC where the system supports it.',
     'video-convert':'Convert, compress, resize, crop, rotate or trim video, or make a GIF.',
     'video-audio':'Save the soundtrack of a video as MP3, WAV, FLAC, Opus or M4A.'})
placed={c for row in CATEGORIES for c in row[5]}
unknown={t['category'] for t in everything}-placed
if unknown: raise SystemExit(f"No website category for {sorted(unknown)}")
TOOL_GUIDES = {
    'convert':'convert-images', 'compress':'compress-images', 'resize':'resize-images',
    'crop':'crop-images', 'watermark':'watermark-photos', 'metadata':'remove-photo-metadata',
    'redact':'blur-and-redact-photos', 'icons':'png-to-ico', 'images-pdf':'images-to-pdf',
    'pdf-organize':'organize-pdf', 'pdf-merge':'merge-pdf', 'pdf-split':'split-pdf',
    'pdf-images':'pdf-to-jpg', 'pdf-compress':'compress-pdf', 'pdf-protect':'protect-pdf',
    'pdf-number':'add-pdf-page-numbers', 'pdf-watermark':'watermark-pdf', 'pdf-unlock':'unlock-pdf',
    'pdf-text':'pdf-to-text', 'document-convert':'convert-documents',
    'ebook-convert':'epub-converter', 'slides-convert':'convert-presentations',
    'sheet-convert':'excel-and-csv', 'data-convert':'json-yaml-converter',
    'archive-create':'zip-and-7z', 'archive-extract':'zip-and-7z',
    'audio-convert':'audio-converter', 'video-convert':'video-converter',
    'video-audio':'extract-audio-from-video', 'checksum':'verify-file-checksum',
    'duplicates':'find-duplicate-files', 'batch-rename':'batch-rename-files',
    'qr-create':'qr-code-generator',
}
guide_slugs={guide['slug'] for guide in json.loads((root/'website/guides.json').read_text())['guides']}
if set(TOOL_GUIDES.values())-guide_slugs:
    raise SystemExit('Tool guide links reference an unpublished guide')
categories=[]
for cid,name,fmt,kind,summary,members in CATEGORIES:
    tools=[{'id':t['id'],'name':t['title'],'description':t['description'],'status':'upcoming' if t['id'] in hidden else 'source',
            'icon':t['icon'],'icon_svg':svg_for(t['icon'],shelf(t)),'short':NOTES.get(t['id'],t['description']),
            'inputs':t.get('input_formats') or [],'output':output_for(t)}
           for t in everything if shelf(t) in members]
    for tool in tools:
        if tool['id'] in TOOL_GUIDES:
            tool['guide']=TOOL_GUIDES[tool['id']]
    categories.append({'id':cid,'name':name,'format':fmt,'summary':summary,'tools':tools,'icon':kind,'icon_svg':svg_for(kind)})
data['categories']=categories
coming=[v for v in upcoming if published<version_of(v)]
if coming: data['statuses']['upcoming']='Coming in '+min(coming,key=version_of)
by_title={t['title'].lower():t for t in data['studio_tools']}
path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
e=html.escape
def ready(c):
    return sum(1 for t in c['tools'] if t['status']=='source')
def slug(name):
    return re.sub(r'[^a-z0-9]+','-',name.lower()).strip('-')
def page_of(tool):
    return '/'+tool['guide'] if tool.get('guide') else '/tools/'+slug(tool['name'])
def card(tool,category):
    badge=f'<span class="tool-badge">{e(data["statuses"][tool["status"]])}</span>' if tool['status']!='source' else ''
    words=' '.join([tool['name'],tool['short'],tool['description'],category['name']]).lower()
    return (f'<li class="tool-card" data-tool="{tool["id"]}" data-status="{tool["status"]}" data-words="{e(words)}"><a class="tool-card-link" href="{e(page_of(tool))}">'
            f'<span class="tool-operation-icon" aria-hidden="true">{tool["icon_svg"]}</span>'
            f'<h3>{e(tool["name"])}{badge}</h3><p>{e(tool["short"])}</p></a></li>')
groups=[]
for c in data['categories']:
    groups.append(f'<section class="tool-group" data-category="{c["id"]}" aria-labelledby="category-{c["id"]}"><div class="tool-group-heading"><h2 id="category-{c["id"]}">{e(c["name"])}</h2>'
                  f'<p>{e(c["summary"])}</p></div><ul class="tool-cards">'+''.join(card(t,c) for t in c['tools'])+'</ul></section>')
def chip(cid,name,count):
    return (f'<button type="button" class="format-choice" data-category="{cid}" aria-pressed="{"true" if cid=="all" else "false"}">'
            f'{e(name)}<small>{count}</small></button>')
total=sum(ready(c) for c in data['categories'])
chips=chip('all','All tools',total)+''.join(chip(c['id'],c['name'],ready(c)) for c in data['categories'])
def fill(text,marker,body):
    return re.sub(rf'(<!-- {marker}:start -->)[\s\S]*?(<!-- {marker}:end -->)',lambda m:m[1]+body+m[2],text,count=1)
p=root/'website/features.html'
s=p.read_text()
s=fill(s,'directory',''.join(groups))
s=fill(s,'chips',chips)
s=re.sub(r'(<p class="availability-note" data-availability>)[\s\S]*?</p>',lambda m:m[1]+html.escape(data['availability'])+'</p>',s,count=1)
p.write_text(s)
# The home page's file types and figures follow the registry too.
def category_card(c):
    names=[t['name'] for t in c['tools'] if t['status']=='source']
    return (f'<li><a class="category-card" href="/features?category={c["id"]}">{c["icon_svg"]}<h3>{e(c["name"])}</h3>'
            f'<span class="category-count">{ready(c)} {"tool" if ready(c)==1 else "tools"}</span><p>{e(", ".join(names[:4]))}{" and more" if len(names)>4 else ""}</p></a></li>')
p=root/'website/index.html'
s=p.read_text()
s=fill(s,'categories',''.join(category_card(c) for c in data['categories']))
s=re.sub(r'(data-stat="tools">)\d+',lambda m:m[1]+str(total),s)
s=re.sub(r'(data-stat="categories">)\d+',lambda m:m[1]+str(len(data['categories'])),s)
p.write_text(s)
print(f'Website lists {total} released and {len(hidden)} upcoming tools in {len(categories)} categories.')
