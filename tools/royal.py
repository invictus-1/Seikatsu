"""Draws the Royal Wisteria theme (ui/royal) and the app icon (dev/icon.svg) with the tools that draw the
GitHub profile, so the two match. Run it after adding an app.

    git clone https://github.com/invictus-1/invictus-1 <folder>
    python tools/royal.py <folder>
    python tools/icons.py

Windows only: it needs Palatino and the Kouzan brush font (installed by hand), and fonttools.
"""
import math
import pathlib
import random
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(pathlib.Path(sys.argv[1]) / 'tools'))

import japan  # noqa: E402
from japan import DEEP, EDGE, NIGHT, VIOLET, brush  # noqa: E402
from kit import BASE_DEFS, Svg, n  # noqa: E402
from palace import marble  # noqa: E402
from themes import IVORY  # noqa: E402

OUT = ROOT / 'ui/royal'
OUT.mkdir(exist_ok=True)
GOLD = re.search(r'<linearGradient id="auD".*?</linearGradient>', BASE_DEFS)[0]


def save(name, w, h, body, defs='', more=''):
    """A still picture: what moves is up to the page."""
    body = re.sub(r' class="[^"]*"| style="[^"]*"', '', body)
    (OUT / f'{name}.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" {more}><defs>{GOLD}{defs}</defs>{body}</svg>', 'utf8', newline='\n')


def part(w, h, draw):
    """What `draw` adds to an empty picture: its body and its definitions."""
    s = Svg(w, h, '', IVORY, 'marble')
    s.defs = []
    draw(s)
    return ''.join(s.body), ''.join(s.defs)


# A hanging scroll. The paper is left open: the page paints it.
def scroll(s):
    japan.shippo(s, 7)
    s.defs.append(f'<linearGradient id="rd" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#6b3aa8"/><stop offset=".35" stop-color="{DEEP}"/><stop offset="1" stop-color="{NIGHT}"/></linearGradient>')
    s.add(f'<path d="M82 5L42 19M82 5L122 19" stroke="#c9973a" stroke-width="1.4" fill="none"/><circle cx="82" cy="4" r="2.6" fill="url(#auD)" {EDGE}/>')
    s.add('<path d="M8 20H156V228H8ZM13.6 37.6V214.4H150.4V37.6Z" fill="url(#sp)" fill-rule="evenodd"/><path d="M8 20H156V228H8Z" fill="none" stroke="#c9973a"/>')
    for x in (52, 104):
        s.add(f'<path d="M{x} 21H{x + 8}V37H{x}Z" fill="#f1eaf6"/><path d="M{x + 2} 21V37M{x + 6} 21V37" stroke="#c9973a" stroke-width=".6"/>')
    s.add('<path d="M12.8 36.8H151.2V215.2H12.8Z" fill="none" stroke="url(#auD)" stroke-width="1.6"/>')
    s.add('<rect x="5" y="17" width="154" height="5" rx="2" fill="url(#rd)"/><rect x="4" y="223" width="156" height="10" rx="3" fill="url(#rd)"/>')
    for x, y, a, b in ((2, 16, 6, 7), (156, 16, 6, 7), (0, 221.5, 8, 13), (156, 221.5, 8, 13)):
        s.add(f'<rect x="{x}" y="{y}" width="{a}" height="{b}" rx="2" fill="url(#auD)" {EDGE}/>')


