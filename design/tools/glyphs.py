# Outlines 雑 and 記 from Noto Serif JP (SIL Open Font License) for the icon and the setup window.
# python design/tools/glyphs.py C:/Windows/Fonts/NotoSerifJP-VF.ttf   -> .harness/glyphs.json, project/assets/Logos/*.svg
import sys, json, pathlib
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen
from fontTools import subset
root = pathlib.Path(__file__).parent.parent
f = TTFont(sys.argv[1]); s = subset.Subsetter(); s.populate(text="雑記"); s.subset(f)
f = instantiateVariableFont(f, {"wght": 800})
gs, cm, out = f.getGlyphSet(), f.getBestCmap(), {}
def path(ch, size=100, fit=100):  # centred in a size box, longest side = fit
    b = BoundsPen(gs); gs[cm[ord(ch)]].draw(b); x0, y0, x1, y1 = b.bounds
    k = fit / max(x1 - x0, y1 - y0); p = SVGPathPen(gs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    gs[cm[ord(ch)]].draw(TransformPen(p, (k, 0, 0, -k, size / 2 - k * (x0 + x1) / 2, size / 2 + k * (y0 + y1) / 2)))
    return p.getCommands()
out = {"zatsu": path("雑", 100, 84), "ki": path("記", 100, 84), "tile": path("記", 32, 24)}
(root / ".harness").mkdir(exist_ok=True); (root / ".harness/glyphs.json").write_text(json.dumps(out))
logos = root / "project/assets/Logos"; logos.mkdir(parents=True, exist_ok=True)
tile = lambda back, ink: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="256" height="256"><rect width="32" height="32" rx="6.4" fill="{back}"/><path fill="{ink}" d="{out["tile"]}"/></svg>'
word = lambda ink: f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100" width="400" height="200"><path fill="{ink}" d="{out["zatsu"]}"/><path transform="translate(100)" fill="{ink}" d="{out["ki"]}"/></svg>'
(logos / "zakki-app-icon.svg").write_text(tile("#f0745a", "#180c09")); (logos / "zakki-word-dark.svg").write_text(word("#e8ebf2")); (logos / "zakki-word-light.svg").write_text(word("#18211c"))
print({k: len(v) for k, v in out.items()})
