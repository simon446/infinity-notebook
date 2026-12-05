// Python math input normalization, live Python-to-LaTeX preview, and
// ```python run math block helpers for Calculator Mode.

const GREEK = {
  pi: "\\pi", tau: "\\tau", inf: "\\infty",
  alpha: "\\alpha", beta: "\\beta", gamma: "\\gamma", delta: "\\delta",
  epsilon: "\\varepsilon", zeta: "\\zeta", eta: "\\eta", theta: "\\theta",
  iota: "\\iota", kappa: "\\kappa", lambda_: "\\lambda", mu: "\\mu",
  nu: "\\nu", xi: "\\xi", rho: "\\rho", sigma: "\\sigma",
  upsilon: "\\upsilon", phi: "\\phi", chi: "\\chi", psi: "\\psi", omega: "\\omega",
  Gamma: "\\Gamma", Delta: "\\Delta", Theta: "\\Theta", Lambda: "\\Lambda",
  Xi: "\\Xi", Pi: "\\Pi", Sigma: "\\Sigma", Phi: "\\Phi", Psi: "\\Psi", Omega: "\\Omega",
};

const TRIG_NAMES = {
  sin: "\\sin", cos: "\\cos", tan: "\\tan",
  asin: "\\arcsin", acos: "\\arccos", atan: "\\arctan",
  sinh: "\\sinh", cosh: "\\cosh", tanh: "\\tanh",
  asinh: "\\operatorname{arsinh}", acosh: "\\operatorname{arcosh}", atanh: "\\operatorname{artanh}",
};

const OPERATOR_FUNCS = new Set([
  "mean", "median", "stdev", "variance", "sum", "min", "max", "gcd", "lcm", "round", "atan2",
]);

const KNOWN_CONSTS = new Set(["pi", "e", "tau", "inf", "ans", "Ans"]);

/**
 * Turns friendly calculator input into clean, valid Python for ```python run math.
 * Examples:
 *   "2sin(pi/4)^2"    -> "2 * sin(pi / 4) ** 2"
 *   "f(x) = x^2 + 2x" -> "f = lambda x: x ** 2 + 2 * x"
 *   "5! + √16"        -> "factorial(5) + sqrt(16)"
 */
