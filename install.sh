#!/bin/sh
set -eu

REPOSITORY="raloonsoc/loom"
RELEASE_URL="https://github.com/${REPOSITORY}/releases/latest/download"
MACOS_ASSET="Loom-macos-universal.tar.gz"
LINUX_ASSET="Loom-linux-x86_64.tar.gz"
MACOS_APPLICATIONS="${HOME}/Applications"
MACOS_APP="${MACOS_APPLICATIONS}/Loom.app"
LINUX_BIN_DIR="${HOME}/.local/bin"
LINUX_DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
LINUX_BINARY="${LINUX_BIN_DIR}/loom"
LINUX_DESKTOP_ENTRY="${LINUX_DATA_DIR}/applications/loom.desktop"
LINUX_ICON="${LINUX_DATA_DIR}/icons/hicolor/256x256/apps/loom.png"

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

download() {
    command -v curl >/dev/null 2>&1 || fail "curl is required"
    printf 'Downloading %s\n' "$1"
    curl --proto '=https' --tlsv1.2 -fsSL "${RELEASE_URL}/$1" -o "$2"
}

install_macos() {
    download "${MACOS_ASSET}" "${workdir}/loom.tar.gz"
    tar -xzf "${workdir}/loom.tar.gz" -C "${workdir}"
    mkdir -p "${MACOS_APPLICATIONS}"
    rm -rf "${MACOS_APP}"
    mv "${workdir}/Loom.app" "${MACOS_APP}"
    printf 'Installed Loom in %s\n' "${MACOS_APP}"
}

uninstall_macos() {
    rm -rf "${MACOS_APP}"
}

install_linux() {
    [ "$(uname -m)" = "x86_64" ] || fail "Loom only ships Linux builds for x86_64"
    download "${LINUX_ASSET}" "${workdir}/loom.tar.gz"
    tar -xzf "${workdir}/loom.tar.gz" -C "${workdir}"
    mkdir -p "${LINUX_BIN_DIR}" "$(dirname "${LINUX_DESKTOP_ENTRY}")" "$(dirname "${LINUX_ICON}")"
    rm -f "${LINUX_BINARY}"
    cp "${workdir}/loom/loom" "${LINUX_BINARY}"
    chmod 755 "${LINUX_BINARY}"
    sed "s|^Exec=.*|Exec=${LINUX_BINARY}|" "${workdir}/loom/loom.desktop" > "${LINUX_DESKTOP_ENTRY}"
    cp "${workdir}/loom/loom.png" "${LINUX_ICON}"
    refresh_linux_launcher
    printf 'Installed Loom in %s\n' "${LINUX_BINARY}"
}

uninstall_linux() {
    rm -f "${LINUX_BINARY}" "${LINUX_DESKTOP_ENTRY}" "${LINUX_ICON}"
    refresh_linux_launcher
}

refresh_linux_launcher() {
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q "${LINUX_DATA_DIR}/icons/hicolor" >/dev/null 2>&1 || true
    fi
}

main() {
    action="install"
    for argument in "$@"; do
        case "${argument}" in
            --uninstall) action="uninstall" ;;
            *) fail "unknown option ${argument}" ;;
        esac
    done

    case "$(uname -s)" in
        Darwin) platform="macos" ;;
        Linux) platform="linux" ;;
        *) fail "unsupported operating system $(uname -s); on Windows use install.ps1" ;;
    esac

    if [ "${action}" = "uninstall" ]; then
        "uninstall_${platform}"
        printf 'Uninstalled Loom. Your settings and cache were kept.\n'
        return
    fi

    workdir="$(mktemp -d)"
    trap 'rm -rf "${workdir}"' EXIT
    "install_${platform}"
}

main "$@"
