// Advanced Calculator Mode UI for Infinity Notebook.
//
// Shows over the rendered page (view mode) and writes compact ```python run math
// blocks into the page's Markdown, which MicroPython executes and typesets as
// KaTeX math, interactive controls, and hand-drawn plots.

import {
  appendMarkdown,
  appendMathBlock,
  clearMathBlocks,
  normalizeInput,
  parseMathBlocks,
  pythonToLatex,
  replaceMathBlock,
  setPageAngleMode,
} from "./pymath.mjs";

let katex;
let katexLoading;

function loadKatex() {
  if (katex) return Promise.resolve(katex);
  katexLoading ??= Promise.all([
    import("katex"),
    new Promise((resolve) => {
      const href = new URL("./katex/katex.min.css", document.baseURI).href;
      if ([...document.querySelectorAll('link[rel="stylesheet"]')].some((l) => l.href === href)) {
        resolve();
        return;
      }
      const link = document.createElement("link");
      link.rel = "stylesheet";
      link.href = href;
      link.onload = link.onerror = resolve;
      document.head.append(link);
    }),
  ]).then(([mod]) => (katex = mod.default));
  return katexLoading;
}

function renderTex(el, tex, displayMode = false) {
  if (!tex) {
    el.textContent = "";
    return;
  }
  if (!katex) {
    el.textContent = tex;
    loadKatex().then(() => {
      if (el.dataset.tex === tex) renderTex(el, tex, displayMode);
    }, () => {});
    return;
  }
  try {
    katex.render(tex, el, { displayMode, throwOnError: false, errorColor: "var(--accent)" });
  } catch {
    el.textContent = tex;
  }
}

const el = (tag, attrs = {}, ...children) => {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") node.className = v;
    else if (k === "text") node.textContent = v;
    else if (k === "html") node.innerHTML = v;
    else if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2), v);
    else if (v !== undefined && v !== null && v !== false) node.setAttribute(k, v === true ? "" : String(v));
  }
  for (const child of children) {
    if (child !== undefined && child !== null && child !== false) node.append(child);
  }
  return node;
};

/**
 * Mounts the Calculator UI into `container`.
 * @param {HTMLElement} container
 * @param {{
 *   getMarkdown: () => string,
 *   setMarkdown: (md: string, opts?: { scrollToBottom?: boolean }) => void,
 *   getProgram: () => { cells: string[], math: boolean[], values: any[], scope: any },
 *   scrollToBottom: () => void,
 *   onClose: () => void,
 * }} host
 */
