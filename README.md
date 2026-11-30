# Infinity Notebook

See https://simon446.me/

## How pages are numbered

A page's text is compressed with a language model, the idea from 3Blue1Brown's
[cross entropy videos](https://github.com/3b1b/videos/tree/master/_2026/cross_entropy):
[SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) predicts each next token and an
arithmetic coder (`src/coder.rs`) spends about `-log2(probability)` bits on it. The resulting
bits are the page number (the `#page=123...` in the URL), so text the model finds likely lands
on low page numbers. The link button copies a shorter address for the same page, with the
number written in base 64 (`#Kx9...`). A page may hold as much as
fits in a short link of 2,000 characters, which is what a chat message commonly allows: about
11,900 bits of page number, or several thousand characters of ordinary writing. Such a page
also fits in a QR code. (The QR code holds a link made for it, `HTTPS://HOST/#.123...`:
capitals and decimal digits take a QR code fewer bits than the short link's letters do.)

A page can hold small drawings too. A sketch is a ```` ```sketch ```` block of plain text
(`www/sketch.mjs`): shapes and freehand strokes on a coarse grid, in the order they were
drawn, which the same model compresses along with the writing. The **Sketch** button opens
a drawing board that straightens lines, turns boxes and circles drawn by hand into shapes
and thins strokes out as they are drawn; a page being read out draws its sketches stroke
by stroke.

A page can compute as well. Its ```` ```python run ```` blocks are one program, run from
top to bottom by [MicroPython](https://micropython.org/) (`www/compute.py`), with controls
(`slider`, `number`, `text`, `checkbox`), tables, plots and drawings, and `{values}` in the
writing that are worked out by it. It runs in a frame with no origin, network or storage
(`www/compute.mjs`), since a page can come from anywhere. Moving a control changes only what is
shown, never the page or its number. A program that takes time is not run from the top for
it: the whole interpreter is pictured after work that took a while (`www/compute-worker.js`),
and the page runs on from the last picture before the block that asked for the control,
exactly as if it had been run from the top. Quick blocks are not pictured but run again.

Decoding a page needs exactly the numbers that were produced when it was encoded, on every
device. So the model does not run on a general runtime or a GPU but in `src/model.rs`, a
small engine for this one model: the matrix products are exact integer arithmetic (8-bit
weights, WebAssembly SIMD) and the rest is float arithmetic in a fixed order. `tests/golden.rs`
pins a known page; if it fails, a change has renumbered every page.

The weights are bundled in `www/model`, split into parts below GitHub's file size limit.
They are made from the original model with

```
python3 tools/convert_weights.py model.safetensors www/model
```

## The page

A page's text is Markdown, and it is the Markdown that gets a page number.

A page opens for reading: just the ruled page with its Markdown rendered (by
[markdown-it](https://github.com/markdown-it/markdown-it), set up in `www/markdown.mjs`):
CommonMark with tables, strikethrough, task lists, footnotes, callouts, a collapsible
section and math ([KaTeX](https://katex.org)), without other HTML or images, and with line
breaks kept as line breaks. Links are those written as `[text](address)` and any
address written out with its scheme. A ```` ```mermaid ```` block is drawn as a diagram
([mermaid](https://mermaid.js.org), in its hand-drawn look and the page's handwriting), and
code blocks that name their language are coloured
([highlight.js](https://highlightjs.org)). Both libraries are fetched only by pages that
use them (`www/extras.mjs`).

The pencil in the corner brings out the page number, page flipping and formatting, and
turns the page into its source: the Markdown exactly as it is, edited as plain text in a
[ProseMirror](https://prosemirror.net) editor (`www/editor.mjs`) that only makes headings
larger and the marks of the syntax fainter.

Writing that has not been put on a page yet is kept as a draft in the browser's local
storage, one per tab, and all drafts can be reopened from any tab. The pages that were
visited are kept there too, with their text, so they can be found again and open at once.

## Building

```
cd www
npm install
npm run build   # builds the Rust wasm package, bundles the page and writes www/dist
```

Needs Rust with the `wasm32-unknown-unknown` target and Node. On pushes to master, GitHub
Actions runs this build and commits the result to `docs/`, which GitHub Pages serves.

## Credits

- <a href="https://codepen.io/MarcMalignan/pen/QbaXGg">Paper Styling by Marc Malignan</a>
- [Comic Mono](https://dtinth.github.io/comic-mono-font/) by Shannon Miwa and dtinth (MIT), the hand that code is written in
- [Comic Relief](https://fonts.google.com/specimen/Comic+Relief) by Jeff Davis (OFL), the hand that math is written in
- [Noto Color Emoji](https://fonts.google.com/noto/specimen/Noto+Color+Emoji) by Google (OFL), for all emoji
- https://github.com/3b1b/videos
- [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) by Hugging Face (Apache-2.0)
