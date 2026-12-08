"""Makes ui/fonts, ui/icons and dev/icon.svg from npm packages and the other apps' own icons.

    python tools/assets.py
    npx tauri icon dev/icon.svg -o src-tauri/icons
"""
import pathlib

from fontTools import subset
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont
from PIL import Image

root = pathlib.Path(__file__).resolve().parent.parent
suite = root.parent

icons = {
    'hizou': 'Hizou/src-tauri/icons/icon.png',
    'tasogare': 'Twilight/build/icon.png',
    'doga': '動画/assets/icon-256.png',
    'kanade': 'Kanade/src-tauri/icons/icon.png',
    'katsudo': '活動/src-tauri/icons/icon.png',
    'ongaku': '音楽/crates/ongaku-app/assets/icon/256.png',
    'gazou': 'Gazou/src-tauri/icons/icon.png',
    'shorui': '書類/assets/icon-256.png',
    'shoko': 'Shoko/assets/icon/256.png',
    'saihai': '采配/docs/icon.png',
    'zakki': '雑記/docs/icon.png',
    'kura': 'Kura/src-tauri/icons/icon.png',
    'tenki': '天気/src-tauri/icons/icon.png',
}
for name, path in icons.items():
    source = next((p for p in (suite / path, suite.parent / path) if p.exists()), None)
    if source:
        Image.open(source).convert('RGBA').resize((128, 128), Image.LANCZOS).save(root / f'ui/icons/{name}.png', optimize=True)
    else:
        print('no icon for', name)

# Only the kanji Seikatsu shows, so the font is a few KB.
text = ''.join((root / f).read_text('utf8') for f in ('ui/index.html', 'ui/setup.html', 'ui/lacquer.js', 'ui/themes.js', 'src-tauri/src/catalog.rs'))
kanji = sorted({c for c in text if ord(c) > 0x2E80} | {'生'})
fonts = root / 'node_modules/@fontsource'
out = root / 'ui/fonts'
for weight in (500, 800):
    mincho = lambda part: fonts / f'shippori-mincho-b1/files/shippori-mincho-b1-{part}-{weight}-normal.woff2'
    font = TTFont(mincho('japanese'))
    cutter = subset.Subsetter(subset.Options())
    cutter.populate(unicodes=[ord(c) for c in kanji])
    cutter.subset(font)
    font.flavor = 'woff2'
    font.save(out / f'mincho-{weight}.woff2')
    missing = [c for c in kanji if ord(c) not in font.getBestCmap()]
    print(f'mincho {weight}: {len(kanji)} kanji, missing {missing}')
    for part, short in (('latin', 'latin'), ('latin-ext', 'ext')):
        (out / f'mincho-{short}-{weight}.woff2').write_bytes(mincho(part).read_bytes())
for weight in (400, 500, 600):
    for part in ('latin', 'latin-ext'):
        (out / f'plex-{part}-{weight}.woff2').write_bytes((fonts / f'ibm-plex-sans/files/ibm-plex-sans-{part}-{weight}-normal.woff2').read_bytes())
for package, name in (('shippori-mincho-b1', 'ShipporiMincho'), ('ibm-plex-sans', 'IBMPlexSans')):
    (out / f'OFL-{name}.txt').write_bytes((fonts / package / 'LICENSE').read_bytes())

# The app icon: 生 in the heart of the crest.
font = TTFont(out / 'mincho-800.woff2')
glyphs = font.getGlyphSet()
glyph = glyphs[font.getBestCmap()[ord('生')]]
pen, box = SVGPathPen(glyphs), BoundsPen(glyphs)
glyph.draw(pen)
glyph.draw(box)
x0, y0, x1, y1 = box.bounds
k = 80 / max(x1 - x0, y1 - y0)
petals = ''.join(f'<path transform="rotate({i * 30})" d="M0,-64C15,-70 17,-88 0,-101C-17,-88 -15,-70 0,-64Z"/>' for i in range(12))
(root / 'dev/icon.svg').write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 256 256"><defs>
<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff0bd"/><stop offset=".35" stop-color="#e2b659"/><stop offset=".62" stop-color="#a87328"/><stop offset="1" stop-color="#f3d382"/></linearGradient>
<linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a1512"/><stop offset=".5" stop-color="#150a0a"/><stop offset="1" stop-color="#0a0606"/></linearGradient>
<radialGradient id="r" cx=".4" cy=".3" r=".8"><stop offset="0" stop-color="#e0402f"/><stop offset="1" stop-color="#8f1611"/></radialGradient></defs>
<rect x="8" y="8" width="240" height="240" rx="46" fill="url(#b)" stroke="url(#g)" stroke-width="6"/>
<g transform="translate(128 128)" fill="url(#g)">{petals}</g>
<circle cx="128" cy="128" r="60" fill="url(#r)" stroke="url(#g)" stroke-width="5"/>
<path fill="#ffe3a0" transform="translate(128 128) scale({k:.5f} {-k:.5f}) translate({-(x0 + x1) / 2} {-(y0 + y1) / 2})" d="{pen.getCommands()}"/></svg>''', 'utf8')
