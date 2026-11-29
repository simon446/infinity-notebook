# Libraries kept with the notebook

Copies of libraries the notebook's paper is built from, kept here because
they are changed where a page's look needs it. Each is as published on
crates.io at the version named, apart from what is listed.

- `merman-render` 0.11.0, from https://github.com/Latias94/merman
  (MIT OR Apache-2.0; see its THIRD_PARTY_NOTICES.md): the part of merman
  that lays Mermaid's diagrams out and draws them.
  Changed:
  - `src/elk_edge_geometry.rs`, `Shape::outside`: a point on a node's edge
    counts as outside it whatever the last bit of the sum says. Mermaid has
    an edge leave a diamond or a rounded box straight, from where its line
    meets the outline; without this some edges left on a slant, or came in
    to a rounded box sideways.
