#!/usr/bin/env bash
# Builds dist/x86_64-pc-windows-msvc/MonoVolt-<version>-x64-setup.exe, the NSIS installer of the
# MonoVolt VST3 and CLAP plugins (scripts/installer/monovolt.nsi). The version is that of
# crates/monovolt/Cargo.toml.
#
#   scripts/package-monovolt-installer.sh
#
# Bundles the plugins first (cargo xtask bundle monovolt --release); SKIP_BUILD=1 uses the
# bundles already in target/bundled/. Run it on Windows (the bundles are native); makensis comes
# from PATH, MAKENSIS, or the default NSIS folder.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
dist=${DIST:-$root/dist}
target=x86_64-pc-windows-msvc
makensis=${MAKENSIS:-}
if [ -z "$makensis" ]; then
    if command -v makensis >/dev/null; then
        makensis=makensis
    elif [ -x "/c/Program Files (x86)/NSIS/makensis.exe" ]; then
        makensis="/c/Program Files (x86)/NSIS/makensis.exe"
    else
        echo "makensis is missing (winget install NSIS.NSIS; choco install nsis)" >&2
        exit 1
    fi
fi
version=$(cd "$root" && cargo pkgid -p monovolt | sed 's/.*[#@]//')

[ -n "${SKIP_BUILD:-}" ] || (cd "$root" && cargo xtask bundle monovolt --release)
bundled=$root/target/bundled
[ -d "$bundled/MonoVolt.vst3" ] && [ -f "$bundled/MonoVolt.clap" ] || {
    echo "missing $bundled/MonoVolt.vst3 (a folder) or MonoVolt.clap (a file)" >&2
    exit 1
}

# The license page and the readme are shown by Windows programs: CRLF line ends.
stage=$dist/$target/monovolt-installer-stage
rm -rf "$stage"
mkdir -p "$stage/plugins"
crlf() { awk '{ printf "%s\r\n", $0 }' "$1" > "$2"; }
crlf "$root/LICENSE" "$stage/LICENSE.txt"
cat > "$stage/readme.in" <<EOF
MonoVolt $version (x64)

A monophonic acid bass synth, as a VST3 and a CLAP instrument plugin.

The installer puts MonoVolt.vst3 in %COMMONPROGRAMFILES%\VST3 and MonoVolt.clap in
%COMMONPROGRAMFILES%\CLAP, the folders every host scans. Rescan plugins in your host, then load
MonoVolt as an instrument on a MIDI track.

Playing it: MIDI notes play the voice, last note priority; a note played while another is held
slides to it. Velocity 100 and up is accented. C2 (MIDI 36) plays C at Tune 0.

The uninstaller (Settings > Apps > MonoVolt) removes the two plugin files and nothing else in
these folders.

The installer and the plugins are not signed, so Windows SmartScreen may say "Windows protected
your PC": choose "More info", then "Run anyway".

Licensed under the GNU General Public License, version 3 only (GPL-3.0-only; see LICENSE.txt).
EOF
crlf "$stage/readme.in" "$stage/README.txt"
rm "$stage/readme.in"
cp -R "$bundled/MonoVolt.vst3" "$bundled/MonoVolt.clap" "$stage/plugins/"

out=$dist/$target/MonoVolt-$version-x64-setup.exe
rm -f "$out"
# makensis is a Windows program: give it Windows paths
win() { cygpath -w "$1" 2>/dev/null || echo "$1"; }
"$makensis" -V2 -WX "-DICON=$(win "$root/assets/app_icon.ico")" "-DVERSION=$version" \
    "-DSTAGEDIR=$(win "$stage")" "-DPLUGINDIR=$(win "$stage/plugins")" "-DOUTFILE=$(win "$out")" \
    "$(win "$root/scripts/installer/monovolt.nsi")"
rm -rf "$stage"
ls -l "$out"
