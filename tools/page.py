"""Draws the GitHub page's moving pictures from the catalog: docs/banner.svg and one docs/apps/<id>.svg
for each app. Run it after adding an app. GitHub blocks fonts inside pictures, so letters become shapes.
Needs: pip install fonttools brotli"""
import math
import pathlib
import random
import re

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).parent.parent
FONTS = {k: [TTFont(ROOT / 'ui/fonts' / f'{n}.woff2') for n in names] for k, names in {
    'mincho': ['mincho-800', 'mincho-latin-800', 'mincho-ext-800'], 'plex': ['plex-latin-500', 'plex-latin-ext-500']}.items()}


def text(words, font, size, x, y):
    """The words as one SVG path, starting at x on the baseline y. Also returns where they end."""
    out = []
    for ch in words:
        bar = ch == 'ō' and not any(ord(ch) in f.getBestCmap() for f in FONTS[font])
        ch = 'o' if bar else ch
        f = next(f for f in FONTS[font] if ord(ch) in f.getBestCmap())
        name, k, glyphs = f.getBestCmap()[ord(ch)], size / f['head'].unitsPerEm, f.getGlyphSet()
        pen = SVGPathPen(glyphs, ntos=lambda v: f'{v:.1f}'.rstrip('0').rstrip('.'))
        glyphs[name].draw(TransformPen(pen, (k, 0, 0, -k, x, y)))
        out.append(pen.getCommands())
        wide = f['hmtx'][name][0] * k
        if bar:  # Mincho has no o with a bar over it, so the bar is drawn here.
            out.append(f'M{x + wide * .2:.1f},{y - size * .6:.1f}h{wide * .6:.1f}v{size * .055:.1f}h{-wide * .6:.1f}Z')
        x += wide
    return ''.join(out), x


rust = (ROOT / 'src-tauri/src/catalog.rs').read_text('utf8').split('pub const APPS')[1].split('pub const HUB')[0]
APPS = re.findall(r'App \{\s+id: "(\w+)", kanji: "([^"]+)", name: "([^"]+)", english: "([^"]+)"', rust)

LEAF = '<linearGradient id="leaf" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff0bd"/><stop offset=".35" stop-color="#e2b659"/><stop offset=".62" stop-color="#a87328"/><stop offset="1" stop-color="#f3d382"/></linearGradient>'
SHINE = '<linearGradient id="shine"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".5" stop-color="#fffbe6" stop-opacity=".95"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>'
CALM = '@media (prefers-reduced-motion:reduce){*{animation:none!important}}'


def banner():
    random.seed(7)
    n = len(APPS)
    w = min(30, 262 / n)
    shape = f'M0,-44C{w:.1f},-56 {w * 1.15:.1f},-82 0,-96C{-w * 1.15:.1f},-82 {-w:.1f},-56 0,-44Z'
    petals = ''.join(f'<g transform="rotate({360 / n * i:.2f})"><path d="{shape}" fill="#180e0d" stroke="#6b4a26"/>'
                     f'<path class="p" style="--i:{i}" d="{shape}" fill="url(#leaf)" stroke="#fff0bd" stroke-width=".6"/></g>' for i in range(n))
    dust = ''.join(f'<circle class="d" cx="{random.randint(0, 1200)}" cy="{random.randint(40, 470)}" r="{random.uniform(.7, 2.3):.1f}" '
                   f'style="--t:{random.uniform(7, 15):.1f}s;--w:-{random.uniform(0, 15):.1f}s" fill="{random.choice(["#fff0bd", "#e2b659", "#b9822f"])}"/>' for _ in range(64))
    seal, end = text('生活', 'mincho', 33, 0, 0)
    kanji, _ = text('生活', 'mincho', 178, 520, 228)
    name, _ = text('Seikatsu', 'mincho', 62, 528, 312)
    line, _ = text('One home for the whole suite', 'plex', 27, 531, 362)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 440" role="img" aria-label="Seikatsu: one home for the whole suite">
