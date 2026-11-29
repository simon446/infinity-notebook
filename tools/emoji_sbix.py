# Repacks Noto Color Emoji from its bitmap form (CBDT, which Apple's browsers
# cannot draw) into Apple's bitmap form (sbix), cut into the same pieces as
# the COLRv1 font in www/noto-emoji.
#
#   pip install fonttools brotli pillow
#   python3 tools/emoji_sbix.py NotoColorEmoji.ttf www/noto-emoji/pieces.tsv www/noto-emoji 136
#
# NotoColorEmoji.ttf is the bitmap font of github.com/googlefonts/noto-emoji
# (2D/fonts/NotoColorEmoji.ttf), of the same release as the COLRv1 pieces, or
# the two show different drawings; pieces.tsv lists the characters of
# each piece; 136 is the width of the pictures, which is their own.
import sys, io, os
from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables._g_l_y_f import Glyph, GlyphCoordinates
from fontTools.ttLib.tables.sbixStrike import Strike
from fontTools.ttLib.tables.sbixGlyph import Glyph as SbixGlyph
from fontTools import subset
from PIL import Image

src, faces, out, size = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
f = TTFont(src)
upem = f['head'].unitsPerEm
strike = f['CBLC'].strikes[0]
ppem = strike.bitmapSizeTable.ppemX
data = f['CBDT'].strikeData[0]
order = f.getGlyphOrder()
scale = size / 136  # the bitmaps are 136 x 128 at 109 pixels per em

sbix = newTable('sbix'); sbix.version = 1; sbix.flags = 1; sbix.strikes = {}
new_ppem = round(ppem * scale)
st = Strike(ppem=new_ppem, resolution=72)
glyf = newTable('glyf'); glyf.glyphs = {}; glyf.glyphOrder = order
for name in order:
    g = Glyph()
    if name in data:
        b = data[name]; b.decompile(); m = b.metrics
        png = b.imageData
        if scale != 1:
            im = Image.open(io.BytesIO(png)).convert('RGBA')
            im = im.resize((round(m.width * scale), round(m.height * scale)), Image.LANCZOS)
            buf = io.BytesIO(); im.save(buf, 'PNG', optimize=True); png = buf.getvalue()
        bottom = (m.BearingY - m.height) * scale
        st.glyphs[name] = SbixGlyph(glyphName=name, graphicType='png ', imageData=png, originOffsetX=round(m.BearingX * scale), originOffsetY=round(bottom))
        # An outline the size of the picture, for the browser to lay it out
        # by (it is not drawn). It stands on the glyph's origin: Apple's
        # browsers place the picture from the outline's lower left corner
        # and others from the origin, and so the two agree.
        u = upem / ppem
        x0, y0, x1, y1 = 0, 0, round(m.width * u), round(m.height * u)
        g.numberOfContours = 1
        g.coordinates = GlyphCoordinates([(x0, y0), (x0, y1), (x1, y1), (x1, y0)])
        g.flags = bytearray([1, 1, 1, 1]); g.endPtsOfContours = [3]; g.program = __import__('fontTools.ttLib.tables.ttProgram', fromlist=['Program']).Program(); g.program.fromBytecode(b'')
        g.xMin, g.yMin, g.xMax, g.yMax = x0, y0, x1, y1
    else:
        g.numberOfContours = 0
    glyf.glyphs[name] = g
sbix.strikes[new_ppem] = st
del f['CBDT'], f['CBLC']
f['glyf'] = glyf; f['loca'] = newTable('loca'); f['sbix'] = sbix
f['head'].indexToLocFormat = 0; f['head'].glyphDataFormat = 0
mp = f['maxp']; mp.tableVersion = 0x00010000
for k, v in dict(maxPoints=4, maxContours=1, maxCompositePoints=0, maxCompositeContours=0, maxZones=1, maxTwilightPoints=0, maxStorage=0, maxFunctionDefs=0, maxInstructionDefs=0, maxStackElements=0, maxSizeOfInstructions=0, maxComponentElements=0, maxComponentDepth=0).items(): setattr(mp, k, v)
f.save(out + '/whole.ttf')
print('whole', os.path.getsize(out + '/whole.ttf'))

total = 0
for line in open(faces).read().split('\n'):
    i, ranges = line.split('\t')
    unicodes = []
    for r in ranges.split(','):
        r = r.strip()[2:]
        a, _, b = r.partition('-'); unicodes += range(int(a, 16), int(b or a, 16) + 1)
    opts = subset.Options(); opts.flavor = 'woff2'; opts.layout_features = ['*']; opts.notdef_outline = True; opts.name_IDs = [1, 2]; opts.drop_tables = []
    font = TTFont(out + '/whole.ttf')
    s = subset.Subsetter(opts); s.populate(unicodes=unicodes); s.subset(font)
    path = f'{out}/NotoColorEmoji-sbix-{i}.woff2'; font.flavor = 'woff2'; font.save(path)
    total += os.path.getsize(path); print(i, os.path.getsize(path), font['maxp'].numGlyphs)
print('total', total)
