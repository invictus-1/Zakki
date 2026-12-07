"""Makes the small fonts that Zakki carries. python design/tools/fonts.py <folder of @fontsource packages>
All are under the SIL Open Font License; see assets/fonts/LICENSES.txt."""
import sys, pathlib
from fontTools.ttLib import TTFont
from fontTools import subset
src, root = pathlib.Path(sys.argv[1]), pathlib.Path(__file__).resolve().parents[2]
out = root / 'assets' / 'fonts'
LATIN = list(range(0x20, 0x7f)) + list(range(0xa0, 0x180)) + [0x2013, 0x2014, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2026, 0x2190, 0x2191, 0x2192, 0x2193, 0x2713, 0x20ac]
def make(path, name, chars, family, weight=400, italic=False):
    f = TTFont(path); f.flavor = None
    o = subset.Options(); o.layout_features = ['kern', 'liga', 'mark', 'mkmk', 'ccmp', 'locl']; o.hinting = False; o.name_IDs = ['*']; o.notdef_outline = True
    s = subset.Subsetter(o); s.populate(unicodes=chars); s.subset(f)
    style = ('SemiBold' if weight > 400 else '') + ('Italic' if italic else '') or 'Regular'
    for r in list(f['name'].names):
        if r.nameID in (16, 17, 21, 22, 25): f['name'].removeNames(nameID=r.nameID)
    for i, v in ((1, family), (2, 'Regular'), (4, f'{family} {style}'), (6, f'{family}-{style}'.replace(' ', '')), (16, family), (17, style)): f['name'].setName(v, i, 3, 1, 0x409)
    f['OS/2'].usWeightClass = weight; f.save(out / name); print(name, (out / name).stat().st_size)
w = lambda p, n: src / p / 'files' / n
make(w('ibm-plex-sans', 'ibm-plex-sans-latin-400-normal.woff'), 'sans.ttf', LATIN, 'Zakki Sans')
make(w('ibm-plex-sans', 'ibm-plex-sans-latin-600-normal.woff'), 'sans-bold.ttf', LATIN, 'Zakki Sans', 600)
make(w('ibm-plex-sans', 'ibm-plex-sans-latin-400-italic.woff'), 'sans-italic.ttf', LATIN, 'Zakki Sans', 400, True)
make(w('klee-one', 'klee-one-latin-600-normal.woff'), 'pencil.ttf', LATIN, 'Zakki Pencil', 600)
make(w('chakra-petch', 'chakra-petch-latin-600-normal.woff'), 'tech.ttf', LATIN, 'Zakki Tech', 600)
make(w('vt323', 'vt323-latin-400-normal.woff'), 'term.ttf', LATIN, 'Zakki Term')
make(root.parent / 'Kura' / 'ui' / 'fonts' / 'ShipporiMincho-SemiBold.ttf', 'display.ttf', [ord(c) for c in '雑記墨原鉛明茶桜電緑 Zaki?Rdytowueplsvnmbcfghjqx0123456789.ISU'], 'Zakki Display', 600)
