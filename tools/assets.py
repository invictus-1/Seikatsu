"""Makes ui/fonts and ui/icons from npm packages and the other apps' own icons.

    python tools/assets.py

The app icon comes from tools/royal.py and tools/icons.py.
"""
import pathlib

from fontTools import subset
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
    'shimatsu': '始末/docs/icon.png',
    'honryuu': 'Honryuu/app/icons/icon.png',
    'akari': '灯り/assets/icon.png',
    'sekisho': '関所/assets/icon.png',
    'hikyaku': '飛脚/assets/icon.png',
    'kaido': '宿場/kaido/assets/icon.png',
    'noren': '宿場/noren/assets/icon.png',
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
    for part in ('latin', 'latin-ext', 'cyrillic'):
        (out / f'plex-{part}-{weight}.woff2').write_bytes((fonts / f'ibm-plex-sans/files/ibm-plex-sans-{part}-{weight}-normal.woff2').read_bytes())
for package, name in (('shippori-mincho-b1', 'ShipporiMincho'), ('ibm-plex-sans', 'IBMPlexSans')):
    (out / f'OFL-{name}.txt').write_bytes((fonts / package / 'LICENSE').read_bytes())
