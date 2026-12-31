# BlindFB as a Nix package, for Sona Linux (sonalinux.com) and other NixOS systems.
# Try it with: nix-build -E 'with import <nixpkgs> { }; callPackage ./package.nix { }'
# When a git dependency in Cargo.lock moves, its outputHashes line moves with it.
# When BACKEND_VERSION moves, so does the hash of the backend below.
{ lib, stdenvNoCC, fetchurl, rustPlatform, cmake, pkg-config, makeWrapper, wrapGAppsHook3, copyDesktopItems
, makeDesktopItem, wxwidgets_3_3, gtk3, libpng, libjpeg, libtiff, expat, libxkbcommon, libxtst
, libGL, libGLU, openssl, gst_all_1, xdg-utils }:

let
  backendVersion = lib.head (builtins.match ".*BACKEND_VERSION: &str = \"([^\"]+)\".*"
    (builtins.readFile ./crates/core/src/backend.rs));
  # The facebook-cli release that BlindFB otherwise downloads the first time it starts.
  backend = stdenvNoCC.mkDerivation {
    pname = "blindfb-backend";
    version = backendVersion;
    src = fetchurl {
      url = "https://github.com/serrebidev/facebook-cli/releases/download/v${backendVersion}/fb-x86_64-linux.tar.gz";
      hash = "sha256-WTa5YZxGnwwvypi9M607G1eIgi4MzCeTiGbGCeW6zHI=";
    };
    sourceRoot = ".";
    installPhase = "install -Dm755 $(find . -name fb -type f) $out/bin/fb";
    meta = {
      license = lib.licenses.mit;
      sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    };
  };
in
rustPlatform.buildRustPackage {
  pname = "blindfb";
  version = (lib.importTOML ./Cargo.toml).workspace.package.version;
  src = lib.cleanSource ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
    outputHashes = {
      "ntfs-0.4.0" = "sha256-k65k/HN46shLuRIjAa4Me5taVh8WPKqVEIvTwTI/55I=";
      "ship-shape-0.6.0" = "sha256-sjPmjwSjkaC8BcK7QZQ9SxCkhZ255JApnCknsUXfsvI=";
      "shipfitter-0.2.5" = "sha256-5LtWCIrtbfOqKzBwZga0BivcanYtKD7DLIcoqIQqGWA=";
    };
  };
  cargoBuildFlags = [ "-p" "blindfb" ];
  # The release workflow runs the tests; some of them need the network.
  doCheck = false;

  nativeBuildInputs = [ cmake pkg-config rustPlatform.bindgenHook makeWrapper wrapGAppsHook3 copyDesktopItems ];
  # No gst-plugins-bad: with it wxWidgets wants libgstplayer, which wxdragon-sys never links.
  buildInputs = [ gtk3 libpng libjpeg libtiff expat libxkbcommon libxtst libGL libGLU openssl ]
    ++ (with gst_all_1; [ gstreamer gst-plugins-base gst-plugins-good gst-libav ]);
  dontUseCmakeConfigure = true;

  # wxdragon-sys downloads wxWidgets unless it is given the source.
  preBuild = ''
    cp -r ${wxwidgets_3_3.src} "$NIX_BUILD_TOP/wxWidgets"
    chmod -R u+w "$NIX_BUILD_TOP/wxWidgets"
    export WXWIDGETS_DIR="$NIX_BUILD_TOP/wxWidgets"
    # nixpkgs asks these crates for system libraries; build the ones they carry, as releases do.
    unset AWS_LC_SYS_USE_SYSTEM LIBSQLITE3_SYS_USE_PKG_CONFIG
  '';

  desktopItems = [
    (makeDesktopItem {
      name = "blindfb";
      desktopName = "BlindFB";
      comment = "Facebook and Messenger for screen reader users";
      exec = "blindfb";
      categories = [ "Network" ];
    })
  ];

  preFixup = ''
    gappsWrapperArgs+=(--set-default BLINDFB_FB ${backend}/bin/fb --suffix PATH : ${lib.makeBinPath [ xdg-utils ]})
  '';

  meta = {
    description = "Accessible Facebook and Messenger client for screen reader users";
    homepage = "https://github.com/serrebidev/BlindFB";
    license = lib.licenses.mit;
    mainProgram = "blindfb";
    platforms = [ "x86_64-linux" ];
  };
}
