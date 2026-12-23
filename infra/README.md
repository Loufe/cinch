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

# Cinch community host

Start with the [OVH conversion](ovh/README.md) on the x86_64 VPS in Germany. The module assumes an installed
NixOS host with SSH key access. Leave the existing production website configuration in place.
Keep cinch.enableSite disabled when using the site module above. Invite-only restricts registration. Assume public reads.

## Before launch

Use a maintained NixOS 26.11 revision, check its Discourse version against
https://meta.discourse.org/c/announcements/67 and pin the tested revision in
the host configuration. Run the evaluation from infra/ with that nixpkgs checkout. The root flake is a compiler pin used for CI compatibility checks. Select a current patched Discourse build separately for deployment.

    nix-instantiate --eval --strict --json --arg nixpkgs /absolute/path/to/nixpkgs check.nix

Copy community.nix next to configuration.nix and merge these options into
the host configuration. Replace all example values. The contact email can
be visible to users. Use a monitored project alias.

    {
      imports = [ ./community.nix ];
      security.acme.acceptTerms = true;
      cinch = {
        adminEmail = "community@example.org";
        smtpHost = "smtp.example.org";
        smtpUser = "account";
        sender = "notifications@cinch.systems";
      };
    }

1. Verify the sender domain with the relay, configure SPF and DKIM, and
   check DMARC alignment. Use a relay supporting STARTTLS on TCP 587.
2. Run nixos-rebuild build and check the package versions. Provision
   /var/lib/cinch-secrets outside the repo and Nix store. As root create it
   with mode 0700. Write three single-line files with mode 0600, named
   admin (unique initial password), smtp (relay password), and key
   (openssl rand -hex 64, generated once). Retain the key across rebuilds.
   Set owner root and group discourse, directory mode 0750 and files 0640
   once the service group exists. For first boot use the tmpfiles rules
   in the module to set permissions before Discourse starts.
3. Point only discuss.cinch.systems at the VM. Set AAAA only with working
   IPv6. Allow TCP 80 and 443 and restrict SSH to management sources.
   Run nixos-rebuild switch and check systemctl --failed plus journalctl
   -u discourse -u nginx -u postgresql -b.
4. Check the HTTP redirect, certificate, and curl -fsS https://discuss.cinch.systems/srv/status.
   Sign in as cinch_admin, enable MFA and send a test invitation. Verify
   delivery, uploads, replies and password reset with a second account.
   After bootstrap set services.discourse.admin.skipCreate = true.
5. Schedule daily Discourse backups with uploads. Copy completed archives
   and the persistent key to encrypted off-host storage, with separate
   recovery credentials. Restore to a disposable host with mail disabled,
   verify posts and uploads, and monitor disk usage and backup age before
   opening registration with services.discourse.siteSettings.login.invite_only = false.
   Take another backup before upgrades. A system rollback alone cannot
   undo database migrations.
