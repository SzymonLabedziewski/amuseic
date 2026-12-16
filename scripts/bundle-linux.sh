#!/usr/bin/env bash
set -euo pipefail

# Builds a self-contained Linux AppDir bundle containing AMuseic and
# amuseic-auth-helper. Populates Qt libraries/plugins with linuxdeploy when
# available, produces a portable .tar.gz, and builds .AppImage, .deb, and .rpm
# when the corresponding packaging tools are installed.

PROFILE="${1:-release}"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ARCH="$(uname -m)"
APPDIR="${ROOT_DIR}/target/Amuseic.AppDir"
DESKTOP_SRC="${ROOT_DIR}/bundle/linux/com.amuseic.app.desktop"
ICON_SVG_SRC="${ROOT_DIR}/bundle/macos/app-icon.svg"
ICON_PNG_SRC="${ROOT_DIR}/bundle/linux/com.amuseic.app.png"
NFPM_CFG="${ROOT_DIR}/bundle/linux/nfpm.yaml"

echo "==> Building amuseic-app and amuseic-auth-helper (${PROFILE})..."
if [[ "${PROFILE}" == "release" ]]; then
    cargo build --release -p amuseic-app -p amuseic-auth-helper
    BIN_DIR="${ROOT_DIR}/target/release"
else
    cargo build -p amuseic-app -p amuseic-auth-helper
    BIN_DIR="${ROOT_DIR}/target/debug"
fi

BIN_PATH="${BIN_DIR}/AMuseic"
HELPER_BIN_PATH="${BIN_DIR}/amuseic-auth-helper"

if [[ ! -f "${BIN_PATH}" ]]; then
    echo "Error: expected main binary at ${BIN_PATH}" >&2
    exit 1
fi
if [[ ! -f "${HELPER_BIN_PATH}" ]]; then
    echo "Error: expected auth helper binary at ${HELPER_BIN_PATH}" >&2
    exit 1
fi

echo "==> Assembling ${APPDIR}..."
rm -rf "${APPDIR}"
mkdir -p \
    "${APPDIR}/usr/bin" \
    "${APPDIR}/usr/share/applications" \
    "${APPDIR}/usr/share/icons/hicolor/scalable/apps" \
    "${APPDIR}/usr/share/icons/hicolor/512x512/apps"

cp "${BIN_PATH}" "${APPDIR}/usr/bin/AMuseic"
cp "${HELPER_BIN_PATH}" "${APPDIR}/usr/bin/amuseic-auth-helper"
chmod +x "${APPDIR}/usr/bin/AMuseic" "${APPDIR}/usr/bin/amuseic-auth-helper"

cp "${DESKTOP_SRC}" "${APPDIR}/usr/share/applications/com.amuseic.app.desktop"
cp "${DESKTOP_SRC}" "${APPDIR}/com.amuseic.app.desktop"

if [[ -f "${ICON_SVG_SRC}" ]]; then
    cp "${ICON_SVG_SRC}" "${APPDIR}/usr/share/icons/hicolor/scalable/apps/com.amuseic.app.svg"
    cp "${ICON_SVG_SRC}" "${APPDIR}/com.amuseic.app.svg"
fi
if [[ -f "${ICON_PNG_SRC}" ]]; then
    cp "${ICON_PNG_SRC}" "${APPDIR}/usr/share/icons/hicolor/512x512/apps/com.amuseic.app.png"
    cp "${ICON_PNG_SRC}" "${APPDIR}/com.amuseic.app.png"
    ln -sf "com.amuseic.app.png" "${APPDIR}/.DirIcon"
elif [[ -f "${ICON_SVG_SRC}" ]]; then
    ln -sf "com.amuseic.app.svg" "${APPDIR}/.DirIcon"
fi

