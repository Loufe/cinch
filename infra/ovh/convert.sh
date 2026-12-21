#!/usr/bin/env bash
# Run on fresh Debian 13. "inspect" is read-only. Installation leaves reboot explicit.
set -euo pipefail
die() { echo "$*" >&2; exit 1; }
[[ $(uname -sm) == 'Linux x86_64' && -f /etc/debian_version ]] || die 'Expected x86_64 Debian'
if ! grep -qx 'ID=debian' /etc/os-release || ! grep -qx 'VERSION_ID="13"' /etc/os-release; then
  die 'Expected Debian 13'
fi
host=$(hostname -s)
[[ $host =~ ^vps-[a-zA-Z0-9-]+$ ]] || die 'Unexpected OVH hostname'
echo "$host"
lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINTS
df -h / /tmp
ip -br address
ip route
[[ ! -e /etc/NIXOS && ! -e /etc/nixos && ! -e /nix ]] || die 'Existing Nix setup, inspect manually'
[[ $(findmnt -no FSTYPE /) == ext4 ]] || die 'Review root filesystem'
[[ $(findmnt -no SOURCE /) =~ ^/dev/(vd|sd)a[0-9]+$ ]] || die 'Review disk layout'
[[ $(lsblk -dn -o TYPE | grep -c '^disk$') == 1 ]] || die 'Review extra disks'
[[ $(df -Pk / | awk 'END{print $4}') -ge 12582912 ]] || die 'Insufficient free space'
ip -4 route show default | grep -q 'proto dhcp' || die 'Verify networking before proceeding. No DHCP default route'
if [[ -d /sys/firmware/efi ]]; then
  findmnt -rn -M /boot/efi -t vfat || die 'Review EFI mount'
fi
if [[ ${1:-inspect} == inspect ]]; then exit 0; fi
[[ $# == 3 && $1 == install && $2 == "$host" && $EUID == 0 ]] || die 'Expected install HOSTNAME VERIFIED_PUBLIC_KEY_FILE as root'
[[ -f $3 ]] || die 'Missing operator public key'
key=$(awk 'NF && $1 !~ /^#/ {print $1, $2}' "$3")
[[ $key =~ ^ssh-ed25519\ [A-Za-z0-9+/=]+$ ]] || die 'Supply exactly one Ed25519 public key'
ssh-keygen -lf "$3"
grep -Fxq "$key" <(awk '{print $1, $2}' /home/debian/.ssh/authorized_keys) || die 'Test the operator key as debian first'
umask 022
work=$(mktemp -d /var/tmp/cinch-convert.XXXXXXXX)
cd "$(dirname "$0")"
rev=40f62a680bb0e8f2f607d79abfaaecd99d59401c
curl --fail --show-error --silent --location --proto '=https' \
  "https://raw.githubusercontent.com/elitak/nixos-infect/$rev/nixos-infect" -o "$work/infect"
echo "4354bd68773b41da65c0e815202c43c8549713b3ed3ff6381c71fbc0b0a840ab  $work/infect" | sha256sum -c -
unset NIXOS_CONFIG NIX_INSTALL_URL NO_INFECT PROVIDER
export NO_SWAP=1 NO_REBOOT=1 NIX_CHANNEL=nixos-26.11 TMPDIR="$work"
NO_INFECT=1 bash "$work/infect"
test -s /etc/nixos/hardware-configuration.nix
install -m 0644 base.nix /etc/nixos/base.nix
printf '%s\n' "$key" > /etc/nixos/operator.pub
install -m 0644 configuration.nix /etc/nixos/host.nix
echo 'import ./host.nix {}' > /etc/nixos/configuration.nix
bash "$work/infect"
test -s /etc/NIXOS_LUSTRATE
echo 'Staged. Check boot, networking and operator key before rebooting.'
