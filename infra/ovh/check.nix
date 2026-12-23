{ nixpkgs }:
let
  host = (import (nixpkgs + "/nixos/lib/eval-config.nix") {
    system = "x86_64-linux";
    modules = [
      (import ./configuration.nix {
        operator = ./test.pub;
        hardware = {
          imports = [ (nixpkgs + "/nixos/modules/profiles/qemu-guest.nix") ];
          fileSystems."/" = { device = "/dev/disk/by-label/test"; fsType = "ext4"; };
          boot.loader.grub.device = "/dev/vda";
        };
      })
    ];
  }).config;
  failed = builtins.filter (a: !a.assertion) host.assertions;
in
assert failed == [] || throw (builtins.toJSON (map (a: a.message) failed));
assert host.users.users.root.openssh.authorizedKeys.keyFiles == [ ./test.pub ];
assert host.services.openssh.enable && !host.services.openssh.settings.PasswordAuthentication;
assert host.networking.firewall.allowedTCPPorts == [ 22 ];
assert host.system.stateVersion == "26.11";
{ inherit (host.system) stateVersion; }
