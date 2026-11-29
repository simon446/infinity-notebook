# Libraries kept with the notebook

Copies of libraries the notebook's paper is built from, kept here so that
they can be changed where a page's look or sameness needs it. Each is as
published on crates.io at the version named, apart from what is listed.

- `mermaid-core` 0.1.5 and `mermaid-dagre` 0.1.5, from
  https://github.com/cmwright/mermaid-rs (MIT OR Apache-2.0): Mermaid's
  diagrams read and laid out in Rust, the layout a port of dagre, which
  Mermaid itself lays flowcharts out with.
  Changed: `mermaid-core` finds `mermaid-dagre` beside it; the words of a
  flowchart's node are broken at 120 px, not 200; a label in quotes is
  measured and shown without them.
