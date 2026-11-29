# What a page's Python is run by (in MicroPython, see compute.mjs).
#
# A page is one program: its ```python run blocks, from top to bottom, and
# then the {values} in its writing. The blocks are run one at a time
# (__cell), each answering with what it has to show and the controls it
# asked for; then the values are worked out (__values).
#
# What runs this (compute-worker.js) keeps a picture of the whole
# interpreter as it was after every block. When a control is moved, it goes
# back to the picture from before the block that asked for it and runs on
# from there: the blocks before are not run again, and nothing they made can
# have been changed by a later block or an earlier run.

import json
import math

_UNIT = 6  # a square of the paper, in the units a sketch counts in


def _number(value):
    """A number as it is written by hand: no noise from how it is stored."""
    if isinstance(value, bool) or not isinstance(value, float):
        return str(value)
    if value != value or value in (float("inf"), float("-inf")):
        return str(value)
    if value == int(value) and abs(value) < 1e15:
        return str(int(value))
    return "%.6g" % value


def _written(value):
    if isinstance(value, float):
        return _number(value)
    if isinstance(value, (list, tuple)) and all(isinstance(item, (int, float)) for item in value):
        inner = ", ".join(_number(item) for item in value)
        return ("[%s]" if isinstance(value, list) else "(%s)") % inner
    return str(value)



space = {}       # the names of the page's program
out = []         # what the block being run has to show
printed = []     # what it has printed since it last showed something
drawn = []       # what it has drawn since then
controls = []    # the controls it has asked for
_positions = []  # where the page's controls are, in the order they are asked for
_count = 0       # how many have been asked for so far
_cell = 0        # which block is being run


def flush():
    if printed:
        out.append({"kind": "text", "text": "".join(printed)})
        printed[:] = []
    if drawn:
        out.append({"kind": "markdown", "text": "```sketch\n" + "\n".join(drawn) + "\n```"})
        drawn[:] = []

# ------------------------------------------------------------ controls

def control(kind, initial, **spec):
    global _count
    index = _count
    _count += 1
    value = _positions[index] if index < len(_positions) and _positions[index] is not None else initial
    spec.update(kind=kind, cell=_cell, value=value)
    controls.append(spec)
    return value

def slider(low, high, value=None, step=None):
    if step is None:
        whole = all(isinstance(bound, int) for bound in (low, high)) and (value is None or isinstance(value, int))
        step = 1 if whole else (high - low) / 100
    if value is None:
        value = low
    got = control("slider", value, low=low, high=high, step=step)
    got = min(max(got, low), high)
    return int(got) if isinstance(step, int) and isinstance(low, int) else float(got)

def number(value=0):
    got = control("number", value)
    try:
        return int(got) if isinstance(value, int) and float(got) == int(float(got)) else float(got)
    except (ValueError, TypeError):
        return value

def text(value=""):
    return str(control("text", value))

def checkbox(value=False):
    return bool(control("checkbox", value))

# ------------------------------------------------------------- showing

def show(*things, sep=" ", end="\n"):
    printed.append(sep.join(_written(thing) for thing in things) + end)

def markdown(source):
    flush()
    out.append({"kind": "markdown", "text": str(source)})

def table(rows, header=None):
    rows = [list(row) for row in rows]
    if header is None and rows:
        header, rows = rows[0], rows[1:]
    cell = lambda value: _written(value).replace("|", "\\|").replace("\n", " ")
    lines = ["| " + " | ".join(cell(value) for value in header) + " |", "|" + " --- |" * len(header)]
    lines += ["| " + " | ".join(cell(value) for value in row) + " |" for row in rows]
    markdown("\n".join(lines))

# ------------------------------------------------------------- drawing
# (in squares of the paper, from the top left of the drawing)

at = lambda value: str(int(round(value * _UNIT)))  # noqa: E731

def rect(x, y, width, height):
    drawn.append("r %s %s %s %s" % (at(x), at(y), at(width), at(height)))

def ellipse(x, y, across, down=None):
    drawn.append("e %s %s %s %s" % (at(x), at(y), at(across / 2), at((across if down is None else down) / 2)))

def line(x1, y1, x2, y2):
    drawn.append("l %s %s %s %s" % (at(x1), at(y1), at(x2), at(y2)))

def moves(kind, points):
    points = [(int(round(x * _UNIT)), int(round(y * _UNIT))) for x, y in points]
    if not points:
        return
    words = ["%d,%d" % points[0]]
    for before, point in zip(points, points[1:]):
        words.append("%d,%d" % (point[0] - before[0], point[1] - before[1]))
    drawn.append(kind + " " + " ".join(words))

def polygon(points):
    points = list(points)
    moves("p", points + points[:1])

def path(points):
    moves("p", list(points))

def curve(points):
    moves("s", list(points))

def label(x, y, words):
    drawn.append("t %s %s %s" % (at(x), at(y), " ".join(_written(words).split())))

