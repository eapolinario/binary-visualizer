{
  description = "Binary Visualizer — 2D/3D/minimap binary file visualizer (Rust + WASM + Python)";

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
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
        "x86_64-darwin"
      ];

      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ (import rust-overlay) ];
            };
            rustToolchain = pkgs.rust-bin.stable.latest.default.override {
              extensions = [
                "clippy"
                "rustfmt"
                "rust-analyzer"
                "rust-src"
              ];
              targets = [ "wasm32-unknown-unknown" ];
            };
            rustPlatform = pkgs.makeRustPlatform {
              cargo = rustToolchain;
              rustc = rustToolchain;
            };
          in
          f {
            inherit
              pkgs
              system
              rustToolchain
              rustPlatform
              ;
          }
        );
    in
    {
      packages = forAllSystems (
        {
          pkgs,
          rustPlatform,
          ...
        }:
        let
          fs = pkgs.lib.fileset;
          rustSrc = fs.toSource {
            root = ./.;
            fileset = fs.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./crates
              ./wasm
            ];
          };
        in
        {
          default = rustPlatform.buildRustPackage {
            pname = "binary-visualizer";
            version = "0.1.0";
            src = rustSrc;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "binary-visualizer-cli"
            ];
            cargoTestFlags = [ "--workspace" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
          };
        }
      );

      devShells = forAllSystems (
        {
          pkgs,
          rustToolchain,
          ...
        }:
        {
          default = pkgs.mkShell {
            name = "binary-visualizer";
            packages = [
              rustToolchain
              pkgs.wasm-pack
              pkgs.wasm-bindgen-cli
              pkgs.just
              pkgs.python3
              pkgs.uv
              pkgs.ruff
              pkgs.ffmpeg
              pkgs.pkg-config
            ];
          };
        }
      );
    };
}
