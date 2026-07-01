{
  description = "NES emulator — learning project";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { nixpkgs, ... }: let
    pkgs = nixpkgs.legacyPackages.x86_64-linux;
  in {
    devShells.x86_64-linux.default = pkgs.mkShell {
      packages = with pkgs; [
        rustup
        rust-analyzer
        cargo
        gcc
        pkg-config
        alsa-lib
        udev
        vulkan-loader
      ];

      shellHook = ''
        export RUSTUP_HOME="$PWD/.rustup"
        export CARGO_HOME="$PWD/.cargo"
        if [ ! -f "$RUSTUP_HOME/settings.toml" ]; then
          rustup toolchain install stable --profile minimal --no-self-update
          rustup default stable
        fi
        export PATH="$CARGO_HOME/bin:$PATH"
        echo "🕹️  NES emulator 开发环境就绪"
        echo "  cargo build     # 编译"
        echo "  cargo test      # 测试"
        echo "  cargo run       # 运行"
      '';
    };
  };
}
