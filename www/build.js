// Builds the static site into dist/: the page with its scripts bundled, the
// Rust wasm package that wasm-pack built into ../pkg, the language model's
// weights and the tokenizer.
//
// Scripts and the wasm package get names that change with their contents. A
// browser can then never pair a fresh page with a stale script from its cache.
const crypto = require("crypto");
const esbuild = require("esbuild");
const fs = require("fs");
const path = require("path");

const dist = path.join(__dirname, "dist");
const copy = (from, to) => fs.cpSync(path.join(__dirname, from), path.join(dist, to), { recursive: true });

async function build() {
  fs.rmSync(dist, { recursive: true, force: true });
  fs.mkdirSync(dist, { recursive: true });

  for (const file of ["favicon.ico", "favicon-32x32.png", "favicon-16x16.png", "apple-touch-icon.png", "CNAME", "model"]) {
    copy(file, file);
  }

  // The hand that code is written in.
  for (const font of ["ComicMono.ttf", "ComicMono-Bold.ttf"]) copy(path.join("node_modules", "comic-mono", font), path.join("fonts", font));

  // What runs a page's Python: MicroPython, and what it is run by.
  for (const file of ["micropython.mjs", "micropython.wasm"]) copy(path.join("node_modules", "@micropython", "micropython-webassembly-pyscript", file), path.join("micropython", file));
  for (const file of ["compute.py", "compute-worker.js"]) copy(file, path.join("micropython", file));

  // The hand that math is written in.
  copy(path.join("comic-relief", "ComicRelief-Regular.woff2"), path.join("fonts", "ComicRelief-Regular.woff2"));

  // The emoji of the notebook, in a folder named after their contents: a
  // browser holds on to a font for long, and would not notice a new one
  // under the old name.
  const emoji = fs.readdirSync(path.join(__dirname, "noto-emoji")).filter((font) => font.endsWith(".woff2")).sort();
  const emojiHash = crypto.createHash("sha256");
  for (const font of emoji) emojiHash.update(fs.readFileSync(path.join(__dirname, "noto-emoji", font)));
  const emojiFolder = `noto-emoji-${emojiHash.digest("hex").slice(0, 10)}`;
  for (const font of emoji) copy(path.join("noto-emoji", font), path.join(emojiFolder, font));

  // What typeset math needs besides its script: a style sheet and its fonts
  // (the compact format only; every current browser reads it).
  copy(path.join("node_modules", "katex", "dist", "katex.min.css"), path.join("katex", "katex.min.css"));
  for (const font of fs.readdirSync(path.join(__dirname, "node_modules", "katex", "dist", "fonts"))) {
    if (font.endsWith(".woff2")) copy(path.join("node_modules", "katex", "dist", "fonts", font), path.join("katex", "fonts", font));
  }

  // The wasm package stays files of its own (it finds its .wasm next to
  // itself), in a folder named after their contents.
  const packageFiles = ["infinity_notebook.js", "infinity_notebook_bg.wasm"];
  const hash = crypto.createHash("sha256");
  for (const file of packageFiles) hash.update(fs.readFileSync(path.join(__dirname, "..", "pkg", file)));
  const packageFolder = `pkg-${hash.digest("hex").slice(0, 10)}`;
  for (const file of packageFiles) copy(path.join("..", "pkg", file), path.join(packageFolder, file));
  // The same for the notebook's paper (../paper): what lays a page out and writes its PDF.
  const paperFiles = ["infinity_paper.js", "infinity_paper_bg.wasm"];
  const paperHash = crypto.createHash("sha256");
  for (const file of paperFiles) paperHash.update(fs.readFileSync(path.join(__dirname, "..", "paper", "pkg", file)));
  const paperFolder = `paper-${paperHash.digest("hex").slice(0, 10)}`;
  for (const file of paperFiles) copy(path.join("..", "paper", "pkg", file), path.join(paperFolder, file));
  // Its two large modules, math and diagrams, are not built here but kept
  // built in modules/ (tools/build-modules.sh): each in a folder named after
  // its contents, and fetched only by a page that has a formula or a diagram.
  const moduleFolders = {};
  for (const module of ["math", "diagrams"]) {
    const files = [`infinity_paper_${module}.js`, `infinity_paper_${module}_bg.wasm`];
    const sum = crypto.createHash("sha256");
    for (const file of files) sum.update(fs.readFileSync(path.join(__dirname, "modules", `paper-${module}`, file)));
    moduleFolders[module] = `paper-${module}-${sum.digest("hex").slice(0, 10)}`;
    for (const file of files) copy(path.join("modules", `paper-${module}`, file), path.join(moduleFolders[module], file));
  }
  // (the fonts it measures, for the screen to draw with)
  copy("type", "type");
  // (and the pictures emoji are)
  copy("emoji", "emoji");

  // The page's script is split: the libraries for diagrams and coloured
  // code go in files of their own, fetched only by pages that need them.
  const bundle = async (entry, define = {}, splitting = false) => {
    const result = await esbuild.build({
      entryPoints: [path.join(__dirname, entry)],
      outdir: dist,
      entryNames: "[name]-[hash]",
      chunkNames: "chunks/[name]-[hash]",
      splitting,
      bundle: true,
      format: "esm",
      target: "es2022",
      minify: true,
      define,
      metafile: true,
      logLevel: "warning",
      plugins: [{
        name: "wasm-package",
        setup(build) {
          build.onResolve({ filter: /^\.\/pkg\// }, (args) => ({
            path: args.path.replace("./pkg/", `./${packageFolder}/`),
            external: true,
          }));
          build.onResolve({ filter: /^\.\/paper-(math|diagrams)-pkg\// }, (args) => ({
            path: args.path.replace(/^\.\/paper-(math|diagrams)-pkg\//, (_, module) => `../${moduleFolders[module]}/`),
            external: true,
          }));
          build.onResolve({ filter: /^\.\/paper-pkg\// }, (args) => ({
            // (asked for by a chunk, which is a folder down)
            path: args.path.replace("./paper-pkg/", `../${paperFolder}/`),
            external: true,
          }));
        },
      }],
    });
    // Files loaded on demand count as entry points too; this is the one asked for.
    const [file] = Object.entries(result.metafile.outputs).find(([, output]) => output.entryPoint && path.basename(output.entryPoint) === entry);
    return path.basename(file);
  };

  // The worker that runs the language model, then the page's script, which
  // needs to know the worker's name.
  const worker = await bundle("worker.mjs");
  const script = await bundle("index.js", { WORKER_FILE: JSON.stringify(`./${worker}`) }, true);

  const page = fs.readFileSync(path.join(__dirname, "index.html"), "utf8");
  if (!page.includes('src="./index.js"')) throw new Error("index.html does not load ./index.js");
  if (!page.includes("url(./noto-emoji/")) throw new Error("index.html does not name the emoji fonts");
  fs.writeFileSync(path.join(dist, "index.html"), page.replace('src="./index.js"', `src="./${script}"`).replaceAll("url(./noto-emoji/", `url(./${emojiFolder}/`));
}

build().catch((error) => {
  console.error(error);
  process.exit(1);
});
