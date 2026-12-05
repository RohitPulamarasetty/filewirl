#!/usr/bin/env python3
"""Exercise a local macOS development bundle's real Studio IPC and worker.

Requires Pillow and a GUI session. This does not automate protected-folder
permissions, the native chooser or assistive technology acceptance.
"""
import base64
import argparse
import hashlib
import io
import json
from pathlib import Path
import struct
import shutil
import subprocess
import tempfile

from PIL import Image, ImageCms, ImageOps

ROOT = Path(__file__).resolve().parent.parent


def run(binary, args):
    result = subprocess.run([str(binary), *map(str, args)], capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    args = parser.parse_args()
    bundle = args.bundle.resolve()
    host = bundle / "Contents/MacOS/Filewirl"
    studio = (bundle / "Contents/Resources/Filewirl Studio.app" if host.is_file() else bundle)
    binary = studio / "Contents/MacOS/filewirl-studio"
    engine = (host.parent if host.is_file() else binary.parent) / "filewirl-engine"
    if not binary.is_file():
        raise SystemExit("Choose a built Filewirl or Filewirl Studio development bundle.")
    with tempfile.TemporaryDirectory(prefix="filewirl-studio-check-") as temporary:
        work = Path(temporary)
        source = work / "earth.png"
        shutil.copyfile(ROOT / "website/samples/sample.png", source)
        before = digest(source)
        receipt = work / "conversion.json"
        if host.is_file():
            run(host, ["--studio-smoke", source, "--receipt", receipt])
        else:
            run(binary, ["--smoke", source, receipt])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"], payload
        assert not payload["result"]["cancelled"], payload
        output = Path(payload["outputs"][0])
        assert digest(source) == before
        with Image.open(source) as original, Image.open(output) as converted:
            assert original.size == converted.size
            assert original.convert("RGBA").tobytes() == converted.convert("RGBA").tobytes()
        print("Native Studio → IPC → worker: exact WebP pixels; original preserved; process exited.")
        # SVG follows the same native chooser/drop tokens, preview and worker path.
        vector=work / "绘图 café.svg"
        vector.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="20" height="20" fill="#2468ac"/><rect x="20" width="10" height="20" fill="red" fill-opacity="0.5"/></svg>')
        vector_before=digest(vector)
        receipt=work / "svg-preview.json"
        run(binary,["--smoke",vector,receipt,"--preview"])
        shown=json.loads(receipt.read_text())
        assert shown["error"] is None and shown["preview"],shown
        with Image.open(io.BytesIO(base64.b64decode(shown["preview"].split(",",1)[1]))) as raster:
            assert raster.size==(40,20)
            assert raster.convert("RGBA").getpixel((2,2))==(0x24,0x68,0xac,255)
            assert raster.convert("RGBA").getpixel((22,2))==(255,0,0,128)
            assert raster.convert("RGBA").getpixel((32,2))[3]==0
        receipt=work / "svg-drop.json"
        run(binary,["--smoke",vector,receipt,"--drop-selection","--to","png"])
        vector_saved=json.loads(receipt.read_text())
        assert not vector_saved["result"]["failures"] and len(vector_saved["outputs"])==1,vector_saved
        vector_png=Path(vector_saved["outputs"][0])
        with Image.open(vector_png) as raster:
            assert raster.size==(40,20) and raster.convert("RGBA").getpixel((22,2))==(255,0,0,128)
        receipt=work / "svg-trial.json"
        run(binary,["--smoke",vector,receipt,"--to","png","--edit-preview"])
        vector_trial=json.loads(receipt.read_text())
        assert vector_trial["error"] is None and vector_trial["cache_removed"],vector_trial
        assert vector_trial["sha256"]==digest(vector_png),vector_trial
        receipt=work / "svg-mixed.json"
        run(binary,["--smoke",vector,receipt,"--to","webp","--also",source])
        mixed=json.loads(receipt.read_text())
        assert not mixed["result"]["failures"] and len(mixed["outputs"])==2,mixed
        assert digest(vector)==vector_before and digest(source)==before
        if host.is_file():
            receipt=work / "svg-wirl.json"
            run(host,["--smoke",vector,"--format","PNG","--receipt",receipt])
            wirl=json.loads(receipt.read_text())
            assert wirl["error"] is None and len(wirl["outputs"])==1,wirl
            with Image.open(wirl["outputs"][0]["path"]) as raster:
                assert raster.size==(40,20) and raster.convert("RGBA").getpixel((22,2))==(255,0,0,128)
        for mode in ("cancel","close"):
            receipt=work / ("svg-"+mode+".json")
            run(binary,["--smoke",vector,receipt,"--to","png","--"+mode+"-on-encode"])
            stopped=json.loads(receipt.read_text())
            assert stopped["result"]["cancelled"] and not stopped["outputs"],stopped
        assert digest(vector)==vector_before
        reference=subprocess.run(["node",str(ROOT/"scripts/check-svg-decoder.mjs"),str(engine)],capture_output=True,timeout=60)
        assert reference.returncode==0,reference.stderr.decode(errors="replace")
        print(reference.stdout.decode().strip())
        print("Native SVG preview/drop/trial/Save, mixed raster batch and Wirl conversion: independently decoded alpha/pixels, measured output, byte-identical trial, cancellation and unchanged originals.")
        # Inject the native event into the same backend handler used by Wry.
        # This verifies the real channel/UI/worker path, not physical Finder dragging.
        receipt = work / "native-drop.json"
        run(binary, ["--smoke", source, receipt, "--drop-selection"])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"] and len(payload["outputs"]) == 1, payload
        with Image.open(source) as original, Image.open(payload["outputs"][0]) as converted:
            assert converted.size == original.size
            assert converted.convert("RGBA").tobytes() == original.convert("RGBA").tobytes()
        assert digest(source) == before
        print("Native injected image-drop → channel → workspace → worker: exact pixels; original preserved.")
        # Foreground preview response from the actual mounted UI and native IPC.
        preview_source=work / "preview-source.png"
        preview_profile=ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        preview_exif=Image.Exif()
        preview_exif[274]=6
        strip=Image.new("RGBA",(2,1))
        strip.putdata([(255,0,0,0),(60,100,140,255)])
        strip.resize((3000,1500),Image.Resampling.NEAREST).save(preview_source,icc_profile=preview_profile,exif=preview_exif)
        preview_before=digest(preview_source)
        files_before=set(work.iterdir())
        receipt=work / "high-resolution-preview.json"
        run(binary,["--smoke",preview_source,receipt,"--preview"])
        shown=json.loads(receipt.read_text())
        assert shown["error"] is None and shown["preview"],shown
        png=base64.b64decode(shown["preview"].split(",",1)[1],validate=True)
        with Image.open(io.BytesIO(png)) as raster:
            assert raster.size==(1024,2048),raster.size
            assert not raster.info.get("icc_profile") and not raster.getexif()
            pixels=raster.convert("RGBA")
            # A half-image invisible red edge must never tint the visible blue.
            assert all(p[:3]==(60,100,140) for p in pixels.getdata() if p[3]>0)
            assert pixels.getchannel("A").getextrema()==(0,255)
        assert digest(preview_source)==preview_before
        assert set(work.iterdir())==files_before|{receipt}
        print("Native mounted preview → token IPC: 2048 px bound, EXIF orientation, sRGB pixels, alpha-correct edges, no metadata/image outputs and unchanged original.")
        settings={"width":256,"height":192,"keep_aspect":False,"rotate":90,"adjustments":{"exposure":10},"name_template":"{name}-{n}-{width}x{height}"}
        receipt=work / "edit-preview.json"
        files_before=set(work.iterdir())
        run(binary,["--smoke",source,receipt,"--edit-preview","--settings",json.dumps(settings)])
        trial=json.loads(receipt.read_text())
        assert trial["error"] is None and not trial["cancelled"] and trial["cache_removed"],trial
        assert set(work.iterdir())==files_before|{receipt} and digest(source)==before
        preview_png=base64.b64decode(trial["preview"]["image"].split(",",1)[1],validate=True)
        receipt=work / "edit-preview-save.json"
        run(binary,["--smoke",source,receipt,"--settings",json.dumps(settings)])
        saved=json.loads(receipt.read_text())
        assert not saved["result"]["failures"] and len(saved["outputs"])==1,saved
        saved_path=Path(saved["outputs"][0])
        assert digest(saved_path)==trial["sha256"] and saved_path.stat().st_size==trial["preview"]["bytes"]
        with Image.open(io.BytesIO(preview_png)) as raster,Image.open(saved_path) as final:
            assert raster.size==final.size==(192,256)
            assert raster.convert("RGBA").tobytes()==final.convert("RGBA").tobytes()
        assert digest(source)==before
        print("Native edit trial → same worker/settings → Save: byte-identical encode, independent display pixels/dimensions, no user image outputs during preview and temporary folder removed before response.")
        for mode in ["cancel","close"]:
            receipt=work / (mode+"-edit-preview.json")
            files_before=set(work.iterdir())
            run(binary,["--smoke",source,receipt,"--edit-preview","--"+mode+"-on-preview"])
            stopped=json.loads(receipt.read_text())
            assert stopped["cancelled"] and stopped["preview"] is None and stopped["error"] and stopped["cache_removed"],stopped
            assert set(work.iterdir())==files_before|{receipt} and digest(source)==before
            print(f"Native {mode} during edit preview: no preview result/user image outputs, temporary folder removed, original unchanged and process exited.")
        png_source=work / "png-compression.png"
        png_profile=ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        png_exif=Image.Exif(); png_exif[274]=6; png_exif[315]="Compression fixture"
        png_raster=Image.new("RGBA",(512,256))
        png_raster.putdata([((x//32)*15,(y//32)*25,90,20+(y//64)*60) for y in range(256) for x in range(512)])
        png_raster.save(png_source,compress_level=0,icc_profile=png_profile,exif=png_exif)
        png_before=digest(png_source)
        with Image.open(png_source) as original:
            expected_png=ImageOps.exif_transpose(original).convert("RGBA").tobytes()
        png_sizes={}
        for effort in ["fast","balanced","high"]:
            receipt=work / ("png-"+effort+".json")
            run(binary,["--smoke",png_source,receipt,"--to","png","--settings",json.dumps({"png_compression":effort,"metadata":{"authorship":True}})])
            payload=json.loads(receipt.read_text())
            assert not payload["result"]["failures"] and len(payload["outputs"])==1,payload
            result=payload["result"]["results"][0]
            assert result["png_compression"]==effort,result
            png_output=Path(payload["outputs"][0]); png_sizes[effort]=png_output.stat().st_size
            assert png_sizes[effort]==result["bytes"]
            with Image.open(png_output) as decoded:
                assert decoded.size==(256,512)
                assert decoded.convert("RGBA").tobytes()==expected_png
                assert decoded.info.get("icc_profile")==png_profile
                assert decoded.getexif().get(315)=="Compression fixture" and decoded.getexif().get(274)==1
            assert digest(png_source)==png_before
        assert png_sizes["high"]<png_sizes["fast"],png_sizes
        receipt=work / "png-high-preview.json"
        files_before=set(work.iterdir())
        run(binary,["--smoke",png_source,receipt,"--to","png","--edit-preview","--settings",json.dumps({"png_compression":"high","metadata":{"authorship":True}})])
        trial=json.loads(receipt.read_text())
        assert trial["error"] is None and trial["cache_removed"] and trial["preview"]["png_compression"]=="high",trial
        assert trial["sha256"]==digest(png_output) and trial["preview"]["bytes"]==png_sizes["high"]
        assert set(work.iterdir())==files_before|{receipt} and digest(png_source)==png_before
        print("Native PNG fast/balanced/high controls → worker: independent exact RGBA/orientation/ICC/selected EXIF, measured fixture compression benefit and byte-identical high-effort trial/Save with temporary cleanup.")
        # Actual mounted WebP controls -> native IPC -> pinned C encoder -> independent Pillow decode.
        for quality in [1, 80, 100]:
            webp_settings={"webp_compression":"lossy","quality":quality,"metadata":{"authorship":True}}
            receipt=work / ("webp-lossy-"+str(quality)+".json")
            run(binary,["--smoke",png_source,receipt,"--to","webp","--settings",json.dumps(webp_settings)])
            payload=json.loads(receipt.read_text())
            assert not payload["result"]["failures"] and len(payload["outputs"])==1,payload
            result=payload["result"]["results"][0]
            assert result["webp_compression"]=="lossy" and result["quality"]==quality,result
            webp_output=Path(payload["outputs"][0])
            assert result["bytes"]==webp_output.stat().st_size
            with Image.open(webp_output) as decoded, Image.open(png_source) as original:
                expected=ImageOps.exif_transpose(original).convert("RGBA")
                assert decoded.size==expected.size
                assert decoded.convert("RGBA").getchannel("A").tobytes()==expected.getchannel("A").tobytes()
                assert decoded.info.get("icc_profile")==png_profile
                assert decoded.getexif().get(315)=="Compression fixture" and decoded.getexif().get(274)==1
            receipt=work / ("webp-trial-"+str(quality)+".json")
            files_before=set(work.iterdir())
            run(binary,["--smoke",png_source,receipt,"--to","webp","--edit-preview","--settings",json.dumps(webp_settings)])
            trial=json.loads(receipt.read_text())
            assert trial["error"] is None and trial["cache_removed"],trial
            assert trial["preview"]["webp_compression"]=="lossy" and trial["preview"]["quality"]==quality,trial
            assert trial["sha256"]==digest(webp_output) and trial["preview"]["bytes"]==result["bytes"]
            assert set(work.iterdir())==files_before|{receipt} and digest(png_source)==png_before
        print("Native lossy WebP quality 1/80/100: independent alpha/orientation/ICC/EXIF decode, measured bytes, identical trial/Save and original preserved.")
        target_source=work / "target-profile.png"
        target_image=Image.frombytes("RGBA",(320,160),bytes((i*73+i//127)%256 if i%4!=3 else 128 for i in range(320*160*4)))
        target_exif=Image.Exif();target_exif[274]=6;target_exif[315]="Target fixture"
        target_image.save(target_source,icc_profile=png_profile,exif=target_exif)
        target_before=digest(target_source)
        for target_format in ["webp","jpeg"]:
            target_settings={"quality":80,"min_quality":80,"target_bytes":2000,"allow_downscale":True,"metadata":{"authorship":True}}
            if target_format=="webp":target_settings["webp_compression"]="lossy"
            receipt=work / (target_format+"-target.json")
            run(binary,["--smoke",target_source,receipt,"--to",target_format,"--settings",json.dumps(target_settings)])
            payload=json.loads(receipt.read_text());assert not payload["result"]["failures"] and len(payload["outputs"])==1,payload
            done=payload["result"]["results"][0];target_output=Path(payload["outputs"][0])
            assert done["bytes"]==target_output.stat().st_size<=2000 and done["quality"]==80,done
            assert done["width"]<=160 and done["height"]<=320
            with Image.open(target_output) as decoded:
                assert decoded.size==(done["width"],done["height"])
                assert decoded.info.get("icc_profile")==png_profile and decoded.getexif().get(315)=="Target fixture"
                assert decoded.getexif().get(274)==1
                if target_format=="webp":assert set(decoded.convert("RGBA").getchannel("A").getdata())=={128}
            receipt=work / (target_format+"-target-trial.json");before_files=set(work.iterdir())
            run(binary,["--smoke",target_source,receipt,"--to",target_format,"--edit-preview","--settings",json.dumps(target_settings)])
            trial=json.loads(receipt.read_text());assert not trial["error"] and trial["cache_removed"],trial
            assert trial["preview"]["bytes"]==done["bytes"] and trial["sha256"]==digest(target_output),trial
            assert set(work.iterdir())==before_files|{receipt} and digest(target_source)==target_before
        print("Native WebP/JPEG byte targets: mounted controls, exact measured budgets, explicit downscaling, independent profile/EXIF/orientation/alpha decode and identical trial/Save.")
        if host.is_file():
            for mode,extension in [(0,"jpeg"),(1,"webp")]:
                receipt=work / ("wirl-target-"+extension+".json")
                run(host,["--smoke",target_source,"--format","Compress…","--compress",f"{mode},2,80,80,1","--receipt",receipt])
                payload=json.loads(receipt.read_text());assert not payload["error"] and len(payload["outputs"])==1,payload
                path=Path(payload["outputs"][0]["path"]);assert path.stat().st_size==payload["outputs"][0]["bytes"]<=2000
                with Image.open(path) as decoded:
                    assert decoded.format==("JPEG" if mode==0 else "WEBP")
                    assert decoded.info.get("icc_profile")==png_profile
                    if mode==1:assert set(decoded.convert("RGBA").getchannel("A").getdata())=={128}
                assert digest(target_source)==target_before
            print("Native Wirl Compress button → shared worker: actual JPEG and WebP budgets, preserved profile/transparency and unchanged original.")
        gif_source=work / "gif-alpha.png"
        raster=Image.new("RGBA",(48,32)); raster.putdata([(20,80,140,127 if x<24 else 128) for y in range(32) for x in range(48)])
        raster.save(gif_source); gif_before=digest(gif_source)
        gif_settings={"gif_transparency":{"mode":"threshold","cutoff":128}}
        receipt=work / "gif-export.json"
        run(binary,["--smoke",gif_source,receipt,"--to","gif","--settings",json.dumps(gif_settings)])
        exported=json.loads(receipt.read_text())
        assert not exported["result"]["failures"] and len(exported["outputs"])==1,exported
        gif_output=Path(exported["outputs"][0])
        assert exported["result"]["results"][0]["gif_transparency"]==gif_settings["gif_transparency"]
        with Image.open(gif_output) as decoded:
            assert decoded.format=="GIF" and decoded.n_frames==1 and decoded.size==(48,32)
            rgba=decoded.convert("RGBA")
            assert rgba.getpixel((0,0))[3]==0 and rgba.getpixel((47,31))==(20,80,140,255)
        receipt=work / "gif-trial.json"; files_before=set(work.iterdir())
        run(binary,["--smoke",gif_source,receipt,"--to","gif","--settings",json.dumps(gif_settings),"--edit-preview"])
        trial=json.loads(receipt.read_text())
        assert trial["error"] is None and trial["cache_removed"] and trial["sha256"]==digest(gif_output),trial
        assert trial["preview"]["gif_transparency"]==gif_settings["gif_transparency"]
        assert set(work.iterdir())==files_before|{receipt} and digest(gif_source)==gif_before
        for interlace in [False,True]:
            static_source=work / ("independent-static-"+str(interlace)+".gif")
            expected=Image.new("RGB",(25,17))
            expected.putdata([(180,50,90) if y%2==0 else (10,20,30) for y in range(17) for x in range(25)])
            expected.save(static_source,interlace=interlace)
            source_before=digest(static_source)
            receipt=work / ("gif-import-"+str(interlace)+".json")
            run(binary,["--smoke",static_source,receipt,"--to","png"])
            imported=json.loads(receipt.read_text()); assert not imported["result"]["failures"],imported
            with Image.open(imported["outputs"][0]) as decoded:
                assert decoded.size==(25,17) and decoded.convert("RGB").tobytes()==expected.tobytes()
            assert digest(static_source)==source_before
        print("Native GIF controls → worker: independent Pillow interlaced/noninterlaced static imports and binary alpha export; byte-identical trial/Save, temporary cleanup and unchanged source.")
        animation_corpus=work / "animation-corpus"; animation_corpus.mkdir()
        for transparent in [False,True]:
            for disposal in [1,2,3]:
                frames=[]
                for n in range(4):
                    frame=Image.new("RGBA",(41,29),(0,0,0,0) if transparent else (180,20,30,255))
                    for x in range(n*7,n*7+10):
                        for y in range(7,18): frame.putpixel((x,y),(20,60+n*40,200,255))
                    frames.append(frame)
                fixture=animation_corpus / (f"animation-{transparent}-{disposal}.gif")
                kwargs={"transparency":0} if transparent else {}
                frames[0].save(fixture,save_all=True,append_images=frames[1:],duration=[0,10,20,30],loop=2,disposal=disposal,optimize=True,**kwargs)
                info=json.loads(run(engine,["animation-info",fixture]).stdout)
                assert info["loop_count"]==2 and info["duration_ms"]==60 and len(info["frames"])==4,info
                assert [f["delay_ms"] for f in info["frames"]]==[0,10,20,30]
        chromium=subprocess.run(["node",str(ROOT / "scripts/check-animation-decoder.mjs"),str(engine),str(animation_corpus)],capture_output=True,timeout=90)
        assert chromium.returncode==0,chromium.stderr.decode(errors="replace")
        print(chromium.stdout.decode().strip())
        animation_source=animation_corpus / "animation-True-3.gif"
        animation_before=digest(animation_source)
        receipt=work / "animation-native.json"
        run(binary,["--smoke",animation_source,receipt,"--animation"])
        extracted=json.loads(receipt.read_text()); assert extracted["error"] is None and extracted["result"]["index"]==3,extracted
        assert extracted["result"]["bytes"]==Path(extracted["output"]).stat().st_size
        with Image.open(animation_source) as reference, Image.open(extracted["output"]) as decoded:
            reference.seek(3); expected=reference.convert("RGBA"); actual=decoded.convert("RGBA")
            assert actual.size==expected.size
            assert all(a[3]==b[3] and (a[3]==0 or a==b) for a,b in zip(actual.get_flattened_data(),expected.get_flattened_data()))
        assert digest(animation_source)==animation_before
        print("Native animation selection → frame preview → Save button → worker: explicit last frame matches independent Pillow; measured bytes and original preserved.")
        original_group=animation_source.with_name(animation_source.stem+"-frames")
        before_group={file.name:digest(file) for file in original_group.iterdir()}
        receipt=work / "all-frames-native.json"
        run(binary,["--smoke",animation_source,receipt,"--animation","--all-frames"])
        extracted=json.loads(receipt.read_text()); assert extracted["error"] is None and extracted["result"]["frames"]==4,extracted
        folder=Path(extracted["output"]); assert folder!=original_group and folder.is_dir()
        manifest=json.loads((folder / "frames.json").read_text());assert manifest["loop_count"]==2 and manifest["duration_ms"]==60
        assert extracted["result"]["bytes"]==sum(file.stat().st_size for file in folder.iterdir())
        with Image.open(animation_source) as reference:
            for n,record in enumerate(manifest["frames"]):
                reference.seek(n);expected=reference.convert("RGBA")
                with Image.open(folder / record["file"]) as decoded:
                    actual=decoded.convert("RGBA");assert actual.size==expected.size
                    assert all(a[3]==b[3] and (a[3]==0 or a==b) for a,b in zip(actual.get_flattened_data(),expected.get_flattened_data()))
                assert record["index"]==n and record["delay_ms"]==n*10
        assert {file.name:digest(file) for file in original_group.iterdir()}==before_group
        assert digest(animation_source)==animation_before
        print("Native all-frames Save button → worker: complete independently decoded PNG folder and raw timing manifest; exact measured bytes, existing folder and source preserved.")

        large_animation=work / "large-animation.gif"
        animation_palette=[v for i in range(256) for v in ((i*7)%256,(i*13)%256,(i*23)%256)]
        large_frames=[]
        for n in range(20):
            frame=Image.new("P",(2000,1000),n+1); frame.putpalette(animation_palette); large_frames.append(frame)
        large_frames[0].save(large_animation,save_all=True,append_images=large_frames[1:],duration=20,disposal=1,transparency=0,loop=0)
        large_before=digest(large_animation)
        for mode in ["cancel","close"]:
            receipt=work / ("frame-"+mode+".json"); before_files=set(work.iterdir())
            run(binary,["--smoke",large_animation,receipt,"--animation","--"+mode+"-on-frame"])
            stopped=json.loads(receipt.read_text())
            assert stopped["cancelled"] and stopped["result"] is None and stopped["output"] is None,stopped
            assert set(work.iterdir())==before_files|{receipt} and digest(large_animation)==large_before
            print(f"Native {mode} during frame extraction: no output or partial receipt result; original preserved and process exited.")
        for mode in ["cancel","close"]:
            receipt=work / ("all-frames-"+mode+".json");before_files=set(work.iterdir())
            run(binary,["--smoke",large_animation,receipt,"--animation","--all-frames","--"+mode+"-on-frames"])
            stopped=json.loads(receipt.read_text());assert stopped["cancelled"] and stopped["result"] is None and stopped["output"] is None,stopped
            assert set(work.iterdir())==before_files|{receipt} and digest(large_animation)==large_before
            print(f"Native {mode} after a staged verified frame: whole private folder removed; no committed outputs; source preserved and process exited.")

        icon_source=work / "icon-source.png"
        Image.new("RGBA",(100,50),(40,80,120,128)).save(icon_source)
        icon_before=digest(icon_source)
        icon_settings={"icon_sizes":[16,32,64]}
        receipt=work / "icon-export.json"
        run(binary,["--smoke",icon_source,receipt,"--to","ico","--settings",json.dumps(icon_settings)])
        exported=json.loads(receipt.read_text())
        assert not exported["result"]["failures"] and len(exported["outputs"])==1,exported
        icon_output=Path(exported["outputs"][0])
        assert [image["width"] for image in exported["result"]["results"][0]["icon_images"]]==[16,32,64]
        with Image.open(icon_output) as icons:
            assert icons.ico.sizes()=={(16,16),(32,32),(64,64)}
            for size in [16,32,64]:
                raster=icons.ico.getimage((size,size)).convert("RGBA")
                assert raster.getpixel((0,0))==(0,0,0,0)
                assert raster.getpixel((size//2,size//2))==(40,80,120,128)
                assert not raster.info.get("icc_profile") and not raster.getexif()
        assert digest(icon_source)==icon_before
        receipt=work / "icon-trial.json"
        files_before=set(work.iterdir())
        run(binary,["--smoke",icon_source,receipt,"--to","ico","--settings",json.dumps(icon_settings),"--edit-preview"])
        trial=json.loads(receipt.read_text())
        assert trial["error"] is None and trial["cache_removed"] and trial["sha256"]==digest(icon_output),trial
        assert len(trial["preview"]["icon_images"])==3 and set(work.iterdir())==files_before|{receipt}
        # Independently authored PNG and classic DIB inputs, including real alpha.
        for bitmap in [False,True]:
            fixture=work / ("dib-source.ico" if bitmap else "png-source.ico")
            rgba=Image.new("RGBA",(64,64))
            rgba.putdata([(x*3,y*3,90,(x+y)*2) for y in range(64) for x in range(64)])
            rgba.save(fixture,format="ICO",sizes=[(16,16),(32,32),(64,64)],bitmap_format="bmp" if bitmap else "png")
            original_hash=digest(fixture)
            with Image.open(fixture) as icons: expected=icons.ico.getimage((64,64)).convert("RGBA").tobytes()
            receipt=work / ("dib-import.json" if bitmap else "png-import.json")
            run(binary,["--smoke",fixture,receipt,"--to","png"])
            converted=json.loads(receipt.read_text())
            assert not converted["result"]["failures"] and len(converted["outputs"])==1,converted
            with Image.open(converted["outputs"][0]) as raster:
                assert raster.size==(64,64) and raster.convert("RGBA").tobytes()==expected
            assert digest(fixture)==original_hash
        managed_icon=work / "profiled-icon.ico"
        managed_exif=Image.Exif(); managed_exif[274]=6; managed_exif[315]="Icon Artist"
        managed_png=io.BytesIO()
        Image.new("RGBA",(32,16),(60,100,140,77)).save(managed_png,format="PNG",icc_profile=png_profile,exif=managed_exif)
        packet=managed_png.getvalue()
        managed_icon.write_bytes(bytes([0,0,1,0,1,0])+struct.pack("<BBBBHHII",32,16,0,0,0,32,len(packet),22)+packet)
        managed_before=digest(managed_icon)
        receipt=work / "profiled-icon-import.json"
        run(binary,["--smoke",managed_icon,receipt,"--to","png","--settings",json.dumps({"metadata":{"authorship":True}})])
        imported=json.loads(receipt.read_text())
        assert not imported["result"]["failures"] and len(imported["outputs"])==1,imported
        with Image.open(imported["outputs"][0]) as raster:
            assert raster.size==(16,32) and raster.getpixel((0,0))==(60,100,140,77)
            assert raster.info.get("icc_profile")==png_profile and raster.getexif().get(315)=="Icon Artist" and raster.getexif().get(274)==1
        assert digest(managed_icon)==managed_before
        print("Native ICO controls → worker: independent Pillow reads all PNG icon sizes, padding/alpha, exact largest PNG/DIB imports and byte-identical trial/Save; originals unchanged and temporary trial removed.")
        crop = {"x": 64, "y": 80, "width": 256, "height": 192}
        receipt = work / "crop.json"
        run(binary, ["--smoke", source, receipt, "--crop", json.dumps(crop)])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"] and len(payload["outputs"]) == 1, payload
        with Image.open(source) as original, Image.open(payload["outputs"][0]) as cropped:
            assert cropped.size == (256, 192)
            assert cropped.convert("RGBA").tobytes() == original.crop((64,80,320,272)).convert("RGBA").tobytes()
        assert digest(source) == before
        print("Native Studio crop → IPC → worker: exact region pixels; original preserved.")
        if host.is_file():
            receipt = work / "wirl-crop.json"
            run(host, ["--smoke", source, "--receipt", receipt, "--format", "Crop…", "--crop", "64,80,256,192"])
            payload = json.loads(receipt.read_text())
            assert payload["error"] is None and len(payload["outputs"]) == 1, payload
            with Image.open(source) as original, Image.open(payload["outputs"][0]["path"]) as cropped:
                assert cropped.size == (256,192)
                assert cropped.convert("RGBA").tobytes() == original.crop((64,80,320,272)).convert("RGBA").tobytes()
            assert digest(source) == before
            print("Native Wirl crop button → worker: exact region pixels; original preserved.")
        for index, (resize, expected) in enumerate([
            ({"resize_percent":50}, (256,255)),
            ({"width":200,"height":100}, (101,100)),
            ({"width":120,"height":80,"keep_aspect":False}, (120,80)),
            ({"resize_percent":125,"allow_upscale":True}, (640,636)),
        ]):
            receipt = work / f"resize-{index}.json"
            run(binary, ["--smoke", source, receipt, "--resize", json.dumps(resize)])
            payload = json.loads(receipt.read_text())
            assert not payload["result"]["failures"] and len(payload["outputs"]) == 1, payload
            with Image.open(payload["outputs"][0]) as resized:
                assert resized.size == expected, (resize,resized.size,expected)
            assert digest(source) == before
        print("Native Studio resize controls → IPC → worker: percentage, fit, exact and explicit enlargement decode at verified dimensions.")
        if host.is_file():
            for index, (settings, expected) in enumerate([("2,,,50,0",(256,255)),("0,200,100,,0",(101,100)),("1,120,80,,0",(120,80)),("2,,,125,1",(640,636))]):
                receipt = work / f"wirl-resize-{index}.json"
                run(host, ["--smoke", source, "--receipt", receipt, "--format", "Resize…", "--resize", settings])
                payload = json.loads(receipt.read_text())
                assert payload["error"] is None and len(payload["outputs"]) == 1, payload
                with Image.open(payload["outputs"][0]["path"]) as resized:
                    assert resized.size == expected
                assert digest(source) == before
            print("Native Wirl resize button → worker: all four resize settings produce decoded dimensions; originals preserved.")
        profiled = work / "profiled-oriented.png"
        profile = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        pattern = Image.new("RGB", (16,10))
        pattern.putdata([(x*13,y*19,(x+y)*7) for y in range(10) for x in range(16)])
        exif = Image.Exif()
        exif[274] = 6
        exif[315] = "Filewirl test fixture"
        pattern.save(profiled, icc_profile=profile, exif=exif)
        profiled_before = digest(profiled)
        for index, (resize, expected) in enumerate([({"resize_percent":50}, (5,8)), ({"width":8,"height":8,"keep_aspect":False}, (8,8))]):
            receipt = work / f"profiled-resize-{index}.json"
            run(binary, ["--smoke", profiled, receipt, "--resize", json.dumps(resize)])
            result = json.loads(receipt.read_text())
            assert not result["result"]["failures"] and len(result["outputs"]) == 1, result
            with Image.open(result["outputs"][0]) as resized:
                assert resized.size == expected, resized.size
                assert resized.info.get("icc_profile") == profile
                assert not resized.getexif()
            assert digest(profiled) == profiled_before
        print("Native profiled Studio resize: percentage/exact dimensions, ICC retained, normalized orientation, originals unchanged.")

        receipt = work / "profiled-crop.json"
        run(binary, ["--smoke", profiled, receipt, "--crop", json.dumps({"x":1,"y":2,"width":7,"height":11})])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"] and len(payload["outputs"]) == 1, payload
        with Image.open(profiled) as original, Image.open(payload["outputs"][0]) as cropped:
            expected = ImageOps.exif_transpose(original).crop((1,2,8,13))
            assert cropped.size == (7,11)
            assert cropped.convert("RGBA").tobytes() == expected.convert("RGBA").tobytes()
            assert cropped.info.get("icc_profile") == profile
            assert not cropped.getexif()
        assert digest(profiled) == profiled_before
        print("Native oriented RGB-ICC crop: exact normalized pixels/profile; EXIF removed; original preserved.")
        adjustment_source = work / "adjustment.png"
        Image.new("RGBA",(16,16),(128,128,128,77)).save(adjustment_source)
        adjustment_before = digest(adjustment_source)
        for index, (settings, expected) in enumerate([({"exposure":10},176), ({"exposure":-10},92), ({"contrast":-100},118)]):
            receipt = work / f"adjustment-{index}.json"
            run(binary,["--smoke",adjustment_source,receipt,"--settings",json.dumps({"adjustments":settings})])
            payload = json.loads(receipt.read_text())
            assert not payload["result"]["failures"] and len(payload["outputs"]) == 1,payload
            with Image.open(payload["outputs"][0]) as adjusted:
                assert adjusted.size == (16,16)
                pixel=adjusted.convert("RGBA").getpixel((8,8))
                assert all(abs(v-expected)<=1 for v in pixel[:3]),pixel
                assert pixel[3] == 77,pixel
            assert digest(adjustment_source)==adjustment_before
        print("Native Studio adjustment controls → worker: +/- exposure and contrast decode at independent reference values; alpha and originals preserved.")
        receipt = work / "canvas-border.json"
        run(binary,["--smoke",adjustment_source,receipt,"--settings",json.dumps({"canvas":{"width":24,"height":20,"anchor":"center","background":[0,0,0,0]},"border":{"width":2,"colour":[255,255,255,255]}})])
        framed=json.loads(receipt.read_text())
        assert not framed["result"]["failures"] and len(framed["outputs"]) == 1,framed
        with Image.open(framed["outputs"][0]) as result:
            assert result.size == (28,24),result.size
            rgba=result.convert("RGBA")
            assert rgba.getpixel((0,0)) == (255,255,255,255)
            assert rgba.getpixel((2,2)) == (0,0,0,0)
            assert rgba.getpixel((6,4)) == (128,128,128,77)
        assert digest(adjustment_source)==adjustment_before
        print("Native Studio canvas+border controls → worker: exact dimensions, pixel position, transparency and unchanged original.")
        watermark_source = work / "watermark.png"
        Image.new("RGBA", (256,96), (0,0,0,255)).save(watermark_source)
        watermark_before = digest(watermark_source)
        receipt = work / "text-watermark.json"
        settings = {"text_watermark":{"text":"H","font_size":32,"opacity":50,"anchor":"center","margin":4,"colour":[255,255,255]}}
        run(binary,["--smoke",watermark_source,receipt,"--settings",json.dumps(settings)])
        marked = json.loads(receipt.read_text())
        assert not marked["result"]["failures"] and len(marked["outputs"]) == 1, marked
        with Image.open(marked["outputs"][0]) as result:
            assert result.size == (256,96), result.size
            pixels = list(result.convert("RGBA").getdata())
            assert any(abs(p[0]-188)<=1 and p[0]==p[1]==p[2] for p in pixels)
            assert all(p[3]==255 and p[0]<=189 for p in pixels)
            assert result.convert("RGBA").getpixel((0,0)) == (0,0,0,255)
        assert digest(watermark_source) == watermark_before
        print("Native text watermark controls → worker: independent linear opacity, bounded ink, original unchanged.")
        logo_source = work / "logo.png"
        Image.new("RGBA",(4,3),(255,255,255,128)).save(logo_source)
        logo_before = digest(logo_source)
        receipt = work / "image-watermark.json"
        settings = {"image_watermark":{"width_percent":20,"opacity":50,"anchor":"bottom_right","margin":2,"allow_upscale":False}}
        run(binary,["--smoke",watermark_source,receipt,"--watermark",logo_source,"--settings",json.dumps(settings)])
        marked = json.loads(receipt.read_text())
        assert not marked["result"]["failures"] and len(marked["outputs"]) == 1, marked
        with Image.open(marked["outputs"][0]) as result:
            rgba=result.convert("RGBA")
            for y in range(96):
                for x in range(256):
                    p=rgba.getpixel((x,y))
                    if 250<=x<254 and 91<=y<94:
                        assert abs(p[0]-137)<=1 and p[0]==p[1]==p[2] and p[3]==255, p
                    else:
                        assert p==(0,0,0,255), (x,y,p)
        assert digest(watermark_source)==watermark_before and digest(logo_source)==logo_before
        print("Native image watermark selection token → worker: independent linear opacity, exact placement, both originals unchanged.")
        output_directory=work / "exports"
        output_directory.mkdir()
        sentinel=output_directory / "watermark-256x96-5.webp"
        sentinel.write_bytes(b"existing")
        receipt=work / "export-names.json"
        run(binary,["--smoke",watermark_source,receipt,"--also",adjustment_source,"--output-directory",output_directory,"--settings",json.dumps({"name_template":"{name}-{width}x{height}-{n}","name_index":5})])
        exported=json.loads(receipt.read_text())
        assert not exported["result"]["failures"] and len(exported["outputs"])==2, exported
        expected_names=["watermark-256x96-5-1.webp","adjustment-16x16-6.webp"]
        assert [result["name"] for result in exported["result"]["results"]]==expected_names, exported
        assert {Path(path).name for path in exported["outputs"]}==set(expected_names), exported
        originals=dict(zip(expected_names,[watermark_source,adjustment_source]))
        for path in exported["outputs"]:
            original=originals[Path(path).name]
            assert Path(path).parent==output_directory.resolve()
            with Image.open(path) as result, Image.open(original) as source_image:
                assert result.size==source_image.size
                assert result.convert("RGBA").tobytes()==source_image.convert("RGBA").tobytes()
        assert sentinel.read_bytes()==b"existing"
        assert digest(watermark_source)==watermark_before and digest(adjustment_source)==adjustment_before
        assert len(list(output_directory.iterdir()))==3
        print("Native output folder token and batch filename templates → worker: final dimensions, ordered numbering, collision copy, unchanged originals and existing destination.")
        palette_source=work / "palette.png"
        palette_image=Image.new("RGBA",(4,1))
        palette_image.putdata([(255,0,0,255),(0,0,255,128),(0,255,0,0),(0,255,0,0)])
        palette_image.save(palette_source)
        palette_before=digest(palette_source)
        files_before=set(work.iterdir())
        receipt=work / "palette.json"
        run(binary,["--smoke",palette_source,receipt,"--palette"])
        extracted=json.loads(receipt.read_text())
        assert not extracted["error"] and not extracted["cancelled"],extracted
        palette=extracted["palette"]
        assert palette["visible_pixels"]==2 and palette["pixel_count"]==4 and palette["colour_space"]=="srgb",palette
        assert [colour["hex"] for colour in palette["colours"]]==["#FF0000","#0000FF"],palette
        assert abs(palette["colours"][0]["weight_percent"]-255/383*100)<0.000001
        assert digest(palette_source)==palette_before
        assert set(work.iterdir())==files_before|{receipt}
        print("Native palette controls → worker: independent opacity-weighted sRGB colours, hidden RGB ignored, no image outputs or input changes.")
        palette_large=work / "palette-large.png"
        with Image.open(ROOT / "website/samples/sample.png") as image:
            image.convert("RGB").resize((2048,2048)).save(palette_large)
        palette_large_before=digest(palette_large)
        for mode in ("cancel","close"):
            receipt=work / (mode+"-palette.json")
            run(binary,["--smoke",palette_large,receipt,"--palette","--"+mode+"-on-palette"])
            cancelled=json.loads(receipt.read_text())
            assert cancelled["cancelled"] and cancelled["palette"] is None and cancelled["error"],cancelled
            assert digest(palette_large)==palette_large_before
            assert not list(work.glob("palette-large*.webp"))
            print(f"Native {mode} during palette analysis: no partial palette or image outputs, original unchanged, exited.")
        from PIL.TiffImagePlugin import IFDRational
        metadata_source=work / "metadata-source.png"
        metadata_profile=ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        metadata_exif=Image.Exif()
        metadata_exif[274]=6
        metadata_exif[315]="Fixture Artist"
        metadata_exif[33432]="Fixture Copyright"
        metadata_exif[271]="Fixture Camera"
        metadata_exif[272]="Fixture Model"
        metadata_exif[34665]={36867:"2020:01:02 03:04:05",36881:"+01:00",37500:b"PRIVATE camera notes",40962:9999}
        metadata_exif[34853]={0:bytes([2,3,0,0]),1:"N",2:(IFDRational(12),IFDRational(30),IFDRational(0)),3:"E",4:(IFDRational(45),IFDRational(15),IFDRational(0)),29:"2020:01:02"}
        Image.new("RGBA",(10,8),(60,100,140,77)).save(metadata_source,icc_profile=metadata_profile,exif=metadata_exif)
        metadata_before=digest(metadata_source)
        files_before=set(work.iterdir())
        receipt=work / "metadata-inspection.json"
        run(binary,["--smoke",metadata_source,receipt,"--metadata"])
        inspected=json.loads(receipt.read_text())
        assert not inspected["error"] and not inspected["cancelled"],inspected
        assert inspected["metadata"]["has_gps"] and inspected["metadata"]["has_icc_profile"]
        assert any(field["name"]=="Artist" and "Fixture Artist" in field["value"] for field in inspected["metadata"]["fields"])
        assert digest(metadata_source)==metadata_before and set(work.iterdir())==files_before|{receipt}
        receipt=work / "metadata-retention.json"
        run(binary,["--smoke",metadata_source,receipt,"--settings",json.dumps({"metadata":{"authorship":True,"capture_time":True},"resize_percent":50})])
        retained=json.loads(receipt.read_text())
        assert not retained["result"]["failures"] and len(retained["outputs"])==1,retained
        expected_tags={"Artist","Copyright","DateTimeOriginal","OffsetTimeOriginal"}
        assert set(retained["result"]["results"][0]["metadata_retained"])==expected_tags,retained
        def check_retained_metadata(path):
            with Image.open(path) as result:
                assert result.size==(4,5),result.size
                assert result.info.get("icc_profile")==metadata_profile
                fields=result.getexif()
                assert fields[315]=="Fixture Artist" and fields[33432]=="Fixture Copyright"
                assert fields[274]==1
                assert not fields.get(271) and not fields.get(272) and not fields.get(34853)
                capture=fields.get_ifd(34665)
                assert capture[36867]=="2020:01:02 03:04:05" and capture[36881]=="+01:00"
                assert 37500 not in capture and 40962 not in capture
        check_retained_metadata(retained["outputs"][0])
        for kind in ("jpeg","png","webp","tiff"):
            out=run(engine,["convert",metadata_source,"--to",kind,"--width","4","--keep-authorship","--keep-capture-time","--json"])
            result=json.loads(out.stdout)["results"][0]
            assert result["ok"] and not result["result"]["metadata_removed"],result
            check_retained_metadata(result["result"]["output"])
        receipt=work / "metadata-gps.json"
        run(binary,["--smoke",metadata_source,receipt,"--settings",json.dumps({"metadata":{"location":True}})])
        located=json.loads(receipt.read_text())
        assert not located["result"]["failures"] and len(located["outputs"])==1,located
        with Image.open(located["outputs"][0]) as result:
            fields=result.getexif()
            assert not fields.get(315)
            assert not fields.get_ifd(34665).get(36867)
            gps=fields.get_ifd(34853)
            assert gps[1]=="N" and gps[3]=="E"
            assert tuple(map(float,gps[2]))==(12,30,0)
            assert tuple(map(float,gps[4]))==(45,15,0)
            assert gps[29]=="2020:01:02"
        assert digest(metadata_source)==metadata_before
        print("Native metadata inspection/retention controls → worker and all four EXIF encoders: independent Pillow values, explicit GPS, normalized orientation/geometry, stale fields/camera notes omitted, exact ICC and unchanged source.")
        metadata_large=work / "metadata-large.png"
        large_exif=Image.Exif()
        large_exif[34665]={37500:b"x"*(3*1024*1024)}
        Image.new("RGB",(32,32),(50,90,130)).save(metadata_large,exif=large_exif)
        metadata_large_before=digest(metadata_large)
        for mode in ("cancel","close"):
            receipt=work / (mode+"-metadata.json")
            run(binary,["--smoke",metadata_large,receipt,"--metadata","--"+mode+"-on-metadata"])
            cancelled=json.loads(receipt.read_text())
            assert cancelled["cancelled"] and cancelled["metadata"] is None and cancelled["error"],cancelled
            assert digest(metadata_large)==metadata_large_before
            assert not list(work.glob("metadata-large*.webp"))
            print(f"Native {mode} during metadata inspection: no partial report or image outputs, original unchanged, exited.")
        for kind, mode in [("tiff","RGBA"),("bmp","RGB")]:
            fixture = work / f"native-input.{kind}"
            sample = Image.new(mode,(13,9),(33,77,121,88) if mode=="RGBA" else (33,77,121))
            sample.save(fixture)
            fixture_before=digest(fixture)
            receipt=work / f"native-{kind}.json"
            run(binary,["--smoke",fixture,receipt])
            payload=json.loads(receipt.read_text())
            assert not payload["result"]["failures"] and len(payload["outputs"])==1,payload
            with Image.open(fixture) as original,Image.open(payload["outputs"][0]) as converted:
                assert converted.size==original.size and converted.convert("RGBA").tobytes()==original.convert("RGBA").tobytes()
            assert digest(fixture)==fixture_before
        print("Native TIFF/BMP selection → workspace → worker: independently decoded exact static pixels, alpha and unchanged inputs.")
        # Verify exported containers using Pillow, separately from Rust codecs.
        result = json.loads(run(engine,["convert",profiled,"--to","tiff","--json"]).stdout)
        output = Path(result["results"][0]["result"]["output"])
        with Image.open(profiled) as original,Image.open(output) as exported:
            expected=ImageOps.exif_transpose(original)
            assert exported.size==expected.size and exported.convert("RGBA").tobytes()==expected.convert("RGBA").tobytes()
            assert exported.info.get("icc_profile")==profile
            assert exported.getexif().get(274,1)==1 and 315 not in exported.getexif()
        entries=set(work.iterdir())
        rejected=subprocess.run([str(engine),"convert",str(profiled),"--to","bmp","--json"],capture_output=True,timeout=60)
        assert rejected.returncode!=0 and set(work.iterdir())==entries
        result=json.loads(run(engine,["convert",profiled,"--to","bmp","--colour-policy","srgb","--json"]).stdout)
        report=result["results"][0]["result"]
        assert report["colour_converted"] and not report["icc_preserved"]
        with Image.open(profiled) as original,Image.open(report["output"]) as exported:
            expected=ImageCms.profileToProfile(ImageOps.exif_transpose(original),ImageCms.ImageCmsProfile(io.BytesIO(profile)),ImageCms.createProfile("sRGB"),renderingIntent=1)
            assert exported.size==expected.size and not exported.info.get("icc_profile")
            assert max(abs(a-b) for a,b in zip(exported.convert("RGB").tobytes(),expected.convert("RGB").tobytes()))<=2
        assert digest(profiled)==profiled_before
        multi=work / "two-pages.tiff"
        Image.new("RGB",(3,2),"red").save(multi,save_all=True,append_images=[Image.new("RGB",(3,2),"blue")])
        multi_before=digest(multi);entries=set(work.iterdir())
        rejected=subprocess.run([str(engine),"convert",str(multi),"--to","png","--json"],capture_output=True,timeout=60)
        assert rejected.returncode!=0 and b"animation_requires_engine" in rejected.stdout
        assert set(work.iterdir())==entries and digest(multi)==multi_before
        print("Independent TIFF/BMP exports: exact TIFF pixels/ICC/orientation; explicit sRGB BMP matches LittleCMS; true multipage TIFF refused without writes.")
        second = work / "photo.jpg"
        shutil.copyfile(ROOT / "website/samples/sample-jpeg.jpg", second)
        originals = {path.name: (path, digest(path)) for path in (source, second)}
        receipt = work / "batch.json"
        run(binary, ["--smoke", source, receipt, "--also", second])
        payload = json.loads(receipt.read_text())
        assert not payload["result"]["failures"] and len(payload["result"]["results"]) == 2, payload
        for result in payload["result"]["results"]:
            original, before = originals[result["input_name"]]
            output = next(Path(path) for path in payload["outputs"] if Path(path).name == result["name"])
            assert digest(original) == before
            reference = original
            if original.suffix.lower() in (".jpg", ".jpeg"):
                # JPEG decoders may round differently. Verify that the native
                # WebP retains the same decoded pixels as a lossless PNG path,
                # then compare both lossless formats with Pillow's decoders.
                decoded = json.loads(run(engine, ["convert", original, "--to", "png", "--json"]).stdout)
                reference = Path(decoded["results"][0]["result"]["output"])
            with Image.open(reference) as a, Image.open(output) as b:
                assert a.size == b.size and a.convert("RGBA").tobytes() == b.convert("RGBA").tobytes()
        print("Native mixed PNG/JPEG batch: two lossless WebP results; originals preserved.")
        # Exercise the real checksum UI -> IPC -> streaming worker on arbitrary files.
        arbitrary = work / "document.txt"
        arbitrary.write_bytes(b"Filewirl offline checksum\x00\xff")
        empty = work / "empty.bin"
        empty.write_bytes(b"")
        archive = work / "archive.zip"
        import zipfile
        with zipfile.ZipFile(archive, "w") as zipped:
            zipped.writestr("notes.txt", "A real ZIP fixture.")
        checksums = {path.name: (path, digest(path)) for path in (arbitrary, empty, archive)}
        receipt = work / "checksums.json"
        run(binary, ["--smoke", arbitrary, receipt, "--checksum", "--also", empty, "--also", archive])
        payload = json.loads(receipt.read_text())
        assert not payload["failures"] and not payload["cancelled"] and len(payload["results"]) == 3, payload
        for result in payload["results"]:
            original, before = checksums[result["name"]]
            assert result["sha256"] == before == digest(original)
            assert result["bytes"] == original.stat().st_size
        print("Native SHA-256 text/empty/ZIP batch matches hashlib; originals unchanged.")
        large = work / "large.bin"
        with large.open("wb") as stream:
            stream.truncate(128 * 1024 * 1024)
        before = digest(large)
        for mode in ("cancel", "close"):
            receipt = work / (mode + "-hash.json")
            run(binary, ["--smoke", large, receipt, "--checksum", "--" + mode + "-on-hash"])
            payload = json.loads(receipt.read_text())
            assert payload["cancelled"] and not payload["results"] and not payload["failures"], payload
            assert digest(large) == before
            print(f"Native {mode} during hashing: no partial checksum; original unchanged; exited.")
        for mode in ("cancel", "close"):
            source = work / (mode + ".png")
            with Image.open(ROOT / "website/samples/sample.png") as image:
                image.convert("RGB").resize((4000, 3000)).save(source)
            before = digest(source)
            receipt = work / (mode + ".json")
            run(binary, ["--smoke", source, receipt, "--" + mode + "-on-encode"])
            payload = json.loads(receipt.read_text())
            assert "encoding" in payload["stages"], payload
            assert payload["result"]["cancelled"] and not payload["outputs"], payload
            assert digest(source) == before
            assert not list(work.glob(mode + "*.webp"))
            assert not list(work.glob("*.part"))
            print(f"Native {mode} during encoding: original preserved; no output; process exited.")


if __name__ == "__main__":
    main()
