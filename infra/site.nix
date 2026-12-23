# Import alongside the live Cloudflare-only edge module on cinch.
{ ... }:
let
  tls = {
    forceSSL = true;
    sslCertificate = "/var/lib/cinch-tls/site.crt";
    sslCertificateKey = "/var/lib/cinch-tls/site.key";
  };
  guard = ''
    if ($cinch_origin_allowed = 0) { return 403; }
    if ($ssl_server_name != $host) { return 421; }
  '';
in {
  systemd.tmpfiles.rules = [ "z /var/lib/cinch-tls/site.key 0640 root nginx -" ];
  services.nginx.virtualHosts = {
    "www.cinch.systems" = tls // {
      extraConfig = guard + ''
        return 308 https://cinch.systems$request_uri;
      '';
    };
    "cinch.systems" = tls // {
      root = "/srv/cinch/current";
      extraConfig = guard + ''
        error_page 404 /404.html;
        absolute_redirect off;
        gzip on;
        gzip_types text/css application/javascript application/json application/wasm image/svg+xml;
        gzip_vary on;
      '';
      locations."/".tryFiles = "$uri $uri/ =404";
      locations."= /install.sh".extraConfig = ''
        types { }
        default_type "text/plain; charset=utf-8";
        add_header Cache-Control "public, max-age=300, must-revalidate";
      '';
    };
  };
}
