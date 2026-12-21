# Cinch community host

Start with the [OVH conversion](ovh/README.md) on the x86_64 VPS in Germany. The module assumes an installed
NixOS host with SSH key access. Keep the existing apex DNS and Vercel deployment
during the forum pilot. Invite-only restricts registration. Assume public reads.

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

## Website cutover (optional)

From a trusted main build under Node 24, run npm ci, npm run build,
npm run verify:docs and npm run verify:downloads in website/. Set
CINCH_CATALOGUE_REGISTRY to the live registry and check that the catalogue
is fresh because the build can fall back to a snapshot. Publish website/dist/
as a versioned directory on the host. Atomically switch /srv/cinch/current
to that directory and retain the prior release for rollback.

Enable cinch.enableSite only when ready to issue the apex certificate.
Check /install.sh headers, docs, Pagefind, WASM and downloads before retiring
Vercel. Replace the daily hook in .github/workflows/catalogue-refresh.yml
with the same trusted build and publish job. Keep Vercel available for DNS
rollback until a scheduled refresh succeeds.

Build fork PRs on GitHub-hosted runners without deployment credentials.
For previews, serve immutable artifacts on a separate domain with no access
to production cookies. Keep registry publishing keys and CI jobs off this VM.
