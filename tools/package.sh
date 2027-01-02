#!/bin/sh
# Builds dist/velvetmp3-PLATFORM.tar.gz: the command line tool, the C libraries, the header and a pkg-config file.
# On a Mac: tools/package.sh macos aarch64-apple-darwin x86_64-apple-darwin     (one universal build)
# On Linux: tools/package.sh linux-x86_64 x86_64-unknown-linux-gnu              (the tool is static, with musl)
set -e
cd "$(dirname "$0")/.."
platform=$1
shift
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
export MACOSX_DEPLOYMENT_TARGET=12.0
root=${CARGO_TARGET_DIR:-$PWD/target}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
out=$work/velvetmp3
mkdir -p "$out/bin" "$out/lib/pkgconfig" "$out/include" dist

case $platform in
macos)
    for t in "$@"; do
        cargo build --release --locked --bin velvetmp3 --target "$t" --target-dir "$root"
        (cd capi && cargo rustc --release --locked --crate-type cdylib --target "$t" --target-dir "$root/c" -- \
            -C link-arg=-Wl,-install_name,@rpath/libvelvetmp3.dylib)
        (cd capi && cargo rustc --release --locked --crate-type staticlib --target "$t" --target-dir "$root/c")
    done
    targets=$*
    # join FOLDER NAME DESTINATION: one file for all the processors.
    join() {
        folder=$1 name=$2 to=$3
        set --
        for t in $targets; do set -- "$@" "$folder/$t/release/$name"; done
        lipo -create "$@" -output "$to"
    }
    join "$root" velvetmp3 "$out/bin/velvetmp3"
    join "$root/c" libvelvetmp3.dylib "$out/lib/libvelvetmp3.dylib"
    join "$root/c" libvelvetmp3.a "$out/lib/libvelvetmp3.a"
    strip "$out/bin/velvetmp3"
    strip -x "$out/lib/libvelvetmp3.dylib"
    strip -S "$out/lib/libvelvetmp3.a" 2>/dev/null
    # Stripping breaks the signature that arm64 requires.
    codesign --force --sign - "$out/bin/velvetmp3" "$out/lib/libvelvetmp3.dylib"
    private=
    ;;
linux-*)
    musl=$(echo "$1" | sed 's/gnu$/musl/')
    CARGO_PROFILE_RELEASE_STRIP=symbols cargo build --release --locked --bin velvetmp3 --target "$musl" --target-dir "$root"
    (cd capi && cargo build --release --locked --target "$1" --target-dir "$root/c")
    cp "$root/$musl/release/velvetmp3" "$out/bin"
    cp "$root/c/$1/release/libvelvetmp3.a" "$root/c/$1/release/libvelvetmp3.so" "$out/lib"
    strip --strip-debug "$out/lib/libvelvetmp3.a" "$out/lib/libvelvetmp3.so"
    private="-lm -lpthread -ldl"
    ;;
*)
    echo "unknown platform $platform" >&2
    exit 1
    ;;
esac

cp capi/include/velvetmp3.h "$out/include"
cp LICENSE-CC0 LICENSE-0BSD "$out"
cat > "$out/lib/pkgconfig/velvetmp3.pc" <<PC
prefix=\${pcfiledir}/../..
libdir=\${prefix}/lib
includedir=\${prefix}/include

Name: velvetmp3
Description: MPEG-1, MPEG-2 and MPEG-2.5 Layer III encoder
Version: $version
Libs: -L\${libdir} -lvelvetmp3
Libs.private: $private
Cflags: -I\${includedir}
PC
tar -czf "dist/velvetmp3-$platform.tar.gz" -C "$work" velvetmp3
ls -l "dist/velvetmp3-$platform.tar.gz"
