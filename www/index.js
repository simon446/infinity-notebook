import { layInSheets, backFromSheets } from './paper.mjs';
import initWasm, * as wasm from "./pkg/infinity_notebook.js";
import { createEditor } from "./editor.mjs";
import { qrCapacity, qrPieces, qrPng, qrSvg } from "./qr.mjs";

await initWasm();
wasm.init();

const pageNumberElement = document.getElementById('pagenum');
const previousButton = document.getElementById('previous');
const nextButton = document.getElementById('next');
const randomButton = document.getElementById('random');
const linkButton = document.getElementById('link');
const qrButton = document.getElementById('qr');
const noteImage = document.getElementById('note-image');
const sheet = document.getElementById('sheet');
const tools = document.getElementById('tools');
const note = document.getElementById('note');
const noteText = document.getElementById('note-text');
const noteProgress = document.getElementById('note-progress');
const noteAction = document.getElementById('note-action');
const editButton = document.getElementById('edit');
const calcButton = document.getElementById('calc');
const barCalcButton = document.getElementById('bar-calc');
const barEditButton = document.getElementById('bar-edit');
const calculatorElement = document.getElementById('calculator');
const findButton = document.getElementById('find');
const viewButton = document.getElementById('view');
const draftsButton = document.getElementById('drafts-button');
const draftsDialog = document.getElementById('drafts');
const draftList = document.getElementById('draft-list');
const visitedList = document.getElementById('visited-list');

// Without a keyboard there is no shortcut to mention.
const touch = window.matchMedia('(pointer: coarse)').matches;
const shortcut = /Mac|iPhone|iPad/.test(navigator.platform) ? "\u2318 + Enter" : "Ctrl + Enter";


// Pages are Markdown: rendered for reading, and edited as the text they are.
const FIRST_PAGE = wasm.first_page();

let pageNumber;          // the page being shown, as a decimal string
let pageContent = "";    // its Markdown as the page gives it back, once known
let written = "";        // the Markdown last put on the page
let searchMode = false;  // the page was edited and can be searched for
let busy = false;        // a page is being read or searched for
let editing = false;     // the page can be written on, and its tools are out
let calculating = false; // calculator mode: view mode with the calculator panel docked
let calculator;          // the mounted calculator UI, once opened
let calculatorLoading;
let latestScope = null;  // latest live MicroPython scope (variables, functions, ans, angleMode)
let getProgramState = () => ({ cells: [], math: [], values: [], scope: latestScope });
let redrawPaper = () => {};
let pendingScrollBottom = false;
let autoJob = {};        // background auto-find job while in Calculator Mode
let job = {};            // the work for the current page
let justFound;           // the page number a search just led to
let lostEnd = "";        // what that search could not fit on the page
const knownPages = new Map([["1", wasm.first_page()]]);

// What the sticky note says while the notebook is busy. Each list is cycled
// through so a long wait does not show the same line all the time.
const MESSAGES = {
    fetching: [
        "Hauling the notebook off the shelf. It is heavier than it looks",
        "Still carrying. Infinity weighs about 135 MB",
        "Almost at the desk",
    ],
    opening: ["Blowing the dust off the cover"],
    searching: [
        "Flipping through the pages",
        "Licking a finger, flipping faster",
        "Past the grocery lists",
        "Somewhere after the love letters",
        "It has to be in here somewhere",
        "Skipping a few trillion pages",
    ],
    closing: ["Getting warmer", "Nearly there", "Just a few more pages"],
};
const MESSAGE_SECONDS = 2.8;
let phase, phaseStart;

/** The current line for a phase of work, with trailing dots that grow. */
function message(name) {
    if (phase !== name) {
        phase = name;
        phaseStart = Date.now();
    }
    const seconds = (Date.now() - phaseStart) / 1000;
    const lines = MESSAGES[name];
    return lines[Math.floor(seconds / MESSAGE_SECONDS) % lines.length] + ".".repeat(1 + Math.floor(seconds * 2) % 3);
}

/**
 * Puts up the sticky note.
 * @param progress a fraction for a pencil line of that length, "scribble"
 *   for work of unknown length, or nothing for no pencil
 * @param action a button: { label, run }
 */
let noteTimer;
function showNote(text, { progress, action, seconds, image } = {}) {
    clearTimeout(noteTimer);
    noteText.textContent = text;
    noteImage.hidden = !image;
    if (image) noteImage.src = image;
    noteProgress.hidden = progress === undefined;
    noteProgress.classList.toggle('scribble', progress === "scribble");
    if (typeof progress === "number") noteProgress.style.setProperty('--progress', `${Math.round(100 * progress)}%`);
    noteAction.hidden = !action;
    if (action) {
        noteAction.textContent = action.label;
        noteAction.onclick = action.run;
    }
    note.hidden = false;
    if (seconds) noteTimer = setTimeout(hideNote, 1000 * seconds);
}

function hideNote() {
    clearTimeout(noteTimer);
    note.hidden = true;
    phase = undefined;
}

/** Reports work in progress; repeats itself so the wording keeps moving. */
let workTimer;
function showWork(describe) {
    clearInterval(workTimer);
    const update = () => {
        const { text, progress } = describe();
        showNote(text, { progress });
    };
    workTimer = setInterval(update, 400);
    update();
    return update;
}

function stopWork() {
    clearInterval(workTimer);
}

// The language model runs in a worker, which fetches it the first time a page
// needs it. See worker.mjs for the messages.
let worker;
let modelReady = false;
let fetched = 0;
let lastRequest = 0;
const requests = new Map();

function startWorker() {
    // WORKER_FILE is the worker's file name, filled in by build.js.
    worker = new Worker(new URL(WORKER_FILE, import.meta.url), { type: "module" });
    worker.onmessage = ({ data }) => {
        if (data.type === "fetched") {
            fetched = data.done / data.total;
            return;
        }
        const request = requests.get(data.id);
        if (!request) return;
        if (data.type === "started") {
            modelReady = true;
            request.onStart?.();
        } else if (data.type === "text") {
            request.onText?.(data.text);
        } else if (data.type === "progress") {
            request.onProgress?.(data.done, data.total);
        } else {
            requests.delete(data.id);
            if (data.type === "done") request.resolve(data.result);
            else request.reject(Object.assign(new Error(data.message), { fetchFailed: !!data.fetchFailed }));
        }
    };
    worker.onerror = (event) => {
        // The worker itself could not start: nothing it was asked will be answered.
        for (const request of requests.values()) {
            request.reject(Object.assign(new Error(event.message || "worker failed"), { fetchFailed: true }));
        }
        requests.clear();
        worker = undefined;
        fetched = 0;
    };
}

/**
 * Asks the worker to read or find a page. Aborting `forJob` gives up on it.
 * @param handlers onStart, onText and onProgress callbacks
 */