def scale(values, low, high):
    least, most = min(values), max(values)
    if most == least:
        return [(low + high) / 2 for _ in values], least, most
    return [low + (value - least) * (high - low) / (most - least) for value in values], least, most

def plot(xs, ys=None, title=None, dots=False, width=14, height=6):
    """A line (or dots) through the points, on axes, drawn as a sketch."""
    flush()
    xs = list(xs)
    if ys is None:
        xs, ys = list(range(len(xs))), xs
    ys = list(ys)
    if not xs or len(xs) != len(ys):
        raise ValueError("plot needs as many xs as ys")
    top = 2 if title else 1
    left, right, bottom = 3, 3 + width, top + height
    short = lambda value: "%.3g" % value if isinstance(value, float) else str(value)
    px, x0, x1 = scale(xs, left, right)
    py, y0, y1 = scale(ys, bottom, top)
    if title:
        label(left, 1, title)
    line(left, top, left, bottom)
    line(left, bottom, right, bottom)
    if dots:
        for x, y in zip(px, py):
            ellipse(x, y, 0.2)
    else:
        curve(zip(px, py))
    label(left, bottom + 1, short(x0))
    label(right - 0.3 * len(short(x1)), bottom + 1, short(x1))
    label(max(0, left - 0.35 * len(short(y0)) - 0.3), bottom, short(y0))
    label(max(0, left - 0.35 * len(short(y1)) - 0.3), top + 0.5, short(y1))
    flush()

def bars(values, names=None, title=None, width=14, height=6):
    """A bar for each value, with its name under it."""
    flush()
    values = list(values)
    if not values:
        raise ValueError("bars needs values")
    top = 2 if title else 1
    left, bottom = 1, top + height
    most = max(max(values), 0) or 1
    each = max(1, int(width / len(values)))
    if title:
        label(left, 1, title)
    line(left, bottom, left + each * len(values), bottom)
    for index, value in enumerate(values):
        # (a whole number of the sketch's units: what stands on the bar
        # then moves only when the bar does)
        tall = round(max(0, value) * height / most * _UNIT) / _UNIT
        x = left + index * each
        if tall > 0:
            rect(x + 0.17, bottom - tall, each - 0.34, tall)
        label(x + 0.2, bottom - tall - 0.2, _number(value))
        if names:
            label(x + 0.2, bottom + 1, names[index])
    flush()


_API = dict(
    math=math, slider=slider, number=number, text=text, checkbox=checkbox,
    print=show, show=show, markdown=markdown, table=table,
    rect=rect, ellipse=ellipse, line=line, polygon=polygon, path=path, curve=curve, label=label,
    plot=plot, bars=bars,
)
for _name in ("pi", "e", "sqrt", "sin", "cos", "tan", "floor", "ceil", "log", "exp"):
    _API[_name] = getattr(math, _name)


# Where chance starts in every notebook page: a number drawn once, at random,
# when this was written. A page's random numbers are so the same every time
# it is opened. A page that wants others starts with random.seed(...).
_SEED = 3345539401


def __begin():
    """A page's program starts here: with nothing of its own yet, and chance at its start."""
    global space, _count
    space = dict(_API)
    _count = 0
    try:
        import random
        random.seed(_SEED)
    except Exception:
        pass


def __cell(payload):
    """Runs one block. Answers with what it has to show, what went wrong, and the controls it asked for."""
    global out, _positions, _cell
    asked = json.loads(payload)
    _positions, _cell = asked["values"], asked["cell"]
    out, error = [], None
    printed[:] = []
    drawn[:] = []
    controls[:] = []
    source = asked["source"]
    lines = source.rstrip().split("\n")
    try:
        # The value of a block's last line is shown, as in a notebook.
        last = lines[-1] if lines else ""
        value = None
        if last and last[0] not in " \t#":
            try:
                exec("\n".join(lines[:-1]), space)
                whole = False
            except SyntaxError:
                whole = True  # the last line belongs to what is before it
            if whole:
                exec(source, space)
            else:
                try:
                    value = eval(last, space)
                except SyntaxError:
                    exec(last, space)
        else:
            exec(source, space)
        if value is not None:
            show(value)
    except Exception as problem:
        error = "%s: %s" % (type(problem).__name__, problem)
    flush()
    return json.dumps({"out": out, "error": error, "controls": controls})


def __values(payload):
    """Works out the values in the page's writing."""
    values = []
    for source in json.loads(payload):
        try:
            try:
                values.append({"text": _written(eval(source, space))})
            except SyntaxError:
                # with a format after a colon, as in an f-string: {price:.2f}
                values.append({"text": eval("f" + repr("{" + source + "}"), space)})
        except Exception as problem:
            values.append({"error": "%s: %s" % (type(problem).__name__, problem)})
    return json.dumps(values)