APPRUN_STAGE="${ROOT_DIR}/target/Amuseic.AppRun"
cat <<'EOF' > "${APPRUN_STAGE}"
#!/usr/bin/env bash
set -euo pipefail
SELF="$(readlink -f "${BASH_SOURCE[0]}")"
HERE="$(cd "$(dirname "${SELF}")" && pwd)"
export PATH="${HERE}/usr/bin:${PATH}"
export XDG_DATA_DIRS="${HERE}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "${HERE}/usr/bin/AMuseic" "$@"
EOF
chmod +x "${APPRUN_STAGE}"
cp "${APPRUN_STAGE}" "${APPDIR}/AppRun"

export APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}"
if [[ -n "${QT_DIR:-}" && -d "${QT_DIR}/lib" ]]; then
    export LD_LIBRARY_PATH="${QT_DIR}/lib${LD_LIBRARY_PATH:+:${LD_LIBRARY_PATH}}"
fi

prune_and_strip_linux_appdir() {
    local appdir="$1"

    rm -rf \
        "${appdir}/usr/translations" \
        "${appdir}/usr/plugins/sqldrivers" \
        "${appdir}/usr/plugins/position" \
        "${appdir}/usr/plugins/sensors" \
        "${appdir}/usr/plugins/qmltooling" \
        "${appdir}/usr/plugins/generic" \
        "${appdir}/usr/plugins/networkinformation" \
        "${appdir}/usr/plugins/platforminputcontexts"

    if [[ -d "${appdir}/usr/plugins/imageformats" ]]; then
        find "${appdir}/usr/plugins/imageformats" -maxdepth 1 -type f \
            ! -name 'libqjpeg.so' \
            ! -name 'libqsvg.so' \
            ! -name 'libqwebp.so' \
            ! -name 'libqgif.so' \
            ! -name 'libqico.so' \
            -delete
    fi

    if [[ -d "${appdir}/usr/qml/QtQuick/Controls" ]]; then
        for style in FluentWinUI3 Fusion Imagine Material Universal Windows macOS iOS; do
            rm -rf "${appdir}/usr/qml/QtQuick/Controls/${style}"
            rm -rf "${appdir}/usr/qml/QtQuick/Controls/${style}Impl"
        done
        rm -rf "${appdir}/usr/qml/QtQuick/Controls/designer"
    fi

    find "${appdir}/usr/qml" -type d -name "designer" -prune -exec rm -rf {} + 2>/dev/null || true
    find "${appdir}/usr/qml" -type f \( -name "*.qmltypes" -o -name "*.a" -o -name "*.prl" \) -delete 2>/dev/null || true

    for pat in \
        'libQt6QuickControls2FluentWinUI3*.so*' \
        'libQt6QuickControls2Fusion*.so*' \
        'libQt6QuickControls2Imagine*.so*' \
        'libQt6QuickControls2Material*.so*' \
        'libQt6QuickControls2Universal*.so*' \
        'libQt6QuickControls2Windows*.so*' \
        'libQt6Sql*.so*' \
        'libQt6VirtualKeyboard*.so*' \
        'libQt6Pdf*.so*'; do
        find "${appdir}/usr/lib" -maxdepth 1 -name "${pat}" -delete 2>/dev/null || true
    done

    local strip_bin=""
    if command -v llvm-strip >/dev/null 2>&1; then
        strip_bin="llvm-strip"
    elif command -v strip >/dev/null 2>&1; then
        strip_bin="strip"
    fi
    if [[ -n "${strip_bin}" ]]; then
        find "${appdir}/usr/lib" "${appdir}/usr/plugins" "${appdir}/usr/qml" \
            -type f \( -name "*.so" -o -name "*.so.*" \) 2>/dev/null | while IFS= read -r so_file; do
            "${strip_bin}" --strip-unneeded "${so_file}" 2>/dev/null || true
        done
    fi
}

