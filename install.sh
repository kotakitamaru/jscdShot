#!/usr/bin/env sh
# Installs the latest release, or a local build when run as `./install.sh --local`.
set -eu

REPO="kotakitamaru/jscdShot"
NAME="jscdShot"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="${DATA_DIR}/applications"
ICONS_DIR="${DATA_DIR}/icons/hicolor/scalable/apps"

fail() {
    echo "$1" >&2
    echo "See https://github.com/${REPO}#build-from-source to build from source." >&2
    exit 1
}

if [ "${1:-}" = "--local" ]; then
    ROOT="$(cd "$(dirname "$0")" && pwd)"
    BINARY="${ROOT}/target/release/${NAME}"
    ICON="${ROOT}/assets/${NAME}.svg"
    [ -f "$BINARY" ] || fail "No local build found. Run: cargo build --release --locked"
else
    PLATFORM="$(uname -s)-$(uname -m)"
    case "$PLATFORM" in
        Linux-x86_64|Linux-amd64) ASSET="${NAME}-linux-x86_64.tar.gz" ;;
        *) fail "No prebuilt ${NAME} binary for ${PLATFORM}." ;;
    esac

    TMP_DIR="$(mktemp -d)"
    trap 'rm -rf "$TMP_DIR"' EXIT

    URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
    echo "Downloading ${URL}"
    curl -fsSL "$URL" -o "${TMP_DIR}/${ASSET}" || fail "Failed to download the prebuilt release."
    curl -fsSL "${URL}.sha256" -o "${TMP_DIR}/${ASSET}.sha256" || fail "Failed to download the checksum."
    (cd "$TMP_DIR" && sha256sum -c "${ASSET}.sha256" >/dev/null) || fail "The download is damaged."
    tar -xzf "${TMP_DIR}/${ASSET}" -C "$TMP_DIR"
    BINARY="${TMP_DIR}/${NAME}"
    ICON="${TMP_DIR}/${NAME}.svg"
fi

# Replaced in one step, so an interrupted install never leaves a broken binary.
install -Dm755 "$BINARY" "${INSTALL_DIR}/${NAME}.new"
mv -f "${INSTALL_DIR}/${NAME}.new" "${INSTALL_DIR}/${NAME}"
echo "Installed ${INSTALL_DIR}/${NAME}"

# Releases up to v0.2.0 do not include the icon.
if [ -f "$ICON" ]; then
    install -Dm644 "$ICON" "${ICONS_DIR}/${NAME}.svg"
    # Makes desktops ignore an icon cache written before this install.
    touch "${DATA_DIR}/icons/hicolor"
    echo "Installed ${ICONS_DIR}/${NAME}.svg"
fi

# Plasma 6.4 and older only grant screenshot access to binaries whose desktop file requests it.
mkdir -p "$APPS_DIR"
cat > "${APPS_DIR}/${NAME}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${NAME}
Comment=Screenshot and annotation tool
Exec=$(cd "$INSTALL_DIR" && pwd -P)/${NAME}
Icon=${NAME}
Categories=Utility;
StartupNotify=false
X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2
EOF
echo "Installed ${APPS_DIR}/${NAME}.desktop"

case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *) echo "Note: ${INSTALL_DIR} is not in your PATH. Add: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac
