{
  description = "Cavegame Rust monorepo with client/server workspace and Cloudflare worker tooling";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
    flake-parts.inputs.nixpkgs-lib.follows = "nixpkgs";
    crane.url = "github:ipetkov/crane";
    fenix.url = "github:nix-community/fenix";
    fenix.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = inputs@{ self, flake-parts, nixpkgs, crane, fenix, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-darwin"
        "x86_64-linux"
      ];

      perSystem = { pkgs, system, lib, self', ... }:
        let
          toolchain = with fenix.packages.${system}; combine [
            stable.cargo
            stable.clippy
            stable.rust-analyzer
            stable.rust-src
            stable.rustc
            stable.rustfmt
            targets.wasm32-unknown-unknown.stable.rust-std
          ];

          craneLib = (crane.mkLib pkgs).overrideToolchain toolchain;
          src = craneLib.cleanCargoSource ./.;

          commonArgs = {
            inherit src;
            cargoLock = ./Cargo.lock;
            strictDeps = true;
            nativeBuildInputs = with pkgs; [
              pkg-config
            ];
            buildInputs =
              with pkgs;
              [
                openssl
              ]
              ++ lib.optionals pkgs.stdenv.isDarwin [
                libiconv
              ];
          };

          cargoArtifacts = craneLib.buildDepsOnly commonArgs;
        in
        {
          packages = {
            default = self'.packages.client;

            client = craneLib.buildPackage (commonArgs // {
              pname = "cavegame-client";
              cargoArtifacts = cargoArtifacts;
              cargoExtraArgs = "-p client";
            });

            server = craneLib.buildPackage (commonArgs // {
              pname = "cavegame-server";
              cargoArtifacts = cargoArtifacts;
              cargoExtraArgs = "-p server --target wasm32-unknown-unknown";
              CARGO_BUILD_TARGET = "wasm32-unknown-unknown";
              doCheck = false;
              installPhase = ''
                mkdir -p $out/lib
                cp target/wasm32-unknown-unknown/release/server.wasm $out/lib/server.wasm
              '';
            });
          };

          checks = {
            inherit (self'.packages) client server;

            fmt = craneLib.cargoFmt {
              inherit src;
            };

            clippy = craneLib.cargoClippy (commonArgs // {
              cargoArtifacts = cargoArtifacts;
              cargoClippyExtraArgs = "--workspace --all-targets -- -D warnings";
            });
          };

          devShells.default = pkgs.mkShell {
            packages = with pkgs; [
              toolchain
              binaryen
              nodejs_22
              openssl
              pkg-config
              wasm-bindgen-cli
            ];

            RUST_SRC_PATH = "${toolchain}/lib/rustlib/src/rust/library";
            CARGO_BUILD_TARGET = "wasm32-unknown-unknown";

            shellHook = ''
              echo "cargo check --workspace"
              echo "cargo run -p client"
              echo "cargo build -p server --target wasm32-unknown-unknown"
              echo "use 'nix develop .#cloudflare' when you need Wrangler"
              echo "copy server/wrangler.toml.example to server/wrangler.toml when you add workers-rs glue"
            '';
          };

          devShells.cloudflare = pkgs.mkShell {
            packages = with pkgs; [
              toolchain
              binaryen
              nodejs_22
              openssl
              pkg-config
              wasm-bindgen-cli
            ];

            RUST_SRC_PATH = "${toolchain}/lib/rustlib/src/rust/library";
            CARGO_BUILD_TARGET = "wasm32-unknown-unknown";

            shellHook = ''
              echo "cargo check --workspace"
              echo "cargo run -p client"
              echo "cargo build -p server --target wasm32-unknown-unknown"
              echo "use 'npx wrangler@latest dev --remote' or 'npm exec wrangler -- dev --remote'"
              echo "use 'npx wrangler@latest deploy' to deploy"
              echo "copy server/wrangler.toml.example to server/wrangler.toml if it is missing"
            '';
          };
        };
    };
}
