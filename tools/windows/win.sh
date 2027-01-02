#!/bin/bash
# Builds Junction for Windows and runs it under Wine, on a Linux machine
# without a Windows (docs/WINDOWS_TEST.md).
#
#   tools/windows/win.sh setup            install what's needed (once per container)
#   tools/windows/win.sh test [FILTER]    unit tests, built for Windows
#   tools/windows/win.sh run [FOLDER]     start the app on FOLDER (Xvfb display :99)
#   tools/windows/win.sh shot FILE.png    screenshot of the display
#   tools/windows/win.sh stop             stop the app and everything else in Wine
#   tools/windows/win.sh wine ARGS…       any Windows program, e.g. cmd /c ver
#   tools/windows/win.sh ci-shot FILE.jpg [BRANCH]   CI's last screenshot, from a real Windows
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
WINENV=${JUNCTION_WINENV:-$HOME/.cache/junction-windows}
# A prebuilt Wine is taken from here and saved here, when the folder exists.
SHARED=${JUNCTION_WINENV_SHARED:-/mnt/project-files/windows-env}
TARGET=x86_64-pc-windows-gnu
WINE_VERSION=11.0
WINE=$WINENV/wine-$WINE_VERSION
PREFIX=$WINENV/prefix
GIT_URL=https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.1/MinGit-2.47.1-64-bit.zip
GIT_SHA=50b04b55425b5c465d076cdb184f63a0cd0f86f6ec8bb4d5860114a713d2c29a
# The copy winetricks installs too.
D3DCOMPILER_URL=https://raw.githubusercontent.com/mozilla/fxc2/master/dll/d3dcompiler_47.dll
D3DCOMPILER_SHA=4432bbd1a390874f3f0a503d45cc48d346abc3a8c0213c289f4b615bf0ee84f3
export CARGO_TARGET_DIR=${JUNCTION_WIN_TARGET:-$WINENV/target}
DISPLAY_NUMBER=:99

# Wine gets a clean environment: with everything a CI container or an agent
# session exports it crashed at startup ("free(): invalid pointer").
# WINEDLLOVERRIDES: no "install Mono / Gecko" dialogs, which wait forever;
# Microsoft's shader compiler, as Wine's can't compile GPUI's shaders.
# GPUI_DISABLE_DIRECT_COMPOSITION: Wine has no DirectComposition.
wine() {
    env -i HOME="$HOME" USER="${USER:-root}" LANG=C.UTF-8 PATH=/usr/bin:/bin DISPLAY=$DISPLAY_NUMBER \
        WINEPREFIX="$PREFIX" WINEDEBUG="${WINEDEBUG:--all}" WINEDLLOVERRIDES="mscoree,mshtml=;d3dcompiler_47=n" GPUI_DISABLE_DIRECT_COMPOSITION=1 \
        ${JUNCTION_THEME:+JUNCTION_THEME=$JUNCTION_THEME} RUST_BACKTRACE=1 \
        "$WINE/bin/wine" "$@"
}

# Ends every program in the Wine environment.
stop() {
    WINEPREFIX=$PREFIX "$WINE/bin/wineserver" -k || true
    WINEPREFIX=$PREFIX "$WINE/bin/wineserver" -w || true
}

windows_path() { echo "Z:$(realpath "$1" | tr / '\\')"; }

download() {
    curl -fsSL --retry 3 -o "$3" "$1"
    echo "$2  $3" | sha256sum -c --quiet
}

display() {
    pgrep -f "Xvfb $DISPLAY_NUMBER" >/dev/null && return
    Xvfb $DISPLAY_NUMBER -screen 0 1600x1000x24 >/dev/null 2>&1 &
    sleep 1
}

build_wine() {
    apt-get install -y -qq flex bison gettext libx11-dev libxext-dev libxi-dev libxrandr-dev libxcursor-dev \
        libxcomposite-dev libxinerama-dev libxfixes-dev libxxf86vm-dev libfreetype-dev libfontconfig-dev \
        libgl-dev libegl-dev libvulkan-dev libgnutls28-dev >/dev/null
    local work=$WINENV/wine-build
    rm -rf "$work" && mkdir -p "$work/source" "$work/build"
    curl -fsSL "https://codeload.github.com/wine-mirror/wine/tar.gz/refs/tags/wine-$WINE_VERSION" |
        tar xz -C "$work/source" --strip-components=1
    # Two things GPUI needs at startup that Wine only has stubs for.
    patch -p1 -d "$work/source" <"$HERE/wine.patch" >/dev/null
    (
        cd "$work/build"
        ../source/configure --prefix="$WINE" --enable-win64 --disable-tests --without-alsa --without-cups \
            --without-gstreamer --without-pulse --without-sane --without-usb --without-v4l2 \
            CFLAGS="-O2 -g0" CROSSCFLAGS="-O2 -g0" >configure.log 2>&1
        make -j"$(nproc)" >make.log 2>&1
        make install-lib >install.log 2>&1
        cp "$REPO/tools/windows/wine.patch" "$WINE/"
    )
    rm -rf "$work"
}

