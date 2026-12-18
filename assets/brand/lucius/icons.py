import math, random, subprocess
from bats import BATS
B=BATS["rise"]
T="M 418.17,100.00 L 605.83,100.00 C 659.34,100.00 719.21,100.00 760.89,108.53 C 837.42,122.77 901.23,186.58 915.47,263.11 C 924.00,304.79 924.00,364.66 924.00,418.17 L 924.00,605.83 C 924.00,659.34 924.00,719.21 915.47,760.89 C 901.23,837.42 837.42,901.23 760.89,915.47 C 719.21,924.00 659.34,924.00 605.83,924.00 L 418.17,924.00 C 364.66,924.00 304.79,924.00 263.11,915.47 C 186.58,901.23 122.77,837.42 108.53,760.89 C 100.00,719.21 100.00,659.34 100.00,605.83 L 100.00,418.17 C 100.00,364.66 100.00,304.79 108.53,263.11 C 122.77,186.58 186.58,122.77 263.11,108.53 C 304.79,100.00 364.66,100.00 418.17,100.00 Z"
COMMON=f'''<clipPath id="tile"><path d="{T}"/></clipPath><path id="bat" d="{B}"/>
<filter id="shadow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="13"/></filter>
<linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".35" stop-color="#fff" stop-opacity=".08"/><stop offset="1" stop-color="#fff" stop-opacity=".16"/></linearGradient>
<filter id="b4" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="4"/></filter>
<filter id="b10" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="10"/></filter>
<filter id="b24" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="24"/></filter>
<filter id="b50" x="-80%" y="-80%" width="260%" height="260%"><feGaussianBlur stdDeviation="50"/></filter>'''
def bleed(defs,body):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="100 100 824 824"><defs>{COMMON}{defs}</defs>{body}</svg>'''
def wrap(defs,body,rim=1.0):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><defs>{COMMON}{defs}</defs>
<path d="{T}" transform="translate(0 7)" fill="#000" opacity=".32" filter="url(#shadow)"/>
<g clip-path="url(#tile)">{body}<path d="{T}" fill="none" stroke="url(#rim)" stroke-width="5" opacity="{rim}"/></g></svg>'''
def bat(s,y=500,x=512,extra=''): return f'<use href="#bat" transform="translate({x} {y}) scale({s})" {extra}/>'
I={}
rings="".join(f'<circle cx="512" cy="512" r="{r}" fill="none" stroke="#7df3ff" stroke-width="{w}" opacity="{o}"/>' for r,w,o in [(150,9,.95),(225,8,.8),(302,7,.6),(382,6,.42),(466,5,.28),(554,4,.17)])
I["sonar"]=wrap('''<radialGradient id="bg" cx=".5" cy=".5" r=".72"><stop offset="0" stop-color="#1fb6d9"/><stop offset=".22" stop-color="#0b6e98"/><stop offset=".55" stop-color="#062a48"/><stop offset="1" stop-color="#020813"/></radialGradient>''',
 f'<rect width="1024" height="1024" fill="url(#bg)"/><g filter="url(#b10)" opacity=".8">{rings}</g>{rings}'
 +bat(.93,502,extra='fill="#5ff0ff" filter="url(#b24)" opacity=".55"')+bat(.93,502,extra='fill="#020a12" stroke="#a5f8ff" stroke-width="5" stroke-linejoin="round"'),.8)
random.seed(4); sky=[]; x=80
while x<950:
    w=random.choice([34,42,50,62,74]); h=random.randint(70,190); sky.append((x,w,h)); x+=w
def town(base,k,c):
    out=''
    for x,w,h in sky:
        h=h*k; out+=f'<rect x="{x:.0f}" y="{base-h:.0f}" width="{w+1}" height="{h+60:.0f}" fill="{c}"/>'
    return out