OUTPUT_APPIMAGE="${ROOT_DIR}/target/AMuseic-linux-${ARCH}.AppImage"
if command -v linuxdeploy >/dev/null 2>&1; then
    echo "==> Packaging AppImage with linuxdeploy..."
    export QML_SOURCES_PATHS="${ROOT_DIR}/crates/amuseic-app/qml:${ROOT_DIR}/crates/amuseic-lyrics/qml"
    export EXTRA_QT_MODULES="svg;multimedia"
    export NO_STRIP="${NO_STRIP:-1}"
    if [[ -n "${QMAKE:-}" ]]; then
        export QMAKE
    fi

    qt_plugins_dir=""
    if [[ -n "${QT_DIR:-}" && -d "${QT_DIR}/plugins" ]]; then
        qt_plugins_dir="${QT_DIR}/plugins"
    elif [[ -n "${QMAKE:-}" ]]; then
        qt_plugins_dir="$("${QMAKE}" -query QT_INSTALL_PLUGINS 2>/dev/null || true)"
    elif command -v qmake6 >/dev/null 2>&1; then
        qt_plugins_dir="$(qmake6 -query QT_INSTALL_PLUGINS 2>/dev/null || true)"
    elif command -v qmake >/dev/null 2>&1; then
        qt_plugins_dir="$(qmake -query QT_INSTALL_PLUGINS 2>/dev/null || true)"
    fi

    extra_platforms="${EXTRA_PLATFORM_PLUGINS:-}"
    for plugin in libqwayland-egl.so libqwayland-generic.so; do
        if [[ -n "${qt_plugins_dir}" && -f "${qt_plugins_dir}/platforms/${plugin}" ]]; then
            extra_platforms="${extra_platforms:+${extra_platforms};}${plugin}"
        fi
    done
    if [[ -n "${extra_platforms}" ]]; then
        export EXTRA_PLATFORM_PLUGINS="${extra_platforms}"
    fi

    # Exclude GTK/WebKitGTK/GStreamer and the GLib/libsecret libraries they link
    # against so the Flatpak runtime and host distros provide a consistent GLib
    # ABI instead of mixing an older bundled GLib with a newer runtime.
    linuxdeploy \
        --appdir "${APPDIR}" \
        --executable "${APPDIR}/usr/bin/amuseic-auth-helper" \
        --desktop-file "${APPDIR}/usr/share/applications/com.amuseic.app.desktop" \
        --icon-file "${APPDIR}/usr/share/icons/hicolor/512x512/apps/com.amuseic.app.png" \
        --exclude-library="libwebkit2gtk*" \
        --exclude-library="libjavascriptcoregtk*" \
        --exclude-library="libgtk-3*" \
        --exclude-library="libgdk-3*" \
        --exclude-library="libsoup*" \
        --exclude-library="libgstreamer*" \
        --exclude-library="libgst*" \
        --exclude-library="libglib-2.0*" \
        --exclude-library="libgobject-2.0*" \
        --exclude-library="libgio-2.0*" \
        --exclude-library="libgmodule-2.0*" \
        --exclude-library="libgthread-2.0*" \
        --exclude-library="libsecret-1*" \
        --plugin qt

    prune_and_strip_linux_appdir "${APPDIR}"

    if [[ -n "${qt_plugins_dir}" && -f "${qt_plugins_dir}/platforms/libqwayland-generic.so" && ! -f "${APPDIR}/usr/plugins/platforms/libqwayland-generic.so" ]]; then
        echo "ERROR: Qt Wayland platform plugin was not bundled into ${APPDIR}/usr/plugins/platforms/" >&2
        exit 1
    fi

    if command -v quick-sharun >/dev/null 2>&1; then
        echo "==> Packaging self-contained AppImage with quick-sharun..."
        SHARUN_APPDIR="${ROOT_DIR}/target/Amuseic.Sharun.AppDir"
        rm -rf "${SHARUN_APPDIR}"
        mkdir -p \
            "${SHARUN_APPDIR}/bin" \
            "${SHARUN_APPDIR}/lib/qt6" \
            "${SHARUN_APPDIR}/share/applications" \
            "${SHARUN_APPDIR}/share/icons/hicolor/512x512/apps" \
            "${SHARUN_APPDIR}/share/icons/hicolor/scalable/apps"

        if [[ -d "${APPDIR}/usr/plugins" ]]; then
            cp -a "${APPDIR}/usr/plugins" "${SHARUN_APPDIR}/lib/qt6/plugins"
        fi
        if [[ -d "${APPDIR}/usr/qml" ]]; then
            cp -a "${APPDIR}/usr/qml" "${SHARUN_APPDIR}/lib/qt6/qml"
        fi
        cp "${DESKTOP_SRC}" "${SHARUN_APPDIR}/share/applications/com.amuseic.app.desktop"
        if [[ -f "${ICON_PNG_SRC}" ]]; then
            cp "${ICON_PNG_SRC}" "${SHARUN_APPDIR}/share/icons/hicolor/512x512/apps/com.amuseic.app.png"
        fi
        if [[ -f "${ICON_SVG_SRC}" ]]; then
            cp "${ICON_SVG_SRC}" "${SHARUN_APPDIR}/share/icons/hicolor/scalable/apps/com.amuseic.app.svg"
        fi

        cat <<'EOF' > "${SHARUN_APPDIR}/bin/qt.conf"
