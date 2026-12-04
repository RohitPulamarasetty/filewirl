#!/usr/bin/env python3
"""Independent macOS PDFKit rendering and optional real Studio-to-worker acceptance."""
import argparse,hashlib,json,subprocess,tempfile,io
from pathlib import Path
from PIL import Image, ImageCms
ROOT=Path(__file__).resolve().parent.parent

def run(binary,args):
    result=subprocess.run([str(binary),*map(str,args)],capture_output=True,timeout=90)
    if result.returncode:raise AssertionError(result.stderr.decode(errors='replace')+'\n'+result.stdout.decode(errors='replace'))
    return result

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('engine',type=Path)
    parser.add_argument('--studio',type=Path)
    args=parser.parse_args();engine=args.engine.resolve()
    with tempfile.TemporaryDirectory(prefix='filewirl-pdf-acceptance-') as temporary:
        root=Path(temporary);probe=root/'pdf-probe'
        subprocess.run(['xcrun','swiftc',str(ROOT/'apps/macos/Tests/PdfProbe.swift'),'-o',str(probe)],check=True,capture_output=True)
        colours=[(210,30,40),(20,170,60),(30,70,210),(230,180,20),(160,20,200)]
        inputs=[]
        for index,colour in enumerate(colours):
            path=root/f'photo-{index} café.png';Image.new('RGB',(40,40),colour).save(path);inputs.append(path)
        transparent=root/'transparent.png';Image.new('RGBA',(40,40),(20,80,140,128)).save(transparent)
        svg=root/'vector.svg';svg.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#2468ac"/></svg>')
        hashes={p:hashlib.sha256(p.read_bytes()).digest() for p in [*inputs,transparent,svg]}
        def create(files,options=None):
            return json.loads(run(engine,['images-to-pdf',*files,'--options',json.dumps(options or {})]).stdout)
        def inspect(path):
            output=root/f'render-{len(list(root.glob("render-*")))}';output.mkdir()
            data=json.loads(run(probe,[path,output]).stdout)
            data['rasters']=[]
            for page in data['pages']:
                with Image.open(output/page['png']) as image:
                    profile=image.info.get('icc_profile')
                    rgb=image.convert('RGB')
                    if profile:rgb=ImageCms.profileToProfile(rgb,ImageCms.ImageCmsProfile(io.BytesIO(profile)),ImageCms.createProfile('sRGB'),outputMode='RGB')
                    data['rasters'].append(rgb)
            return data
        combined=create([inputs[0],transparent,svg],{'page_numbers':True,'title':'Résumé 日本語','author':'Filewirl test'})
        assert combined['pages']==3 and combined['bytes']==Path(combined['output']).stat().st_size
        seen=inspect(combined['output']);assert len(seen['pages'])==3 and seen['title']=='Résumé 日本語' and seen['author']=='Filewirl test',seen
        for page in seen['pages']:assert abs(page['width']-595.2756)<.05 and abs(page['height']-841.8898)<.05
        def centre(image):return image.getpixel((image.width//2,image.height//2))
        assert all(abs(a-b)<=2 for a,b in zip(centre(seen['rasters'][0]),colours[0])),centre(seen['rasters'][0])
        expected=tuple(round(c*128/255+255*127/255) for c in (20,80,140))
        assert all(abs(a-b)<=3 for a,b in zip(centre(seen['rasters'][1]),expected)),(centre(seen['rasters'][1]),expected)
        assert all(abs(a-b)<=2 for a,b in zip(centre(seen['rasters'][2]),(36,104,172)))
        assert [p['text'].strip() for p in seen['pages']]==['1','2','3']
        grid=create(inputs,{'paper':{'kind':'custom','width_mm':100,'height_mm':100},'columns':2,'rows':2,'margin_mm':0,'gap_mm':0})
        raster=inspect(grid['output']);assert len(raster['pages'])==2
        first=raster['rasters'][0]
        for colour,(x,y) in zip(colours,[(.25,.25),(.75,.25),(.25,.75),(.75,.75)]):assert all(abs(a-b)<=2 for a,b in zip(first.getpixel((int(first.width*x),int(first.height*y))),colour))
        separate=create(inputs,{'separate':True});assert separate['directory'] and separate['files']==len(inputs)
        assert len(list(Path(separate['output']).glob('*.pdf')))==len(inputs)
        for path in Path(separate['output']).glob('*.pdf'):assert len(inspect(path)['pages'])==1
        jpeg=create([transparent],{'jpeg_quality':75});assert len(inspect(jpeg['output'])['pages'])==1
        print('Independent PDFKit: mixed image/SVG pages, colour, soft-mask transparency, Unicode metadata, numbering, grid order, lossless/JPEG and individual PDFs passed.')
        if args.studio:
            studio=args.studio.resolve()
            for flags in [[],['--drop-selection'],['--cancel-on-encode'],['--close-on-encode']]:
                receipt=root/f'native-{len(list(root.glob("native-*.json")))}.json'
                result=run(studio,['--smoke',inputs[0],receipt,'--also',svg,'--image-pdf',*flags])
                payload=json.loads(receipt.read_text())
                if flags and flags[0] in ['--cancel-on-encode','--close-on-encode']:assert payload['cancelled'] and payload['pdf'] is None,payload
                else:
                    assert not payload['error'] and payload['pdf']['pages']==2,payload
                    assert len(inspect(payload['pdf']['output'])['pages'])==2
            print('Real Studio: selected-file tokens/injected native drop channel → shared layout → Create PDF button → bundled worker, with cancellation and close cleanup passed.')
        for path,before in hashes.items():assert hashlib.sha256(path.read_bytes()).digest()==before
        assert not list(root.glob('*.part'))
        print('All original hashes preserved; no partial PDF outputs remain.')

if __name__=='__main__':main()