export function createCalculator(container, host) {
  let activeTab = "calc";       // "calc" | "math" | "vars" | "entries"
  let second = false;           // 2nd function layer on scientific pad
  let angleMode = "rad";        // "rad" | "deg"
  let scope = null;             // live scope from compute.py: { vars, funcs, ans, ansLatex, angleMode }
  let editingIndex = null;      // index of ```python run math block being edited, or null
  let collapsed = false;        // mobile bottom-sheet collapse toggle
  let undoStack = [];           // previous Markdown snapshots for quick Undo
  let inputHistory = [];        // recently submitted expressions for Up/Down recall
  let historyCursor = -1;
  let previewTimer;
  let previewSeq = 0;
  let runnerPromise;

  const getRunner = () => (runnerPromise ??= import("./program.mjs"));

  // ----------------------------------------------------------------- DOM

  container.innerHTML = "";
  container.classList.add("calc-panel");

  // Mobile collapse handle
  const collapseBtn = el("button", {
    type: "button",
    class: "calc-collapse",
    "aria-label": "Toggle calculator height",
    title: "Collapse or expand calculator",
    onclick: () => {
      collapsed = !collapsed;
      container.classList.toggle("collapsed", collapsed);
      collapseBtn.setAttribute("aria-expanded", String(!collapsed));
    },
  }, el("span", { class: "calc-grip" }));

  // Header row 1: utility toolbar
  const angleBtn = el("button", {
    type: "button",
    class: "calc-pill",
    title: "Switch between radians and degrees (writes deg() to the page)",
    text: "RAD",
    onclick: () => {
      const next = angleMode === "rad" ? "deg" : "rad";
      angleMode = next;
      angleBtn.textContent = next.toUpperCase();
      angleBtn.setAttribute("aria-pressed", String(next === "deg"));
      commitMarkdown(setPageAngleMode(host.getMarkdown(), next));
      schedulePreview();
    },
  });

  const undoBtn = el("button", {
    type: "button",
    class: "calc-pill",
    title: "Undo last calculator change",
    text: "Undo",
    disabled: true,
    onclick: () => {
      if (undoStack.length === 0) return;
      const prev = undoStack.pop();
      undoBtn.disabled = undoStack.length === 0;
      editingIndex = null;
      syncEditBanner();
      host.setMarkdown(prev);
      refreshEntries();
      schedulePreview();
    },
  });

  function closePopovers() {
    notePopover.hidden = true;
    clearPopover.hidden = true;
    noteToggleBtn.setAttribute("aria-expanded", "false");
    clearToggleBtn.setAttribute("aria-expanded", "false");
  }

  const noteToggleBtn = el("button", {
    type: "button",
    class: "calc-pill",
    title: "Insert a heading or note onto the page",
    text: "+ Note",
    "aria-expanded": "false",
    onclick: () => {
      const open = notePopover.hidden;
      closePopovers();
      if (open) {
        notePopover.hidden = false;
        noteToggleBtn.setAttribute("aria-expanded", "true");
        noteInput.focus();
      }
    },
  });

  const clearToggleBtn = el("button", {
    type: "button",
    class: "calc-pill danger",
    title: "Clear calculations or clear the entire page",
    text: "Clear",
    "aria-expanded": "false",
    onclick: () => {
      const open = clearPopover.hidden;
      closePopovers();
      if (open) {
        syncClearButtons();
        clearPopover.hidden = false;
        clearToggleBtn.setAttribute("aria-expanded", "true");
      }
    },
  });

  const closeCalcBtn = el("button", {
    type: "button",
    class: "calc-pill close",
    "aria-label": "Close calculator",
    title: "Close calculator mode (Esc)",
    text: "×",
    onclick: () => host.onClose(),
  });

  const toolbarRow = el("div", { class: "calc-toolbar" },
    angleBtn,
    el("span", { class: "calc-spacer" }),
    undoBtn,
    noteToggleBtn,
    clearToggleBtn,
    closeCalcBtn,
  );

  // Header row 2: full-width equal segmented tab bar
  const tabButtons = {};
  const entriesBadge = el("span", { class: "calc-badge", hidden: true });
  const tabsBar = el("div", { class: "calc-tabs", role: "tablist" });
  for (const [id, label] of [["calc", "Calc"], ["math", "Math"], ["vars", "Var / Plot"], ["entries", "Entries"]]) {
    const btn = el("button", {
      type: "button",
      role: "tab",
      class: "calc-tab",
      "aria-selected": String(id === activeTab),
      onclick: () => setTab(id),
    }, el("span", { text: label }), id === "entries" ? entriesBadge : null);
    tabButtons[id] = btn;
    tabsBar.append(btn);
  }

  const headerBar = el("div", { class: "calc-header" }, toolbarRow, tabsBar);

  // Quick Note popover
  const noteKind = el("select", { class: "calc-select", "aria-label": "Note style" },
    el("option", { value: "h2", text: "Heading" }),
    el("option", { value: "h1", text: "Title" }),
    el("option", { value: "p", text: "Note" }),
  );
  const noteInput = el("input", {
    type: "text",
    class: "calc-mini-input",
    placeholder: "Write a heading or note...",
    autocomplete: "off",
    onkeydown: (e) => {
      if (e.key === "Enter") { e.preventDefault(); insertNote(); }
      if (e.key === "Escape") { e.preventDefault(); closePopovers(); exprInput.focus(); }
    },
  });
  const notePopover = el("div", { class: "calc-popover calc-note-popover", hidden: true },
    noteKind,
    noteInput,
    el("button", { type: "button", class: "calc-mini-btn primary", text: "Add", onclick: insertNote }),
  );

  function insertNote() {
    const text = noteInput.value.trim();
    if (!text) return;
    const prefix = noteKind.value === "h1" ? "# " : noteKind.value === "h2" ? "## " : "";
    commitMarkdown(appendMarkdown(host.getMarkdown(), prefix + text), { scrollToBottom: true });
    noteInput.value = "";
    closePopovers();
    exprInput.focus();
  }

  // Clear popover (Clear calculations / Clear entire page)
  function clearCalculations() {
    const md = host.getMarkdown();
    const next = clearMathBlocks(md);
    if (next === md) return;
    editingIndex = null;
    syncEditBanner();
    commitMarkdown(next);
    closePopovers();
    exprInput.focus();
  }

  function clearEntirePage() {
    const md = host.getMarkdown();
    if (md === "") return;
    editingIndex = null;
    syncEditBanner();
    commitMarkdown("");
    closePopovers();
    exprInput.focus();
  }

  const clearCalcsPopBtn = el("button", {
    type: "button",
    class: "calc-mini-btn",
    text: "Clear calculations",
    title: "Remove all calculator blocks while keeping other page text (can Undo)",
    onclick: clearCalculations,
  });
  const clearPagePopBtn = el("button", {
    type: "button",
    class: "calc-mini-btn danger",
    text: "Clear entire page",
    title: "Clear all text and calculations to a blank page (can Undo)",
    onclick: clearEntirePage,
  });
  const clearPopover = el("div", { class: "calc-popover calc-clear-popover", hidden: true },
    clearCalcsPopBtn,
    clearPagePopBtn,
  );

  function syncClearButtons() {
    const md = host.getMarkdown();
    const hasCalcs = parseMathBlocks(md).length > 0;
    const hasAnything = md.trim().length > 0;
    clearCalcsPopBtn.disabled = !hasCalcs;
    clearPagePopBtn.disabled = !hasAnything;
    if (entriesClearCalcsBtn) entriesClearCalcsBtn.disabled = !hasCalcs;
    if (entriesClearPageBtn) entriesClearPageBtn.disabled = !hasAnything;
  }

  // Editing banner (shown only when editing an existing math block)
  const editLabel = el("span", { class: "calc-edit-label" });
  const editBanner = el("div", { class: "calc-edit-banner", hidden: true },
    editLabel,
    el("button", {
      type: "button",
      class: "calc-link-btn",
      text: "Cancel",
      onclick: () => {
        editingIndex = null;
        exprInput.value = "";
        syncEditBanner();
        updatePreview();
        exprInput.focus();
      },
    }),
  );

  // Display well: rendered KaTeX preview + live evaluated result
  const mathPreview = el("div", { class: "calc-math-preview", "aria-live": "polite" });
  const resultPreview = el("div", { class: "calc-result-preview", "aria-live": "polite" });
  const displayWell = el("div", { class: "calc-display", onclick: () => exprInput.focus() },
    editBanner,
    mathPreview,
    resultPreview,
  );

  // Expression input bar
  const exprInput = el("input", {
    type: "text",
    class: "calc-input",
    placeholder: "Type math, e.g. sin(pi/4)^2 or f(x) = x^2 - 1",
    autocomplete: "off",
    autocorrect: "off",
    autocapitalize: "off",
    spellcheck: "false",
    "aria-label": "Calculator expression",
    oninput: () => {
      historyCursor = -1;
      updatePreview();
    },
    onkeydown: (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        submitExpression();
      } else if (e.key === "Escape") {
        e.preventDefault();
        if (!notePopover.hidden || !clearPopover.hidden) {
          closePopovers();
        } else if (editingIndex !== null) {
          editingIndex = null;
          exprInput.value = "";
          syncEditBanner();
          updatePreview();
        } else if (exprInput.value) {
          exprInput.value = "";
          updatePreview();
        } else {
          host.onClose();
        }
      } else if (e.key === "ArrowUp" && inputHistory.length > 0 && exprInput.selectionStart === 0) {
        e.preventDefault();
        historyCursor = Math.min(historyCursor + 1, inputHistory.length - 1);
        exprInput.value = inputHistory[inputHistory.length - 1 - historyCursor];
        updatePreview();
      } else if (e.key === "ArrowDown" && historyCursor >= 0) {
        e.preventDefault();
        historyCursor--;
        exprInput.value = historyCursor < 0 ? "" : inputHistory[inputHistory.length - 1 - historyCursor];
        updatePreview();
      }
    },
  });

  const commitBtn = el("button", {
    type: "button",
    class: "calc-commit",
    title: "Add calculation to page (Enter)",
    text: "=",
    onclick: submitExpression,
  });

  const inputRow = el("div", { class: "calc-input-row" }, exprInput, commitBtn);

  // Quick variable chips bar (visible when page defines variables/functions)
  const quickChips = el("div", { class: "calc-quick-chips", hidden: true });

  // ----------------------------------------------------------- Tab: Calc

  const sciGrid = el("div", { class: "calc-sci-grid" });
  const PRIMARY_SCI = [
    { html: "2nd", cls: "toggle", action: () => { second = !second; renderSciKeys(); } },
    { html: "sin", insert: "sin(", back: 0, wrap: ["sin(", ")"] },
    { html: "cos", insert: "cos(", back: 0, wrap: ["cos(", ")"] },
    { html: "tan", insert: "tan(", back: 0, wrap: ["tan(", ")"] },
    { html: "ln", insert: "ln(", back: 0, wrap: ["ln(", ")"] },
    { html: "log<sub>10</sub>", insert: "log10(", back: 0, wrap: ["log10(", ")"] },

    { html: "√", insert: "sqrt(", back: 0, wrap: ["sqrt(", ")"] },
    { html: "x<sup>2</sup>", insert: "^2" },
    { html: "x<sup>y</sup>", insert: "^" },
    { html: "e<sup>x</sup>", insert: "exp(", back: 0, wrap: ["exp(", ")"] },
    { html: "n!", insert: "!" },
    { html: "|x|", insert: "abs(", back: 0, wrap: ["abs(", ")"] },

    { html: "π", insert: "pi" },
    { html: "e", insert: "e" },
    { html: "Ans", insert: "ans" },
    { html: "(", insert: "(" },
    { html: ")", insert: ")" },
    { html: "x =", insert: "x = " },
  ];

  const SECOND_SCI = [
    { html: "2nd", cls: "toggle active", action: () => { second = !second; renderSciKeys(); } },
    { html: "sin<sup>−1</sup>", insert: "asin(", back: 0, wrap: ["asin(", ")"] },
    { html: "cos<sup>−1</sup>", insert: "acos(", back: 0, wrap: ["acos(", ")"] },
    { html: "tan<sup>−1</sup>", insert: "atan(", back: 0, wrap: ["atan(", ")"] },
    { html: "sinh", insert: "sinh(", back: 0, wrap: ["sinh(", ")"] },
    { html: "cosh", insert: "cosh(", back: 0, wrap: ["cosh(", ")"] },

    { html: "tanh", insert: "tanh(", back: 0, wrap: ["tanh(", ")"] },
    { html: "log<sub>2</sub>", insert: "log2(", back: 0, wrap: ["log2(", ")"] },
    { html: "<sup>3</sup>√", insert: "cbrt(", back: 0, wrap: ["cbrt(", ")"] },
    { html: "<sup>n</sup>√", insert: "root(3, )", back: 1 },
    { html: "nCr", insert: "comb(, )", back: 3 },
    { html: "nPr", insert: "perm(, )", back: 3 },

    { html: "⌊x⌋", insert: "floor(", back: 0, wrap: ["floor(", ")"] },
    { html: "⌈x⌉", insert: "ceil(", back: 0, wrap: ["ceil(", ")"] },
    { html: "τ", insert: "tau" },
    { html: "mod", insert: " % " },
    { html: "10<sup>x</sup>", insert: "10^" },
    { html: "f(x)=", insert: "f(x) = " },
  ];

  function renderSciKeys() {
    sciGrid.replaceChildren(...(second ? SECOND_SCI : PRIMARY_SCI).map((k) =>
      el("button", {
        type: "button",
        class: `calc-key sci${k.cls ? " " + k.cls : ""}`,
        html: k.html,
        onmousedown: (e) => e.preventDefault(),
        onclick: () => (k.action ? k.action() : insertSnippet(k.insert, k.back ?? 0, k.wrap)),
      }),
    ));
  }
  renderSciKeys();

  const numGrid = el("div", { class: "calc-num-grid" });
  const NUM_KEYS = [
    { html: "7", insert: "7" },
    { html: "8", insert: "8" },
    { html: "9", insert: "9" },
    { html: "÷", insert: " / ", cls: "op" },
    { html: "⌫", cls: "util", action: backspace },

    { html: "4", insert: "4" },
    { html: "5", insert: "5" },
    { html: "6", insert: "6" },
    { html: "×", insert: " * ", cls: "op" },
    { html: "AC", cls: "util danger", action: clearInput },

    { html: "1", insert: "1" },
    { html: "2", insert: "2" },
    { html: "3", insert: "3" },
    { html: "−", insert: " - ", cls: "op" },
    { html: ",", insert: ", ", cls: "util" },

    { html: "0", insert: "0" },
    { html: ".", insert: "." },
    { html: "×10<sup>x</sup>", insert: "e", cls: "util" },
    { html: "+", insert: " + ", cls: "op" },
    { html: "=", cls: "enter", action: submitExpression },
  ];

  for (const k of NUM_KEYS) {
    numGrid.append(el("button", {
      type: "button",
      class: `calc-key${k.cls ? " " + k.cls : ""}`,
      html: k.html,
      onmousedown: (e) => e.preventDefault(),
      onclick: () => (k.action ? k.action() : insertSnippet(k.insert)),
    }));
  }

  const calcPane = el("div", { class: "calc-pane" }, sciGrid, numGrid);

  // ----------------------------------------------------------- Tab: Math (Calculus & Stats)

  const calcOpSelect = el("select", { class: "calc-select", "aria-label": "Calculus operation" },
    el("option", { value: "deriv", text: "Derivative — d/dx" }),
    el("option", { value: "integrate", text: "Integral — ∫ f(x) dx" }),
    el("option", { value: "summation", text: "Summation — ∑ f(k)" }),
    el("option", { value: "product", text: "Product — ∏ f(k)" }),
    el("option", { value: "solve", text: "Solve — f(x) = 0" }),
  );
  const calcBodyInput = el("input", { type: "text", class: "calc-mini-input", placeholder: "e.g. x^2 * sin(x)", autocomplete: "off" });
  const calcVarInput = el("input", { type: "text", class: "calc-mini-input", value: "x", placeholder: "x", autocomplete: "off" });
  const calcFromInput = el("input", { type: "text", class: "calc-mini-input", value: "0", placeholder: "0", autocomplete: "off" });
  const calcToInput = el("input", { type: "text", class: "calc-mini-input", value: "pi", placeholder: "pi", autocomplete: "off" });
  const calcToWrap = el("label", { class: "calc-field" }, el("span", { text: "To" }), calcToInput);
  const calcFromLabel = el("span", { text: "At" });
  const calcBoundsRow = el("div", { class: "calc-form-grid bounds-2" },
    el("label", { class: "calc-field" }, calcFromLabel, calcFromInput),
    calcToWrap,
  );

  function syncCalculusFields() {
    const op = calcOpSelect.value;
    const hasRange = op === "integrate" || op === "summation" || op === "product";
    calcToWrap.hidden = !hasRange;
    calcBoundsRow.className = hasRange ? "calc-form-grid bounds-2" : "calc-form-grid bounds-1";
    calcFromLabel.textContent = op === "deriv" ? "At point" : op === "solve" ? "Initial guess" : "From";
    if (op === "summation" || op === "product") {
      if (calcVarInput.value === "x") calcVarInput.value = "k";
      if (calcFromInput.value === "0") calcFromInput.value = "1";
      if (calcToInput.value === "pi") calcToInput.value = "10";
    } else {
      if (calcVarInput.value === "k") calcVarInput.value = "x";
    }
  }
  calcOpSelect.addEventListener("change", syncCalculusFields);
  syncCalculusFields();

  function buildCalculusCode() {
    const op = calcOpSelect.value;
    const body = normalizeInput(calcBodyInput.value.trim() || "x^2");
    const v = calcVarInput.value.trim() || "x";
    const a = normalizeInput(calcFromInput.value.trim() || "0");
    const b = normalizeInput(calcToInput.value.trim() || "1");
    if (op === "deriv") return `deriv(lambda ${v}: ${body}, ${a})`;
    if (op === "solve") return `solve(lambda ${v}: ${body}, ${a})`;
    return `${op}(lambda ${v}: ${body}, ${a}, ${b})`;
  }

  const calculusBuilder = el("div", { class: "calc-card" },
    el("div", { class: "calc-card-title", text: "Calculus & Solver Builder" }),
    el("label", { class: "calc-field" }, el("span", { text: "Operation" }), calcOpSelect),
    el("div", { class: "calc-form-grid expr-var" },
      el("label", { class: "calc-field" }, el("span", { text: "Expression" }), calcBodyInput),
      el("label", { class: "calc-field" }, el("span", { text: "Var" }), calcVarInput),
    ),
    calcBoundsRow,
    el("div", { class: "calc-form-grid actions-2" },
      el("button", {
        type: "button",
        class: "calc-mini-btn",
        text: "Copy to input",
        onclick: () => {
          exprInput.value = buildCalculusCode();
          updatePreview();
          exprInput.focus();
        },
      }),
      el("button", {
        type: "button",
        class: "calc-mini-btn primary",
        text: "Add to page",
        onclick: () => {
          const code = buildCalculusCode();
          commitExpression(code);
          calcBodyInput.value = "";
        },
      }),
    ),
  );

  const MATH_TEMPLATES = [
    { html: "d/dx", insert: "deriv(lambda x: , 1)", back: 4 },
    { html: "∫", insert: "integrate(lambda x: , 0, pi)", back: 8 },
    { html: "∑", insert: "summation(lambda k: , 1, 10)", back: 8 },
    { html: "∏", insert: "product(lambda k: , 1, 5)", back: 7 },
    { html: "solve", insert: "solve(lambda x: , 0)", back: 4 },
    { html: "mean", insert: "mean([])", back: 2 },
    { html: "median", insert: "median([])", back: 2 },
    { html: "stdev", insert: "stdev([])", back: 2 },
    { html: "var", insert: "variance([])", back: 2 },
    { html: "sum", insert: "sum([])", back: 2 },
    { html: "min", insert: "min([])", back: 2 },
    { html: "max", insert: "max([])", back: 2 },
    { html: "gcd", insert: "gcd(, )", back: 3 },
    { html: "lcm", insert: "lcm(, )", back: 3 },
    { html: "log<sub>b</sub>", insert: "log(, 10)", back: 5 },
    { html: "[list]", insert: "[]", back: 1 },
  ];

  const mathTemplatesGrid = el("div", { class: "calc-template-grid" },
    ...MATH_TEMPLATES.map((t) => el("button", {
      type: "button",
      class: "calc-key sci",
      html: t.html,
      onmousedown: (e) => e.preventDefault(),
      onclick: () => insertSnippet(t.insert, t.back ?? 0),
    })),
  );

  const mathPane = el("div", { class: "calc-pane", hidden: true }, calculusBuilder, mathTemplatesGrid);

  // ----------------------------------------------------------- Tab: Var / Plot

  const scopeChipsBox = el("div", { class: "calc-scope-box" });

  // Interactive Control builder (slider / number)
  const ctrlName = el("input", { type: "text", class: "calc-mini-input", value: "a", placeholder: "r", autocomplete: "off" });
  const ctrlKind = el("select", { class: "calc-select", "aria-label": "Control type" },
    el("option", { value: "slider", text: "Slider" }),
    el("option", { value: "number", text: "Number" }),
  );
  const ctrlMin = el("input", { type: "number", step: "any", class: "calc-mini-input", value: "0" });
  const ctrlMax = el("input", { type: "number", step: "any", class: "calc-mini-input", value: "10" });
  const ctrlStep = el("input", { type: "number", step: "any", min: "0", class: "calc-mini-input", placeholder: "auto" });
  const ctrlVal = el("input", { type: "number", step: "any", class: "calc-mini-input", value: "5" });
  const ctrlRangeRow = el("div", { class: "calc-form-grid bounds-3" },
    el("label", { class: "calc-field" }, el("span", { text: "Min" }), ctrlMin),
    el("label", { class: "calc-field" }, el("span", { text: "Max" }), ctrlMax),
    el("label", { class: "calc-field" }, el("span", { text: "Step" }), ctrlStep),
  );

  ctrlKind.addEventListener("change", () => {
    ctrlRangeRow.hidden = ctrlKind.value !== "slider";
  });

  const controlCard = el("div", { class: "calc-card" },
    el("div", { class: "calc-card-title", text: "Interactive Variable Control" }),
    el("div", { class: "calc-form-grid ctrl-top" },
      el("label", { class: "calc-field" }, el("span", { text: "Name" }), ctrlName),
      el("label", { class: "calc-field" }, el("span", { text: "Type" }), ctrlKind),
      el("label", { class: "calc-field" }, el("span", { text: "Value" }), ctrlVal),
    ),
    ctrlRangeRow,
    el("button", {
      type: "button",
      class: "calc-mini-btn primary full",
      text: "Insert Control",
      onclick: () => {
        const name = (ctrlName.value.trim() || "x").replace(/[^A-Za-z0-9_]/g, "");
        if (!name || /^\d/.test(name)) return;
        const v = ctrlVal.value === "" ? "0" : ctrlVal.value;
        const stepRaw = ctrlStep.value.trim();
        const stepNum = stepRaw !== "" ? Number(stepRaw) : NaN;
        const stepArg = Number.isFinite(stepNum) && stepNum > 0 ? `, ${stepRaw}` : "";
        const code = ctrlKind.value === "slider"
          ? `${name} = slider(${ctrlMin.value || 0}, ${ctrlMax.value || 10}, ${v}${stepArg})`
          : `${name} = number(${v})`;
        commitExpression(code);
      },
    }),
  );

  // Graph Plotter builder
  const plotExpr = el("input", { type: "text", class: "calc-mini-input", placeholder: "f or sin(x) * exp(-0.1*x)", autocomplete: "off" });
  const plotMin = el("input", { type: "text", class: "calc-mini-input", value: "-10" });
  const plotMax = el("input", { type: "text", class: "calc-mini-input", value: "10" });
  const plotTitle = el("input", { type: "text", class: "calc-mini-input", placeholder: "Optional title", autocomplete: "off" });

  const plotCard = el("div", { class: "calc-card" },
    el("div", { class: "calc-card-title", text: "Plot Function on Paper" }),
    el("label", { class: "calc-field" }, el("span", { text: "Expression or function name" }), plotExpr),
    el("div", { class: "calc-form-grid plot-meta" },
      el("label", { class: "calc-field" }, el("span", { text: "x min" }), plotMin),
      el("label", { class: "calc-field" }, el("span", { text: "x max" }), plotMax),
      el("label", { class: "calc-field" }, el("span", { text: "Title" }), plotTitle),
    ),
    el("button", {
      type: "button",
      class: "calc-mini-btn primary full",
      text: "Plot on Page",
      onclick: () => {
        const raw = plotExpr.value.trim() || "sin(x)";
        const x0 = normalizeInput(plotMin.value.trim() || "-10");
        const x1 = normalizeInput(plotMax.value.trim() || "10");
        const title = plotTitle.value.trim();
        const isFnName = /^[A-Za-z_]\w*$/.test(raw) && (
          scope?.funcs?.some((f) => f.name === raw) ||
          parseMathBlocks(host.getMarkdown()).some((b) => new RegExp(`^\\s*(?:${raw}\\s*=\\s*lambda\\b|def\\s+${raw}\\s*\\()`, "m").test(b.source))
        );
        const fnCode = isFnName ? raw : `lambda x: ${normalizeInput(raw)}`;
        const titleArg = title ? `, title=${JSON.stringify(title)}` : "";
        commitExpression(`plot_fn(${fnCode}, ${x0}, ${x1}${titleArg})`);
      },
    }),
  );

  const varsPane = el("div", { class: "calc-pane", hidden: true }, scopeChipsBox, controlCard, plotCard);

  // ----------------------------------------------------------- Tab: Entries

  const entriesCountLabel = el("span", { class: "calc-card-title", text: "Calculations" });
  const entriesClearCalcsBtn = el("button", {
    type: "button",
    class: "calc-entry-btn",
    text: "Clear calcs",
    title: "Remove all calculator blocks from the page",
    onclick: clearCalculations,
  });
  const entriesClearPageBtn = el("button", {
    type: "button",
    class: "calc-entry-btn danger-text",
    text: "Clear page",
    title: "Clear the entire page to blank",
    onclick: clearEntirePage,
  });
  const entriesBar = el("div", { class: "calc-entries-bar" },
    entriesCountLabel,
    el("div", { class: "calc-entry-actions" }, entriesClearCalcsBtn, entriesClearPageBtn),
  );
  const entriesList = el("div", { class: "calc-entries" });
  const entriesPane = el("div", { class: "calc-pane", hidden: true }, entriesBar, entriesList);

  const panes = { calc: calcPane, math: mathPane, vars: varsPane, entries: entriesPane };

  function setTab(id) {
    activeTab = id;
    for (const [k, btn] of Object.entries(tabButtons)) btn.setAttribute("aria-selected", String(k === id));
    for (const [k, pane] of Object.entries(panes)) pane.hidden = k !== id;
    if (id === "entries") refreshEntries();
    if (id === "vars") renderScope();
  }

  // Assemble panel
  container.append(
    collapseBtn,
    headerBar,
    notePopover,
    clearPopover,
    displayWell,
    inputRow,
    quickChips,
    calcPane,
    mathPane,
    varsPane,
    entriesPane,
  );

  // ------------------------------------------------------------ Editing / Insertion

  function insertSnippet(snippet, back = 0, wrapPair = null) {
    const start = exprInput.selectionStart ?? exprInput.value.length;
    const end = exprInput.selectionEnd ?? exprInput.value.length;
    const val = exprInput.value;
    let next, caret;
    if (wrapPair && start !== end) {
      const selected = val.slice(start, end);
      next = val.slice(0, start) + wrapPair[0] + selected + wrapPair[1] + val.slice(end);
      caret = start + wrapPair[0].length + selected.length + wrapPair[1].length;
    } else {
      next = val.slice(0, start) + snippet + val.slice(end);
      caret = start + snippet.length - back;
    }
    exprInput.value = next;
    exprInput.focus();
    exprInput.setSelectionRange(caret, caret);
    updatePreview();
  }

  function backspace() {
    const start = exprInput.selectionStart ?? exprInput.value.length;
    const end = exprInput.selectionEnd ?? exprInput.value.length;
    const val = exprInput.value;
    if (start !== end) {
      exprInput.value = val.slice(0, start) + val.slice(end);
      exprInput.setSelectionRange(start, start);
    } else if (start > 0) {
      exprInput.value = val.slice(0, start - 1) + val.slice(start);
      exprInput.setSelectionRange(start - 1, start - 1);
    }
    exprInput.focus();
    updatePreview();
  }

  function clearInput() {
    exprInput.value = "";
    editingIndex = null;
    syncEditBanner();
    exprInput.focus();
    updatePreview();
  }

  function syncEditBanner() {
    const isEditing = editingIndex !== null;
    editBanner.hidden = !isEditing;
    if (isEditing) editLabel.textContent = `Editing entry #${editingIndex + 1}`;
    commitBtn.textContent = isEditing ? "Save" : "=";
    commitBtn.title = isEditing ? "Save changes to this entry (Enter)" : "Add calculation to page (Enter)";
  }

  function commitMarkdown(nextMarkdown, opts = {}) {
    const before = host.getMarkdown();
    if (nextMarkdown === before) return;
    undoStack.push(before);
    if (undoStack.length > 40) undoStack.shift();
    undoBtn.disabled = false;
    host.setMarkdown(nextMarkdown, opts);
    refreshEntries();
  }

  function commitExpression(code) {
    const clean = code.trim();
    if (!clean) return;
    const md = host.getMarkdown();
    const isAppending = editingIndex === null;
    const next = isAppending
      ? appendMathBlock(md, clean)
      : replaceMathBlock(md, editingIndex, clean);
    editingIndex = null;
    syncEditBanner();
    commitMarkdown(next, { scrollToBottom: isAppending });
  }

  function submitExpression() {
    const raw = exprInput.value.trim();
    if (!raw) return;
    const normalized = normalizeInput(raw);
    inputHistory.push(raw);
    if (inputHistory.length > 50) inputHistory.shift();
    historyCursor = -1;
    exprInput.value = "";
    commitExpression(normalized);
    updatePreview();
    exprInput.focus();
  }

  // ------------------------------------------------------ Live Preview

  function updatePreview() {
    const raw = exprInput.value.trim();
    if (!raw) {
      mathPreview.dataset.tex = "";
      mathPreview.innerHTML = '<span class="calc-placeholder">Formula preview appears here</span>';
      resultPreview.textContent = scope?.ans ? `Ans = ${scope.ans}` : "";
      resultPreview.className = "calc-result-preview muted";
      clearTimeout(previewTimer);
      return;
    }
    const py = normalizeInput(raw);
    const tex = pythonToLatex(py);
    if (tex) {
      mathPreview.dataset.tex = tex;
      renderTex(mathPreview, tex, false);
    } else {
      mathPreview.dataset.tex = "";
      mathPreview.textContent = raw;
    }
    schedulePreview(py);
  }

  function schedulePreview(pyArg) {
    clearTimeout(previewTimer);
    const raw = exprInput.value.trim();
    if (!raw) return;
    const py = pyArg ?? normalizeInput(raw);
    const seq = ++previewSeq;
    previewTimer = setTimeout(async () => {
      try {
        const prog = host.getProgram();
        const { run } = await getRunner();
        const answer = await run({
          cells: prog.cells,
          math: prog.math,
          values: prog.values,
          exprs: [],
          preview: py,
          angleMode,
        });
        if (seq !== previewSeq) return;
        const p = answer.preview;
        if (!p || p.empty) {
          resultPreview.textContent = "";
          return;
        }
        if (p.error) {
          resultPreview.textContent = p.error;
          resultPreview.className = "calc-result-preview err";
        } else if (p.valueLatex) {
          resultPreview.className = "calc-result-preview";
          resultPreview.dataset.tex = `= ${p.valueLatex}`;
          renderTex(resultPreview, `= ${p.valueLatex}`, false);
        } else if (p.kind === "func") {
          resultPreview.textContent = "function definition";
          resultPreview.className = "calc-result-preview muted";
        } else if (p.kind === "control") {
          resultPreview.textContent = "interactive control";
          resultPreview.className = "calc-result-preview muted";
        } else {
          resultPreview.textContent = "press Enter to run";
          resultPreview.className = "calc-result-preview muted";
        }
      } catch {
        if (seq === previewSeq) {
          resultPreview.textContent = "";
        }
      }
    }, 110);
  }

  // --------------------------------------------------- Scope & Entries

  function renderScope() {
    const vars = scope?.vars ?? [];
    const funcs = scope?.funcs ?? [];

    // Update quick chips bar above keypad
    const chips = [];
    for (const v of vars) {
      chips.push(el("button", {
        type: "button",
        class: "calc-chip",
        title: `${v.name} = ${v.value} (click to insert)`,
        onmousedown: (e) => e.preventDefault(),
        onclick: () => insertSnippet(v.name),
      }, el("strong", { text: v.name }), el("span", { text: `= ${v.value}` })));
    }
    for (const f of funcs) {
      chips.push(el("button", {
        type: "button",
        class: "calc-chip fn",
        title: `Function ${f.name}(${f.params.join(", ")}) (click to insert)`,
        onmousedown: (e) => e.preventDefault(),
        onclick: () => insertSnippet(`${f.name}(`),
      }, el("strong", { text: `${f.name}(${f.params.join(", ")})` })));
    }
    quickChips.hidden = chips.length === 0;
    quickChips.replaceChildren(...chips);

    // Update Var / Plot tab scope summary
    if (vars.length === 0 && funcs.length === 0) {
      scopeChipsBox.replaceChildren(
        el("div", { class: "calc-empty-hint", text: "No variables or functions on this page yet. Assign one like x = 5 or f(x) = x^2, or insert a slider below." }),
      );
    } else {
      const box = el("div", { class: "calc-chip-wrap" });
      for (const v of vars) {
        box.append(el("button", {
          type: "button",
          class: "calc-chip",
          onclick: () => { setTab("calc"); insertSnippet(v.name); },
        }, el("strong", { text: v.name }), el("span", { text: `= ${v.value}` })));
      }
      for (const f of funcs) {
        box.append(el("button", {
          type: "button",
          class: "calc-chip fn",
          onclick: () => { plotExpr.value = f.name; },
          title: "Click to select for plotting",
        }, el("strong", { text: `${f.name}(${f.params.join(", ")})` })));
      }
      scopeChipsBox.replaceChildren(el("div", { class: "calc-card-title", text: "Defined on this page" }), box);
    }
  }

  function refreshEntries() {
    const blocks = parseMathBlocks(host.getMarkdown());
    const visible = blocks.filter((b) => b.source !== "deg()" && b.source !== "rad()");
    entriesBadge.hidden = visible.length === 0;
    entriesBadge.textContent = String(visible.length);
    entriesCountLabel.textContent = visible.length === 1 ? "1 calculation" : `${visible.length} calculations`;
    syncClearButtons();

    if (visible.length === 0) {
      entriesList.replaceChildren(
        el("div", { class: "calc-empty-hint", text: "Calculations you add will appear here so you can edit, reuse, or remove them." }),
      );
      return;
    }

    entriesList.replaceChildren(...blocks.map((block) => {
      if (block.source === "deg()" || block.source === "rad()") return null;
      const preview = el("div", { class: "calc-entry-math" });
      const firstLine = block.source.split("\n")[0];
      const tex = pythonToLatex(firstLine);
      if (tex) {
        preview.dataset.tex = tex;
        renderTex(preview, tex, false);
      } else {
        preview.textContent = block.source;
      }

      const row = el("div", { class: `calc-entry${editingIndex === block.index ? " active" : ""}` },
        el("div", { class: "calc-entry-body" },
          preview,
          el("code", { class: "calc-entry-code", text: block.source }),
        ),
        el("div", { class: "calc-entry-actions" },
          el("button", {
            type: "button",
            class: "calc-entry-btn",
            text: "Use",
            title: "Copy expression into calculator input",
            onclick: () => {
              editingIndex = null;
              syncEditBanner();
              exprInput.value = block.source;
              updatePreview();
              setTab("calc");
              exprInput.focus();
            },
          }),
          el("button", {
            type: "button",
            class: "calc-entry-btn",
            text: "Edit",
            title: "Edit this block in place",
            onclick: () => {
              editingIndex = block.index;
              syncEditBanner();
              exprInput.value = block.source;
              updatePreview();
              setTab("calc");
              exprInput.focus();
            },
          }),
          el("button", {
            type: "button",
            class: "calc-entry-btn danger",
            text: "×",
            "aria-label": "Delete entry",
            title: "Remove this calculation from the page",
            onclick: () => {
              if (editingIndex === block.index) { editingIndex = null; syncEditBanner(); }
              else if (editingIndex !== null && editingIndex > block.index) editingIndex--;
              commitMarkdown(replaceMathBlock(host.getMarkdown(), block.index, ""));
            },
          }),
        ),
      );
      return row;
    }).filter(Boolean));
  }

  // Keep --calc-h synced with the bottom drawer height so the sheet scrolls cleanly above it
  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(() => {
      if (!container.hidden) {
        document.documentElement.style.setProperty("--calc-h", `${container.offsetHeight}px`);
      }
    }).observe(container);
  }

  // Initial state
  loadKatex().catch(() => {});
  updatePreview();
  refreshEntries();
  renderScope();

  return {
    open() {
      collapsed = false;
      container.classList.remove("collapsed");
      collapseBtn.setAttribute("aria-expanded", "true");
      closePopovers();
      this.sync();
      if (parseMathBlocks(host.getMarkdown()).length > 0) host.scrollToBottom();
      setTimeout(() => exprInput.focus(), 0);
    },
    sync() {
      const blocks = parseMathBlocks(host.getMarkdown());
      const first = blocks[0];
      if (first?.source === "deg()") angleMode = "deg";
      else if (scope?.angleMode) angleMode = scope.angleMode;
      else angleMode = "rad";
      angleBtn.textContent = angleMode.toUpperCase();
      angleBtn.setAttribute("aria-pressed", String(angleMode === "deg"));
      refreshEntries();
      renderScope();
      if (!exprInput.value.trim()) updatePreview();
    },
    setScope(nextScope) {
      scope = nextScope;
      if (scope?.angleMode) {
        angleMode = scope.angleMode;
        angleBtn.textContent = angleMode.toUpperCase();
        angleBtn.setAttribute("aria-pressed", String(angleMode === "deg"));
      }
      renderScope();
      if (!exprInput.value.trim()) updatePreview();
      else schedulePreview();
    },
    hasFocus() {
      return container.contains(document.activeElement);
    },
  };
}
