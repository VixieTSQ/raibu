{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-unstable";
  };

  outputs =
    {
      self,
      nixpkgs,
      ...
    }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ self.overlays.default ];
      };
    in
    {
      overlays.default = pkgs: prev: {
        raibu-node = pkgs.callPackage ./raibu-node/default.nix { };
      };
      packages.${system} = {
        raibu-node = pkgs.raibu-node;
      };

      devShells."x86_64-linux".default = pkgs.mkShell {
        packages = with pkgs; [
          pkg-config
          openssl
          nodejs
          stripe-cli
        ];
      };
    };
}