I["moonrise"]=wrap('''<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0c1030"/><stop offset=".5" stop-color="#2b2a63"/><stop offset=".82" stop-color="#8a4c7c"/><stop offset="1" stop-color="#e08a6e"/></linearGradient>
<radialGradient id="moon" cx=".42" cy=".36" r=".75"><stop offset="0" stop-color="#fffdf0"/><stop offset=".6" stop-color="#ffe9b8"/><stop offset="1" stop-color="#f6c583"/></radialGradient>''',
 f'<rect width="1024" height="1024" fill="url(#bg)"/><circle cx="512" cy="470" r="290" fill="#ffdf9e" opacity=".55" filter="url(#b50)"/><circle cx="512" cy="470" r="262" fill="url(#moon)"/><g opacity=".13" fill="#b98a55"><circle cx="420" cy="352" r="34"/><circle cx="600" cy="300" r="22"/><circle cx="640" cy="600" r="40"/><circle cx="430" cy="622" r="24"/></g>'
 +f'<g transform="translate(-30 0)" opacity=".75">{town(850,1.0,"#3a2a5c")}</g>{town(935,.95,"#0d0d22")}'+bat(.98,476,extra='fill="#0b0c1d"'),.7)
I["daylight"]=wrap('''<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#dfe2e8"/></linearGradient>
<linearGradient id="ink" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#34373f"/><stop offset="1" stop-color="#0c0d11"/></linearGradient>''',
 '<rect width="1024" height="1024" fill="url(#bg)"/>'+bat(.95,520,extra='fill="#3a4252" opacity=".3" filter="url(#b10)"')+bat(.95,502,extra='fill="url(#ink)"'),1)

def folds(hi,lo,k=1.0):
    ridge=[((344,-104),(120,-52)),((262,20),(128,-40)),((158,66),(96,-22))]
    out=f'<clipPath id="batclip"><path d="{B}"/></clipPath><g clip-path="url(#batclip)">'
    for m,up,down in ((1,hi,lo),(-1,hi,lo)):
        g=lambda p:f"{p[0]*m},{p[1]}"
        out+=f'<path d="M{g((136,-150))} L{g((128,-40))} L{g((262,20))} L{g((344,-104))}Z" fill="{up}" opacity="{.30*k if m<0 else .12*k}"/>'
        out+=f'<path d="M{g((128,-40))} L{g((262,20))} L{g((220,60))} L{g((158,66))}Z" fill="{down}" opacity="{.22*k if m<0 else .40*k}"/>'
        out+=f'<path d="M{g((128,-40))} L{g((158,66))} L{g((0,172))} L{g((60,-10))}Z" fill="{up if m<0 else down}" opacity="{.16*k if m<0 else .24*k}"/>'
    out+=f'<path d="M0,-40 L0,172 L60,-10Z" fill="{lo}" opacity="{.30*k}"/><path d="M0,-40 L0,172 L-60,-10Z" fill="{hi}" opacity="{.30*k}"/></g>'
    return out
def faceted(scale,y,hi,lo,k=1.0): return f'<g transform="translate(512 {y}) scale({scale})">{folds(hi,lo,k)}</g>'
I["gold"]=wrap('''<radialGradient id="bg" cx=".5" cy=".36" r=".85"><stop offset="0" stop-color="#3a2f3a"/><stop offset=".5" stop-color="#17131d"/><stop offset="1" stop-color="#070609"/></radialGradient>
<linearGradient id="foil" x1="0" y1="0" x2="1" y2=".7"><stop offset="0" stop-color="#ffe9a8"/><stop offset=".35" stop-color="#efbd52"/><stop offset=".55" stop-color="#f7d884"/><stop offset="1" stop-color="#b87c22"/></linearGradient>''',
 '<rect width="1024" height="1024" fill="url(#bg)"/>'+bat(.95,502,extra='fill="#f0a93c" opacity=".38" filter="url(#b50)"')+bat(.95,524,extra='fill="#000" opacity=".6" filter="url(#b10)"')
 +bat(.95,502,extra='fill="url(#foil)"')+faceted(.95,502,"#fffbe6","#6e3f07")+bat(.95,502,extra='fill="none" stroke="#fff3c4" stroke-opacity=".7" stroke-width="2.5"'),.7)