export function normalizeInput(raw) {
  let s = String(raw ?? "").trim();
  if (!s) return "";

  // Unicode math symbols to ASCII Python equivalents
  s = s
    .replace(/[×·⋅]/g, "*")
    .replace(/÷/g, "/")
    .replace(/[−–]/g, "-")
    .replace(/π/g, "pi")
    .replace(/τ/g, "tau")
    .replace(/∞/g, "inf")
    .replace(/≤/g, "<=")
    .replace(/≥/g, ">=")
    .replace(/≠/g, "!=")
    .replace(/²/g, "**2")
    .replace(/³/g, "**3")
    .replace(/\^/g, "**");

  // √(...) -> sqrt(...), √number/ident -> sqrt(...)
  s = s.replace(/√\s*\(/g, "sqrt(");
  s = s.replace(/√\s*([A-Za-z_]\w*|\d+(?:\.\d+)?)/g, "sqrt($1)");

  // Function definition shorthand: f(x) = expr  or  f(x, y) = expr
  const fnDef = /^([A-Za-z_]\w*)\s*\(\s*([A-Za-z_]\w*(?:\s*,\s*[A-Za-z_]\w*)*)\s*\)\s*=(?!=)\s*(.+)$/.exec(s);
  if (fnDef) {
    const [, name, params, body] = fnDef;
    const cleanParams = params.split(",").map((p) => p.trim()).join(", ");
    return `${name} = lambda ${cleanParams}: ${normalizeExpr(body)}`;
  }

  // Simple variable assignment: x = expr (not ==, !=, <=, >=)
  const assign = /^([A-Za-z_]\w*)\s*=(?!=)\s*(.+)$/.exec(s);
  if (assign) {
    const [, lhs, rhs] = assign;
    return `${lhs} = ${normalizeExpr(rhs)}`;
  }

  return normalizeExpr(s);
}

/** Converts postfix factorials like 5!, x!, (n+1)! into factorial(...). */
function replaceFactorials(expr) {
  let out = expr;
  for (let guard = 0; guard < 32; guard++) {
    let idx = -1;
    let inStr = null;
    for (let i = 0; i < out.length; i++) {
      const ch = out[i];
      if (inStr) {
        if (ch === "\\") { i++; continue; }
        if (ch === inStr) inStr = null;
        continue;
      }
      if (ch === "'" || ch === '"') { inStr = ch; continue; }
      if (ch === "!" && out[i + 1] !== "=") { idx = i; break; }
    }
    if (idx < 0) break;
    // Find operand immediately preceding idx
    let end = idx - 1;
    while (end >= 0 && out[end] === " ") end--;
    if (end < 0) break;
    let start = end;
    if (out[end] === ")") {
      let depth = 1;
      start = end - 1;
      while (start >= 0 && depth > 0) {
        if (out[start] === ")") depth++;
        else if (out[start] === "(") depth--;
        start--;
      }
      start++;
      // Include preceding function name if any (e.g. abs(x)!)
      while (start > 0 && /[A-Za-z0-9_]/.test(out[start - 1])) start--;
    } else if (/[A-Za-z0-9_.]/.test(out[end])) {
      while (start > 0 && /[A-Za-z0-9_.]/.test(out[start - 1])) start--;
    } else {
      break;
    }
    const operand = out.slice(start, end + 1);
    out = `${out.slice(0, start)}factorial(${operand})${out.slice(idx + 1)}`;
  }
  return out;
}

/** Inserts explicit * for implicit multiplication like 2pi, 2x, 3sin(x), 2(x+1), )( */
function insertImplicitMul(expr) {
  const tokens = tokenize(expr);
  const out = [];
  for (let i = 0; i < tokens.length; i++) {
    const cur = tokens[i];
    if (cur.kind === "eof") break;
    if (out.length > 0) {
      const prev = out[out.length - 1];
      const needMul =
        (prev.kind === "num" && (cur.kind === "id" || cur.kind === "(")) ||
        (prev.kind === ")" && (cur.kind === "num" || cur.kind === "id" || cur.kind === "(")) ||
        (prev.kind === "id" && KNOWN_CONSTS.has(prev.val) && (cur.kind === "num" || cur.kind === "("));
      if (needMul) out.push({ kind: "op", val: "*" });
    }
    out.push(cur);
  }
  // Reconstruct with clean spacing
  let res = "";
  for (let i = 0; i < out.length; i++) {
    const t = out[i];
    const prev = i > 0 ? out[i - 1] : null;
    const isUnary = t.kind === "op" && (t.val === "+" || t.val === "-") && (!prev || prev.kind === "op" || prev.kind === "(" || prev.kind === "[" || prev.kind === "," || prev.kind === ":" || prev.kind === "kw");
    if (t.kind === "kw") {
      if (res && !res.endsWith(" ") && !res.endsWith("(") && !res.endsWith("[")) res += " ";
      res += t.val + (t.val === "lambda" ? " " : "");
    } else if (t.kind === "op") {
      if (isUnary) {
        if (prev && prev.kind === "op" && prev.val !== "**" && !res.endsWith(" ")) res += " ";
        res += t.val;
      } else {
        res = res.trimEnd() + ` ${t.val} `;
      }
    } else if (t.kind === ",") {
      res = res.trimEnd() + ", ";
    } else if (t.kind === ":") {
      res = res.trimEnd() + ": ";
    } else if (t.kind === "(" || t.kind === "[") {
      res += t.val;
    } else if (t.kind === ")" || t.kind === "]") {
      res = res.trimEnd() + t.val;
    } else {
      res += t.val;
    }
  }
  return res.trim();
}

function normalizeExpr(expr) {
  const withFact = replaceFactorials(expr.trim());
  try {
    return insertImplicitMul(withFact);
  } catch {
    return withFact;
  }
}

// ------------------------------------------------ Python-to-LaTeX (JS mirror)

function tokenize(src) {
  const tokens = [];
  let i = 0;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    if (c === " " || c === "\t" || c === "\r" || c === "\n") { i++; continue; }
    if (c === "#") break;
    if (/[0-9]/.test(c) || (c === "." && i + 1 < n && /[0-9]/.test(src[i + 1]))) {
      const start = i;
      while (i < n && /[0-9.]/.test(src[i])) i++;
      if (i < n && (src[i] === "e" || src[i] === "E")) {
        const save = i;
        i++;
        if (i < n && (src[i] === "+" || src[i] === "-")) i++;
        if (i < n && /[0-9]/.test(src[i])) {
          while (i < n && /[0-9]/.test(src[i])) i++;
        } else {
          i = save; // e.g. 2e means 2 * e, not scientific notation!
        }
      }
      if (i < n && (src[i] === "j" || src[i] === "J")) i++;
      tokens.push({ kind: "num", val: src.slice(start, i) });
      continue;
    }
    if (/[A-Za-z_]/.test(c)) {
      const start = i;
      while (i < n && /[A-Za-z0-9_]/.test(src[i])) i++;
      const word = src.slice(start, i);
      const isKw = word === "lambda" || word === "and" || word === "or" || word === "not" || word === "in" || word === "if" || word === "else";
      tokens.push({ kind: isKw ? "kw" : "id", val: word });
      continue;
    }
    if (c === "'" || c === '"') {
      const quote = c;
      const start = i++;
      while (i < n && src[i] !== quote) {
        if (src[i] === "\\") i++;
        i++;
      }
      if (i < n) i++;
      tokens.push({ kind: "str", val: src.slice(start, i) });
      continue;
    }
    const two = src.slice(i, i + 2);
    if (two === "**" || two === "//" || two === "==" || two === "!=" || two === "<=" || two === ">=") {
      tokens.push({ kind: "op", val: two });
      i += 2;
      continue;
    }
    if ("+-*/%<>=".includes(c)) {
      tokens.push({ kind: "op", val: c });
      i++;
      continue;
    }
    if ("()[],:".includes(c)) {
      tokens.push({ kind: c, val: c });
      i++;
      continue;
    }
    i++;
  }
  tokens.push({ kind: "eof", val: "" });
  return tokens;
}

