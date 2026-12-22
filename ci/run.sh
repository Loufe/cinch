#!/usr/bin/env bash
# Buck resolves and orders the stages. Keep the checkout as the working tree
# so Nix, Cargo and npm retain their own caches and can inspect Git metadata.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ " $* " == *" website-deploy "* ]]; then
  [[ -z ${CI:-} && ${CINCH_DEPLOY_HOST:-} == root@?* ]] || {
    echo "Manual deployment requires CINCH_DEPLOY_HOST=root@HOST outside CI" >&2
    exit 1
  }
  if [[ -z ${CINCH_CATALOGUE_REGISTRY:-} ]]; then
    export CINCH_CATALOGUE_OFFLINE=1
  fi
fi
for step in "$@"; do
  echo "==> $step" >&2
  case "$step" in
    website-check) (
      python3 infra/test_site.py
      cd website
      bash scripts/test-vercel-ignore.sh
      sh ../tooling/tests/test_install_sh.sh
      npm ci
      npm run check
    ) ;;
    website-build) (cd website && npm run build) ;;
    website-audit) (
      cd website
      npm run verify:preview
      npm run verify:downloads
      npm run verify:hoogle
    ) ;;
    website-deploy) bash infra/deploy-site.sh ;;
    *) echo "Unknown CI step: $step" >&2; exit 2 ;;
  esac
done
