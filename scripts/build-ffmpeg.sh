#!/usr/bin/env bash
# Builds the small, audio-only FFmpeg that ships inside Saymoth, from the
# official sources. It turns recordings into Opus for the services that need
# smaller files, and does nothing else: no network, no video, no GPL parts.
#
#   scripts/build-ffmpeg.sh [target]     e.g. aarch64-apple-darwin
#
# Needs a C compiler, make and curl (on Windows, run it in an MSYS2 MINGW64
# shell). The result is src-tauri/binaries/saymoth-ffmpeg-<target>, which
# src-tauri/bundled.conf.json adds to the app. Without it, Saymoth uses the
# ffmpeg installed on the computer, if there is one.
set -euo pipefail

FFMPEG=ffmpeg-8.1.4.tar.xz
FFMPEG_SHA=8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac
OPUS=opus-1.6.1.tar.gz
OPUS_SHA=6ffcb593207be92584df15b32466ed64bbec99109f007c82205f0194572411a1

root=$(cd "$(dirname "$0")/.." && pwd)
target=${1:-$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')}
work=${FFMPEG_WORK:-$root/src-tauri/target/ffmpeg}
jobs=$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)
mkdir -p "$work" "$root/src-tauri/binaries"
cd "$work"

fetch() { # file, url, checksum
  [ -f "$1" ] || curl -fsSL --retry 3 -o "$1" "$2"
  local got
  got=$( (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d' ' -f1)
  [ "$got" = "$3" ] || { echo "$1 doesn't match its checksum" >&2; rm -f "$1"; exit 1; }
}
fetch "$FFMPEG" "https://ffmpeg.org/releases/$FFMPEG" "$FFMPEG_SHA"
fetch "$OPUS" "https://downloads.xiph.org/releases/opus/$OPUS" "$OPUS_SHA"
[ "$target" = sources ] && exit 0

cflags="-O2" ldflags="" exe="" threads=pthreads opus_args=() ff_args=()
case $target in
  *-apple-darwin)
    arch=${target%%-*}; [ "$arch" = aarch64 ] && arch=arm64
    min=11.0; [ "$arch" = x86_64 ] && min=10.15
    cflags="-O2 -arch $arch -mmacosx-version-min=$min"; ldflags="-arch $arch -mmacosx-version-min=$min"
    if [ "$arch" != "$(uname -m)" ]; then
      opus_args=(--host="$target"); ff_args=(--enable-cross-compile --target-os=darwin --arch="$arch")
    fi ;;
  *-windows-*) exe=.exe ldflags="-static" ff_args=(--target-os=mingw32 --arch=x86_64) threads=w32threads ;;
  *-linux-*) ldflags="-static-libgcc" ;;
  *) echo "Unknown target $target" >&2; exit 1 ;;
esac

out="$work/$target"
rm -rf "$out"; mkdir -p "$out/opus" "$out/ffmpeg"
tar -xf "$OPUS" -C "$out/opus" --strip-components=1
tar -xf "$FFMPEG" -C "$out/ffmpeg" --strip-components=1

(cd "$out/opus"
 ./configure --prefix="$out/lib" --disable-shared --enable-static --disable-doc --disable-extra-programs \
   ${opus_args[@]+"${opus_args[@]}"} CFLAGS="$cflags" LDFLAGS="$ldflags" >/dev/null
 make -j"$jobs" install >/dev/null)

# Every format the app's file picker offers. Assembly is off so no extra
# assembler is needed; audio is quick enough without it.
(cd "$out/ffmpeg"
 # FFmpeg finds Opus through pkg-config; this stands in for it, so the build
 # can't pick up anything else installed on the machine.
 cat > pc <<'PC'
#!/bin/sh
case "$*" in
  *opus*) case "$*" in
    *--cflags*) echo "-I$OPUS_DIR/include/opus" ;;
    *--libs*) echo "-L$OPUS_DIR/lib -lopus -lm" ;;
  esac; exit 0 ;;
esac
[ "$1" = --version ] && echo 1.0 && exit 0
exit 1
PC
 chmod +x pc
 export OPUS_DIR="$out/lib"
 ./configure --prefix="$out/lib" --pkg-config="$PWD/pc" ${ff_args[@]+"${ff_args[@]}"} \
   --disable-everything --disable-autodetect --disable-network --disable-doc --disable-debug \
   --enable-$threads --disable-ffplay --disable-ffprobe --disable-x86asm --disable-avdevice --disable-swscale \
   --enable-libopus --enable-encoder=libopus --enable-muxer=segment,ogg,opus --enable-protocol=file \
   --enable-demuxer=mov,mp3,aac,wav,w64,flac,ogg,matroska,asf,aiff,caf \
   --enable-parser=aac,aac_latm,mpegaudio,flac,opus,vorbis,ac3 \
   --enable-decoder='aac,aac_latm,alac,mp1float,mp2float,mp3float,flac,vorbis,opus,ac3,eac3,wmav1,wmav2,wmapro,wmalossless,wmavoice,amrnb,amrwb,gsm_ms,pcm_*,adpcm_ms,adpcm_ima_wav,adpcm_ima_qt' \
   --enable-filter=aresample,aformat,anull \
   --extra-cflags="$cflags" --extra-ldflags="$ldflags" >/dev/null || { tail -20 ffbuild/config.log; exit 1; }
 grep -q '^#define CONFIG_GPL 0' config.h
 make -j"$jobs" "ffmpeg$exe" >/dev/null 2>make.log || { tail -30 make.log; exit 1; }
 strip "ffmpeg$exe")

cp "$out/ffmpeg/ffmpeg$exe" "$root/src-tauri/binaries/saymoth-ffmpeg-$target$exe"
ls -l "$root/src-tauri/binaries/saymoth-ffmpeg-$target$exe"