class Parser {
  constructor(tokens) {
    this.tokens = tokens;
    this.pos = 0;
  }
  peek() { return this.tokens[this.pos]; }
  eat(kind, val) {
    const tok = this.tokens[this.pos];
    if ((kind && tok.kind !== kind) || (val !== undefined && tok.val !== val)) throw new Error("unexpected token");
    this.pos++;
    return tok;
  }
  parse() {
    const node = this.parseExpr();
    if (this.peek().kind !== "eof") throw new Error("trailing tokens");
    return node;
  }
  parseExpr() {
    if (this.peek().kind === "kw" && this.peek().val === "lambda") {
      this.eat("kw", "lambda");
      const params = [];
      if (this.peek().kind !== ":") {
        params.push(this.eat("id").val);
        while (this.peek().kind === ",") { this.eat(","); params.push(this.eat("id").val); }
      }
      this.eat(":");
      return { kind: "lambda", params, body: this.parseExpr() };
    }
    return this.parseCompare();
  }
  parseCompare() {
    const left = this.parseAdd();
    const ops = [];
    while (this.peek().kind === "op" && ["==", "!=", "<", ">", "<=", ">="].includes(this.peek().val)) {
      const op = this.eat("op").val;
      ops.push([op, this.parseAdd()]);
    }
    return ops.length ? { kind: "compare", left, ops } : left;
  }
  parseAdd() {
    let left = this.parseMul();
    while (this.peek().kind === "op" && (this.peek().val === "+" || this.peek().val === "-")) {
      const op = this.eat("op").val;
      left = { kind: "bin", op, left, right: this.parseMul() };
    }
    return left;
  }
  parseMul() {
    let left = this.parseUnary();
    while (this.peek().kind === "op" && ["*", "/", "//", "%"].includes(this.peek().val)) {
      const op = this.eat("op").val;
      left = { kind: "bin", op, left, right: this.parseUnary() };
    }
    return left;
  }
  parseUnary() {
    if (this.peek().kind === "op" && (this.peek().val === "+" || this.peek().val === "-")) {
      const op = this.eat("op").val;
      return { kind: "unary", op, inner: this.parseUnary() };
    }
    return this.parsePow();
  }
  parsePow() {
    const base = this.parsePostfix();
    if (this.peek().kind === "op" && this.peek().val === "**") {
      this.eat("op", "**");
      return { kind: "bin", op: "**", left: base, right: this.parseUnary() };
    }
    return base;
  }
  parsePostfix() {
    let node = this.parsePrimary();
    for (;;) {
      if (this.peek().kind === "(") {
        this.eat("(");
        const args = [];
        const kwargs = [];
        if (this.peek().kind !== ")") {
          for (;;) {
            if (this.peek().kind === "id" && this.tokens[this.pos + 1]?.kind === "op" && this.tokens[this.pos + 1]?.val === "=") {
              const key = this.eat("id").val;
              this.eat("op", "=");
              kwargs.push([key, this.parseExpr()]);
            } else {
              args.push(this.parseExpr());
            }
            if (this.peek().kind === ",") {
              this.eat(",");
              if (this.peek().kind === ")") break;
            } else break;
          }
        }
        this.eat(")");
        node = { kind: "call", fn: node, args, kwargs };
      } else if (this.peek().kind === "[") {
        this.eat("[");
        const index = this.parseExpr();
        this.eat("]");
        node = { kind: "index", obj: node, index };
      } else break;
    }
    return node;
  }
  parsePrimary() {
    const tok = this.peek();
    if (tok.kind === "num") { this.eat("num"); return { kind: "num", val: tok.val }; }
    if (tok.kind === "id") { this.eat("id"); return { kind: "id", val: tok.val }; }
    if (tok.kind === "str") { this.eat("str"); return { kind: "str", val: tok.val }; }
    if (tok.kind === "(") {
      this.eat("(");
      if (this.peek().kind === ")") { this.eat(")"); return { kind: "tuple", items: [] }; }
      const first = this.parseExpr();
      if (this.peek().kind === ",") {
        const items = [first];
        while (this.peek().kind === ",") {
          this.eat(",");
          if (this.peek().kind === ")") break;
          items.push(this.parseExpr());
        }
        this.eat(")");
        return { kind: "tuple", items };
      }
      this.eat(")");
      return first;
    }
    if (tok.kind === "[") {
      this.eat("[");
      const items = [];
      if (this.peek().kind !== "]") {
        items.push(this.parseExpr());
        while (this.peek().kind === ",") {
          this.eat(",");
          if (this.peek().kind === "]") break;
          items.push(this.parseExpr());
        }
      }
      this.eat("]");
      return { kind: "list", items };
    }
    throw new Error("unexpected expression");
  }
}

