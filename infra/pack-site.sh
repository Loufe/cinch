#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
node -e '
  const c = require("./website/dist/packages/index.json");
  if (c.fallback || c.sample || (process.env.CINCH_CATALOGUE_REGISTRY && c.offline))
    throw Error("Refusing to publish an unexpected catalogue");
'
if [[ -n $(find website/dist ! -type f ! -type d -print -quit) ]]; then
  echo "Unexpected symlink or special file in site" >&2
  exit 1
fi
COPYFILE_DISABLE=1 tar --no-xattrs -czf "${1:?archive destination}" -C website/dist .
