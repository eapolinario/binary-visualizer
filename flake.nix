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
          in
          f { inherit pkgs system; }
        );
    in
    {
      packages = forAllSystems (
        { pkgs, ... }:
        {
          default =
            if builtins.pathExists ./Cargo.lock && builtins.pathExists ./Cargo.toml then
              pkgs.rustPlatform.buildRustPackage {
                pname = "binary-visualizer";
                version = "0.1.0";
                src = ./.;
                cargoLock.lockFile = ./Cargo.lock;
                cargoBuildFlags = [
                  "-p"
                  "binary-visualizer-cli"
                ];
                cargoTestFlags = [ "--workspace" ];
                nativeBuildInputs = [ pkgs.pkg-config ];
              }
            else
              pkgs.stdenv.mkDerivation {
                pname = "binary-visualizer";
                version = "0.1.0";
                dontUnpack = true;
                installPhase = ''
                  mkdir -p $out/share/doc/binary-visualizer
                  cat > $out/share/doc/binary-visualizer/README <<'EOF'
                  binary-visualizer stub package: root Cargo.toml and Cargo.lock are not present on this branch yet.
                  EOF
                '';
              };
        }
      );

      devShells = forAllSystems (
        { pkgs, ... }:
        let
          rustToolchain = pkgs.rust-bin.stable.latest.default.override {
            extensions = [
              "clippy"
              "rustfmt"
              "rust-analyzer"
              "rust-src"
            ];
            targets = [ "wasm32-unknown-unknown" ];
          };
        in
        {
          default = pkgs.mkShell {
            name = "binary-visualizer";
            packages = [
              rustToolchain
              pkgs.wasm-pack
              pkgs.wasm-bindgen-cli
              pkgs.just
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
