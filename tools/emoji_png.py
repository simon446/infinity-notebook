# Cuts Noto Color Emoji's bitmap font into one picture per emoji, for the
# notebook's own paper (paper/), which puts emoji on a page as pictures: the
# same on every screen, and in the PDF.
#
#   pip install fonttools
#   python3 tools/emoji_png.py NotoColorEmoji.ttf www/emoji paper/src/emoji.txt
#
# NotoColorEmoji.ttf is 2D/fonts/NotoColorEmoji.ttf of
# github.com/googlefonts/noto-emoji. A picture is named after the characters
# it is for, in hex, joined by "-", without the "show as emoji" mark (fe0f);
# emoji.txt lists the names, for the paper to know what there is a picture of.
import sys, os
from fontTools.ttLib import TTFont

source, folder, listing = sys.argv[1:4]
font = TTFont(source)
pictures = font['CBDT'].strikeData[0]
names = {}  # glyph -> the characters it is for
for code, glyph in font.getBestCmap().items():
    names.setdefault(glyph, (code,))
# What several characters in a row turn into (flags, families, skin tones, keycaps).
changed = True
while changed:
    changed = False
    for lookup in font['GSUB'].table.LookupList.Lookup:
        for table in lookup.SubTable:
            table = getattr(table, 'ExtSubTable', table)
            for first, ligatures in (getattr(table, 'ligatures', None) or {}).items():
                for ligature in ligatures:
                    parts = [first] + ligature.Component
                    if ligature.LigGlyph in names or any(part not in names for part in parts):
                        continue
                    names[ligature.LigGlyph] = tuple(code for part in parts for code in names[part])
                    changed = True

os.makedirs(folder, exist_ok=True)
written = []
for glyph, picture in pictures.items():
    if glyph not in names:
        continue
    codes = [code for code in names[glyph] if code != 0xfe0f]
    if not codes or (len(codes) == 1 and codes[0] < 0x80):
        continue  # (digits and signs by themselves are writing, not emoji)
    name = '-'.join('%x' % code for code in codes)
    with open(os.path.join(folder, name + '.png'), 'wb') as out:
        out.write(picture.imageData)
    written.append(name)
with open(listing, 'w') as out:
    out.write('\n'.join(sorted(written)) + '\n')
metrics = next(iter(pictures.values())).metrics
print(len(written), 'pictures;', 'pixels per em', font['CBLC'].strikes[0].bitmapSizeTable.ppemX, 'bearing', metrics.BearingX, metrics.BearingY, 'size', metrics.width, metrics.height, 'advance', metrics.Advance)
