{ hardware ? ./hardware-configuration.nix, operator ? ./operator.pub }: {
  imports = [ hardware ./base.nix ];
  networking.hostName = "cinch";
  networking.useDHCP = true;
  zramSwap.enable = true;
  users.users.root.openssh.authorizedKeys.keyFiles = [ operator ];
}