function ask(message, handlers, forJob) {
    if (!worker) startWorker();
    const id = ++lastRequest;
    forJob.cancel = () => worker?.postMessage({ type: "abort", id });
    return new Promise((resolve, reject) => {
        requests.set(id, { ...handlers, resolve, reject });
        worker.postMessage({ ...message, id });
    }).catch((error) => {
        if (error.fetchFailed) fetched = 0;
        throw error;
    });
}

function describeFetching() {
    return fetched < 1
        ? { text: message("fetching"), progress: fetched }
        : { text: message("opening"), progress: "scribble" };
}

function pageName(number) {
    return wasm.get_pagename(number).trim();
}

function showPageName() {
    pageNumberElement.value = "Page " + pageName(pageNumber);
    previousButton.disabled = pageNumber === "1";
}

const content = document.getElementById('content');
// (with ?old in the address the page is read as it was before the notebook's own paper: see the end of this file)
const OLD = new URLSearchParams(location.search).has('old');
if (!OLD) document.documentElement.classList.add('papered');
const editor = createEditor(document.getElementById('source'), content, {
    onEdit: edited,
    onSubmit: () => search(),
    onState: showFormatting,
});

/**
 * Sets every kind of writing exactly on the rules.
 *
 * A rule is the last pixel row of each line. For each kind of writing this
 * measures where a line's baseline falls and how far below the baseline its
 * letters reach once drawn (bold reaches a little further, small type less),
 * then shifts that kind so its ink ends on the row above a rule. All of it
 * is in device pixels, so it holds on any screen.
 */