save('scroll', 164, 240, *part(164, 240, scroll))
# Its roller alone, for the moment it unrolls.
roller = part(164, 14, scroll)
save('roller', 164, 14, f'<g transform="translate(0 -221)">{"".join(re.findall(r'<rect x="(?:4|0|156)" y="22[^>]*>', roller[0]))}</g>', roller[1])
# Lacquer with gold corners, cut in nine by the page (border-image: 42 from each edge).
save('frame', 200, 200, *part(200, 200, lambda s: japan.lacquer_frame(s, 40)), more='width="200" height="200"')


# White marble. The light that runs along its gold veins is a mask of its own.
LIGHT, SLICE = r'<path class="ve mo".*?/>', 'preserveAspectRatio="xMidYMid slice"'
body, defs = part(400, 740, lambda s: marble(s, 0, 23, (200, 470, 220, 250), (('tl', .5, .16), ('br', .4, .2))))
save('marble', 400, 740, re.sub(LIGHT, '', body), defs, SLICE)
veins = ''.join(f'<path d="{d}" fill="none" stroke="#000" stroke-width="5"/>' for d in re.findall(r' d="([^"]+)"', ''.join(re.findall(LIGHT, body))))
(OUT / 'veins.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 740" {SLICE}>{veins}</svg>', 'utf8', newline='\n')

# Wisteria: three racemes to sway, and the leaves they hang from.
body, defs = part(200, 190, lambda s: japan.wisteria(s, ((26, 0, 54), (66, 0, 86), (112, 0, 112), (160, 0, 168)), 5))
for i, vine in enumerate(re.findall(r'<g id="ws\d">(.*?</g>)</g>(?=<g id="ws|$)', defs)):
    (OUT / f'vine{i}.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-21 0 42 104" preserveAspectRatio="none">{vine}</svg>', 'utf8', newline='\n')
leaves = re.sub(r'<g class="sy".*?</g>|<g clip-path="[^"]*">', lambda m: '' if 'sy' in m[0] else '<g>', body)
save('leaves', 200, 24, leaves)

# Gold mist, an origami crane and one wave.
_, mist = part(170, 34, japan.scene_defs)
save('mist', 170, 34, japan.cloud(4, 2, ((0, 130), (26, 130))), re.search(r'<linearGradient id="kn">.*?</linearGradient>', mist)[0])
save('crane', 92, 66, japan.crane(40, 45, 1))
_, wave = part(44, 44, lambda s: (s.defs.append('<clipPath id="pl"/>'), japan.waves(s, 0, 1, 22)))
save('wave', 44, 46, re.search(r'<g id="wv">(.*?)</g>', wave)[1].replace('<circle', '<circle cx="22" cy="23"'), more='width="44" height="46"')


def ring():
    """The gold brush circle, as a shape."""
    rnd, a0, r, N, span, up, dn = random.Random(2), math.radians(-84), 45, 90, math.radians(330), [], []
    for j in range(N + 1):
        t = j / N
        a, v = a0 + span * t, 6 * (.35 + .65 * math.sin(math.pi * min(1, t * 1.15 + .12)) ** .6) * (1 - .75 * t ** 5) / 2
        rr = r + 1.6 * math.sin(a * 2 + 2)
        up.append(((rr + v) * math.cos(a), (rr + v) * math.sin(a)))
        dn.append(((rr - v + rnd.uniform(-.5, .5)) * math.cos(a), (rr - v + rnd.uniform(-.5, .5)) * math.sin(a)))
    return 'M' + 'L'.join(f'{x:.1f} {y:.1f}' for x, y in up + dn[::-1]) + 'Z'


RING = ring()


def mask(name, w, h, d):
    (OUT / f'{name}.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}"><path d="{d}" stroke="#000" stroke-width=".9" stroke-linejoin="round"/></svg>', 'utf8', newline='\n')


(OUT / 'ring.svg').write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-50 -50 100 100"><path d="{RING}"/></svg>', 'utf8', newline='\n')
rust = (ROOT / 'src-tauri/src/catalog.rs').read_text('utf8').split('pub const APPS')[1].split('pub const HUB')[0]
for app, kanji in re.findall(r'App \{\s+id: "(\w+)", kanji: "([^"]+)"', rust):
    two = len(kanji) == 2
    mask(app, 76, 76, brush(kanji, 38, 2.5 if two else 10, 34 if two else 56, 3))
mask('seikatsu', 76, 76, brush('生活', 38, 2.5, 34, 3))

# The heart of the crest, for ui/themes.js.
heart = brush('生活', 0, -26.5, 25.5, 2)
(OUT / 'heart.js').write_text(f"// Made by tools/royal.py.\nexport const RING = '{RING}';\nexport const SEIKATSU = '{heart}';\n", 'utf8', newline='\n')

# The app icon: white stone in a lacquer frame, and the crest with 生 in its heart.
k, R = 12, 84
hw = R * .82 * math.sin(math.pi / k)


def side(m, back=False):
    p = [(0, -.36 * R), (m * hw * .5, -.5 * R), (m * hw * 1.15, -.66 * R), (m * hw, -.84 * R), (m * hw * .9, -.98 * R), (m * hw * .4, -1.02 * R), (0, -.965 * R)]
    p = [f'{n(x)} {n(y)}' for x, y in (p[::-1] if back else p)]
    return f"C{' '.join(p[1:4])}C{' '.join(p[4:])}"


petal = f'M0 {n(-.36 * R)}{side(-1)}{side(1, True)}Z'
(ROOT / 'dev/icon.svg').write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 256 256"><defs>{GOLD}
<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff3c4"/><stop offset=".4" stop-color="#efc562"/><stop offset=".7" stop-color="#c08a30"/><stop offset="1" stop-color="#f7d988"/></linearGradient>
<linearGradient id="w" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#e6dcf2"/></linearGradient>
<linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7a2fd0"/><stop offset=".5" stop-color="{DEEP}"/><stop offset="1" stop-color="{NIGHT}"/></linearGradient>
<radialGradient id="d"><stop offset=".4" stop-color="#8b3fe0"/><stop offset="1" stop-color="{DEEP}"/></radialGradient></defs>
<rect x="6" y="6" width="244" height="244" rx="50" fill="url(#l)"/><rect x="19" y="19" width="218" height="218" rx="38" fill="url(#w)" stroke="url(#g)" stroke-width="5"/>
<circle cx="128" cy="128" r="98" fill="url(#d)" stroke="url(#g)" stroke-width="5"/>
<g transform="translate(128 128)" fill="url(#g)" stroke="{DEEP}" stroke-width="1.6">{''.join(f'<path transform="rotate({i * 360 / k:g})" d="{petal}"/>' for i in range(k))}</g>
<circle cx="128" cy="128" r="52" fill="#fffdf8" stroke="url(#g)" stroke-width="4"/>
<path d="{brush('生', 128, 93, 70)}" fill="{DEEP}" stroke="{DEEP}" stroke-width="3" stroke-linejoin="round"/></svg>''', 'utf8', newline='\n')
# For the taskbar and other small places: only the brushwork.
(ROOT / 'dev/icon-small.svg').write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 256 256"><defs>
<linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8b3fe0"/><stop offset="1" stop-color="#4a1290"/></linearGradient></defs>
<rect width="256" height="256" rx="56" fill="url(#l)"/><rect x="25" y="25" width="206" height="206" rx="34" fill="#fffdf8" stroke="#e8b84e" stroke-width="10"/>
<path d="{brush('生', 128, 45, 166)}" fill="{DEEP}" stroke="{DEEP}" stroke-width="8" stroke-linejoin="round"/></svg>''', 'utf8', newline='\n')
print(*(f'{f.name} {f.stat().st_size}' for f in sorted(OUT.iterdir())), sep='\n')