function identLatex(name) {
  if (GREEK[name]) return GREEK[name];
  if (name === "ans" || name === "Ans") return "\\mathrm{Ans}";
  if (name.includes("_") && !name.startsWith("_") && !name.endsWith("_")) {
    const idx = name.indexOf("_");
    const head = name.slice(0, idx);
    const tail = name.slice(idx + 1).replace(/_/g, "\\_");
    const headTex = GREEK[head] ?? (head.length === 1 ? head : `\\mathrm{${head}}`);
    const tailTex = (/^\d+$/.test(tail) || tail.length === 1) ? tail : `\\mathrm{${tail}}`;
    return `${headTex}_{${tailTex}}`;
  }
  if (/^[A-Za-z]\d+$/.test(name)) return `${name[0]}_{${name.slice(1)}}`;
  if (name.length === 1) return name;
  return `\\mathrm{${name.replace(/_/g, "\\_")}}`;
}

function numLatex(text) {
  const low = text.toLowerCase();
  if (low.includes("e")) {
    const [m, rawExp] = low.split("e");
    const expStr = rawExp.replace(/^\+/, "");
    const sign = expStr.startsWith("-") ? "-" : "";
    const digits = expStr.replace(/^-/, "").replace(/^0+/, "") || "0";
    return `${m} \\times 10^{${sign}${digits}}`;
  }
  return text;
}

function prec(node) {
  if (["num", "id", "str", "list", "tuple", "call", "index"].includes(node.kind)) return 50;
  if (node.kind === "bin") {
    if (node.op === "**") return 35;
    if (node.op === "/") return 45;
    if (["*", "//", "%"].includes(node.op)) return 20;
    return 10;
  }
  if (node.kind === "unary") return 25;
  if (node.kind === "compare") return 5;
  return 1;
}

const wrap = (tex, need) => (need ? `\\left(${tex}\\right)` : tex);

