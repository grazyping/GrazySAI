# Local Linux cross-compilation with LLVM 21 and a preinstalled macOS SDK.
mkdir -p target/mac-build
for item in MacOSX15.2.sdk rcodesign; do
    if [[ ! -e target/mac-build/$item && -e ../build-kit/macos/$item ]]; then
        ln -s "../../../build-kit/macos/$item" "target/mac-build/$item"
    fi
done
export PATH=/usr/lib/llvm-21/bin:$HOME/.cargo/bin:$PATH SDKROOT="$PWD/target/mac-build/MacOSX15.2.sdk" MACOSX_DEPLOYMENT_TARGET=11.0
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_BUILD_JOBS=9
for a in aarch64 x86_64; do
 for c in clang clang++;do
 f="$PWD/target/mac-build/$a-$c"
 printf '#!/bin/sh\nexec /usr/lib/llvm-21/bin/%s --target=%s-apple-macos11 -isysroot "$SDKROOT" -fuse-ld=lld -Wno-unused-command-line-argument "$@"\n' "$c" "$a" >"$f";chmod +x "$f"
 done
 export CC_${a}_apple_darwin="$PWD/target/mac-build/$a-clang" CXX_${a}_apple_darwin="$PWD/target/mac-build/$a-clang++" AR_${a}_apple_darwin=llvm-ar CARGO_TARGET_${a^^}_APPLE_DARWIN_LINKER="$PWD/target/mac-build/$a-clang"
done
export RCODESIGN="$PWD/target/mac-build/rcodesign" LIPO=llvm-lipo
test -d "$SDKROOT" && test -x "$RCODESIGN" || { echo "Missing SDK or rcodesign" >&2; exit 1; }
