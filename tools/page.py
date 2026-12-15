"""Draws the GitHub page's moving pictures with the tools that draw the GitHub profile, so the two match:
docs/banner.svg, which every app's page shows too, and one docs/apps/<id>.svg for each app.
Run it after adding an app (to the profile's tools/suite.py as well).

    git clone https://github.com/invictus-1/invictus-1 <folder>
    python tools/page.py <folder> [social.svg]

The second one is the still picture for links, 1280 x 640: open it in a browser and save it as docs/social.jpg.
Windows only: it needs Palatino and the Kouzan brush font (installed by hand), and fonttools."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(pathlib.Path(sys.argv[1]) / 'tools'))

from japan import DEEP, NIGHT, brush, cloud, enso, lacquer_frame, scene_defs, wisteria  # noqa: E402
from kit import Svg, sheen, width, wrap  # noqa: E402
from palace import marble, petals  # noqa: E402
from suite import crest  # noqa: E402
from themes import IVORY  # noqa: E402

rust = (ROOT / 'src-tauri/src/catalog.rs').read_text('utf8').split('pub const APPS')[1].split('pub const HUB')[0]
APPS = re.findall(r'App \{\s+id: "(\w+)", kanji: "([^"]+)", name: "([^"]+)", english: "([^"]+)"', rust)


def name_mark(ry):
    """Keep the release artwork beside the title in both banner sizes."""
    icon = (ROOT / 'dev/icon.svg').read_text('utf8').strip()
    body = icon.split('>', 1)[1].removesuffix('</svg>')
    # The crest and frame have their own gradients in the same document.
    body = body.replace('id="', 'id="newMark-').replace('url(#', 'url(#newMark-')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" x="662" y="{ry - 52:g}" '
            f'width="64" height="64" viewBox="0 0 128 128">{body}</svg>')


def banner(path, h=306, still=False):
    """Seikatsu's crest in a round window, beside its name."""
    s = Svg(834, h, 'Seikatsu: one home for the whole suite', IVORY, 'marble')
    c, rx, ry, R, x = s.c, 186, h / 2, 110, 378
    scene_defs(s)
    marble(s, 0, 23, (590, ry, 270, 160), (('tl', .3, .4), ('tr', .16, .3)))
    s.add(f'<g clip-path="url(#pl)">{cloud(-30, ry - 106, ((0, 120), (22, 130)), 1, 3)}{cloud(252, ry + 96, ((14, 110), (-10, 112)), .9, 8)}</g>')
    q = R + 16
    s.defs.append(f'<radialGradient id="nw"><stop offset=".4" stop-color="#7a2fd0"/><stop offset="1" stop-color="{NIGHT}"/></radialGradient><clipPath id="rw"><circle r="{q}"/></clipPath>')
    grid = ''.join(f'M{v} {-q}V{q}M{-q} {v}H{q}' for v in range(-126, 127, 28))
    s.add(f'<g transform="translate({rx} {ry})"><circle r="{q + 7}" fill="url(#auD)"/><circle r="{q + 5}" fill="{NIGHT}"/><circle r="{q}" fill="url(#nw)" stroke="url(#auD)" stroke-width="1.6"/>'
          f'<path d="{grid}" clip-path="url(#rw)" stroke="#e2b551" stroke-opacity=".4"/></g>')
    crest(s, rx, ry, R, (DEEP, '#ecd9ff'), ('url(#au)', NIGHT))
    s.add(f'<circle cx="{rx}" cy="{ry}" r="49" fill="#fffdf8" stroke="url(#auD)" stroke-width="2.4"/>')
    enso(s, rx, ry, 41.5, 2, 6.5)
    s.add(f'<path d="{brush("生活", rx, ry - 30, 29, 2)}" fill="{NIGHT}" stroke="{NIGHT}" stroke-width="1.2" stroke-linejoin="round"/>')
    wisteria(s, ((676, 4, 48), (712, 4, 66), (750, 4, 84), (792, 4, 122)), 5)
    petals(s, 12, 9, ((.9, .95),), ('#9a4be0', '#b983ee', '#d9a63a'))
    s.add(s.text(x, ry - 49, 'THE WHOLE SUITE', 13.5, 'bold', c['label'], track=3.2))
    d, wide = s.outline(x, ry + 10, 'Seikatsu', 64, 'bold', 'start', 1.6), width('Seikatsu', 64, 'bold', 1.6)
    s.add(f'<path d="{d}" fill="url(#ti)"/>')
    sheen(s, d, 'fc', x, x + wide, ry - 46, 72, 8, 1, 90)
    s.add(s.text(x + 1, ry + 47, 'One home for every app.', 24, 'roman', c['text']))
    s.add(s.text(x + 1, ry + 77, 'Pick them, install them, keep them new.', 20, 'italic', c['quote']))
    lacquer_frame(s, 40)
    s.add(name_mark(ry))
    if still:
        s.css.append('*{animation:none!important}.mo{display:none}')
    return s.save(path)


def tile(i, kanji, name, english):
    """A small plaque: the name in brushwork inside a gold circle."""
    s = Svg(278, 146, f'{name}: {english.replace("&", "&amp;")}', IVORY, 'marble')
    marble(s, 0, 40 + i, (190, 73, 110, 70), (('tl' if i % 2 else 'br', .3, .5),))
    s.add('<circle cx="71" cy="73" r="50" fill="#fffdf8" fill-opacity=".8"/>')
    enso(s, 71, 73, 46, i % 5, 6)
    two = len(kanji) == 2
    s.add(f'<path d="{brush(kanji, 71, 33.5 if two else 41, 38 if two else 64, 3)}" fill="{NIGHT}" stroke="{NIGHT}" stroke-width="1.1" stroke-linejoin="round"/>')
    x, size = 130, 26
    while width(name, size, 'bold', .6) > 128:
        size -= .5
    d = s.outline(x, 69, name, size, 'bold', 'start', .6)
    s.add(f'<path d="{d}" fill="url(#ti)"/>')
    # The light crosses the wall of tiles as one wave, three to a row.
    sheen(s, d, 'nm', x, x + 130, 40, 40, 8, 2 + (i % 3 + i // 3) * .3, 60)
    for j, line in enumerate(wrap(english, 15.5, 126)):
        s.add(s.text(x + 1, 91 + j * 18, line, 15.5, 'roman', s.c['text']))
    lacquer_frame(s, 26, 5)
    return s.save(ROOT / f'docs/apps/{APPS[i][0]}.svg')


(ROOT / 'docs/apps').mkdir(parents=True, exist_ok=True)
sizes = [banner(ROOT / 'docs/banner.svg')] + [tile(i, *a[1:]) for i, a in enumerate(APPS)]
if len(sys.argv) > 2:
    banner(sys.argv[2], 417, True)
print(len(APPS), 'apps drawn,', *(f'{v // 1024} KB' for v in sizes))