<defs>{LEAF}{SHINE}<radialGradient id="red" cx=".21" cy=".5" r=".62"><stop offset="0" stop-color="#6a1510"/><stop offset=".5" stop-color="#260a09"/><stop offset="1" stop-color="#0a0606"/></radialGradient>
<clipPath id="box"><rect width="1200" height="440" rx="14"/></clipPath><clipPath id="k"><path d="{kanji}"/></clipPath></defs>
<style>
.p{{animation:bloom .7s calc(.25s + var(--i)*.11s) backwards,glint {n * .42:.2f}s calc(2.2s + var(--i)*.42s) infinite}}
@keyframes bloom{{from{{opacity:0}}}}
@keyframes glint{{0%,16%,100%{{filter:none}}7%{{filter:brightness(1.5)}}}}
.turn{{animation:turn 80s linear infinite}}@keyframes turn{{to{{transform:rotate(360deg)}}}}
.s{{transform:translateX(-400px);animation:sweep 6s 1.4s ease-in-out infinite}}@keyframes sweep{{from{{transform:translateX(-400px)}}38%,to{{transform:translateX(620px)}}}}
.in{{animation:in .9s cubic-bezier(.2,.8,.2,1) backwards}}@keyframes in{{from{{opacity:0;transform:translateX(34px)}}}}
.d{{opacity:.45;animation:drift var(--t) var(--w) linear infinite}}@keyframes drift{{0%{{opacity:0;transform:none}}30%{{opacity:.85}}60%{{opacity:.35}}80%{{opacity:.8}}to{{opacity:0;transform:translate(74px,-86px)}}}}
{CALM}</style>
<g clip-path="url(#box)"><rect width="1200" height="440" fill="url(#red)"/>{dust}</g>
<rect x="11" y="11" width="1178" height="418" rx="7" fill="none" stroke="#9a6a24" stroke-opacity=".6"/>
<g transform="translate(258 220) scale(1.78)"><circle r="102" fill="none" stroke="url(#leaf)" stroke-width="1.6"/><circle r="98.5" fill="none" stroke="#9a6a24" stroke-width=".5"/>
<g class="turn">{petals}</g><circle r="41" fill="#8f1a14" stroke="url(#leaf)" stroke-width="2"/><circle r="37.5" fill="none" stroke="#e2b659" stroke-width=".5"/>
<path d="{seal}" transform="translate({-end / 2:.1f} 12.5)" fill="url(#leaf)"/></g>
<g class="in"><path d="{kanji}" fill="url(#leaf)"/><g clip-path="url(#k)"><rect class="s" x="420" y="40" width="190" height="240" fill="url(#shine)"/></g></g>
<path class="in" style="animation-delay:.15s" d="{name}" fill="#f5e9d4"/><path class="in" style="animation-delay:.3s" d="{line}" fill="#e2b659"/>
</svg>
'''


def tile(i, kanji, name, english):
    k, _ = text(kanji, 'mincho', 84, 24, 104)
    n, _ = text(name, 'mincho', 27, 26, 158)
    e, _ = text(english, 'plex', 18, 26, 186)
    # The shine crosses the wall of tiles as one wave, three tiles to a row.
    wave = (i % 3 + i // 3) * .32
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 210" role="img" aria-label="{name}: {english.replace('&', '&amp;')}">
<defs>{LEAF}{SHINE}<linearGradient id="b" x1="0" y1="0" x2=".25" y2="1"><stop offset="0" stop-color="#4a120f"/><stop offset=".5" stop-color="#1c0b0a"/><stop offset="1" stop-color="#0c0707"/></linearGradient>
<clipPath id="k"><path d="{k}"/></clipPath><clipPath id="c"><rect x="4" y="4" width="392" height="202" rx="8"/></clipPath></defs>
<style>
.f{{animation:fill 1.5s {.3 + i * .16:.2f}s cubic-bezier(.4,0,.3,1) backwards}}@keyframes fill{{from{{transform:translateY(104px)}}}}
.s{{transform:translateX(-260px);animation:sweep 7s {3.2 + wave:.2f}s ease-in-out infinite}}@keyframes sweep{{from{{transform:translateX(-260px)}}22%,to{{transform:translateX(520px)}}}}
{CALM}</style>
<rect x="4" y="4" width="392" height="202" rx="8" fill="url(#b)" stroke="#9a6a24"/>
<path d="{k}" fill="#33211c" stroke="#7a5730" stroke-width=".7"/><g clip-path="url(#k)"><rect class="f" x="20" y="22" width="360" height="104" fill="url(#leaf)"/></g>
<path d="{n}" fill="#f5e9d4"/><path d="{e}" fill="#dcc79f"/>
<g clip-path="url(#c)"><rect class="s" y="-20" width="130" height="250" fill="url(#shine)" opacity=".2"/></g>
</svg>
'''


(ROOT / 'docs/apps').mkdir(parents=True, exist_ok=True)
(ROOT / 'docs/banner.svg').write_text(banner(), 'utf8', newline='\n')
for i, (id_, kanji, name, english) in enumerate(APPS):
    (ROOT / f'docs/apps/{id_}.svg').write_text(tile(i, kanji, name, english), 'utf8', newline='\n')
print(len(APPS), 'apps drawn')
