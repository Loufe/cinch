{ nixpkgs ? <nixpkgs> }:
let
  evaluate = enableSite: (import (nixpkgs + "/nixos/lib/eval-config.nix") {
    system = "x86_64-linux";
    modules = [
      ./community.nix
      {
        system.stateVersion = "26.11";
        boot.isContainer = true;
        security.acme.acceptTerms = true;
        cinch = {
          inherit enableSite;
          adminEmail = "test@example.org";
          smtpHost = "smtp.example.org";
          smtpUser = "test";
        };
      }
    ];
  }).config;
  forum = evaluate false;
  both = evaluate true;
  host = "discuss.cinch.systems";
  failed = builtins.filter (a: !a.assertion) both.assertions;
in
assert failed == [] || throw (builtins.toJSON (map (a: a.message) failed));
assert forum.services.nginx.virtualHosts.${host}.forceSSL;
assert forum.services.nginx.virtualHosts.${host}.enableACME;
assert !(forum.services.nginx.virtualHosts ? "cinch.systems");
assert both.services.nginx.virtualHosts."cinch.systems".locations ? "= /install.sh";
assert both.services.postgresql.enable;
assert both.services.discourse.siteSettings.login.invite_only;
assert both.services.discourse.mail.outgoing.port == 587;
assert builtins.all (p: builtins.elem p [ 22 80 443 ]) both.networking.firewall.allowedTCPPorts;
{
  inherit (both.services.discourse.package) version;
  services = builtins.filter (n: builtins.match "(discourse.*|redis.*|postgresql|nginx)" n != null)
    (builtins.attrNames both.systemd.services);
}
