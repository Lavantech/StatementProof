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

      versionInScript =
        script: lib.head (builtins.match ".*\nversion=([0-9.]+)\n.*" (builtins.readFile script));

      exactly =
        needed: source: tool:
        lib.throwIf (tool.version != needed) ''
          nixpkgs has ${tool.pname} ${tool.version}, but ${baseNameOf source} needs ${needed}.
          Run "nix flake update nixpkgs", or change the version there, in ci.yml, in CONTRIBUTING.md and in the dev container.
        '' tool;

      neededBy = script: exactly (versionInScript script) script;

      prekSettings = ./prek.toml;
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
            (neededBy ./scripts/write_licenses.sh pkgs.cargo-about)
            pkgs.jq
            (exactly (lib.importTOML prekSettings).minimum_prek_version prekSettings pkgs.prek)
          ];
        };
      });

      checks = forEachSystem (pkgs: {
        shell = self.devShells.${pkgs.stdenv.hostPlatform.system}.default;
      });

      formatter = forEachSystem (pkgs: pkgs.nixfmt);
    };
}
