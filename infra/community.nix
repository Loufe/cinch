{ config, lib, pkgs, ... }:
let
  cfg = config.cinch;
  required = description: lib.mkOption { inherit description; type = lib.types.nonEmptyStr; };
in {
  options.cinch = {
    adminEmail = required "Forum operator and ACME contact";
    smtpHost = required "SMTP submission host with STARTTLS";
    smtpUser = required "SMTP account name";
    sender = lib.mkOption {
      type = lib.types.nonEmptyStr;
      default = "notifications@cinch.systems";
    };
    enableSite = lib.mkEnableOption "the production Astro site";
  };

  config = {
    networking.firewall.allowedTCPPorts = [ 80 443 ];
    security.acme.defaults.email = cfg.adminEmail;
    # For a fresh host only. Discourse checks the major version at evaluation.
    services.postgresql.package = pkgs.postgresql_15;
    systemd.tmpfiles.rules = [
      "d /var/lib/cinch-secrets 0750 root discourse -"
      "z /var/lib/cinch-secrets/admin 0640 root discourse -"
      "z /var/lib/cinch-secrets/smtp 0640 root discourse -"
      "z /var/lib/cinch-secrets/key 0640 root discourse -"
    ];
    services.discourse = {
      enable = true;
      hostname = "discuss.cinch.systems";
      secretKeyBaseFile = "/var/lib/cinch-secrets/key";
      enableACME = true;
      admin = {
        email = cfg.adminEmail;
        username = "cinch_admin";
        fullName = "Cinch Admin";
        passwordFile = "/var/lib/cinch-secrets/admin";
      };
      mail = {
        notificationEmailAddress = cfg.sender;
        contactEmailAddress = cfg.adminEmail;
        outgoing = {
          serverAddress = cfg.smtpHost;
          username = cfg.smtpUser;
          passwordFile = "/var/lib/cinch-secrets/smtp";
          port = 587;
          enableStartTLSAuto = true;
          opensslVerifyMode = "peer";
        };
      };
      siteSettings = {
        required.title = "Cinch";
        required.site_description = "Discuss the Cinch language, compiler and packages.";
        login.invite_only = lib.mkDefault true;
      };
    };

    services.nginx.virtualHosts."cinch.systems" = lib.mkIf cfg.enableSite {
      enableACME = true;
      forceSSL = true;
      root = "/srv/cinch/current";
      locations."/" = { tryFiles = "$uri $uri/ =404"; };
      locations."= /install.sh".extraConfig = ''
        types { }
        default_type "text/plain; charset=utf-8";
        add_header Cache-Control "public, max-age=300, must-revalidate";
      '';
    };
  };
}
