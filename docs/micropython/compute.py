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

def _fmt_coord(value):
    s = "%.2f" % value
    if "." in s:
        s = s.rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


def _simplify_pts(points, tol=0.04):
    """Ramer-Douglas-Peucker simplification so straight lines become 2 points and curves stay smooth."""
    if len(points) <= 2:
        return list(points)
    # Iterative stack-based RDP (safe in MicroPython with limited recursion depth)
    keep = [False] * len(points)
    keep[0] = keep[-1] = True
    stack = [(0, len(points) - 1)]
    while stack:
        lo, hi = stack.pop()
        if hi - lo <= 1:
            continue
        x1, y1 = points[lo]
        x2, y2 = points[hi]
        dx, dy = x2 - x1, y2 - y1
        seg = math.sqrt(dx * dx + dy * dy)
        worst_idx, worst_d = lo, -1.0
        for i in range(lo + 1, hi):
            px, py = points[i]
            if seg == 0.0:
                d = math.sqrt((px - x1) ** 2 + (py - y1) ** 2)
            else:
                d = abs(dy * px - dx * py + x2 * y1 - y2 * x1) / seg
            if d > worst_d:
                worst_d = d
                worst_idx = i
        if worst_d > tol:
            keep[worst_idx] = True
            stack.append((lo, worst_idx))
            stack.append((worst_idx, hi))
    return [p for p, ok in zip(points, keep) if ok]


def _fine_line(x1, y1, x2, y2):
    drawn.append("l %s %s %s %s" % (_fmt_coord(x1 * _UNIT), _fmt_coord(y1 * _UNIT), _fmt_coord(x2 * _UNIT), _fmt_coord(y2 * _UNIT)))


def _dashed_line(x1, y1, x2, y2):
    drawn.append("d %s %s %s %s" % (_fmt_coord(x1 * _UNIT), _fmt_coord(y1 * _UNIT), _fmt_coord(x2 * _UNIT), _fmt_coord(y2 * _UNIT)))


def _smooth_curve(points):
    pts = _simplify_pts([(x * _UNIT, y * _UNIT) for x, y in points], tol=0.05)
    if not pts:
        return
    words = ["%s,%s" % (_fmt_coord(pts[0][0]), _fmt_coord(pts[0][1]))]
    prev_x, prev_y = float(_fmt_coord(pts[0][0])), float(_fmt_coord(pts[0][1]))
    for x, y in pts[1:]:
        nx, ny = float(_fmt_coord(x)), float(_fmt_coord(y))
        dx, dy = nx - prev_x, ny - prev_y
        if dx == 0.0 and dy == 0.0:
            continue
        words.append("%s,%s" % (_fmt_coord(dx), _fmt_coord(dy)))
        prev_x, prev_y = nx, ny
    if len(words) == 1:
        words.append("0.01,0")
    drawn.append("c " + " ".join(words))


def _plot_axes(left, right, top, bottom, x0, x1, y0, y1, title=None):
    short = lambda value: "0" if abs(value) < 1e-12 else ("%.3g" % value if isinstance(value, float) else str(value))
    if title:
        label(left, 1, title)
    # Dashed origin crosshairs when 0 is strictly inside the range
    has_x0 = x0 < 0.0 < x1
    has_y0 = y0 < 0.0 < y1
    if has_x0:
        zx = left + (0.0 - x0) * (right - left) / (x1 - x0)
        _dashed_line(zx, top, zx, bottom)
        _fine_line(zx, bottom - 0.14, zx, bottom + 0.14)
        if zx - left > 1.4 and right - zx > 1.4:
            label(zx - 0.15, bottom + 1, "0")
    if has_y0:
        zy = bottom + (0.0 - y0) * (top - bottom) / (y1 - y0)
        _dashed_line(left, zy, right, zy)
        _fine_line(left - 0.14, zy, left + 0.14, zy)
        if bottom - zy > 0.9 and zy - top > 0.9:
            label(max(0, left - 0.7), zy + 0.25, "0")
    # Framing axes + end ticks
    line(left, top, left, bottom)
    line(left, bottom, right, bottom)
    _fine_line(left - 0.14, top, left + 0.14, top)
    _fine_line(left - 0.14, bottom, left + 0.14, bottom)
    _fine_line(left, bottom - 0.14, left, bottom + 0.14)
    _fine_line(right, bottom - 0.14, right, bottom + 0.14)
    sx0, sx1, sy0, sy1 = short(x0), short(x1), short(y0), short(y1)
    label(left, bottom + 1, sx0)
    label(right - 0.3 * len(sx1), bottom + 1, sx1)
    label(max(0, left - 0.35 * len(sy0) - 0.35), bottom, sy0)
    label(max(0, left - 0.35 * len(sy1) - 0.35), top + 0.5, sy1)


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
    x0, x1 = min(xs), max(xs)
    y0, y1 = min(ys), max(ys)
    if x1 == x0:
        x0, x1 = x0 - 1.0, x1 + 1.0
    if y1 == y0:
        y0, y1 = y0 - 1.0, y1 + 1.0
    px = [left + (v - x0) * (right - left) / (x1 - x0) for v in xs]
    py = [bottom + (v - y0) * (top - bottom) / (y1 - y0) for v in ys]
    _plot_axes(left, right, top, bottom, x0, x1, y0, y1, title=title)
    if dots:
        for x, y in zip(px, py):
            ellipse(x, y, 0.2)
    else:
        _smooth_curve(list(zip(px, py)))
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

# ------------------------------------------------------ advanced math & calc

_angle_mode = "rad"
_fn_params = {}


