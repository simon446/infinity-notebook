#!/bin/sh
# Builds the notebook's two large modules, math and diagrams, and puts them
# in www/modules, where they are kept in the repository: building them takes
# long (diagrams half an hour), and they change only when their libraries
# do, so the site's own build just copies them. The paper itself (paper/,
# the layout and the PDF) is small and is built every time.
#
#   tools/build-modules.sh [math] [diagrams]      (both, if none is named)
#
# What they were built with is written beside them (built.txt), with a sum
# of each file: built again with the same tools, the sums should be the same.
set -e
cd "$(dirname "$0")/.."
[ $# -eq 0 ] && set -- math diagrams
for module in "$@"; do
    (cd www && npx wasm-pack build --release --target web "../paper/$module")
    mkdir -p "www/modules/paper-$module"
    cp "paper/$module/pkg/infinity_paper_$module.js" "paper/$module/pkg/infinity_paper_${module}_bg.wasm" "www/modules/paper-$module/"
done
{
    echo "Built by tools/build-modules.sh with:"
    rustc --version
    (cd www && npx wasm-pack --version)
    echo
    (cd www/modules && sha256sum paper-*/*)
} > www/modules/built.txt
cat www/modules/built.txt
