import json, subprocess, tempfile
from pathlib import Path
from PIL import Image, ImageStat
from icons import B, F, I, bat, bleed, faceted, sky

here=Path(__file__).resolve().parent
repo=here.parents[2]
app=repo/"crates/ardia-app/resources"
ui=repo/"crates/ardia-ui/assets"
SLOTS={"default":"armor","midnight":"moonrise","daylight":"daylight","plum":"violet","ocean":"sonar","mono":"stealth","noir":"gold"}

def rendered(svgs, side=1024):
    with tempfile.TemporaryDirectory() as folder:
        folder=Path(folder)
        subprocess.run(["swiftc","-O","-o",folder/"render",here/"render.swift"],check=True)
        args=[]
        for name, svg in svgs.items():
            (folder/f"{name}.svg").write_text(svg)
            args+=[folder/f"{name}.svg",folder/f"{name}.png"]
        subprocess.run([folder/"render",str(side),*args],check=True,stdout=subprocess.DEVNULL)
        return {name: Image.open(folder/f"{name}.png").convert("RGBA").copy() for name in svgs}

def sized(image, side): return image.resize((side,side),Image.LANCZOS)
def save(image, path): path.parent.mkdir(parents=True,exist_ok=True); image.save(path,optimize=True)

PLATE='''<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#30343b"/><stop offset=".55" stop-color="#17191d"/><stop offset="1" stop-color="#08090a"/></linearGradient>
<radialGradient id="back" cx=".5" cy=".46" r=".5"><stop offset="0" stop-color="#8fa6c4" stop-opacity=".42"/><stop offset="1" stop-color="#8fa6c4" stop-opacity="0"/></radialGradient>'''
STEEL='''<linearGradient id="steel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a3afc0"/><stop offset=".5" stop-color="#69748a"/><stop offset="1" stop-color="#3b4352"/></linearGradient>
<linearGradient id="edge" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".45" stop-color="#c3cfe0"/><stop offset="1" stop-color="#75839a"/></linearGradient>'''
bird=bat(.95,526,extra='fill="#000" opacity=".85" filter="url(#b24)"')+bat(.95,502,extra='fill="url(#steel)"')+faceted(.95,502,"#c9d8ee","#000",.8)+bat(.95,502,extra='fill="none" stroke="url(#edge)" stroke-width="5" stroke-linejoin="round"')

def scene(far, near, moon):
    def town(base, k, c, shift=0): return "".join(f'<rect x="{(x-80)*.222+shift:.1f}" y="{base-h*k:.1f}" width="{w*.222+.4:.1f}" height="{h*k+40:.1f}" fill="{c}"/>' for x,w,h in sky)
    frame=lambda body: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200">{body}</svg>'
    return {"sun":frame(f'<circle cx="100" cy="78" r="56" fill="{moon}"/><path d="{B}" transform="translate(100 84) scale(.2)" fill="{near}"/>'),
            "back":frame(town(178,.28,far,-4)),"front":frame(town(200,.26,near))}

def tint(path):
    image=Image.open(path).convert("RGBA")
    return "#%02x%02x%02x" % tuple(int(v) for v in ImageStat.Stat(image.convert("RGB"),image.getchannel("A")).mean)

def main():
    jobs={f"full-{n}":s for n,s in I.items()}|{f"flat-{n}":s for n,s in F.items()}
    jobs["layer-plate"]=bleed(PLATE,'<rect width="1024" height="1024" fill="url(#bg)"/><rect width="1024" height="1024" fill="url(#back)"/>')
    jobs["layer-bat"]=bleed(STEEL,bird)
    jobs["glyph"]=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-360 -349 720 720"><path d="{B}"/></svg>'
    marks=ui/"ntp-mark"
    palette=here/"new-tab-colors.json"
    if not palette.exists():
        palette.write_text(json.dumps({p.name[:-9]:{k:tint(marks/f"{p.name[:-9]}-{k}.png") for k in ("sun","back","front")} for p in sorted(marks.glob("*-back.png"))},indent=2)+"\n")
    colors=json.loads(palette.read_text())
    for name, c in colors.items():
        jobs|={f"ntp-{name}-{k}":s for k,s in scene(c["back"],c["front"],c["sun"]).items()}
    out=rendered(jobs)
    main_icon=out["full-armor"]
    for slot, name in SLOTS.items():
        if slot!="default": save(sized(out[f"full-{name}"],512),app/f"app-icons/{slot}.png")
        save(sized(out[f"flat-{name}"],512),app/f"app-icons/{slot}-flat.png")
    for path in (app/"AppIcon.appiconset").glob("icon_*.png"):
        points, scale=path.stem.split("_")[1:]
        save(sized(main_icon,int(points.split("x")[0])*int(scale[0])),path)
    layers=app/"AppIcon.icon/Assets"
    for old in layers.glob("*.png"): old.unlink()
    grey=lambda image: Image.merge("RGBA",(*[image.convert("L")]*3,image.getchannel("A")))
    for part in ("plate","bat"):
        image=out[f"layer-{part}"]
        save(image,layers/f"{part}.png"); save(grey(image),layers/f"{part}-tinted.png")
    still={"shadow":{"kind":"none","opacity":.5},"specular":False,"translucency":{"enabled":False,"value":.5}}
    group=lambda part: {"name":part,"layers":[{"name":part,"glass":False,"image-name-specializations":[{"value":f"{part}.png"},{"appearance":"tinted","value":f"{part}-tinted.png"}]}],**still}
    (app/"AppIcon.icon/icon.json").write_text(json.dumps({"fill":{"solid":"srgb:0.09020,0.09804,0.11373,1.00000"},"groups":[group("bat"),group("plate")],"supported-platforms":{"squares":["macOS"]}},indent=2)+"\n")
    for path in (ui/"app-icon.png",ui/"onboarding/app-icon.png",repo/"apps/browser/assets/app-icon.png",here/"icon.png"): save(sized(main_icon,512),path)
    glyph=sized(out["glyph"],32).getchannel("A")
    shade=Image.open(ui/"new-tab-mark.png").convert("LA").getchannel("L").getextrema()[0]
    save(Image.merge("LA",(Image.new("L",(32,32),shade),glyph)),ui/"new-tab-mark.png")
    for name in colors:
        for k in ("sun","back","front"): save(sized(out[f"ntp-{name}-{k}"],200),marks/f"{name}-{k}.png")
    for side in (16,24,32,48,64,128,256): save(sized(main_icon.crop((84,84,940,940)),side),here/f"logo/{side}.png")

if __name__=="__main__": main()
