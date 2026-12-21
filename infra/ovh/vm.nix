# A disposable NixOS guest, using nixpkgs' test CA and an isolated network.
{ pkgs }:
let
  certs = import (pkgs.path + "/nixos/tests/common/acme/server/snakeoil-certs.nix");
  inherit (certs) domain;
  password = "Vm-Only-Admin-44799533";
  key = builtins.concatStringsSep "" (builtins.genList (_: "abcd") 32);
in
pkgs.testers.runNixOSTest {
  name = "cinch-community";
  nodes.forum = { lib, ... }: {
    imports = [
      (import ./configuration.nix { hardware = {}; operator = ./test.pub; })
      ../community.nix
    ];
    # The driver owns the QEMU guest name and NIC.
    networking.hostName = lib.mkForce "forum";
    networking.useDHCP = lib.mkForce false;
    networking.extraHosts = "127.0.0.1 ${domain}";
    virtualisation = {
      cores = 4;
      memorySize = 6144;
      diskSize = 8192;
      useNixStoreImage = true;
      writableStore = false;
    };
    environment.systemPackages = [ pkgs.jq ];
    security.pki.certificateFiles = [ certs.ca.cert ];
    cinch = {
      adminEmail = "operator@example.org";
      smtpHost = "localhost";
      smtpUser = "fixture";
      sender = "forum@example.org";
    };
    services.discourse = {
      hostname = lib.mkForce domain;
      enableACME = lib.mkForce false;
      sslCertificate = "${certs.${domain}.cert}";
      sslCertificateKey = "${certs.${domain}.key}";
      unicornTimeout = 900;
    };
    systemd.tmpfiles.rules = [
      "f /var/lib/cinch-secrets/admin 0640 root discourse - ${password}"
      "f /var/lib/cinch-secrets/smtp 0640 root discourse - fixture"
      "f /var/lib/cinch-secrets/key 0640 root discourse - ${key}"
    ];
  };

  testScript = ''
    def ready() -> None:
        for unit in ["sshd", "postgresql", "redis-discourse", "nginx", "discourse"]:
            forum.wait_for_unit(unit + ".service", timeout=900)
        forum.wait_until_succeeds("curl -fsS https://${domain}/srv/status | grep -iq ok", timeout=900)
        forum.succeed("curl -fsSI http://${domain}/ | grep -i '^location: https://${domain}/'")
        forum.succeed("sshd -T -f /etc/ssh/sshd_config | grep -Fx 'passwordauthentication no'")
        forum.succeed("for f in /var/lib/cinch-secrets/{admin,smtp,key}; do test \"$(stat -c %a:%U:%G $f)\" = 640:root:discourse || exit 1; done")

    forum.start()
    ready()
    forum.succeed(
        "curl -fsS https://${domain}/session/csrf -c cookie -H 'Accept: application/json' | jq -er '\"X-CSRF-Token: \" + .csrf' > token",
        "curl -fsS https://${domain}/session -b cookie -H @token -H 'Accept: application/json' -d 'login=cinch_admin' -d 'password=${password}' | jq -e '.user.username == \"cinch_admin\"'",
    )
    forum.succeed("touch /var/lib/discourse/uploads/cinch-persistence-test")
    forum.shutdown()
    forum.start()
    ready()
    forum.succeed("test -f /var/lib/discourse/uploads/cinch-persistence-test")
  '';
}