setup() {
    mkdir -p "$WINENV"
    apt-get update -qq || true
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq mingw-w64 xvfb xdotool imagemagick unzip \
        x11-utils libgl1-mesa-dri libfreetype6 libfontconfig1 libgnutls30t64 libxcomposite1 libxcursor1 libxi6 \
        libxinerama1 libxrandr2 libxxf86vm1 fonts-dejavu-core fonts-liberation fonts-noto-cjk python3-fonttools >/dev/null
    rustup target add $TARGET

    if [ ! -x "$WINE/bin/wine" ]; then
        local archive=$SHARED/wine-$WINE_VERSION-x86_64.tar.gz
        if [ -f "$archive" ]; then
            tar xzf "$archive" -C "$WINENV"
        else
            echo "Building Wine $WINE_VERSION (about 15 minutes)…"
            build_wine
            if [ -d "$(dirname "$SHARED")" ]; then
                mkdir -p "$SHARED"
                tar czf "$archive.part" -C "$WINENV" "wine-$WINE_VERSION" && mv "$archive.part" "$archive"
            fi
        fi
    fi

    display
    [ ! -d "$PREFIX" ] || stop
    wine wineboot -i
    local system=$PREFIX/drive_c/windows/system32
    # Part of Windows 10 1903 and later, not of Wine.
    x86_64-w64-mingw32-gcc -shared -O2 -o "$system/icuuc.dll" "$HERE/icuuc.c"
    download "$D3DCOMPILER_URL" "$D3DCOMPILER_SHA" "$system/d3dcompiler_47.dll"
    # What the GNU target links to; the released MSVC build doesn't need them.
    cp "$(x86_64-w64-mingw32-g++-posix -print-file-name=libstdc++-6.dll)" \
        "$(x86_64-w64-mingw32-g++-posix -print-file-name=libgcc_s_seh-1.dll)" \
        /usr/x86_64-w64-mingw32/lib/libwinpthread-1.dll "$system/"
    local fonts=$PREFIX/drive_c/windows/Fonts
    python3 "$HERE/alias_font.py" Consolas "$fonts" /usr/share/fonts/truetype/liberation*/LiberationMono-*.ttf
    python3 "$HERE/alias_font.py" "Segoe UI" "$fonts" /usr/share/fonts/truetype/liberation*/LiberationSans-*.ttf
    # DirectWrite lists the fonts in the registry; Wine adds only the ones
    # installed on Linux by itself.
    local font
    for font in "$fonts"/{Consolas,SegoeUI}*.ttf; do
        font=$(basename "$font" .ttf)
        wine reg add 'HKLM\Software\Microsoft\Windows NT\CurrentVersion\Fonts' /v "$font (TrueType)" /t REG_SZ /d "$font.ttf" /f >/dev/null
    done

    # C:\Git, not Program Files: MinGit's own config includes the one there.
    if [ ! -f "$PREFIX/drive_c/Git/cmd/git.exe" ]; then
        download "$GIT_URL" "$GIT_SHA" "$WINENV/mingit.zip"
        unzip -q -o "$WINENV/mingit.zip" -d "$PREFIX/drive_c/Git"
    fi
    wine reg add 'HKLM\System\CurrentControlSet\Control\Session Manager\Environment' /v PATH /t REG_EXPAND_SZ \
        /d 'C:\windows\system32;C:\windows;C:\windows\system32\wbem;C:\Git\cmd' /f >/dev/null
    # Junction draws its own title bar.
    wine reg add 'HKCU\Software\Wine\X11 Driver' /v Decorated /t REG_SZ /d N /f >/dev/null
    wine cmd /c ver
    wine 'C:\Git\cmd\git.exe' --version
}

ci_shot() {
    local branch=${2:-$(git -C "$REPO" branch --show-current)} repo=repos/wizardmly/junction job
    job=$(gh api "$repo/commits/${branch//\//%2F}/check-runs?check_name=windows-app" --jq '.check_runs[0].id')
    gh api "$repo/actions/jobs/$job/logs" | grep -o ' SHOT:.*' | cut -c7- | tr -d '\r\n' | base64 -d >"$1"
}

need_setup() { [ -f "$PREFIX/drive_c/Git/cmd/git.exe" ] || setup; display; }

run_tests() {
    need_setup
    local exe
    exe=$(cd "$REPO" && cargo test --no-run --target $TARGET --message-format=json 2>"$WINENV/build.log" |
        grep -o '"executable":"[^"]*junction[^"]*\.exe"' | tail -1 | cut -d'"' -f4) ||
        { tail -40 "$WINENV/build.log"; exit 1; }
    python3 -I "$HERE/run_tests.py" "$HERE/win.sh" "$(windows_path "$exe")" "$@"
}

run_app() {
    need_setup
    (cd "$REPO" && cargo build --target $TARGET 2>"$WINENV/build.log") || { tail -40 "$WINENV/build.log"; exit 1; }
    local args=()
    [ $# -gt 0 ] && args=("$(windows_path "$1")")
    setsid "$HERE/win.sh" wine "$(windows_path "$CARGO_TARGET_DIR/$TARGET/debug/junction.exe")" "${args[@]}" \
        >"$WINENV/app.log" 2>&1 &
    echo "Output: $WINENV/app.log; logs of the app: $PREFIX/drive_c/users/${USER:-root}/AppData/Roaming/Junction"
}

command=${1:-help}
shift || true
case $command in
    setup) setup ;;
    test) run_tests "$@" ;;
    run) run_app "$@" ;;
    shot) DISPLAY=$DISPLAY_NUMBER import -window root "$1" ;;
    stop) stop ;;
    wine) wine "$@" ;;
    ci-shot) ci_shot "$@" ;;
    *) sed -n '2,13p' "$0" ;;
esac
