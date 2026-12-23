{ pkgs, ... }:
let
  receive = pkgs.writeShellScript "receive-cinch-site" ''
    export PATH=${pkgs.lib.makeBinPath [ pkgs.curl ]}
    ulimit -v 1048576
    exec ${pkgs.coreutils}/bin/timeout 600 ${pkgs.python3}/bin/python3 -I ${./receive-site.py}
  '';
in {
  users.groups.cinch-site = {};
  users.users.cinch-site = {
    isSystemUser = true;
    group = "cinch-site";
    home = "/var/empty";
    shell = pkgs.bash;
    openssh.authorizedKeys.keys = [
      ''restrict,command="${receive}" ${pkgs.lib.removeSuffix "\n" (builtins.readFile ./website-deploy.pub)}''
    ];
  };
  environment.etc."cinch-site-ca.pem".source = ./site-ca.pem;
  environment.etc."cinch-site-receive".source = receive;
  systemd.tmpfiles.rules = [
    "d /srv/cinch 0755 cinch-site cinch-site -"
    "d /srv/cinch/releases 0755 cinch-site cinch-site -"
    "f /srv/cinch/.deploy.lock 0600 cinch-site cinch-site -"
  ];
}
