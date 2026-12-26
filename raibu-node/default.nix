{
  pkg-config,
  openssl,
  rustPlatform,
}:
rustPlatform.buildRustPackage {
  pname = "raibu-node";
  version = "0.1.0";

  src = ./.;

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [
    pkg-config
  ];
  buildInputs = [
    openssl
  ];

  doCheck = false;
}
