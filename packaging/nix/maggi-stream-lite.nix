{
  lib,
  rustPlatform,
  makeBinaryWrapper,
  pkg-config,
  dbus,
  fontconfig,
  libxkbcommon,
  mpv-unwrapped,
  openssl,
  xdg-utils,
}:

rustPlatform.buildRustPackage {
  pname = "maggi-stream-lite";
  inherit (lib.importJSON ../../package.json) version;

  src = ../..;
  cargoLock.lockFile = ../../Cargo.lock;
  cargoBuildFlags = [ "--package=maggi-stream-lite" ];
  # They need a screen and a network, the workflows run them.
  doCheck = false;

  nativeBuildInputs = [
    makeBinaryWrapper
    pkg-config
  ];
  buildInputs = [
    dbus
    fontconfig
    libxkbcommon
    openssl
  ];

  installPhase = ''
    runHook preInstall
    bash packaging/linux/stage.sh maggi-stream-lite target/*/release/maggi-stream-lite $out
    runHook postInstall
  '';

  postFixup = ''
    wrapProgram $out/bin/maggi-stream-lite \
      --set-default MAGGI_MPV ${lib.getExe mpv-unwrapped} \
      --suffix PATH : ${lib.makeBinPath [ xdg-utils ]}
  '';

  meta = {
    description = "Jellyfin player with live picture enhancement and little memory use";
    homepage = "https://github.com/N0tMaggi/maggi-stream";
    license = lib.licenses.asl20;
    mainProgram = "maggi-stream-lite";
    platforms = [ "x86_64-linux" ];
  };
}
