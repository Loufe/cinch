# Production website

Website builds use the version of Node in website/.node-version and Buck2
from the repository’s locked nixpkgs. Run `CINCH_CATALOGUE_OFFLINE=1 ci/buck website`
to reproduce the production checks and bundled standard library catalogue.

The Website workflow builds main on push, after the integration train advances
main, or on manual dispatch. The train pushes with GITHUB_TOKEN, so its
completion event covers landings without a push event. Empty trains and dry
runs with unchanged main skip the build. Pull requests run checks only.
The publish job downloads only this run’s archive, checks the digest and
main revision, then streams it over SSH. It never checks out or executes the
site build. Re-run the Website workflow on main to redeploy.

## Credentials and host

Keep the GitHub environment `website-production` restricted to the branch
`main` only. It has no reviewer gate. Review changes to all workflows on
main carefully. The key can replace the whole public site including install.sh.

- `SITE_SSH_KEY` is an environment secret with a dedicated Ed25519 private key.
- `SITE_DEPLOY_HOST` is an environment variable containing cinch-site@HOST.
- `SITE_KNOWN_HOSTS` is an environment variable containing the verified
  Ed25519 known_hosts entry for HOST. Verify it via the operator connection.

Import site.nix and site-publisher.nix alongside the existing Cloudflare edge
module on the VPS. The nginx config requires $cinch_origin_allowed, the
Cloudflare-only firewall and the site's Origin CA credentials in
/var/lib/cinch-tls. Put receive-site.py, website-deploy.pub and site-ca.pem
(the public Origin CA root bundle) beside the modules in /etc/nixos. Keep
private keys outside the Nix store. Test the configuration before switching.

For rotation, create a fresh key pair on a trusted machine. Install only its
public half on the host. Test the restricted command with the new key and
the pinned host. Set the environment secret with
`gh secret set SITE_SSH_KEY -R iand675/cinch --env website-production < KEYFILE`
and remove the temporary private key after verification.

## Operations

The receiver accepts `publish COMMIT SHA256` with a tar.gz on stdin. The
`verify` command compares a candidate to the running origin without switching.
A failed origin check restores the previous link. Public checks report failures
separately. Watch disk use and prune old releases manually, retaining rollback
copies. The previous Vercel deployment remains available as a fallback.

For an operator release from a trusted checkout outside CI, run
`CINCH_DEPLOY_HOST=root@HOST ci/buck website-deploy`. This uses the same
unprivileged receiver. For rollback, select a known good release basename
and run the following as cinch-site on the host with RELEASE set.

    cd /srv/cinch
    (
      flock -x 9
      test -s "releases/${RELEASE:?}/index.html" &&
        ln -s "releases/$RELEASE" .rollback && mv -Tf .rollback current
    ) 9>.deploy.lock
