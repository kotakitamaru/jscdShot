#!/usr/bin/env sh
set -eu

REPO="kotakitamaru/jscdShot"
BIN_NAME="jscdShot"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

if [ "$OS" != "Linux" ]; then
    echo "Unsupported OS: $OS (currently Linux/Wayland only)" >&2
    exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

mkdir -p "$INSTALL_DIR"

install_prebuilt() {
    case "$ARCH" in
        x86_64|amd64) ASSET="${BIN_NAME}-linux-x86_64.tar.gz" ;;
        *) return 1 ;;
    esac

    URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
    echo "Downloading ${BIN_NAME} (${ARCH})..."
    if ! curl -fsSL "$URL" -o "${TMP_DIR}/${ASSET}"; then
        return 1
    fi

    tar -xzf "${TMP_DIR}/${ASSET}" -C "$TMP_DIR"
    install -m 755 "${TMP_DIR}/${BIN_NAME}" "${INSTALL_DIR}/${BIN_NAME}"
}

install_from_source() {
    if ! command -v cargo >/dev/null 2>&1 || ! command -v git >/dev/null 2>&1; then
        echo "No prebuilt release found for ${ARCH}, and 'git'/'cargo' are not installed." >&2
        exit 1
    fi

    echo "Building ${BIN_NAME} from source..."
    git clone --depth 1 "https://github.com/${REPO}.git" "${TMP_DIR}/src"
    (cd "${TMP_DIR}/src" && cargo build --release --locked)
    install -m 755 "${TMP_DIR}/src/target/release/${BIN_NAME}" "${INSTALL_DIR}/${BIN_NAME}"
}

if ! install_prebuilt; then
    echo "Prebuilt binary unavailable; falling back to source build..."
    install_from_source
fi

echo "Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"

case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
        echo "Note: ${INSTALL_DIR} is not in your PATH. Add:"
        echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
        ;;
esac
