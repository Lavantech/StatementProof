{
  description = "Development shell for StatementProof";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      inherit (nixpkgs) lib;

      systems = [
        "aarch64-darwin"
        "x86_64-linux"
        "aarch64-linux"
      ];

      forEachSystem =
        build:
        lib.genAttrs systems (
          system:
          build (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );

      versionNeededBy =
        script: lib.head (builtins.match ".*\nversion=([0-9.]+)\n.*" (builtins.readFile script));

      neededBy =
        script: tool:
        let
          needed = versionNeededBy script;
        in
        lib.throwIf (tool.version != needed) ''
          nixpkgs has ${tool.pname} ${tool.version}, but ${baseNameOf script} needs ${needed}.
          Run "nix flake update nixpkgs", or change the version in the script, ci.yml and CONTRIBUTING.md.
        '' tool;
    in
    {
      devShells = forEachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = [
            ((pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml).override (toolchain: {
              extensions = toolchain.extensions ++ [
                "rust-analyzer"
                "rust-src"
              ];
            }))
            (neededBy ./scripts/check_dependencies.sh pkgs.cargo-deny)
            (neededBy ./scripts/check_tests_notice_broken_code.sh pkgs.cargo-mutants)
          ];
        };
      });

      checks = forEachSystem (pkgs: {
        shell = self.devShells.${pkgs.stdenv.hostPlatform.system}.default;
      });

      formatter = forEachSystem (pkgs: pkgs.nixfmt);
    };
}