function implicitMul(left, right) {
  if (left.kind !== "num") return false;
  if (right.kind === "id") return true;
  if (right.kind === "call" && right.fn.kind === "id") {
    return Boolean(TRIG_NAMES[right.fn.val]) || ["sqrt", "cbrt", "root", "ln", "log", "log10", "log2", "exp", "abs"].includes(right.fn.val);
  }
  if (right.kind === "bin" && right.op === "**" && right.left.kind === "id") return true;
  return false;
}

function nodeToLatex(node) {
  switch (node.kind) {
    case "num": {
      if (node.val.endsWith("j") || node.val.endsWith("J")) {
        const core = node.val.slice(0, -1);
        return core === "1" ? "i" : `${numLatex(core)}i`;
      }
      return numLatex(node.val);
    }
    case "id": return identLatex(node.val);
    case "str": return `\\text{${node.val.slice(1, -1)}}`;
    case "list": return `\\left[${node.items.map(nodeToLatex).join(", ")}\\right]`;
    case "tuple": return `\\left(${node.items.map(nodeToLatex).join(", ")}\\right)`;
    case "index": return `${nodeToLatex(node.obj)}_{${nodeToLatex(node.index)}}`;
    case "unary": return `${node.op}${wrap(nodeToLatex(node.inner), prec(node.inner) < 20)}`;
    case "compare": {
      const map = { "==": "=", "!=": "\\neq", "<": "<", ">": ">", "<=": "\\le", ">=": "\\ge" };
      return [nodeToLatex(node.left), ...node.ops.flatMap(([op, rhs]) => [map[op], nodeToLatex(rhs)])].join(" ");
    }
    case "lambda": return `${node.params.map(identLatex).join(", ")} \\mapsto ${nodeToLatex(node.body)}`;
    case "bin": {
      const { op, left, right } = node;
      if (op === "/") return `\\frac{${nodeToLatex(left)}}{${nodeToLatex(right)}}`;
      if (op === "//") return `\\left\\lfloor \\frac{${nodeToLatex(left)}}{${nodeToLatex(right)}} \\right\\rfloor`;
      if (op === "%") return `${wrap(nodeToLatex(left), prec(left) < 20)} \\bmod ${wrap(nodeToLatex(right), prec(right) <= 20)}`;
      if (op === "**") {
        if (left.kind === "call" && left.fn.kind === "id" && ["sin", "cos", "tan", "sinh", "cosh", "tanh"].includes(left.fn.val) && left.args.length === 1 && right.kind === "num") {
          return `${TRIG_NAMES[left.fn.val]}^{${nodeToLatex(right)}}\\left(${nodeToLatex(left.args[0])}\\right)`;
        }
        const needL = prec(left) <= 35 || left.kind === "unary" || (left.kind === "bin" && left.op === "/");
        return `${wrap(nodeToLatex(left), needL)}^{${nodeToLatex(right)}}`;
      }
      if (op === "*") {
        const l = wrap(nodeToLatex(left), prec(left) < 20);
        const r = wrap(nodeToLatex(right), prec(right) < 20);
        if (implicitMul(left, right)) return `${l} ${r}`;
        return `${l}${left.kind === "num" && right.kind === "num" ? " \\times " : " \\cdot "}${r}`;
      }
      const l = wrap(nodeToLatex(left), prec(left) < 10);
      const r = wrap(nodeToLatex(right), prec(right) < 10 || (op === "-" && prec(right) === 10));
      return `${l} ${op} ${r}`;
    }
    case "call": {
      const fname = node.fn.kind === "id" ? node.fn.val : null;
      const args = node.args;
      if (fname === "sqrt" && args.length === 1) return `\\sqrt{${nodeToLatex(args[0])}}`;
      if (fname === "cbrt" && args.length === 1) return `\\sqrt[3]{${nodeToLatex(args[0])}}`;
      if (fname === "root" && args.length === 2) return `\\sqrt[${nodeToLatex(args[0])}]{${nodeToLatex(args[1])}}`;
      if (fname === "abs" && args.length === 1) return `\\left|${nodeToLatex(args[0])}\\right|`;
      if (fname === "floor" && args.length === 1) return `\\left\\lfloor ${nodeToLatex(args[0])} \\right\\rfloor`;
      if (fname === "ceil" && args.length === 1) return `\\left\\lceil ${nodeToLatex(args[0])} \\right\\rceil`;
      if ((fname === "factorial" || fname === "fact") && args.length === 1) return `${wrap(nodeToLatex(args[0]), prec(args[0]) < 50)}!`;
      if (fname === "exp" && args.length === 1) return `e^{${nodeToLatex(args[0])}}`;
      if (fname === "ln" && args.length === 1) return `\\ln\\left(${nodeToLatex(args[0])}\\right)`;
      if (fname === "log") {
        if (args.length === 1) return `\\ln\\left(${nodeToLatex(args[0])}\\right)`;
        if (args.length === 2) return `\\log_{${nodeToLatex(args[1])}}\\left(${nodeToLatex(args[0])}\\right)`;
      }
      if (fname === "log10" && args.length === 1) return `\\log_{10}\\left(${nodeToLatex(args[0])}\\right)`;
      if (fname === "log2" && args.length === 1) return `\\log_{2}\\left(${nodeToLatex(args[0])}\\right)`;
      if (fname && TRIG_NAMES[fname] && args.length === 1) return `${TRIG_NAMES[fname]}\\left(${nodeToLatex(args[0])}\\right)`;
      if ((fname === "comb" || fname === "nCr") && args.length === 2) return `\\binom{${nodeToLatex(args[0])}}{${nodeToLatex(args[1])}}`;
      if ((fname === "perm" || fname === "nPr") && args.length === 2) return `P\\left(${nodeToLatex(args[0])}, ${nodeToLatex(args[1])}\\right)`;
      if (fname === "deriv" && args.length >= 2) {
        if (args[0].kind === "lambda" && args[0].params.length === 1) {
          const v = identLatex(args[0].params[0]);
          return `\\left.\\frac{d}{d${v}}\\left(${nodeToLatex(args[0].body)}\\right)\\right|_{${v}=${nodeToLatex(args[1])}}`;
        }
        if (args[0].kind === "id") return `${identLatex(args[0].val)}'\\left(${nodeToLatex(args[1])}\\right)`;
      }
      if (fname === "integrate" && args.length >= 3) {
        if (args[0].kind === "lambda" && args[0].params.length === 1) {
          const v = identLatex(args[0].params[0]);
          return `\\int_{${nodeToLatex(args[1])}}^{${nodeToLatex(args[2])}} ${nodeToLatex(args[0].body)} \\, d${v}`;
        }
        if (args[0].kind === "id") return `\\int_{${nodeToLatex(args[1])}}^{${nodeToLatex(args[2])}} ${identLatex(args[0].val)}(x) \\, dx`;
      }
      if ((fname === "summation" || fname === "product") && args.length >= 3) {
        const sym = fname === "summation" ? "\\sum" : "\\prod";
        if (args[0].kind === "lambda" && args[0].params.length === 1) {
          const v = identLatex(args[0].params[0]);
          return `${sym}_{${v}=${nodeToLatex(args[1])}}^{${nodeToLatex(args[2])}} ${nodeToLatex(args[0].body)}`;
        }
        if (args[0].kind === "id") return `${sym}_{k=${nodeToLatex(args[1])}}^{${nodeToLatex(args[2])}} ${identLatex(args[0].val)}(k)`;
      }
      if (fname === "solve" && args.length >= 1) {
        if (args[0].kind === "lambda" && args[0].params.length === 1) return `\\operatorname{solve}\\left(${nodeToLatex(args[0].body)} = 0\\right)`;
        if (args[0].kind === "id") return `\\operatorname{solve}\\left(${identLatex(args[0].val)}(x) = 0\\right)`;
      }
      const argTex = args.map(nodeToLatex).join(", ");
      if (fname && OPERATOR_FUNCS.has(fname)) return `\\operatorname{${fname}}\\left(${argTex}\\right)`;
      return `${nodeToLatex(node.fn)}\\left(${argTex}\\right)`;
    }
    default: return "";
  }
}

