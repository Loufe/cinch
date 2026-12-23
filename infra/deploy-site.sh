#!/usr/bin/env bash
# Manual operator fallback. The receiver runs as the same unprivileged user as Actions.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ -z ${CI:-} && ${CINCH_DEPLOY_HOST:-} == root@?* ]] || exit 2
tmp=$(mktemp -d)
trap 'rm -f "$tmp/site.tar.gz"; rmdir "$tmp"' EXIT
bash infra/pack-site.sh "$tmp/site.tar.gz"
digest=$(shasum -a 256 "$tmp/site.tar.gz" | cut -d' ' -f1)
commit=$(git rev-parse HEAD)
ssh -T -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=10 "$CINCH_DEPLOY_HOST" \
  "runuser -u cinch-site -- env SSH_ORIGINAL_COMMAND='publish $commit $digest' /etc/cinch-site-receive" \
  < "$tmp/site.tar.gz"
