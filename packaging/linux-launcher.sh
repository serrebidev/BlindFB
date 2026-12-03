#!/bin/sh
set -eu

# Resolve a symlink (such as one in /usr/local/bin) to the real app folder.
app_dir=$(CDPATH= cd -- "$(dirname -- "$(readlink -f -- "$0")")" && pwd)

fail() {
    printf 'BlindFB: %s\n' "$1" >&2
    exit 1
}

# BlindFB itself needs GTK and GStreamer (every desktop has them); the media
# player also needs GStreamer's codec plugins, which minimal installs leave out.
if command -v dpkg-query >/dev/null 2>&1 && command -v apt-get >/dev/null 2>&1; then
    # Ubuntu and Debian.
    manager=$(command -v apt-get)
    install_options='install -y --no-install-recommends'
    packages='libgtk-3-0 gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav gstreamer1.0-x'
    installed() {
        dpkg-query -W -f='${db:Status-Status}\n' "$1" 2>/dev/null | grep -qx installed && return
        # Ubuntu 24.04 and Debian 13 renamed GTK; apt still accepts its older package name.
        [ "$1" = libgtk-3-0 ] && installed libgtk-3-0t64
    }
elif command -v rpm >/dev/null 2>&1 && command -v dnf >/dev/null 2>&1; then
    # Fedora.
    manager=$(command -v dnf)
    install_options='install -y'
    packages='gtk3 gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugin-libav'
    installed() {
        rpm -q --quiet "$1"
    }
else
    # Another distribution: start anyway, and say what video playback needs.
    manager=
    packages=
fi

dependencies_installed() {
    for package in $packages; do
        installed "$package" || return 1
    done
}

if [ -z "$manager" ]; then
    printf 'BlindFB: install GTK 3 and the GStreamer base, good and libav plugins if videos do not play.\n' >&2
elif ! dependencies_installed; then
    printf 'BlindFB needs to install its media libraries. Your system may ask for your password.\n' >&2
    install_dependencies() {
        if [ "$(id -u)" = 0 ]; then
            "$manager" $install_options $packages
        elif command -v pkexec >/dev/null 2>&1; then
            pkexec "$manager" $install_options $packages
        elif [ -t 0 ] && command -v sudo >/dev/null 2>&1; then
            sudo "$manager" $install_options $packages
        else
            return 1
        fi
    }
    install_dependencies || fail 'could not install the media libraries. Launch BlindFB from a terminal to try again.'
    dependencies_installed || fail 'the media libraries are still unavailable. Launch BlindFB from a terminal to try again.'
fi

exec "$app_dir/blindfb-bin" "$@"
