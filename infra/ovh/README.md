# OVH first boot

Use only on a fresh, empty OVH VPS-2 running Debian 13. The conversion changes the
bootloader and replaces Debian on reboot. The included weekly backup is not a
verified rollback. Check the OVH console and rescue access before proceeding.
Keep the server identity, credentials and generated hardware file out of Git.

1. Match the hostname and addresses to the OVH order. Verify the SSH host key
   against the KVM console. Enable the operator public key for debian and test
   a separate key-only SSH session with sudo access.
2. Copy this directory and the tested Ed25519 **public** key to the machine.
   Review the files as root in a root-owned directory. Run
   `bash convert.sh inspect` there and check disk, firmware and DHCP.
   Stop for any existing application state or custom mounts.
3. After confirming the conversion, run
   `sudo bash convert.sh install <verified-short-hostname> ./operator.pub`.
   The pinned nixos-infect script generates hardware configuration, installs
   NixOS from the 26.11 channel and stages a boot without automatic reboot.
   If a step fails, keep Debian running and inspect the state before retrying.
4. Verify /etc/nixos, the operator key fingerprint, the bootloader entries and
   the IP configuration. Reboot from the console. Check key-only root SSH,
   `nixos-version`, `systemctl --failed`, networking and `nixos-rebuild test`.
   If boot or access fails use OVH rescue to mount the disk and repair the
   configuration or reinstall the empty VPS. Do not expect Debian to boot.
5. For updates copy only the reviewed modules to /etc/nixos, retaining the
   generated hardware file and public key. Use nixos-rebuild test before switch.
   Follow ../README.md for the forum. Keep DNS unchanged until the host is ready.

## Disposable guest test

Run `ci/buck hosting-vm` from the root with an x86_64 Linux KVM builder,
or use `nix build -L --no-link .#checks.x86_64-linux.community-vm` directly.
The Website workflow has a manual VM input. Keep the refresh input off.
The VM requires a builder that advertises kvm and nixos-test. It runs outside
the normal CI target so routine checks work without virtualization.

The test boots NixOS with the same base and Discourse modules. It uses
nixpkgs' test CA, a local hostname, a disposable public key and synthetic
secrets. It checks SSH settings, file modes, the HTTP redirect, HTTPS health,
admin login and upload persistence across a shutdown and second boot.
It does not run nixos-infect, contact OVH, send external mail, obtain public
certificates or test the VPS bootloader. Never deploy this test fixture.
