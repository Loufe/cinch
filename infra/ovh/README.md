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