def deg():
    """Switch trig functions to degrees."""
    global _angle_mode
    _angle_mode = "deg"


def rad():
    """Switch trig functions to radians."""
    global _angle_mode
    _angle_mode = "rad"


def _to_rad(x):
    return x * math.pi / 180.0 if _angle_mode == "deg" else x


def _from_rad(x):
    return x * 180.0 / math.pi if _angle_mode == "deg" else x


def _sin(x):
    if _angle_mode == "deg" and not isinstance(x, complex) and x % 180 == 0:
        return 0.0
    return math.sin(_to_rad(x))


def _cos(x):
    if _angle_mode == "deg" and not isinstance(x, complex) and (x - 90) % 180 == 0:
        return 0.0
    return math.cos(_to_rad(x))


def _tan(x):
    if _angle_mode == "deg" and not isinstance(x, complex) and x % 180 == 0:
        return 0.0
    return math.tan(_to_rad(x))


def _asin(x):
    return _from_rad(math.asin(x))


def _acos(x):
    return _from_rad(math.acos(x))


def _atan(x):
    return _from_rad(math.atan(x))


def _atan2(y, x):
    return _from_rad(math.atan2(y, x))


def _log(x, base=None):
    return math.log(x) if base is None else math.log(x) / math.log(base)


def _ln(x):
    return math.log(x)


def _log10(x):
    return math.log10(x)


def _log2(x):
    return math.log(x) / math.log(2.0)


def _sqrt(x):
    if isinstance(x, complex):
        return x ** 0.5
    return math.sqrt(x)


def _cbrt(x):
    if isinstance(x, complex):
        return x ** (1.0 / 3.0)
    return -((-x) ** (1.0 / 3.0)) if x < 0 else x ** (1.0 / 3.0)


def root(n, x):
    """The n-th root of x."""
    if isinstance(x, complex) or isinstance(n, complex):
        return x ** (1.0 / n)
    if x < 0 and int(n) == n and int(n) % 2 != 0:
        return -((-x) ** (1.0 / n))
    return x ** (1.0 / n)


def factorial(n):
    if isinstance(n, bool):
        raise ValueError("factorial expects a number")
    if isinstance(n, int) or (isinstance(n, float) and n == int(n) and n >= 0):
        k = int(n)
        if k < 0:
            raise ValueError("factorial not defined for negative values")
        if k > 1000:
            raise ValueError("factorial argument too large")
        result = 1
        for i in range(2, k + 1):
            result *= i
        return result
    return math.gamma(n + 1.0)


def comb(n, k):
    n, k = int(n), int(k)
    if k < 0 or k > n:
        return 0
    k = min(k, n - k)
    num, den = 1, 1
    for i in range(1, k + 1):
        num *= n - k + i
        den *= i
    return num // den


def perm(n, k=None):
    n = int(n)
    k = n if k is None else int(k)
    if k < 0 or k > n:
        return 0
    result = 1
    for i in range(n - k + 1, n + 1):
        result *= i
    return result


def gcd(a, b):
    a, b = abs(int(a)), abs(int(b))
    while b:
        a, b = b, a % b
    return a