/** Converts a normalized Python calculation line to KaTeX LaTeX, or null if incomplete/invalid. */
export function pythonToLatex(source) {
  const s = source.trim();
  if (!s) return null;
  const assign = /^([A-Za-z_]\w*)\s*=(?!=)\s*(.+)$/.exec(s);
  if (assign) {
    const [, lhs, rhs] = assign;
    const ctrl = /^(slider|number|text|checkbox)\s*\(/.exec(rhs.trim());
    if (ctrl) return `${identLatex(lhs)} = \\text{${ctrl[1]}}`;
    try {
      const node = new Parser(tokenize(rhs)).parse();
      if (node.kind === "lambda") {
        return `${identLatex(lhs)}\\left(${node.params.map(identLatex).join(", ")}\\right) = ${nodeToLatex(node.body)}`;
      }
      return `${identLatex(lhs)} = ${nodeToLatex(node)}`;
    } catch {
      return null;
    }
  }
  try {
    return nodeToLatex(new Parser(tokenize(s)).parse());
  } catch {
    return null;
  }
}

// ----------------------------------------- Markdown ```python run math blocks

const MATH_FENCE = /^([ \t]{0,3})(`{3,}|~{3,})[ \t]*python[ \t]+run\b([^\n]*)\n([\s\S]*?)\n\1\2[ \t]*(?:\n|$)/gim;

/** Finds all ```python run math blocks in `markdown` with their exact offsets. */
export function parseMathBlocks(markdown) {
  const blocks = [];
  const regex = new RegExp(MATH_FENCE.source, "gim");
  let match;
  while ((match = regex.exec(markdown)) !== null) {
    if (!/\bmath\b/i.test(match[3])) continue;
    blocks.push({
      index: blocks.length,
      start: match.index,
      end: match.index + match[0].length,
      source: match[4].trim(),
    });
  }
  return blocks;
}

/** Wraps Python source in a ```python run math fenced block. */
export function makeMathBlock(source) {
  return "```python run math\n" + source.trim() + "\n```";
}

/** Appends a new ```python run math block to the end of `markdown`. */
export function appendMathBlock(markdown, source) {
  const block = makeMathBlock(source);
  const trimmed = markdown.replace(/\s+$/, "");
  return trimmed ? `${trimmed}\n\n${block}\n` : `${block}\n`;
}

/** Appends a Markdown note/heading to the end of `markdown`. */
export function appendMarkdown(markdown, snippet) {
  const clean = snippet.trim();
  if (!clean) return markdown;
  const trimmed = markdown.replace(/\s+$/, "");
  return trimmed ? `${trimmed}\n\n${clean}\n` : `${clean}\n`;
}

/** Replaces the math block at `blockIndex` with `newSource` (or removes it if empty). */
export function replaceMathBlock(markdown, blockIndex, newSource) {
  const blocks = parseMathBlocks(markdown);
  const target = blocks[blockIndex];
  if (!target) return markdown;
  const before = markdown.slice(0, target.start).replace(/[ \t]+$/, "");
  const after = markdown.slice(target.end);
  if (!newSource.trim()) {
    const joined = before.replace(/\n{2,}$/, "\n") + after.replace(/^\n+/, "");
    return joined.replace(/^\n+/, "");
  }
  const replacement = makeMathBlock(newSource) + (after.startsWith("\n") ? "\n" : after ? "\n\n" : "\n");
  return before + replacement + after.replace(/^\n+/, "");
}

/** Removes all ```python run math blocks from `markdown`, keeping non-calculator writing. */
export function clearMathBlocks(markdown) {
  const blocks = parseMathBlocks(markdown);
  if (blocks.length === 0) return markdown;
  let out = "";
  let cursor = 0;
  for (const b of blocks) {
    out += markdown.slice(cursor, b.start);
    cursor = b.end;
  }
  out += markdown.slice(cursor);
  return out.replace(/\n{3,}/g, "\n\n").trim();
}

/** Ensures the page's leading angle mode matches `mode` ("deg" or "rad"). */
export function setPageAngleMode(markdown, mode) {
  const blocks = parseMathBlocks(markdown);
  const first = blocks[0];
  if (first && (first.source === "deg()" || first.source === "rad()")) {
    if (mode === "rad") return replaceMathBlock(markdown, 0, "");
    return replaceMathBlock(markdown, 0, "deg()");
  }
  if (mode === "deg") {
    const trimmed = markdown.replace(/^\s+/, "");
    const header = makeMathBlock("deg()");
    return trimmed ? `${header}\n\n${trimmed}` : `${header}\n`;
  }
  return markdown;
}
