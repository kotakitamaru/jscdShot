#!/usr/bin/env sh
set -eu

REPO="kotakitamaru/jscdShot"
BIN_NAME="jscdShot"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

if [ "$OS" != "Linux" ]; then
    echo "No prebuilt ${BIN_NAME} binary for ${OS} (${ARCH})." >&2
    echo "See https://github.com/${REPO}#build-from-source to build from source." >&2
    exit 1
fi

case "$ARCH" in
    x86_64|amd64) ASSET="${BIN_NAME}-linux-x86_64.tar.gz" ;;
    *)
        echo "No prebuilt ${BIN_NAME} binary for Linux (${ARCH})." >&2
        echo "See https://github.com/${REPO}#build-from-source to build from source." >&2
        exit 1
        ;;
esac

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
echo "Downloading ${BIN_NAME} (${ARCH})..."
if ! curl -fsSL "$URL" -o "${TMP_DIR}/${ASSET}"; then
    echo "Failed to download prebuilt release (${URL})." >&2
    echo "Check https://github.com/${REPO}/releases or build from source:" >&2
    echo "  https://github.com/${REPO}#build-from-source" >&2
    exit 1
fi

mkdir -p "$INSTALL_DIR"
tar -xzf "${TMP_DIR}/${ASSET}" -C "$TMP_DIR"
install -m 755 "${TMP_DIR}/${BIN_NAME}" "${INSTALL_DIR}/${BIN_NAME}"

echo "Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"

# Older Plasma 6 versions (6.4 and earlier at least) only grant screenshot access to binaries whose desktop file requests it.
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$APPS_DIR"
cat > "${APPS_DIR}/${BIN_NAME}.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${BIN_NAME}
Comment=Screenshot and annotation tool
Exec=$(cd "$INSTALL_DIR" && pwd -P)/${BIN_NAME}
Icon=applets-screenshooter
Categories=Utility;
StartupNotify=false
X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2
EOF
echo "Installed desktop entry to ${APPS_DIR}/${BIN_NAME}.desktop"

case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
        echo "Note: ${INSTALL_DIR} is not in your PATH. Add:"
        echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
        ;;
esac
