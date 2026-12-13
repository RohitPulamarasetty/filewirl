#!/bin/sh
# Filewirl installer for macOS and 64-bit x86 Linux.
#
# Run it with the command on https://filewirl.vercel.app/download, which checks
# this file against its published SHA-256 before running it.
#
# What it does: downloads one release package from GitHub, checks it against the
# SHA-256 written below, and installs it. Running it again upgrades or repairs.
#   macOS          Filewirl.app into Applications
#   Debian/Ubuntu  the DEB, through apt
#   Fedora and co. the RPM, through dnf or zypper
#   other Linux    the AppImage, as ~/Applications/Filewirl.AppImage
# It changes no security setting and sends nothing anywhere. The packages are
# not notarized by Apple or signed with a paid certificate.
#
# Options (environment):
#   FILEWIRL_PACKAGE=appimage   Linux: use the AppImage even if apt or dnf exist
#   FILEWIRL_INSTALL_DIR=DIR    macOS and AppImage: install into DIR
#   FILEWIRL_NO_OPEN=1          macOS: do not open Filewirl afterwards
#   FILEWIRL_YES=1              Linux: let the package manager proceed unasked
set -eu

# Written by scripts/make-downloads-json.py from the published release.
VERSION="0.7.0"
DMG="Filewirl-0.7.0-macos-universal.dmg"
DMG_SHA256="b475c61b53ef5823d26fb0c2bed402e1871cec6d62eae3d93c9da383254d23b4"
DEB="Filewirl.Studio_0.7.0_amd64.deb"
DEB_SHA256="2f252fc03acc4041ea5548371edff7c608abac1ec617d08f4468df5dbfa2f4f9"
RPM="Filewirl.Studio-0.7.0-1.x86_64.rpm"
RPM_SHA256="7ac33868dcbc0e4884b8b1799e4e0c4c44bc5cc4d26bc24a906cad4ecea53290"
APPIMAGE="Filewirl.Studio_0.7.0_amd64.AppImage"
APPIMAGE_SHA256="00fb87ab03ad5f23fa2b6261feb4eb07e88581be05fb965cfb99a2b6a63a2738"

BASE="https://github.com/RohitPulamarasetty/filewirl/releases/download/v${VERSION}"
PAGE="https://filewirl.vercel.app/download"

say() { printf '%s\n' "$*"; }
die() { printf 'Filewirl installer: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "this system has no '$1'. Download Filewirl from $PAGE instead."; }

work=""
mounted=""
cleanup() {
  [ -z "$mounted" ] || hdiutil detach "$mounted" -quiet >/dev/null 2>&1 || true
  [ -z "$work" ] || rm -rf "$work"
}

# fetch NAME SHA256: download a release file and refuse anything else.
fetch() {
  say "Downloading $1..."
  curl -fL --proto '=https' --proto-redir '=https' --tlsv1.2 --progress-bar -o "$work/$1" "$BASE/$1" ||
    die "the download failed. Check your connection and try again."
  if [ "$(uname -s)" = "Darwin" ]; then
    actual=$(shasum -a 256 "$work/$1" | awk '{print $1}')
  else
    actual=$(sha256sum "$work/$1" | awk '{print $1}')
  fi
  [ "$actual" = "$2" ] || die "$1 does not match its published checksum. Nothing was installed."
}

install_macos() {
  major=$(sw_vers -productVersion | cut -d. -f1)
  [ "$major" -ge 13 ] || die "Filewirl needs macOS 13 or later (this Mac has $(sw_vers -productVersion))."
  for tool in shasum hdiutil ditto; do need "$tool"; done

  # Applications for everyone, or your own Applications folder if that is not writable.
  if [ -n "${FILEWIRL_INSTALL_DIR:-}" ]; then
    dest="$FILEWIRL_INSTALL_DIR"
  elif [ -w /Applications ]; then
    dest="/Applications"
  else
    dest="$HOME/Applications"
  fi
  mkdir -p "$dest"

  fetch "$DMG" "$DMG_SHA256"
  mounted="$work/mount"
  mkdir -p "$mounted"
  hdiutil attach "$work/$DMG" -nobrowse -readonly -mountpoint "$mounted" -quiet >/dev/null ||
    die "could not open the disk image."
  [ -d "$mounted/Filewirl.app" ] || die "Filewirl.app is not in the disk image."

  # Quit a running copy, then swap the new one in. The old copy is only removed
  # once the new one is in place.
  [ ! -e "$dest/Filewirl.app" ] ||
    osascript -e 'tell application id "io.github.rohitpulamarasetty.filewirl.dev" to quit' >/dev/null 2>&1 || true
  say "Installing into $dest..."
  rm -rf "$dest/.Filewirl.app.new" "$dest/.Filewirl.app.old"
  ditto "$mounted/Filewirl.app" "$dest/.Filewirl.app.new" || die "could not copy Filewirl into $dest."
  if [ -e "$dest/Filewirl.app" ]; then
    mv "$dest/Filewirl.app" "$dest/.Filewirl.app.old" || die "could not replace the installed copy."
  fi
  if ! mv "$dest/.Filewirl.app.new" "$dest/Filewirl.app"; then
    [ ! -e "$dest/.Filewirl.app.old" ] || mv "$dest/.Filewirl.app.old" "$dest/Filewirl.app"
    die "could not install into $dest. Your previous copy is unchanged."
  fi
  rm -rf "$dest/.Filewirl.app.old"

  say "Filewirl $VERSION is installed in $dest."
  [ -n "${FILEWIRL_NO_OPEN:-}" ] || open "$dest/Filewirl.app"
}

# Run a package manager command as root.
as_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  else
    need sudo
    sudo "$@"
  fi
}

install_linux() {
  machine=$(uname -m)
  case "$machine" in
    x86_64 | amd64) ;;
    *) die "Filewirl for Linux needs a 64-bit x86 computer; this one is $machine." ;;
  esac
  need sha256sum

  kind=${FILEWIRL_PACKAGE:-}
  if [ -z "$kind" ]; then
    if command -v apt-get >/dev/null 2>&1; then
      kind=deb
    elif command -v dnf >/dev/null 2>&1 || command -v zypper >/dev/null 2>&1; then
      kind=rpm
    else
      kind=appimage
    fi
  fi

  yes=""
  [ -z "${FILEWIRL_YES:-}" ] || yes="-y"
  # Package managers read the file as another user.
  chmod 755 "$work"
  case "$kind" in
    deb)
      need apt-get
      fetch "$DEB" "$DEB_SHA256"
      as_root apt-get install $yes "$work/$DEB" ||
        die "apt could not install the package. If it reported missing dependencies, run 'sudo apt update' and try again."
      say "Filewirl $VERSION is installed. Open Filewirl Studio from your applications."
      ;;
    rpm)
      fetch "$RPM" "$RPM_SHA256"
      if command -v dnf >/dev/null 2>&1; then
        as_root dnf install $yes "$work/$RPM" || die "dnf could not install the package."
      else
        need zypper
        as_root zypper install --allow-unsigned-rpm $yes "$work/$RPM" || die "zypper could not install the package."
      fi
      say "Filewirl $VERSION is installed. Open Filewirl Studio from your applications."
      ;;
    appimage)
      dest=${FILEWIRL_INSTALL_DIR:-$HOME/Applications}
      mkdir -p "$dest"
      fetch "$APPIMAGE" "$APPIMAGE_SHA256"
      chmod 755 "$work/$APPIMAGE"
      mv -f "$work/$APPIMAGE" "$dest/Filewirl.AppImage" || die "could not write into $dest."
      say "Filewirl $VERSION is saved as $dest/Filewirl.AppImage. Run it to start."
      ;;
    *) die "FILEWIRL_PACKAGE must be deb, rpm or appimage." ;;
  esac
}

# Everything runs from main, so a partly downloaded script does nothing.
main() {
  need curl
  case "$(uname -s)" in
    Darwin | Linux) ;;
    *) die "this installer is for macOS and Linux. Windows: $PAGE" ;;
  esac
  work=$(mktemp -d "${TMPDIR:-/tmp}/filewirl-install.XXXXXX")
  trap cleanup EXIT
  trap 'exit 130' INT TERM
  if [ "$(uname -s)" = "Darwin" ]; then
    install_macos
  else
    install_linux
  fi
}

main "$@"