[Paths]
Prefix = ..
Plugins = lib/qt6/plugins
QmlImports = lib/qt6/qml
EOF

        QT_SOS=()
        while IFS= read -r so; do
            QT_SOS+=("${so}")
        done < <(find "${SHARUN_APPDIR}/lib/qt6" -type f -name "*.so*" 2>/dev/null)

        (
            export APPDIR="${SHARUN_APPDIR}"
            export OUTPATH="${ROOT_DIR}/target"
            export OUTNAME="AMuseic-linux-${ARCH}.AppImage"
            export DESKTOP="${DESKTOP_SRC}"
            export ICON="${ICON_PNG_SRC}"
            export DEPLOY_OPENGL=0
            export DEPLOY_VULKAN=0
            export DEPLOY_PIPEWIRE=0
            export USE_HOST_DRIVERS=1
            export LIBSYSTEMD_STUB=1
            export LIBSNDFILE_STUB=1
            export STRACE_MODE=0
            export DEBLOAT_LOCALE=1
            export ANYLINUX_LIB=1
            export LD_LIBRARY_PATH="${APPDIR}/lib:${ROOT_DIR}/target/Amuseic.AppDir/usr/lib${QT_DIR:+:${QT_DIR}/lib}${LD_LIBRARY_PATH:+:${LD_LIBRARY_PATH}}"
            quick-sharun "${ROOT_DIR}/target/Amuseic.AppDir/usr/bin/AMuseic" "${QT_SOS[@]}"
            cp "${ROOT_DIR}/target/Amuseic.AppDir/usr/bin/amuseic-auth-helper" "${SHARUN_APPDIR}/bin/amuseic-auth-helper"
            chmod +x "${SHARUN_APPDIR}/bin/amuseic-auth-helper"
            {
                echo 'QT_PLUGIN_PATH=${SHARUN_DIR}/lib/qt6/plugins'
                echo 'QML2_IMPORT_PATH=${SHARUN_DIR}/lib/qt6/qml'
                echo 'QML_IMPORT_PATH=${SHARUN_DIR}/lib/qt6/qml'
            } >> "${SHARUN_APPDIR}/.env"
            quick-sharun --make-appimage
        )
    else
        OUTPUT="${OUTPUT_APPIMAGE}" linuxdeploy \
            --appdir "${APPDIR}" \
            --custom-apprun "${APPRUN_STAGE}" \
            --output appimage
    fi
    cp "${APPRUN_STAGE}" "${APPDIR}/AppRun"
    chmod +x "${APPDIR}/AppRun"
    echo "==> AppImage: ${OUTPUT_APPIMAGE}"
elif command -v appimagetool >/dev/null 2>&1; then
    echo "==> Packaging AppImage with appimagetool..."
    prune_and_strip_linux_appdir "${APPDIR}"
    appimagetool "${APPDIR}" "${OUTPUT_APPIMAGE}"
    echo "==> AppImage: ${OUTPUT_APPIMAGE}"
else
    echo "==> Skipping AppImage (install linuxdeploy + linuxdeploy-plugin-qt or appimagetool to enable)."
fi

