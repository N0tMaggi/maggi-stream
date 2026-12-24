{
  description = "Jellyfin player with live picture enhancement";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { nixpkgs, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      apps = {
        maggi-stream = pkgs.callPackage ./packaging/nix/maggi-stream.nix { };
        maggi-stream-lite = pkgs.callPackage ./packaging/nix/maggi-stream-lite.nix { };
      };
    in
    {
      packages.${system} = apps // {
        default = apps.maggi-stream;
      };

      apps.${system} = builtins.mapAttrs (_: app: {
        type = "app";
        program = pkgs.lib.getExe app;
        meta = { inherit (app.meta) description; };
      }) (apps // { default = apps.maggi-stream; });

      checks.${system} = apps;

      devShells.${system}.default = pkgs.mkShell {
        inputsFrom = builtins.attrValues apps;
        packages = [
          pkgs.clippy
          pkgs.mpv-unwrapped
          pkgs.rustfmt
        ];
      };
    };
}