def lcm(a, b):
    a, b = abs(int(a)), abs(int(b))
    return 0 if a == 0 or b == 0 else (a // gcd(a, b)) * b


def deriv(f, x, h=1e-5):
    """Numerical derivative df/dx at x (4-point central difference)."""
    return (-f(x + 2.0 * h) + 8.0 * f(x + h) - 8.0 * f(x - h) + f(x - 2.0 * h)) / (12.0 * h)


def integrate(f, a, b, n=200):
    """Numerical definite integral of f from a to b (composite Simpson's rule)."""
    if a == b:
        return 0.0
    n = max(2, int(n))
    if n % 2 != 0:
        n += 1
    h = (b - a) / n
    total = f(a) + f(b)
    for i in range(1, n):
        total += (4.0 if i % 2 == 1 else 2.0) * f(a + i * h)
    return total * h / 3.0


def summation(f, a, b):
    """Discrete sum of f(k) for integer k from a to b inclusive."""
    lo, hi = int(round(a)), int(round(b))
    if hi - lo > 100000:
        raise ValueError("summation range too large")
    total = 0
    for k in range(lo, hi + 1):
        total += f(k)
    return total


def product(f, a, b):
    """Discrete product of f(k) for integer k from a to b inclusive."""
    lo, hi = int(round(a)), int(round(b))
    if hi - lo > 100000:
        raise ValueError("product range too large")
    total = 1
    for k in range(lo, hi + 1):
        total *= f(k)
    return total


def solve(f, x0=0.0, tol=1e-10, max_iter=100):
    """Find a root of f(x) = 0 starting near x0 (Newton-Raphson)."""
    x = float(x0)
    for _ in range(max_iter):
        fx = f(x)
        if abs(fx) <= tol:
            return x
        dfx = deriv(f, x)
        if abs(dfx) < 1e-14:
            x += 0.1
            continue
        step = fx / dfx
        x -= step
        if abs(step) <= tol * (1.0 + abs(x)):
            return x
    return x


def _unpack_values(args):
    if len(args) == 1 and isinstance(args[0], (list, tuple)):
        return list(args[0])
    return list(args)


def mean(*args):
    xs = _unpack_values(args)
    if not xs:
        raise ValueError("mean needs at least one value")
    return sum(xs) / len(xs)


def median(*args):
    xs = sorted(_unpack_values(args))
    if not xs:
        raise ValueError("median needs at least one value")
    mid = len(xs) // 2
    return xs[mid] if len(xs) % 2 == 1 else (xs[mid - 1] + xs[mid]) / 2.0


def variance(*args):
    xs = _unpack_values(args)
    if not xs:
        raise ValueError("variance needs at least one value")
    m = sum(xs) / len(xs)
    return sum((x - m) ** 2 for x in xs) / len(xs)


def stdev(*args):
    return math.sqrt(variance(*args))


def plot_fn(f, x0=-10, x1=10, title=None, samples=200, width=14, height=6):
    """Plot a function f(x) over [x0, x1] on the notebook paper with smooth curves and asymptote splitting."""
    flush()
    x0, x1 = float(x0), float(x1)
    if x1 <= x0:
        raise ValueError("plot_fn needs x_min < x_max")
    n = max(40, int(samples))
    raw = []
    valid_y = []
    for i in range(n + 1):
        x = x0 + (x1 - x0) * i / n
        try:
            y = f(x)
            if isinstance(y, (int, float)) and not isinstance(y, bool) and y == y and abs(y) < 1e9:
                yf = float(y)
                raw.append((x, yf))
                valid_y.append(yf)
            else:
                raw.append(None)
        except Exception:
            raw.append(None)
    if not valid_y:
        raise ValueError("plot_fn produced no finite points")
    # Robust y-range clamping for functions with vertical asymptotes (e.g. 1/x, tan(x))
    ys_sorted = sorted(valid_y)
    m = len(ys_sorted)
    q1 = ys_sorted[int(0.10 * (m - 1))]
    q3 = ys_sorted[int(0.90 * (m - 1))]
    span = q3 - q1
    y_min, y_max = ys_sorted[0], ys_sorted[-1]
    if span > 0 and (y_max - y_min) > 12.0 * span:
        y_min = max(y_min, q1 - 3.0 * span)
        y_max = min(y_max, q3 + 3.0 * span)
    if abs(y_max - y_min) < 1e-12:
        pad = max(1.0, abs(y_min) * 0.2)
        y_min, y_max = y_min - pad, y_max + pad
    top = 2 if title else 1
    left, right, bottom = 3, 3 + width, top + height
    _plot_axes(left, right, top, bottom, x0, x1, y_min, y_max, title=title)
    # Split into continuous segments, breaking across out-of-range spikes / jumps
    y_span = y_max - y_min
    segments = []
    cur = []
    for pt in raw:
        if pt is None or pt[1] < y_min - 0.05 * y_span or pt[1] > y_max + 0.05 * y_span:
            if len(cur) >= 2:
                segments.append(cur)
            cur = []
            continue
        if cur and abs(pt[1] - cur[-1][1]) > 0.65 * y_span:
            if len(cur) >= 2:
                segments.append(cur)
            cur = []
        cur.append(pt)
    if len(cur) >= 2:
        segments.append(cur)
    for seg in segments:
        mapped = [
            (
                left + (x - x0) * (right - left) / (x1 - x0),
                bottom + (y - y_min) * (top - bottom) / (y_max - y_min),
            )
            for x, y in seg
        ]
        _smooth_curve(mapped)
    flush()


_API.update(
    deg=deg, rad=rad,
    pi=math.pi, e=math.e, tau=2.0 * math.pi, inf=float("inf"),
    sin=_sin, cos=_cos, tan=_tan, asin=_asin, acos=_acos, atan=_atan, atan2=_atan2,
    sinh=math.sinh, cosh=math.cosh, tanh=math.tanh,
    asinh=math.asinh, acosh=math.acosh, atanh=math.atanh,
    log=_log, ln=_ln, log10=_log10, log2=_log2, exp=math.exp,
    sqrt=_sqrt, cbrt=_cbrt, root=root,
    floor=math.floor, ceil=math.ceil,
    factorial=factorial, fact=factorial,
    comb=comb, nCr=comb, perm=perm, nPr=perm,
    gcd=gcd, lcm=lcm,
    deriv=deriv, integrate=integrate, summation=summation, product=product, solve=solve,
    mean=mean, median=median, variance=variance, stdev=stdev,
    plot_fn=plot_fn,
)
_BUILTIN_NAMES = set(_API.keys())


# ---------------------------------------------- Python-to-LaTeX math renderer

_GREEK = {
    "pi": r"\pi", "tau": r"\tau", "inf": r"\infty",
    "alpha": r"\alpha", "beta": r"\beta", "gamma": r"\gamma", "delta": r"\delta",
    "epsilon": r"\varepsilon", "zeta": r"\zeta", "eta": r"\eta", "theta": r"\theta",
    "iota": r"\iota", "kappa": r"\kappa", "lambda_": r"\lambda", "mu": r"\mu",
    "nu": r"\nu", "xi": r"\xi", "rho": r"\rho", "sigma": r"\sigma",
    "upsilon": r"\upsilon", "phi": r"\phi", "chi": r"\chi", "psi": r"\psi", "omega": r"\omega",
    "Gamma": r"\Gamma", "Delta": r"\Delta", "Theta": r"\Theta", "Lambda": r"\Lambda",
    "Xi": r"\Xi", "Pi": r"\Pi", "Sigma": r"\Sigma", "Phi": r"\Phi", "Psi": r"\Psi", "Omega": r"\Omega",
}

_TRIG_NAMES = {
    "sin": r"\sin", "cos": r"\cos", "tan": r"\tan",
    "asin": r"\arcsin", "acos": r"\arccos", "atan": r"\arctan",
    "sinh": r"\sinh", "cosh": r"\cosh", "tanh": r"\tanh",
    "asinh": r"\operatorname{arsinh}", "acosh": r"\operatorname{arcosh}", "atanh": r"\operatorname{artanh}",
}

_OPERATOR_FUNCS = {
    "mean", "median", "stdev", "variance", "sum", "min", "max", "gcd", "lcm", "round", "atan2",
}


def _is_alpha(c):
    return ("a" <= c <= "z") or ("A" <= c <= "Z")


def _is_digit(c):
    return "0" <= c <= "9"


def _is_alnum(c):
    return _is_alpha(c) or _is_digit(c)


def _all_digits(s):
    return len(s) > 0 and all(_is_digit(c) for c in s)


def _is_ident(s):
    return len(s) > 0 and (_is_alpha(s[0]) or s[0] == "_") and all(_is_alnum(c) or c == "_" for c in s)


def _ident_latex(name):
    if name in _GREEK:
        return _GREEK[name]
    if name in ("ans", "Ans"):
        return r"\mathrm{Ans}"
    if "_" in name and not name.startswith("_") and not name.endswith("_"):
        head, tail = name.split("_", 1)
        head_tex = _GREEK.get(head, head if len(head) == 1 else r"\mathrm{" + head + "}")
        tail_clean = tail.replace("_", r"\_")
        tail_tex = tail_clean if _all_digits(tail_clean) or len(tail_clean) == 1 else r"\mathrm{" + tail_clean + "}"
        return "%s_{%s}" % (head_tex, tail_tex)
    if len(name) >= 2 and _is_alpha(name[0]) and _all_digits(name[1:]):
        return "%s_{%s}" % (name[0], name[1:])
    if len(name) == 1:
        return name
    return r"\mathrm{" + name.replace("_", r"\_") + "}"


def _num_latex(text):
    low = text.lower()
    if "e" in low:
        parts = low.split("e", 1)
        exp_str = parts[1].lstrip("+")
        sign = "-" if exp_str.startswith("-") else ""
        exp_digits = exp_str.lstrip("-").lstrip("0") or "0"
        return r"%s \times 10^{%s%s}" % (parts[0], sign, exp_digits)
    return text


def _latex_value(value):
    if isinstance(value, bool):
        return r"\text{True}" if value else r"\text{False}"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if value != value:
            return r"\text{NaN}"
        if value == float("inf"):
            return r"\infty"
        if value == float("-inf"):
            return r"-\infty"
        if value == int(value) and abs(value) < 1e15:
            return str(int(value))
        return _num_latex("%.6g" % value)
    if isinstance(value, complex):
        re_v, im_v = value.real, value.imag
        if abs(im_v) < 1e-15:
            return _latex_value(re_v)
        im_abs = abs(im_v)
        im_part = "i" if im_abs == 1 else _latex_value(im_abs) + "i"
        if abs(re_v) < 1e-15:
            return ("-" if im_v < 0 else "") + im_part
        return "%s %s %s" % (_latex_value(re_v), "-" if im_v < 0 else "+", im_part)
    if isinstance(value, (list, tuple)):
        inner = ", ".join(_latex_value(item) for item in value)
        return (r"\left[%s\right]" if isinstance(value, list) else r"\left(%s\right)") % inner
    escaped = str(value).replace("\\", r"\textbackslash ").replace("{", r"\{").replace("}", r"\}")
    return r"\text{" + escaped + "}"


def _tokenize_py(src):
    tokens = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c in " \t\r\n":
            i += 1
            continue
        if c == "#":
            break
        if _is_digit(c) or (c == "." and i + 1 < n and _is_digit(src[i + 1])):
            start = i
            while i < n and (_is_digit(src[i]) or src[i] == "."):
                i += 1
            if i < n and src[i] in "eE":
                i += 1
                if i < n and src[i] in "+-":
                    i += 1
                while i < n and _is_digit(src[i]):
                    i += 1
            if i < n and src[i] in "jJ":
                i += 1
            tokens.append(("num", src[start:i]))
            continue
        if _is_alpha(c) or c == "_":
            start = i
            while i < n and (_is_alnum(src[i]) or src[i] == "_"):
                i += 1
            word = src[start:i]
            tokens.append(("kw" if word in ("lambda", "and", "or", "not", "in", "if", "else") else "id", word))
            continue
        if c in ("'", '"'):
            quote = c
            start = i
            i += 1
            while i < n and src[i] != quote:
                if src[i] == "\\":
                    i += 1
                i += 1
            if i < n:
                i += 1
            tokens.append(("str", src[start:i]))
            continue
        two = src[i:i + 2]
        if two in ("**", "//", "==", "!=", "<=", ">="):
            tokens.append(("op", two))
            i += 2
            continue
        if c in "+-*/%<>=":
            tokens.append(("op", c))
            i += 1
            continue
        if c in "()[],:":
            tokens.append((c, c))
            i += 1
            continue
        i += 1
    tokens.append(("eof", ""))
    return tokens


class _PyParser:
    def __init__(self, tokens):
        self.tokens = tokens
        self.pos = 0

    def peek(self):
        return self.tokens[self.pos]

    def eat(self, kind=None, val=None):
        tok = self.tokens[self.pos]
        if (kind is not None and tok[0] != kind) or (val is not None and tok[1] != val):
            raise ValueError("unexpected token")
        self.pos += 1
        return tok

    def parse(self):
        node = self.parse_expr()
        if self.peek()[0] != "eof":
            raise ValueError("trailing tokens")
        return node

    def parse_expr(self):
        if self.peek() == ("kw", "lambda"):
            self.eat("kw", "lambda")
            params = []
            if self.peek()[0] != ":":
                params.append(self.eat("id")[1])
                while self.peek()[0] == ",":
                    self.eat(",")
                    params.append(self.eat("id")[1])
            self.eat(":")
            return ("lambda", params, self.parse_expr())
        return self.parse_compare()

    def parse_compare(self):
        left = self.parse_add()
        ops = []
        while self.peek()[0] == "op" and self.peek()[1] in ("==", "!=", "<", ">", "<=", ">="):
            op = self.eat("op")[1]
            ops.append((op, self.parse_add()))
        return ("compare", left, ops) if ops else left

    def parse_add(self):
        left = self.parse_mul()
        while self.peek()[0] == "op" and self.peek()[1] in ("+", "-"):
            op = self.eat("op")[1]
            left = ("bin", op, left, self.parse_mul())
        return left

    def parse_mul(self):
        left = self.parse_unary()
        while self.peek()[0] == "op" and self.peek()[1] in ("*", "/", "//", "%"):
            op = self.eat("op")[1]
            left = ("bin", op, left, self.parse_unary())
        return left

    def parse_unary(self):
        if self.peek()[0] == "op" and self.peek()[1] in ("+", "-"):
            op = self.eat("op")[1]
            return ("unary", op, self.parse_unary())
        return self.parse_pow()

    def parse_pow(self):
        base = self.parse_postfix()
        if self.peek() == ("op", "**"):
            self.eat("op", "**")
            return ("bin", "**", base, self.parse_unary())
        return base

    def parse_postfix(self):
        node = self.parse_primary()
        while True:
            if self.peek()[0] == "(":
                self.eat("(")
                args, kwargs = [], []
                if self.peek()[0] != ")":
                    while True:
                        if self.peek()[0] == "id" and self.pos + 1 < len(self.tokens) and self.tokens[self.pos + 1] == ("op", "="):
                            k = self.eat("id")[1]
                            self.eat("op", "=")
                            kwargs.append((k, self.parse_expr()))
                        else:
                            args.append(self.parse_expr())
                        if self.peek()[0] == ",":
                            self.eat(",")
                            if self.peek()[0] == ")":
                                break
                        else:
                            break
                self.eat(")")
                node = ("call", node, args, kwargs)
            elif self.peek()[0] == "[":
                self.eat("[")
                idx = self.parse_expr()
                self.eat("]")
                node = ("index", node, idx)
            else:
                break
        return node

    def parse_primary(self):
        tok = self.peek()
        if tok[0] == "num":
            self.eat("num")
            return ("num", tok[1])
        if tok[0] == "id":
            self.eat("id")
            return ("id", tok[1])
        if tok[0] == "str":
            self.eat("str")
            return ("str", tok[1])
        if tok[0] == "(":
            self.eat("(")
            if self.peek()[0] == ")":
                self.eat(")")
                return ("tuple", [])
            first = self.parse_expr()
            if self.peek()[0] == ",":
                items = [first]
                while self.peek()[0] == ",":
                    self.eat(",")
                    if self.peek()[0] == ")":
                        break
                    items.append(self.parse_expr())
                self.eat(")")
                return ("tuple", items)
            self.eat(")")
            return first
        if tok[0] == "[":
            self.eat("[")
            items = []
            if self.peek()[0] != "]":
                items.append(self.parse_expr())
                while self.peek()[0] == ",":
                    self.eat(",")
                    if self.peek()[0] == "]":
                        break
                    items.append(self.parse_expr())
            self.eat("]")
            return ("list", items)
        raise ValueError("unexpected expression")


def _prec(node):
    kind = node[0]
    if kind in ("num", "id", "str", "list", "tuple", "call", "index"):
        return 50
    if kind == "bin":
        op = node[1]
        if op == "**":
            return 35
        if op == "/":
            return 45
        if op in ("*", "//", "%"):
            return 20
        return 10
    if kind == "unary":
        return 25
    if kind == "compare":
        return 5
    return 1


def _wrap(tex, need):
    return (r"\left(%s\right)" % tex) if need else tex


def _implicit_mul(left, right):
    if left[0] != "num":
        return False
    if right[0] == "id":
        return True
    if right[0] == "call" and right[1][0] == "id":
        return right[1][1] in _TRIG_NAMES or right[1][1] in ("sqrt", "cbrt", "root", "ln", "log", "log10", "log2", "exp", "abs")
    if right[0] == "bin" and right[1] == "**" and right[2][0] == "id":
        return True
    return False


def _node_to_latex(node):
    kind = node[0]
    if kind == "num":
        s = node[1]
        if s.endswith("j") or s.endswith("J"):
            core = s[:-1]
            return "i" if core == "1" else _num_latex(core) + "i"
        return _num_latex(s)
    if kind == "id":
        return _ident_latex(node[1])
    if kind == "str":
        return r"\text{" + node[1][1:-1] + "}"
    if kind == "list":
        return r"\left[" + ", ".join(_node_to_latex(x) for x in node[1]) + r"\right]"
    if kind == "tuple":
        return r"\left(" + ", ".join(_node_to_latex(x) for x in node[1]) + r"\right)"
    if kind == "index":
        return "%s_{%s}" % (_node_to_latex(node[1]), _node_to_latex(node[2]))
    if kind == "unary":
        op, inner = node[1], node[2]
        inner_tex = _wrap(_node_to_latex(inner), _prec(inner) < 20)
        return op + inner_tex
    if kind == "compare":
        op_map = {"==": "=", "!=": r"\neq", "<": "<", ">": ">", "<=": r"\le", ">=": r"\ge"}
        parts = [_node_to_latex(node[1])]
        for op, rhs in node[2]:
            parts.append(op_map[op])
            parts.append(_node_to_latex(rhs))
        return " ".join(parts)
    if kind == "lambda":
        params = ", ".join(_ident_latex(p) for p in node[1])
        return r"%s \mapsto %s" % (params, _node_to_latex(node[2]))
    if kind == "bin":
        op, left, right = node[1], node[2], node[3]
        if op == "/":
            return r"\frac{%s}{%s}" % (_node_to_latex(left), _node_to_latex(right))
        if op == "//":
            return r"\left\lfloor \frac{%s}{%s} \right\rfloor" % (_node_to_latex(left), _node_to_latex(right))
        if op == "%":
            l_tex = _wrap(_node_to_latex(left), _prec(left) < 20)
            r_tex = _wrap(_node_to_latex(right), _prec(right) <= 20)
            return r"%s \bmod %s" % (l_tex, r_tex)
        if op == "**":
            if left[0] == "call" and left[1][0] == "id" and left[1][1] in ("sin", "cos", "tan", "sinh", "cosh", "tanh") and len(left[2]) == 1 and right[0] == "num":
                return r"%s^{%s}\left(%s\right)" % (_TRIG_NAMES[left[1][1]], _node_to_latex(right), _node_to_latex(left[2][0]))
            need_l = _prec(left) <= 35 or left[0] in ("unary",) or (left[0] == "bin" and left[1] == "/")
            l_tex = _wrap(_node_to_latex(left), need_l)
            return "%s^{%s}" % (l_tex, _node_to_latex(right))
        if op == "*":
            l_tex = _wrap(_node_to_latex(left), _prec(left) < 20)
            r_tex = _wrap(_node_to_latex(right), _prec(right) < 20)
            if _implicit_mul(left, right):
                return "%s %s" % (l_tex, r_tex)
            sep = r" \times " if (left[0] == "num" and right[0] == "num") else r" \cdot "
            return l_tex + sep + r_tex
        if op in ("+", "-"):
            l_tex = _wrap(_node_to_latex(left), _prec(left) < 10)
            r_tex = _wrap(_node_to_latex(right), _prec(right) < 10 or (op == "-" and _prec(right) == 10))
            return "%s %s %s" % (l_tex, op, r_tex)
    if kind == "call":
        fn, args, _kwargs = node[1], node[2], node[3]
        fname = fn[1] if fn[0] == "id" else None
        if fname == "sqrt" and len(args) == 1:
            return r"\sqrt{%s}" % _node_to_latex(args[0])
        if fname == "cbrt" and len(args) == 1:
            return r"\sqrt[3]{%s}" % _node_to_latex(args[0])
        if fname == "root" and len(args) == 2:
            return r"\sqrt[%s]{%s}" % (_node_to_latex(args[0]), _node_to_latex(args[1]))
        if fname == "abs" and len(args) == 1:
            return r"\left|%s\right|" % _node_to_latex(args[0])
        if fname == "floor" and len(args) == 1:
            return r"\left\lfloor %s \right\rfloor" % _node_to_latex(args[0])
        if fname == "ceil" and len(args) == 1:
            return r"\left\lceil %s \right\rceil" % _node_to_latex(args[0])
        if fname in ("factorial", "fact") and len(args) == 1:
            a = args[0]
            return _wrap(_node_to_latex(a), _prec(a) < 50) + "!"
        if fname == "exp" and len(args) == 1:
            return "e^{%s}" % _node_to_latex(args[0])
        if fname == "ln" and len(args) == 1:
            return r"\ln\left(%s\right)" % _node_to_latex(args[0])
        if fname == "log":
            if len(args) == 1:
                return r"\ln\left(%s\right)" % _node_to_latex(args[0])
            if len(args) == 2:
                return r"\log_{%s}\left(%s\right)" % (_node_to_latex(args[1]), _node_to_latex(args[0]))
        if fname == "log10" and len(args) == 1:
            return r"\log_{10}\left(%s\right)" % _node_to_latex(args[0])
        if fname == "log2" and len(args) == 1:
            return r"\log_{2}\left(%s\right)" % _node_to_latex(args[0])
        if fname in _TRIG_NAMES and len(args) == 1:
            return r"%s\left(%s\right)" % (_TRIG_NAMES[fname], _node_to_latex(args[0]))
        if fname in ("comb", "nCr") and len(args) == 2:
            return r"\binom{%s}{%s}" % (_node_to_latex(args[0]), _node_to_latex(args[1]))
        if fname in ("perm", "nPr") and len(args) == 2:
            return r"P\left(%s, %s\right)" % (_node_to_latex(args[0]), _node_to_latex(args[1]))
        if fname == "deriv" and len(args) >= 2:
            farg, at_arg = args[0], args[1]
            if farg[0] == "lambda" and len(farg[1]) == 1:
                v = _ident_latex(farg[1][0])
                return r"\left.\frac{d}{d%s}\left(%s\right)\right|_{%s=%s}" % (v, _node_to_latex(farg[2]), v, _node_to_latex(at_arg))
            if farg[0] == "id":
                return r"%s'\left(%s\right)" % (_ident_latex(farg[1]), _node_to_latex(at_arg))
        if fname == "integrate" and len(args) >= 3:
            farg, a_arg, b_arg = args[0], args[1], args[2]
            if farg[0] == "lambda" and len(farg[1]) == 1:
                v = _ident_latex(farg[1][0])
                return r"\int_{%s}^{%s} %s \, d%s" % (_node_to_latex(a_arg), _node_to_latex(b_arg), _node_to_latex(farg[2]), v)
            if farg[0] == "id":
                return r"\int_{%s}^{%s} %s(x) \, dx" % (_node_to_latex(a_arg), _node_to_latex(b_arg), _ident_latex(farg[1]))
        if fname in ("summation", "product") and len(args) >= 3:
            sym = r"\sum" if fname == "summation" else r"\prod"
            farg, a_arg, b_arg = args[0], args[1], args[2]
            if farg[0] == "lambda" and len(farg[1]) == 1:
                v = _ident_latex(farg[1][0])
                return r"%s_{%s=%s}^{%s} %s" % (sym, v, _node_to_latex(a_arg), _node_to_latex(b_arg), _node_to_latex(farg[2]))
            if farg[0] == "id":
                return r"%s_{k=%s}^{%s} %s(k)" % (sym, _node_to_latex(a_arg), _node_to_latex(b_arg), _ident_latex(farg[1]))
        if fname == "solve" and len(args) >= 1:
            farg = args[0]
            if farg[0] == "lambda" and len(farg[1]) == 1:
                return r"\operatorname{solve}\left(%s = 0\right)" % _node_to_latex(farg[2])
            if farg[0] == "id":
                return r"\operatorname{solve}\left(%s(x) = 0\right)" % _ident_latex(farg[1])
        arg_tex = ", ".join(_node_to_latex(a) for a in args)
        if fname in _OPERATOR_FUNCS:
            return r"\operatorname{%s}\left(%s\right)" % (fname, arg_tex)
        return r"%s\left(%s\right)" % (_node_to_latex(fn), arg_tex)
    return ""


def _expr_to_latex(expr):
    try:
        return _node_to_latex(_PyParser(_tokenize_py(expr)).parse())
    except Exception:
        return r"\text{" + expr.replace("\\", r"\textbackslash ").replace("{", r"\{").replace("}", r"\}") + "}"


def _is_literal_expr(expr):
    try:
        node = _PyParser(_tokenize_py(expr)).parse()
        if node[0] == "num":
            return True
        if node[0] == "unary" and node[1] in ("+", "-") and node[2][0] == "num":
            return True
    except Exception:
        pass
    return False


def _split_statements(source):
    """Split a Python block into top-level statements, keeping indented blocks and bracketed lines together."""
    stmts = []
    buf = []
    depth = 0
    for raw in source.split("\n"):
        stripped = raw.strip()
        if not buf:
            if not stripped or stripped.startswith("#"):
                continue
            buf.append(raw)
        else:
            indented = raw.startswith(" ") or raw.startswith("\t")
            continuation = any(stripped.startswith(kw) for kw in ("elif ", "else:", "except", "finally:"))
            if depth > 0 or indented or continuation:
                buf.append(raw)
            else:
                stmts.append("\n".join(buf))
                buf = []
                if stripped and not stripped.startswith("#"):
                    buf.append(raw)
        # Track bracket nesting (ignoring strings and comments)
        in_str = None
        i = 0
        while i < len(raw):
            ch = raw[i]
            if in_str:
                if ch == "\\":
                    i += 2
                    continue
                if ch == in_str:
                    in_str = None
            else:
                if ch == "#":
                    break
                if ch in ("'", '"'):
                    in_str = ch
                elif ch in "([{":
                    depth += 1
                elif ch in ")]}":
                    depth = max(0, depth - 1)
            i += 1
    if buf:
        stmts.append("\n".join(buf))
    return stmts


def _split_assign(stmt):
    """If stmt is a simple top-level `name = rhs`, return (name, rhs); else None."""
    if "\n" in stmt:
        return None
    depth = 0
    in_str = None
    i = 0
    while i < len(stmt):
        ch = stmt[i]
        if in_str:
            if ch == "\\":
                i += 2
                continue
            if ch == in_str:
                in_str = None
        else:
            if ch == "#":
                break
            if ch in ("'", '"'):
                in_str = ch
            elif ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
            elif ch == "=" and depth == 0:
                prev = stmt[i - 1] if i > 0 else ""
                nxt = stmt[i + 1] if i + 1 < len(stmt) else ""
                if prev not in "=!<>+-*/%" and nxt != "=":
                    lhs = stmt[:i].strip()
                    rhs = stmt[i + 1:].strip()
                    if _is_ident(lhs):
                        return lhs, rhs
                return None
        i += 1
    return None


def _is_control_rhs(rhs):
    s = rhs.lstrip()
    for name in ("slider(", "number(", "text(", "checkbox("):
        if s.startswith(name):
            return True
    return False


def _parse_def_return(stmt):
    """If stmt is `def name(params): return expr`, return (name, params_list, expr)."""
    lines = [line.strip() for line in stmt.strip().split("\n") if line.strip() and not line.strip().startswith("#")]
    if not lines or not lines[0].startswith("def "):
        return None
    header = lines[0][4:].strip()
    lp = header.find("(")
    rp = header.find(")", lp + 1) if lp >= 0 else -1
    colon = header.find(":", rp + 1) if rp >= 0 else -1
    if lp < 0 or rp < 0 or colon < 0:
        return None
    name = header[:lp].strip()
    params = [p.strip() for p in header[lp + 1:rp].split(",") if p.strip()]
    tail = header[colon + 1:].strip()
    if tail.startswith("return "):
        return name, params, tail[7:].strip()
    if len(lines) == 2 and lines[1].startswith("return "):
        return name, params, lines[1][7:].strip()
    return None


def _run_math_cell(source):
    """Execute a ```python run math block and render each statement as typeset math."""
    for stmt in _split_statements(source):
        fn_def = _parse_def_return(stmt)
        if fn_def is not None:
            name, params, body = fn_def
            exec(stmt, space)
            _fn_params[name] = params
            p_tex = ", ".join(_ident_latex(p) for p in params)
            markdown("$$%s(%s) = %s$$" % (_ident_latex(name), p_tex, _expr_to_latex(body)))
            continue
        assign = _split_assign(stmt)
        if assign is not None:
            lhs, rhs = assign
            if _is_control_rhs(rhs):
                exec(stmt, space)
                continue
            exec(stmt, space)
            val = space.get(lhs)
            if callable(val):
                try:
                    node = _PyParser(_tokenize_py(rhs)).parse()
                    if node[0] == "lambda":
                        _fn_params[lhs] = list(node[1])
                        p_tex = ", ".join(_ident_latex(p) for p in node[1])
                        markdown("$$%s(%s) = %s$$" % (_ident_latex(lhs), p_tex, _node_to_latex(node[2])))
                        continue
                except Exception:
                    pass
                markdown("$$%s = %s$$" % (_ident_latex(lhs), _expr_to_latex(rhs)))
                continue
            space["ans"] = val
            space["Ans"] = val
            if _is_literal_expr(rhs):
                markdown("$$%s = %s$$" % (_ident_latex(lhs), _latex_value(val)))
            else:
                markdown("$$%s = %s = %s$$" % (_ident_latex(lhs), _expr_to_latex(rhs), _latex_value(val)))
            continue
        try:
            val = eval(stmt, space)
        except SyntaxError:
            exec(stmt, space)
            continue
        if val is not None:
            space["ans"] = val
            space["Ans"] = val
            markdown("$$%s = %s$$" % (_expr_to_latex(stmt), _latex_value(val)))


# Where chance starts in every notebook page: a number drawn once, at random,
# when this was written. A page's random numbers are so the same every time
# it is opened. A page that wants others starts with random.seed(...).
_SEED = 3345539401


def __begin():
    """A page's program starts here: with nothing of its own yet, and chance at its start."""
    global space, _count, _angle_mode, _fn_params
    space = dict(_API)
    _count = 0
    _angle_mode = "rad"
    _fn_params = {}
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
    is_math = bool(asked.get("math", False))
    try:
        if is_math:
            _run_math_cell(source)
        else:
            lines = source.rstrip().split("\n")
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
                space["ans"] = value
                space["Ans"] = value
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


def __scope(_payload):
    """Returns user-defined variables, functions, ans, and angle mode for Calculator Mode."""
    variables = []
    funcs = []
    for name, val in space.items():
        if name.startswith("_") or name in _BUILTIN_NAMES or name in ("ans", "Ans"):
            continue
        if callable(val):
            funcs.append({"name": name, "params": _fn_params.get(name, ["x"])})
        else:
            variables.append({"name": name, "value": _written(val), "latex": _latex_value(val)})
    variables.sort(key=lambda item: item["name"])
    funcs.sort(key=lambda item: item["name"])
    ans_val = space.get("ans", None)
    return json.dumps({
        "vars": variables,
        "funcs": funcs,
        "ans": None if ans_val is None else _written(ans_val),
        "ansLatex": None if ans_val is None else _latex_value(ans_val),
        "angleMode": _angle_mode,
    })


def __preview(payload):
    """Evaluates a calculator preview expression without mutating the page's state."""
    global _angle_mode
    asked = json.loads(payload)
    source = (asked.get("source") or "").strip()
    if not source:
        return json.dumps({"empty": True})
    saved_mode = _angle_mode
    if asked.get("angleMode") in ("rad", "deg"):
        _angle_mode = asked["angleMode"]
    temp = dict(space)
    for blocked in ("plot", "plot_fn", "bars", "table", "show", "print", "markdown", "rect", "ellipse", "line", "polygon", "path", "curve", "label", "slider", "number", "text", "checkbox", "deg", "rad"):
        temp[blocked] = lambda *_a, **_kw: None
    try:
        fn_def = _parse_def_return(source)
        if fn_def is not None:
            name, params, body = fn_def
            p_tex = ", ".join(_ident_latex(p) for p in params)
            return json.dumps({"latex": "%s(%s) = %s" % (_ident_latex(name), p_tex, _expr_to_latex(body)), "kind": "func"})
        assign = _split_assign(source)
        if assign is not None:
            lhs, rhs = assign
            if _is_control_rhs(rhs):
                return json.dumps({"latex": r"%s = \text{control}" % _ident_latex(lhs), "kind": "control"})
            val = eval(rhs, temp)
            if callable(val):
                try:
                    node = _PyParser(_tokenize_py(rhs)).parse()
                    if node[0] == "lambda":
                        p_tex = ", ".join(_ident_latex(p) for p in node[1])
                        return json.dumps({"latex": "%s(%s) = %s" % (_ident_latex(lhs), p_tex, _node_to_latex(node[2])), "kind": "func"})
                except Exception:
                    pass
                return json.dumps({"latex": "%s = %s" % (_ident_latex(lhs), _expr_to_latex(rhs)), "kind": "func"})
            return json.dumps({
                "latex": "%s = %s" % (_ident_latex(lhs), _expr_to_latex(rhs)),
                "value": _written(val),
                "valueLatex": _latex_value(val),
                "kind": "assign",
            })
        val = eval(source, temp)
        if val is None:
            return json.dumps({"latex": _expr_to_latex(source), "kind": "action"})
        return json.dumps({
            "latex": _expr_to_latex(source),
            "value": _written(val),
            "valueLatex": _latex_value(val),
            "kind": "value",
        })
    except Exception as problem:
        return json.dumps({"error": "%s: %s" % (type(problem).__name__, problem)})
    finally:
        _angle_mode = saved_mode