function setWritingOnRules() {
    const ratio = window.devicePixelRatio || 1;
    const line = parseFloat(getComputedStyle(content).lineHeight);
    // Measured on a hidden twin of the page, so the editor never sees it.
    const twin = document.createElement('div');
    twin.className = content.className;
    // (shown for the measuring even while the page itself is put away for editing)
    twin.style.cssText = 'display:block;position:absolute;visibility:hidden;top:0;left:0;padding:0;min-height:0';
    sheet.append(twin);

    const measure = (tag, inner = "") => {
        const probe = document.createElement(tag);
        probe.style.cssText = 'position:absolute;visibility:hidden;top:0;left:0;white-space:nowrap;margin:0;padding:0';
        probe.innerHTML = `${inner}Hnmhi<span style="display:inline-block;width:0;height:0"></span>`;
        twin.append(probe);
        const writing = probe.querySelector('strong, code') ?? probe;
        const style = getComputedStyle(writing);
        const baseline = probe.querySelector('span').getBoundingClientRect().top - probe.getBoundingClientRect().top;
        const lines = Math.round(parseFloat(getComputedStyle(probe).lineHeight) / line);
        const font = `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
        const size = parseFloat(style.fontSize);
        probe.remove();
        return { baseline, lines, sink: inkBelowBaseline(font, size, ratio) };
    };

    const text = measure('p');
    // The device row a line's baseline has to be on for its ink to end just
    // above the rule, as a distance from the top of the line.
    const baselineRow = (kind) => (kind.lines * line - 1) - kind.sink / ratio;
    const shiftText = baselineRow(text) - text.baseline;
    sheet.style.setProperty('--shift-text', `${shiftText}px`);
    for (const [name, tag, inner] of [['h1', 'h1'], ['h2', 'h2'], ['h3', 'h3'], ['h4', 'h4'], ['pre', 'pre']]) {
        const kind = measure(tag, inner);
        sheet.style.setProperty(`--shift-${name}`, `${baselineRow(kind) - kind.baseline - shiftText}px`);
    }
    // Inline styles share the line's baseline and only differ in how far they reach.
    for (const [name, inner] of [['strong', '<strong>'], ['code', '<code>']]) {
        const kind = measure('p', inner);
        sheet.style.setProperty(`--shift-${name}`, `${(text.sink - kind.sink) / ratio}px`);
    }
    twin.remove();
}

/**
 * How many device pixel rows the letters of a font reach below its baseline
 * (negative if they stop short of it), found by drawing them.
 */
function inkBelowBaseline(font, size, ratio) {
    const canvas = document.createElement('canvas');
    const baseline = Math.ceil(size * 1.5 * ratio);
    canvas.width = Math.ceil(size * 5 * ratio);
    canvas.height = baseline + Math.ceil(size * ratio);
    const context = canvas.getContext('2d', { willReadFrequently: true });
    context.scale(ratio, ratio);
    context.font = font;
    context.textBaseline = 'alphabetic';
    context.fillText('Hnmhi', 2, baseline / ratio);
    const { data, width, height } = context.getImageData(0, 0, canvas.width, canvas.height);
    // The lowest inked row of every column; letters stand on the baseline
    // with their stems, so most columns that reach low end at the same row.
    const bottoms = [];
    for (let x = 0; x < width; x++) {
        for (let y = height - 1; y >= 0; y--) {
            if (data[4 * (y * width + x) + 3] > 127) {
                bottoms.push(y);
                break;
            }
        }
    }
    if (bottoms.length === 0) return 0;
    bottoms.sort((a, b) => a - b);
    return bottoms[Math.floor(bottoms.length * 0.8)] + 1 - baseline;
}

/** Puts Markdown on the page. */
function write(markdown, growing = false) {
    written = markdown;
    editor.setMarkdown(markdown, growing);
}

/** Lights up the formatting buttons that apply at the cursor. */
function showFormatting() {
    for (const button of tools.querySelectorAll('button[data-format]')) {
        button.setAttribute('aria-pressed', editor.active(button.dataset.format));
    }
}

// A page holds what fits in a link that can be posted: the short link to it
// (see shortLink) may be this long. 2000 characters is what a chat message
// commonly allows (Discord's limit), and far below what browsers accept in an
// address. Such a link also fits in a QR code, with room to spare.
const MAX_LINK_LENGTH = 2000;
// Longer than this cannot fit however predictable the text; not worth trying.
const MAX_PAGE_LENGTH = 12000;

/** The largest page number, in bits, whose short link is short enough (and fits in a QR code). */
function maxPageBits() {
    const base = window.location.href.split('#')[0];
    // (a character of a short link carries six bits)
    return Math.min(6 * (MAX_LINK_LENGTH - base.length - 1), qrCapacity(base));
}

/**
 * Says that the end of what was written did not fit on the page, and offers
 * it back. `rest` is the Markdown that was left off.
 */
function showFellOff(rest) {
    showNote("I ran out of page! The end of what you wrote fell off the bottom. A page only holds what fits in its link.", {
        action: {
            label: "Copy what fell off",
            run: async () => {
                const copied = await copy(rest);
                showNote(copied ? "The rest is on your clipboard. Try the next page." : "I could not reach the clipboard, sorry.", { seconds: 5 });
            },
        },
    });
}

// A short link writes the page number in base 64 with the URL-safe alphabet:
// six bits a character, where decimal digits carry a little over three.
const SHORT_DIGITS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

function shortCode(number) {
    let code = "";
    for (let rest = BigInt(number); rest > 0n; rest >>= 6n) code = SHORT_DIGITS[Number(rest & 63n)] + code;
    return code;
}

function shortFragment(number) {
    const code = shortCode(number);
    // A code that reads as "p" and digits would be taken for the older form
    // of link to another page, so such a page keeps its long address.
    return /^p\d+$/.test(code) ? 'page=' + number : code;
}

/** The address of a page, as short as it can be written. */
function shortLink(number) {
    return window.location.href.split('#')[0] + '#' + shortFragment(number);
}

/** Updates the browser URL in place: ?calc#<b64> in Calculator Mode, #page=<decimal> otherwise. */
function syncUrl(number = pageNumber) {
    if (!number) return;
    const params = new URLSearchParams(window.location.search);
    if (calculating) params.set('calc', '');
    else params.delete('calc');
    const query = [...params.entries()]
        .map(([k, v]) => (v === '' ? encodeURIComponent(k) : `${encodeURIComponent(k)}=${encodeURIComponent(v)}`))
        .join('&');
    const search = query ? `?${query}` : '';
    const hash = calculating ? `#${shortFragment(number)}` : `#page=${number}`;
    const target = `${window.location.pathname}${search}${hash}`;
    if (`${window.location.pathname}${window.location.search}${window.location.hash}` !== target) {
        history.replaceState(null, "", target);
    }
}

// Pages live in the URL as #page=<page number>. A short link (#<code>) and
// the older #p<page number> lead to the same pages.
function pageNumberFromHash() {
    const hash = window.location.hash;
    // (#page=123, its older form #p123, and #.123, which is what a QR code holds)
    const decimal = /^#(?:p(?:age=)?|\.)(\d+)$/.exec(hash);
    let number;
    if (decimal) {
        number = BigInt(decimal[1]);
    } else if (/^#[A-Za-z0-9_-]+$/.test(hash)) {
        number = 0n;
        for (const digit of hash.slice(1)) number = number * 64n + BigInt(SHORT_DIGITS.indexOf(digit));
    } else {
        return undefined;
    }
    return number === 0n ? undefined : number.toString();
}

function jumpTo(number) {
    // Compare with the URL, not `pageNumber`, which lags behind it for a
    // moment after every jump.
    if (number === pageNumberFromHash()) const START_CALC = new URLSearchParams(location.search).has('calc');
if (START_CALC) calculating = true;
showPage();
if (START_CALC) setCalculating(true);
    else window.location.hash = 'page=' + number;
}

/**
 * A page is for reading until the pencil or calculator is pressed.
 * - Edit mode shows Markdown source and formatting tools.
 * - Calculator mode keeps the rendered view visible and docks the calculator UI.
 */
function setEditing(value) {
    editing = value;
    if (editing && calculating) setCalculating(false);
    document.body.classList.toggle('editing', editing);
    syncEditable();
    if (editing) {
        editor.focus();
        return;
    }
    editor.render();
    redrawPaper();
    if (!busy && !calculating) hideNote();
}

function scrollPageToBottom() {
    requestAnimationFrame(() => {
        const target = Math.max(0, document.documentElement.scrollHeight - window.innerHeight);
        window.scrollTo({ top: target, behavior: 'smooth' });
    });
}

function cancelAutoFind() {
    if (autoJob.active) {
        autoJob.aborted = true;
        autoJob.cancel?.();
        autoJob = {};
        if (!busy) {
            stopWork();
            if (noteAction.hidden) hideNote();
        }
    }
}

/**
 * Finds the page for the current Markdown in the background while in
 * Calculator Mode, without blocking further calculations or losing focus.
 */
async function autoFind() {
    cancelAutoFind();
    if (!calculating || busy || !searchMode) return;
    const snapshot = editor.getMarkdown();
    const text = snapshot.slice(0, MAX_PAGE_LENGTH);
    let fellOff = snapshot.slice(MAX_PAGE_LENGTH);
    const thisAuto = autoJob = { active: true, aborted: false };
    let done = 0, total = 0;
    let noteDelay;
    const showProgress = () => showWork(() => {
        if (total === 0) return describeFetching();
        const progress = done / total;
        return { text: message(progress < 0.7 ? "searching" : "closing"), progress };
    });
    if (!modelReady) showProgress();
    else noteDelay = setTimeout(() => { if (thisAuto.active && !thisAuto.aborted) showProgress(); }, 1200);
    try {
        let number = "1";
        let finalText = FIRST_PAGE;
        if (text !== FIRST_PAGE) {
            const found = await ask({ type: "encode", text, maxBits: maxPageBits() }, {
                onProgress(tokensDone, tokens) {
                    done = tokensDone;
                    total = Math.max(tokens, 1);
                },
            }, thisAuto);
            number = found.number;
            finalText = found.text;
            fellOff = found.rest + fellOff;
        }
        clearTimeout(noteDelay);
        if (thisAuto.aborted || editor.getMarkdown() !== snapshot) return;
        thisAuto.active = false;
        stopWork();
        knownPages.set(number, finalText);
        pageNumber = number;
        pageContent = finalText;
        if (finalText !== snapshot) {
            write(finalText);
            editor.render();
            redrawPaper();
        }
        searchMode = false;
        showFind();
        showPageName();
        if (fellOff === "") {
            forgetDraft(draftId);
            hideNote();
        } else {
            showFellOff(fellOff);
        }
        syncUrl(number);
        rememberVisit(number, finalText);
    } catch (error) {
        clearTimeout(noteDelay);
        if (thisAuto.aborted) return;
        thisAuto.active = false;
        console.error(error);
        stopWork();
        showNote(
            error.fetchFailed
                ? "The notebook slipped on the way to the desk. Shall I pick it up again?"
                : "Could not find this page right now. Try again?",
            { action: { label: "Try again", run: autoFind } }
        );
    }
}

async function ensureCalculator() {
    if (calculator) return calculator;
    calculatorLoading ??= import('./calculator.mjs').then(({ createCalculator }) => {
        calculator = createCalculator(calculatorElement, {
            getMarkdown: () => editor.getMarkdown(),
            setMarkdown: (markdown, opts = {}) => {
                if (busy) return;
                if (opts.scrollToBottom) pendingScrollBottom = true;
                write(markdown);
                edited();
                editor.render();
                if (OLD && pendingScrollBottom) {
                    pendingScrollBottom = false;
                    setTimeout(scrollPageToBottom, 180);
                }
                redrawPaper();
                autoFind();
            },
            getProgram: () => getProgramState(),
            scrollToBottom: scrollPageToBottom,
            onClose: () => setCalculating(false),
        });
        if (latestScope) calculator.setScope(latestScope);
        return calculator;
    });
    return calculatorLoading;
}

async function setCalculating(value) {
    calculating = value;
    if (!calculating) cancelAutoFind();
    if (calculating && editing) {
        editing = false;
        document.body.classList.remove('editing');
        syncEditable();
    }
    document.body.classList.toggle('calculating', calculating);
    calcButton.setAttribute('aria-pressed', String(calculating));
    calcButton.title = calculating ? 'Close calculator mode' : 'Open calculator mode';
    calculatorElement.hidden = !calculating;
    syncUrl();
    editor.render();
    redrawPaper();
    if (calculating) {
        const calc = await ensureCalculator();
        if (!calculating) return;
        calc.open();
        redrawPaper();
        if (searchMode) autoFind();
    } else if (!busy && !editing) {
        hideNote();
    }
}

function setBusy(value) {
    busy = value;
    syncEditable();
}

function syncEditable() {
    editor.setEditable(editing && !busy);
}

/** "Find page" is there when the page has been changed, and so is a mark on the pencil. */
function showFind() {
    findButton.hidden = !searchMode;
    findButton.title = touch ? "" : `Find the page this is written on (${shortcut})`;
    document.body.classList.toggle('unsaved', searchMode);
}

const favicon = document.getElementById('favicon');
const NOTEBOOK_ICON = new URL('./favicon.ico', document.baseURI).href;
// An emoji, with what may be joined to it: a skin tone, another emoji, a flag's second letter.
const EMOJI = /^(?:\p{Extended_Pictographic}(?:\uFE0F|\u200D\p{Extended_Pictographic}|[\u{1F3FB}-\u{1F3FF}])*|[\u{1F1E6}-\u{1F1FF}]{2})/u;
const emojiIcons = new Map();
// The notebook's own emoji, where the browser can draw that kind of font (index.html).
const OWN_EMOJI = ['COLRv1', 'sbix'].some((kind) => window.CSS?.supports?.(`font-tech(color-${kind})`));
let iconWanted; // the emoji the tab's icon is to be, if any

/** An emoji as a picture for the tab. */
function emojiIcon(emoji) {
    if (!emojiIcons.has(emoji)) {
        // Drawn with room to spare, then cut out by where its ink is: fonts
        // differ in where they say an emoji is.
        const [size, room] = [64, 160];
        const sketch = document.createElement('canvas');
        sketch.width = sketch.height = room;
        const pen = sketch.getContext('2d', { willReadFrequently: true });
        pen.font = `${size}px ${OWN_EMOJI ? '"Noto Color Emoji", ' : ''}"Apple Color Emoji", "Segoe UI Emoji", sans-serif`;
        pen.textAlign = 'center';
        pen.textBaseline = 'middle';
        pen.fillText(emoji, room / 2, room / 2);
        const { data } = pen.getImageData(0, 0, room, room);
        let [left, top, right, bottom] = [room, room, -1, -1];
        for (let y = 0; y < room; y++) {
            for (let x = 0; x < room; x++) {
                if (data[4 * (y * room + x) + 3] < 16) continue;
                [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
            }
        }
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = size;
        if (right >= left) {
            const [width, height] = [right - left + 1, bottom - top + 1];
            const scale = (size - 2) / Math.max(width, height);
            canvas.getContext('2d').drawImage(sketch, left, top, width, height,
                (size - width * scale) / 2, (size - height * scale) / 2, width * scale, height * scale);
        }
        emojiIcons.set(emoji, canvas.toDataURL('image/png'));
    }
    return emojiIcons.get(emoji);
}

function showIcon(href) {
    if (favicon.href !== href) favicon.href = href;
}

/**
 * The tab is named after the page's first large heading. An emoji that the
 * heading starts with becomes the tab's icon, in place of the notebook, and
 * is left out of the name.
 */
function showTitle(markdown) {
    const title = editor.title(markdown) ?? "";
    const emoji = EMOJI.exec(title)?.[0];
    window.document.title = (emoji ? title.slice(emoji.length).trim() : title) || "Notes";
    iconWanted = emoji;
    if (!emoji) {
        showIcon(NOTEBOOK_ICON);
        return;
    }
    // Drawn once the notebook's own emoji are there (or cannot be had).
    const draw = () => { if (iconWanted === emoji) showIcon(emojiIcon(emoji)); };
    ((OWN_EMOJI && document.fonts?.load('54px "Noto Color Emoji"', emoji)) || Promise.resolve()).then(draw, draw);
}

async function showPage() {
    let number = pageNumberFromHash();
    if (number === undefined) number = "1";
    syncUrl(number);

    cancelAutoFind();
    job.aborted = true;
    job.cancel?.();
    const thisJob = job = {};
    stopWork();
    clearTimeout(visitTimer);
    // Leaving a page with a draft on it: the draft is kept, to come back to.
    if (draftId && pageNumber !== undefined && pageNumber !== number) letGoOfDraft();
    pageNumber = number;
    searchMode = false;
    showFind();
    showPageName();
    // The tab keeps its name and icon until the new page's are known: they
    // start out blank (index.html), and flipping pages does not blank them.

    // What is on the page stays there until the new page differs from it, so
    // that flipping between similar pages does not flicker.
    const before = searchMode ? editor.getMarkdown() : written;

    if (!knownPages.has(number)) {
        setBusy(true);
        if (modelReady) hideNote();
        else showWork(describeFetching);
        let latest, frame;
        let titled = false, linesRead = 0;
        try {
            const text = await ask({ type: "decode", page: number }, {
                onStart() {
                    if (thisJob.aborted) return;
                    stopWork();
                    hideNote();
                },
                // Text arrives token by token; the page is redrawn once a frame.
                onText(text) {
                    latest = text;
                    frame ??= requestAnimationFrame(() => {
                        frame = undefined;
                        if (thisJob.aborted || thisJob.finished) return;
                        if (!before.startsWith(latest)) write(latest, true);
                        // The tab gets its name and icon as soon as the first
                        // large heading is all there: its line has ended.
                        const whole = latest.slice(0, latest.lastIndexOf("\n") + 1);
                        if (titled || whole.length === linesRead) return;
                        linesRead = whole.length;
                        if (editor.title(whole) === undefined) return;
                        titled = true;
                        showTitle(whole);
                    });
                },
            }, thisJob);
            thisJob.finished = true;
            knownPages.set(number, text);
        } catch (error) {
            if (thisJob.aborted) return;
            console.error(error);
            stopWork();
            setBusy(false);
            showNote(
                error.fetchFailed
                    ? "The notebook slipped on the way to the desk. Shall I pick it up again?"
                    : "This page is smudged beyond reading. Shall I try once more?",
                { action: { label: "Try again", run: showPage } }
            );
            return;
        }
        if (thisJob.aborted) return;
        stopWork();
    }

    write(knownPages.get(number));
    pageContent = editor.getMarkdown();
    setBusy(false);
    showTitle();
    calculator?.sync();
    redrawPaper();
    if (justFound === number && lostEnd !== "") {
        showFellOff(lostEnd);
    } else if (justFound === number) {
        showNote(pageContent === "" ? "Found it! The one blank page in the whole notebook." : "Found it! It was on this page all along.", { seconds: 4 });
    } else if (pageContent === "") {
        showNote("Nothing on this page yet. Whatever you write here already has a page of its own.", { seconds: 5 });
    } else {
        hideNote();
    }
    // The page has been visited once it has stayed up for a moment, or at
    // once if it was searched for.
    clearTimeout(visitTimer);
    const visited = () => rememberVisit(number, knownPages.get(number));
    if (justFound === number) visited();
    else visitTimer = setTimeout(visited, 1000 * VISIT_SECONDS);

    justFound = undefined;
    lostEnd = "";

    // A draft that was waiting for this page goes back on it.
    if (pendingDraft?.page === number) {
        const draft = pendingDraft;
        pendingDraft = undefined;
        holdDraft(draft.id);
        write(draft.text);
        setEditing(true);
        edited();
        showNote("Picked up your draft where you left it.", { seconds: 3 });
    } else {
        pendingDraft = undefined;
    }
}

/** Finds the page that what is written is on. */
async function search() {
    if (busy || !searchMode) return;
    cancelAutoFind();
    // Far more than a page: do not even try the part that can never fit.
    const all = editor.getMarkdown();
    const text = all.slice(0, MAX_PAGE_LENGTH);
    let fellOff = all.slice(MAX_PAGE_LENGTH);
    const thisJob = job;
    setBusy(true);
    let done = 0, total = 0;
    showWork(() => {
        if (total === 0) return describeFetching();
        const progress = done / total;
        return { text: message(progress < 0.7 ? "searching" : "closing"), progress };
    });
    try {
        let number = "1";
        let finalText = FIRST_PAGE;
        if (text !== FIRST_PAGE) {
            const found = await ask({ type: "encode", text, maxBits: maxPageBits() }, {
                onProgress(tokensDone, tokens) {
                    done = tokensDone;
                    total = Math.max(tokens, 1);
                },
            }, thisJob);
            number = found.number;
            finalText = found.text;
            fellOff = found.rest + fellOff;
            knownPages.set(number, finalText);
        }
        if (thisJob.aborted) return;
        stopWork();
        // Update the page and URL in place without triggering a reload or hashchange.
        pageNumber = number;
        pageContent = finalText;
        if (finalText !== all) {
            write(finalText);
            editor.render();
            redrawPaper();
        }
        searchMode = false;
        setBusy(false);
        showFind();
        showPageName();
        showTitle();
        calculator?.sync();
        syncUrl(number);
        if (fellOff === "") {
            forgetDraft(draftId);
            showNote(pageContent === "" ? "Found it! The one blank page in the whole notebook." : "Found it! It was on this page all along.", { seconds: 4 });
        } else {
            showFellOff(fellOff);
        }
        rememberVisit(number, finalText);
    } catch (error) {
        if (thisJob.aborted) return;
        console.error(error);
        stopWork();
        setBusy(false);
        showNote(
            error.fetchFailed
                ? "The notebook slipped on the way to the desk. Shall I pick it up again?"
                : "I lost my place somewhere around page a-gazillion. Shall I start over?",
            { action: { label: "Try again", run: search } }
        );
    }
}

/** The person changed the page. */
function edited() {
    if (busy) return;
    const text = editor.getMarkdown();
    searchMode = text !== pageContent;
    showFind();
    showTitle();
    // Writing that is not on a page yet is kept as a draft from the first change.
    if (searchMode && text.trim() !== "") {
        if (!draftId) holdDraft(crypto.randomUUID?.() ?? String(Date.now()) + Math.random());
        saveTimer ??= setTimeout(saveDraft, 400);
    } else if (draftId) {
        forgetDraft(draftId);
    }
    // A note with a button on it stays until it has been dealt with.
    if (noteAction.hidden) hideNote();
    calculator?.sync();
}

editButton.addEventListener('click', () => setEditing(true));
calcButton.addEventListener('click', () => setCalculating(!calculating));
barCalcButton.addEventListener('click', () => setCalculating(true));
barEditButton?.addEventListener('click', () => setEditing(true));
viewButton.addEventListener('click', () => {
    if (editing) setEditing(false);
    if (calculating) setCalculating(false);
});
findButton.addEventListener('click', () => search());

// Drafts: writing that has not been put on a page yet.
//
// Every draft is kept in this browser's storage from its first change until
// its page is found or it is thrown away, so closing a tab, flipping to
// another page or reloading never loses work. Each tab works on its own
// draft, and all of them are listed under "Drafts", from any tab.
const DRAFTS_KEY = "infinity-notebook-drafts";
const TAB_DRAFT_KEY = "infinity-notebook-draft";    // which draft this tab is on, for reloads
const DRAFT_LOCK = "infinity-notebook-draft-";      // held while a tab has the draft open

let draftId;                    // the draft this tab is working on, if any
let releaseDraft = () => {};    // lets go of its lock
let saveTimer;                  // a save that is due
let pendingDraft;               // a draft to put on the page once the page is there

/** All drafts, most recently changed first: { id, page, text, updated }. */
function readDrafts() {
    try {
        const drafts = JSON.parse(localStorage.getItem(DRAFTS_KEY) ?? "[]");
        return Array.isArray(drafts) ? drafts : [];
    } catch {
        return [];
    }
}

function writeDrafts(drafts) {
    try {
        localStorage.setItem(DRAFTS_KEY, JSON.stringify(drafts));
        return true;
    } catch {
        return false;
    }
}

/** Makes `id` the draft this tab works on. */
function holdDraft(id) {
    releaseDraft();
    draftId = id;
    try { sessionStorage.setItem(TAB_DRAFT_KEY, id); } catch { /* reloading will not bring it back */ }
    // Other tabs can tell from the lock that the draft is open here.
    let release;
    releaseDraft = () => release?.();
    navigator.locks?.request(DRAFT_LOCK + id, () => new Promise((resolve) => {
        release = resolve;
        if (draftId !== id) resolve();
    }));
}

/** Stops working on this tab's draft; it stays among the drafts. */
function letGoOfDraft() {
    if (saveTimer !== undefined) saveDraft();
    draftId = undefined;
    try { sessionStorage.removeItem(TAB_DRAFT_KEY); } catch { /* nothing to remove */ }
    releaseDraft();
    releaseDraft = () => {};
}

function saveDraft() {
    clearTimeout(saveTimer);
    saveTimer = undefined;
    if (!draftId) return;
    const drafts = readDrafts().filter((draft) => draft.id !== draftId);
    drafts.unshift({ id: draftId, page: pageNumber, text: editor.getMarkdown(), updated: Date.now() });
    if (!writeDrafts(drafts)) {
        showNote("This browser has no room left to keep drafts, so this one is not being saved. Find its page, or throw away some old drafts.", { seconds: 8 });
    }
    showKept();
}

/** Throws a draft away. */
function forgetDraft(id) {
    if (id === undefined) return;
    if (id === draftId) {
        clearTimeout(saveTimer);
        saveTimer = undefined;
        letGoOfDraft();
    }
    writeDrafts(readDrafts().filter((draft) => draft.id !== id));
    showKept();
}

/** The drafts that some tab has open right now. */
async function openDraftIds() {
    try {
        const { held } = await navigator.locks.query();
        return new Set(held.map((lock) => lock.name).filter((name) => name.startsWith(DRAFT_LOCK)).map((name) => name.slice(DRAFT_LOCK.length)));
    } catch {
        return new Set();
    }
}

/** Shows how to get to what this browser keeps, if it keeps anything. */
function showKept() {
    const drafts = readDrafts().length;
    const pages = readVisited().length;
    const label = [
        drafts === 1 ? "1 draft" : drafts > 1 ? `${drafts} drafts` : "",
        pages > 0 ? "pages you have visited" : "",
    ].filter(Boolean).join(" and ");
    for (const button of [draftsButton]) {
        button.hidden = drafts + pages === 0;
        const count = button.querySelector('span');
        count.hidden = drafts === 0;
        count.textContent = drafts;
        button.title = label.charAt(0).toUpperCase() + label.slice(1);
        button.setAttribute('aria-label', button.title);
    }
    if (drafts + pages === 0 && draftsDialog.open) draftsDialog.close();
}

// Pages that have been visited, with their text, so they can be found again
// and open at once. A page counts once it has been on screen for a moment,
// which leaves out the ones flipped past.
const VISITED_KEY = "infinity-notebook-pages";
const MAX_VISITED = 100;
const VISIT_SECONDS = 3;
let visitTimer;

/** Visited pages, most recent first: { page, text, visited }. */
function readVisited() {
    try {
        const pages = JSON.parse(localStorage.getItem(VISITED_KEY) ?? "[]");
        return Array.isArray(pages) ? pages : [];
    } catch {
        return [];
    }
}

function writeVisited(pages) {
    // If there is no room, the oldest pages make way.
    for (let kept = pages.slice(0, MAX_VISITED); ; kept = kept.slice(0, Math.floor(kept.length / 2))) {
        try {
            localStorage.setItem(VISITED_KEY, JSON.stringify(kept));
            break;
        } catch {
            if (kept.length === 0) break;
        }
    }
    showKept();
}

function rememberVisit(page, text) {
    if (page === "1" || text.trim() === "") return;
    writeVisited([{ page, text, visited: Date.now() }, ...readVisited().filter((visit) => visit.page !== page)]);
}

/** What a draft is called in the list: its first line, without Markdown marks. */
function draftName(text) {
    const line = text.split('\n').map((line) => line.replace(/^[#>*\-\s\d.]+/, '').replace(/[*_`\\]/g, '').trim()).find((line) => line !== "");
    return line ?? "Blank";
}

function timeAgo(time) {
    const minutes = Math.round((Date.now() - time) / 60000);
    if (minutes < 1) return "just now";
    if (minutes < 60) return `${minutes} min ago`;
    if (minutes < 60 * 24) return `${Math.round(minutes / 60)} h ago`;
    return new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}

/**
 * A row of the list: a button that opens the thing, and one that removes it,
 * which takes two presses.
 */
function keptRow({ name, details, disabled, open, remove, removeLabel }) {
    const item = document.createElement('li');
    const opener = document.createElement('button');
    opener.type = 'button';
    opener.className = 'draft-open';
    opener.disabled = disabled;
    const title = document.createElement('strong');
    title.textContent = name;
    const line = document.createElement('span');
    line.textContent = details;
    opener.append(title, line);
    opener.addEventListener('click', open);

    const remover = document.createElement('button');
    remover.type = 'button';
    remover.className = 'draft-discard';
    remover.textContent = removeLabel;
    remover.disabled = disabled;
    remover.addEventListener('click', () => {
        if (!remover.classList.contains('sure')) {
            remover.classList.add('sure');
            remover.textContent = `Really ${removeLabel.toLowerCase()}?`;
            return;
        }
        remove();
    });
    item.append(opener, remover);
    return item;
}

/** Shows what this browser keeps: drafts, and the pages that were visited. */
async function showDrafts() {
    if (saveTimer !== undefined) saveDraft();
    const elsewhere = await openDraftIds();
    const drafts = readDrafts();
    draftList.textContent = "";
    for (const draft of drafts) {
        const here = draft.id === draftId;
        const taken = !here && elsewhere.has(draft.id);
        const where = here ? "open here" : taken ? "open in another tab" : timeAgo(draft.updated);
        draftList.append(keptRow({
            name: draftName(draft.text),
            details: `${where} \u00b7 ${draft.text.length} characters`,
            disabled: taken,
            open: () => openDraft(draft),
            remove: () => discardDraft(draft),
            removeLabel: "Discard",
        }));
    }
    document.getElementById('drafts-section').hidden = drafts.length === 0;

    const visits = readVisited();
    visitedList.textContent = "";
    for (const visit of visits) {
        visitedList.append(keptRow({
            name: draftName(visit.text),
            details: `${visit.page === pageNumber ? "this page" : timeAgo(visit.visited)} \u00b7 ${visit.text.length} characters`,
            disabled: false,
            open: () => {
                draftsDialog.close();
                jumpTo(visit.page);
            },
            remove: () => {
                writeVisited(readVisited().filter((other) => other.page !== visit.page));
                if (draftsDialog.open) showDrafts();
            },
            removeLabel: "Forget",
        }));
    }
    document.getElementById('visited-section').hidden = visits.length === 0;
    if (!draftsDialog.open) draftsDialog.showModal();
}

/** Puts a draft back on the page it was started from, to go on writing. */
function openDraft(draft) {
    draftsDialog.close();
    if (draft.id === draftId) {
        setEditing(true);
        return;
    }
    letGoOfDraft();
    pendingDraft = draft;
    if (draft.page === pageNumber) const START_CALC = new URLSearchParams(location.search).has('calc');
if (START_CALC) calculating = true;
showPage();
if (START_CALC) setCalculating(true);
    else jumpTo(draft.page);
}

function discardDraft(draft) {
    const here = draft.id === draftId;
    forgetDraft(draft.id);
    if (here && !busy) {
        write(knownPages.get(pageNumber) ?? "");
        edited();
    }
    if (draftsDialog.open) showDrafts();
}

draftsButton.addEventListener('click', showDrafts);
document.getElementById('drafts-close').addEventListener('click', () => draftsDialog.close());
draftsDialog.addEventListener('click', (e) => { if (e.target === draftsDialog) draftsDialog.close(); });

// Another tab changed the drafts.
window.addEventListener('storage', function (e) {
    if (e.key !== DRAFTS_KEY && e.key !== VISITED_KEY) return;
    showKept();
    if (draftsDialog.open) showDrafts();
});
// Do not leave a save waiting when the tab goes away.
window.addEventListener('pagehide', () => { if (saveTimer !== undefined) saveDraft(); });
document.addEventListener('visibilitychange', () => { if (document.hidden && saveTimer !== undefined) saveDraft(); });

tools.addEventListener('mousedown', (e) => e.preventDefault()); // keep the cursor on the page
tools.addEventListener('click', function (e) {
    const button = e.target.closest('button[data-format]');
    if (button && !busy) editor.run(button.dataset.format);
});

// The drawing board: on the sketch the cursor is in, or for a new one there.
document.getElementById('sketch-button').addEventListener('click', async function () {
    if (busy) return;
    const place = editor.sketchAtCursor();
    const { openSketcher } = await import('./sketcher.mjs');
    const sketch = await openSketcher(place.text);
    if (sketch !== undefined && sketch !== place.text) editor.putSketch(sketch, place);
    editor.focus();
});

// The page number shows the page's name, and its digits while being edited.
pageNumberElement.addEventListener('focus', function () {
    pageNumberElement.value = pageNumber;
    setTimeout(() => pageNumberElement.select(), 10);
});

pageNumberElement.addEventListener('input', function () {
    const digits = pageNumberElement.value.replace(/\D/g, '');
    if (digits !== pageNumberElement.value) pageNumberElement.value = digits;
    if (digits !== "" && digits !== pageNumber) {
        turnOffered = true;
        showNote(touch ? "Shall I turn to that page?" : "Press Enter and I will turn to that page.", {
            action: { label: "Turn the page", run: () => turnTo(digits) },
        });
    }
});

let turnOffered = false; // the note is offering to turn to a typed page number

function turnTo(digits) {
    const number = digits === "" ? "0" : BigInt(digits).toString();
    pageNumberElement.blur();
    if (number !== "0") jumpTo(number);
}

pageNumberElement.addEventListener('blur', function () {
    showPageName();
    if (!turnOffered) return;
    turnOffered = false;
    // Leave the offer up for a moment: a tap on its button comes after the blur.
    clearTimeout(noteTimer);
    noteTimer = setTimeout(() => {
        if (busy) return;
        hideNote();
    }, 4000);
});

pageNumberElement.addEventListener('keydown', function (e) {
    if (e.key === 'Enter') turnTo(pageNumberElement.value);
    else if (e.key === 'Escape') pageNumberElement.blur();
});

// Flip from the page in the URL, which is ahead of `pageNumber` for a moment
// after every jump.
function flip(pages) {
    const number = BigInt(pageNumberFromHash() ?? pageNumber) + pages;
    if (number >= 1n) jumpTo(number.toString());
}
previousButton.addEventListener('click', () => flip(-1n));
nextButton.addEventListener('click', () => flip(1n));

// Page Up and Page Down flip pages, and so do the arrow keys while nothing
// is being typed. Only with the tools out: a page that is just being read
// stays the page it is.
document.addEventListener('keydown', function (e) {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (e.key === 'Escape' && !draftsDialog.open && document.activeElement !== pageNumberElement) {
        if (editing) { setEditing(false); return; }
        if (calculating && !calculator?.hasFocus()) { setCalculating(false); return; }
    }
    if (!editing && !calculating) return;
    const typing = editor.hasFocus() || document.activeElement === pageNumberElement || calculator?.hasFocus() || document.activeElement?.matches?.('input, textarea, select');
    let pages;
    if (e.key === 'PageDown' || (e.key === 'ArrowRight' && !typing)) pages = 1n;
    else if (e.key === 'PageUp' || (e.key === 'ArrowLeft' && !typing)) pages = -1n;
    else return;
    e.preventDefault();
    flip(pages);
});

// A quick sideways swipe across the page flips it too, unless there are
// edits on it that a stray swipe would throw away.
let swipe;
sheet.addEventListener('touchstart', function (e) {
    const { clientX: x, clientY: y } = e.touches[0];
    swipe = e.touches.length === 1 ? { x, y, time: Date.now() } : undefined;
}, { passive: true });
sheet.addEventListener('touchend', function (e) {
    if (!swipe || searchMode || !editing) return;
    const { clientX: x, clientY: y } = e.changedTouches[0];
    const [dx, dy] = [x - swipe.x, y - swipe.y];
    const quick = Date.now() - swipe.time < 600;
    swipe = undefined;
    if (!quick || Math.abs(dx) < 70 || Math.abs(dx) < 2.5 * Math.abs(dy)) return;
    if (window.getSelection().toString() !== "") return;
    flip(dx < 0 ? 1n : -1n);
}, { passive: true });

randomButton.addEventListener('click', function () {
    // Anything from a short scribble to a few lines of text.
    const digits = 8 + Math.floor(Math.random() * 60);
    let number = String(1 + Math.floor(Math.random() * 9));
    while (number.length < digits) number += Math.floor(Math.random() * 10);
    randomButton.classList.remove('rolling');
    void randomButton.offsetWidth;
    randomButton.classList.add('rolling');
    jumpTo(number);
});

/** Copies text to the clipboard; false if the browser will not allow it. */
async function copy(text) {
    try {
        await navigator.clipboard.writeText(text);
        return true;
    } catch {
        // Older browsers, and pages not served over HTTPS.
        const field = document.createElement('textarea');
        field.value = text;
        field.style.cssText = 'position:fixed;opacity:0';
        document.body.append(field);
        field.select();
        const copied = document.execCommand('copy');
        field.remove();
        return copied;
    }
}

linkButton.addEventListener('click', async function () {
    if (busy) return;
    const link = shortLink(pageNumber);
    const copied = await copy(link);
    showNote(copied ? "Copied a short link to this page. Paste it anywhere to come back here." : `Here is a short link to this page: ${link}`);
    // Make room again for the note that was up, if any.
    clearTimeout(noteTimer);
    noteTimer = setTimeout(() => {
        if (busy) return;
        hideNote();
    }, copied ? 3500 : 12000);
});

// The QR code of a link to the page, copied as a picture. It is also shown,
// so that it can be scanned straight off the screen.
qrButton.addEventListener('click', async function () {
    if (busy) return;
    const pieces = qrPieces(window.location.href.split('#')[0], pageNumber);
    let svg, png;
    try {
        svg = qrSvg(pieces);
        png = qrPng(pieces);
    } catch {
        showNote("This page's link is too long for a QR code.", { seconds: 5 });
        return;
    }
    // A PNG pastes anywhere; the SVG goes along where the browser can carry it.
    let copied = true;
    try {
        const pictures = { 'image/png': png };
        if (ClipboardItem.supports?.('image/svg+xml')) pictures['image/svg+xml'] = new Blob([svg], { type: 'image/svg+xml' });
        await navigator.clipboard.write([new ClipboardItem(pictures)]);
    } catch {
        copied = false;
    }
    const image = `data:image/svg+xml,${encodeURIComponent(svg)}`;
    if (copied) {
        showNote("Copied a QR code for this page.", { image, seconds: 8 });
        return;
    }
    showNote("Here is a QR code for this page. I could not copy it, but you can save it.", {
        image,
        action: {
            label: "Save the QR code",
            run: async () => {
                const save = document.createElement('a');
                save.href = URL.createObjectURL(await png);
                save.download = "infinity-notebook-page.png";
                save.click();
                URL.revokeObjectURL(save.href);
                hideNote();
            },
        },
    });
});

// The handwriting font arrives after the page; measure again once it has.
setWritingOnRules();
if (document.fonts) {
    document.fonts.ready.then(setWritingOnRules);
    document.fonts.addEventListener('loadingdone', setWritingOnRules);
    const fonts = ['400 19px Handlee', '700 19px Handlee', '700 34px Handlee', "16px 'Comic Mono'"];
    Promise.all(fonts.map((font) => document.fonts.load(font))).then(setWritingOnRules, () => {});
}
window.addEventListener('resize', setWritingOnRules);
// What is printed is the page as it reads, also in the middle of editing.
// It is printed in sheets laid out here (paper.mjs), not cut up by the browser.
function inSheets() {
    editor.render();
    layInSheets(document.getElementById('content'));
}
window.addEventListener('beforeprint', () => (OLD ? inSheets() : paperInSheets()));
window.addEventListener('afterprint', () => (OLD ? backFromSheets() : paperBack()));
// The page as the notebook's own paper has it, in the sheets of its PDF
// (paperview.mjs draws them): shown in place of the page while it prints.
let paperSheets = () => null;
function paperInSheets() {
    paperBack();
    const sheets = paperSheets(editor.getMarkdown());
    if (!sheets) return;
    const paper = document.createElement('div');
    paper.id = 'paper';
    paper.append(...sheets);
    document.body.prepend(paper);
    document.documentElement.classList.add('paged');
}
function paperBack() {
    if (!document.documentElement.classList.contains('paged')) return;
    document.getElementById('paper')?.remove();
    document.documentElement.classList.remove('paged');
}
document.getElementById('print').addEventListener('click', () => {
    inSheets();
    window.print();
});
// (should a browser not say when it is done printing: the first touch brings the page back)
window.addEventListener('pointerdown', () => (OLD ? backFromSheets() : paperBack()), true);
window.addEventListener('hashchange', showPage);

// Pages visited before open at once, from what was kept of them.
for (const visit of readVisited()) {
    if (!knownPages.has(visit.page)) knownPages.set(visit.page, visit.text);
}

// After a reload, go on with the draft this tab was working on, unless the
// tab is a copy of one that still has it open.
showKept();
try {
    const id = sessionStorage.getItem(TAB_DRAFT_KEY);
    const draft = id && readDrafts().find((draft) => draft.id === id);
    if (draft && draft.page === pageNumberFromHash() && !(await openDraftIds()).has(id)) pendingDraft = draft;
    else sessionStorage.removeItem(TAB_DRAFT_KEY);
} catch { /* no storage: nothing to go on with */ }
const START_CALC = new URLSearchParams(location.search).has('calc');
if (START_CALC) calculating = true;
showPage();
if (START_CALC) setCalculating(true);

// A page is read as the notebook's own paper lays it out (../paper, in Rust:
// paperview.mjs draws it from the same marks its PDF is written from), and
// the print button saves that PDF. The page as it was read before (drawn
// by the browser, from Markdown turned into HTML) is still here, to go
// back to and compare: with ?old in the address. The paper never falls
// back to it by itself.
if (OLD) {
    import('./compute.mjs').then((compute) => {
        compute.scoped.call = (nextScope) => {
            latestScope = nextScope;
            calculator?.setScope(nextScope);
        };
        getProgramState = () => {
            const cellNodes = [...content.querySelectorAll('.cell[data-cell]')];
            return {
                cells: cellNodes.map((cell) => cell.dataset.source),
                math: cellNodes.map((cell) => cell.dataset.math === '1'),
                values: [],
                scope: latestScope,
            };
        };
    }).catch(() => {});
}
if (!OLD) {
    import('./paperview.mjs').then(async (view) => {
        await view.ready();
        const holder = document.getElementById('paperview');
        holder.hidden = false;
        paperSheets = view.sheets;
        getProgramState = () => view.currentProgram();
        view.scoped.call = (nextScope) => {
            latestScope = nextScope;
            calculator?.setScope(nextScope);
        };
        let drawn = null;
        let busy = false;
        let queued = false;
        const draw = async () => {
            const markdown = editor.getMarkdown();
            const available = sheet.clientWidth || document.documentElement.clientWidth;
            const width = Math.min(661, Math.max(280, available - 40));
            if (busy) {
                queued = true;
                return;
            }
            if (drawn === `${width} ${markdown}`) {
                if (pendingScrollBottom) {
                    pendingScrollBottom = false;
                    scrollPageToBottom();
                }
                return;
            }
            busy = true;
            try {
                await view.draw(holder, markdown, width);
            } catch (error) {
                console.error(error);
            } finally {
                // (a control moved while this was being drawn: it is drawn again)
                drawn = moved ? null : `${width} ${markdown}`;
                moved = false;
                busy = false;
                if (queued || editor.getMarkdown() !== markdown) {
                    queued = false;
                    draw();
                } else if (pendingScrollBottom) {
                    pendingScrollBottom = false;
                    scrollPageToBottom();
                }
            }
        };
        redrawPaper = () => { draw(); };
        // (a control of the page's program has been moved: the same page, drawn again)
        let moved = false;
        view.changed.call = () => { moved = busy; drawn = null; draw(); };
        draw();
        setInterval(draw, 200);
        document.getElementById('print').addEventListener('click', async (event) => {
            event.stopImmediatePropagation();
            const link = document.createElement('a');
            link.href = URL.createObjectURL(await view.pdf(editor.getMarkdown(), document.title));
            link.download = `${document.title || 'page'}.pdf`;
            link.click();
        }, true);
    }).catch((error) => console.error(error));
}