I["armor"]=wrap('''<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#30343b"/><stop offset=".55" stop-color="#17191d"/><stop offset="1" stop-color="#08090a"/></linearGradient>
<radialGradient id="back" cx=".5" cy=".46" r=".5"><stop offset="0" stop-color="#8fa6c4" stop-opacity=".42"/><stop offset="1" stop-color="#8fa6c4" stop-opacity="0"/></radialGradient>
<linearGradient id="steel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a3afc0"/><stop offset=".5" stop-color="#69748a"/><stop offset="1" stop-color="#3b4352"/></linearGradient>
<linearGradient id="edge" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".45" stop-color="#c3cfe0"/><stop offset="1" stop-color="#75839a"/></linearGradient>''',
 '<rect width="1024" height="1024" fill="url(#bg)"/><rect width="1024" height="1024" fill="url(#back)"/>'+bat(.95,526,extra='fill="#000" opacity=".85" filter="url(#b24)"')
 +bat(.95,502,extra='fill="url(#steel)"')+faceted(.95,502,"#c9d8ee","#000",.8)+bat(.95,502,extra='fill="none" stroke="url(#edge)" stroke-width="5" stroke-linejoin="round"'),.9)
I["violet"]=wrap('''<linearGradient id="bg" x1=".1" y1="0" x2=".9" y2="1"><stop offset="0" stop-color="#9aa6ff"/><stop offset=".5" stop-color="#6f5ff0"/><stop offset="1" stop-color="#35199c"/></linearGradient>
<radialGradient id="pink" cx=".22" cy=".12" r=".7"><stop offset="0" stop-color="#ffc9f2" stop-opacity=".75"/><stop offset="1" stop-color="#ffc9f2" stop-opacity="0"/></radialGradient>
<radialGradient id="sea" cx=".85" cy=".92" r=".6"><stop offset="0" stop-color="#1fa8ff" stop-opacity=".6"/><stop offset="1" stop-color="#1fa8ff" stop-opacity="0"/></radialGradient>
<linearGradient id="ice" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#d6d3ff"/></linearGradient>''',
 '<rect width="1024" height="1024" fill="url(#bg)"/><rect width="1024" height="1024" fill="url(#pink)"/><rect width="1024" height="1024" fill="url(#sea)"/>'
 +bat(.95,528,extra='fill="#1c0a6b" opacity=".5" filter="url(#b24)"')+bat(.95,502,extra='fill="url(#ice)"')+faceted(.95,502,"#ffffff","#6a5be0",.45),1)

I["stealth"]=wrap('''<radialGradient id="bg" cx=".5" cy=".4" r=".8"><stop offset="0" stop-color="#1b1c20"/><stop offset="1" stop-color="#050506"/></radialGradient>
<linearGradient id="line" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset=".6" stop-color="#8a8f99"/><stop offset="1" stop-color="#3a3d44"/></linearGradient>''',
 '<rect width="1024" height="1024" fill="url(#bg)"/>'+bat(.95,502,extra='fill="#fff" opacity=".22" filter="url(#b24)"')+bat(.95,502,extra='fill="#08080a" stroke="url(#line)" stroke-width="9" stroke-linejoin="round"'),.7)
def flat(plate,ink): return wrap('',f'<rect width="1024" height="1024" fill="{plate}"/>'+bat(.95,502,extra=f'fill="{ink}"'),.35)
F={"armor":flat("#23262c","#aeb9ca"),"moonrise":flat("#2b2a63","#ffe9b8"),"daylight":flat("#f4f5f7","#15171c"),"violet":flat("#6f5ff0","#ffffff"),
   "sonar":flat("#0b4a6b","#7df3ff"),"stealth":flat("#0b0b0d","#e9ebef"),"gold":flat("#17131d","#efbd52")}