TARBALL="${ROOT_DIR}/target/AMuseic-linux-${ARCH}.tar.gz"
echo "==> Creating portable tarball ${TARBALL}..."
GZIP=-9 tar -C "${ROOT_DIR}/target" -czf "${TARBALL}" "Amuseic.AppDir"
echo "==> Tarball: ${TARBALL}"

if command -v nfpm >/dev/null 2>&1; then
    VERSION="$(sed -n '/^\[workspace\.package\]/,/^\[/{s/^version[[:space:]]*=[[:space:]]*"\([^"]*\)"/\1/p;}' "${ROOT_DIR}/Cargo.toml" | head -n 1)"
    if [[ -z "${VERSION}" ]]; then
        echo "Error: could not read workspace version from Cargo.toml" >&2
        exit 1
    fi
    case "${ARCH}" in
        x86_64|amd64)   NFPM_ARCH="amd64" ;;
        aarch64|arm64)  NFPM_ARCH="arm64" ;;
        *)              NFPM_ARCH="${ARCH}" ;;
    esac

    export AMUSEIC_VERSION="${VERSION}"
    export NFPM_ARCH

    DEB_OUT="${ROOT_DIR}/target/AMuseic-linux-${ARCH}.deb"
    RPM_OUT="${ROOT_DIR}/target/AMuseic-linux-${ARCH}.rpm"

    echo "==> Packaging .deb and .rpm with nfpm (${VERSION}, ${NFPM_ARCH})..."
    (cd "${ROOT_DIR}" && nfpm package --config "${NFPM_CFG}" --packager deb --target "${DEB_OUT}")
    (cd "${ROOT_DIR}" && nfpm package --config "${NFPM_CFG}" --packager rpm --target "${RPM_OUT}")
    echo "==> Packages: ${DEB_OUT}, ${RPM_OUT}"
else
    echo "==> Skipping .deb/.rpm (install nfpm to enable)."
fi

if command -v flatpak-builder >/dev/null 2>&1 && command -v flatpak >/dev/null 2>&1; then
    FLATPAK_WORK="${ROOT_DIR}/target/flatpak"
    FLATPAK_STAGE="${FLATPAK_WORK}/stage"
    FLATPAK_BUILD="${FLATPAK_WORK}/build"
    FLATPAK_REPO="${FLATPAK_WORK}/repo"
    FLATPAK_OUT="${ROOT_DIR}/target/AMuseic-linux-${ARCH}.flatpak"

    echo "==> Packaging Flatpak bundle (${FLATPAK_OUT})..."
    rm -rf "${FLATPAK_WORK}"
    mkdir -p "${FLATPAK_STAGE}" "${FLATPAK_REPO}"
    cp "${ROOT_DIR}/bundle/linux/com.amuseic.app.yml" "${FLATPAK_WORK}/com.amuseic.app.yml"
    cp -a "${APPDIR}" "${FLATPAK_STAGE}/AppDir"
    cp "${DESKTOP_SRC}" "${FLATPAK_STAGE}/com.amuseic.app.desktop"
    cp "${ICON_PNG_SRC}" "${FLATPAK_STAGE}/com.amuseic.app.png"
    cp "${ICON_SVG_SRC}" "${FLATPAK_STAGE}/app-icon.svg"
    cp "${ROOT_DIR}/bundle/linux/com.amuseic.app.metainfo.xml" "${FLATPAK_STAGE}/com.amuseic.app.metainfo.xml"

    flatpak-builder \
        --user \
        --force-clean \
        --disable-rofiles-fuse \
        --repo="${FLATPAK_REPO}" \
        "${FLATPAK_BUILD}" \
        "${FLATPAK_WORK}/com.amuseic.app.yml"
    flatpak build-bundle "${FLATPAK_REPO}" "${FLATPAK_OUT}" com.amuseic.app
    echo "==> Flatpak: ${FLATPAK_OUT}"
else
    echo "==> Skipping .flatpak (install flatpak and flatpak-builder to enable)."
fi

echo "==> Done! Run directly with: \"${APPDIR}/AppRun\""
