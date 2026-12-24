{
  lib,
  fetchurl,
  rustPlatform,
  nodejs_24,
  pkg-config,
  wrapGAppsHook3,
  writeText,
  dbus,
  gtk3,
  mpv-unwrapped,
  openssl,
  webkitgtk_4_1,
  xdg-utils,
}:

let
  # Lets npm install from the store. The checksums are those of the lock file, so there
  # is no other one to keep up to date.
  fromStore =
    module:
    if module ? resolved && !(module.link or false) then
      module
      // {
        resolved = "file:${
          fetchurl {
            url = module.resolved;
            hash = module.integrity;
          }
        }";
      }
    else
      module;
  lock = lib.importJSON ../../package-lock.json;
  offlineLock = writeText "package-lock.json" (
    builtins.toJSON (lock // { packages = lib.mapAttrs (_: fromStore) lock.packages; })
  );
in
rustPlatform.buildRustPackage {
  pname = "maggi-stream";
  inherit (lib.importJSON ../../package.json) version;

  src = ../..;
  cargoLock.lockFile = ../../Cargo.lock;
  cargoBuildFlags = [ "--package=maggi-stream-desktop" ];
  buildFeatures = [ "custom-protocol" ];
  # They need a screen and a network, the workflows run them.
  doCheck = false;

  nativeBuildInputs = [
    nodejs_24
    pkg-config
    wrapGAppsHook3
  ];
  buildInputs = [
    dbus
    gtk3
    openssl
    webkitgtk_4_1
  ];

  preBuild = ''
    export HOME=$TMPDIR
    cp --no-preserve=mode ${offlineLock} package-lock.json
    npm ci --offline --ignore-scripts --no-audit --no-fund
    patchShebangs node_modules
    npm run frontend:build --workspace @maggi-stream/desktop
  '';

  installPhase = ''
    runHook preInstall
    bash packaging/linux/stage.sh maggi-stream target/*/release/maggi-stream $out
    runHook postInstall
  '';

  preFixup = ''
    gappsWrapperArgs+=(
      --set-default MAGGI_MPV ${lib.getExe mpv-unwrapped}
      --suffix PATH : ${lib.makeBinPath [ xdg-utils ]}
    )
  '';

  meta = {
    description = "Jellyfin player with live picture enhancement";
    homepage = "https://github.com/N0tMaggi/maggi-stream";
    license = lib.licenses.asl20;
    mainProgram = "maggi-stream";
    platforms = [ "x86_64-linux" ];
  };
}
