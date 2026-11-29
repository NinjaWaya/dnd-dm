#!/usr/bin/env bash
# Builds the Android player APK on Linux (x86_64 or ARM64), without Gradle.
#
#   ./build-android.sh              debug build -> dist/dnd-player.apk
#   ./build-android.sh --release    optimized build (use this one on a phone)
#   ./build-android.sh --install    also install on the attached phone with adb
#
# The APK is the manifest, two resources, libdnd_player.so and classes.dex
# (the one Java class, MainActivity, which opens the file picker for homebrew
# imports). This script compiles the library with the system clang and lld
# against the NDK's sysroot, compiles the Java with the JDK's javac and the
# SDK's d8, then packs and signs the APK with aapt2, zipalign and apksigner
# from the SDK's build-tools.
#
# Needs:
#   - Rust from rustup with the Android target:  rustup target add aarch64-linux-android
#   - clang, lld, llvm (llvm-ar, llvm-strip), zip, python3, a JDK (java,
#     keytool, and javac or the jdk.compiler module, which Fedora's headless
#     JDK has)
#   - an Android SDK folder ($ANDROID_HOME, default ~/Android/Sdk) holding
#       ndk/<version in app/build.gradle.kts>, platforms/android-<compileSdk>, build-tools/<BUILD_TOOLS>
#   - on a machine that is not x86_64 (Google ships aapt2 and zipalign for
#     x86_64 only): qemu-x86_64-static, and an x86_64 glibc + libgcc unpacked
#     in $X86_ROOT (default ~/Android/x86_64-root). See docs/PLAYER_APP.md.
set -euo pipefail
cd "$(dirname "$0")"
root="$PWD"

release=0; install=0
for a in "$@"; do
    case "$a" in
        --release) release=1 ;;
        --install) install=1 ;;
        -h|--help) sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $a (try --help)" >&2; exit 2 ;;
    esac
done

say() { printf '\033[33m== %s\033[0m\n' "$*"; }
die() { echo "build-android.sh: $*" >&2; exit 1; }

# ---- what to build, read from the Gradle file so there is one place to edit
android="$root/crates/dnd-player/android"
gradle="$android/app/build.gradle.kts"
val() { sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*\"\{0,1\}\([^\"]*\)\"\{0,1\}[[:space:]]*$/\1/p" "$gradle" | head -n1; }
app_id="$(val applicationId)"
min_sdk="$(val minSdk)"
target_sdk="$(val targetSdk)"
compile_sdk="$(val compileSdk)"
version_code="$(val versionCode)"
version_name="$(val versionName)"
ndk_version="$(val ndkVersion)"
for v in app_id min_sdk target_sdk compile_sdk version_code version_name ndk_version; do
    [ -n "${!v}" ] || die "could not read $v from $gradle"
done

# ---- toolchain locations
sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
build_tools="$sdk/build-tools/${BUILD_TOOLS:-34.0.0}"
ndk="$sdk/ndk/$ndk_version"
ndk_llvm="$ndk/toolchains/llvm/prebuilt/linux-x86_64"
platform_jar="$sdk/platforms/android-$compile_sdk/android.jar"
x86_root="${X86_ROOT:-$HOME/Android/x86_64-root}"
keystore="${ANDROID_KEYSTORE:-$HOME/.android/debug.keystore}"

[ -d "$ndk_llvm/sysroot" ] || die "NDK $ndk_version not found at $ndk"
[ -f "$platform_jar" ] || die "android.jar not found at $platform_jar"
[ -f "$build_tools/lib/apksigner.jar" ] || die "build-tools not found at $build_tools"
[ -f "$build_tools/lib/d8.jar" ] || die "d8.jar not found in $build_tools/lib"
for t in clang ld.lld llvm-ar llvm-strip zip python3 java keytool; do
    command -v "$t" >/dev/null || die "$t is not installed"
done
# javac; a headless JDK has no javac command but may carry the compiler module
if command -v javac >/dev/null; then
    javac() { command javac "$@"; }
elif java --list-modules 2>/dev/null | grep -q '^jdk\.compiler@'; then
    javac() { java -m jdk.compiler/com.sun.tools.javac.Main "$@"; }
else
    die "no Java compiler: install a full JDK (Fedora: java-25-openjdk-devel)"
fi
# rustup's cargo, not a distro cargo that has no Android target
if [ -x "$HOME/.cargo/bin/rustup" ]; then export PATH="$HOME/.cargo/bin:$PATH"; fi
command -v rustup >/dev/null || die "rustup is not installed (https://rustup.rs)"
rustup target list --installed | grep -qx aarch64-linux-android \
    || die "Rust Android target missing: rustup target add aarch64-linux-android"

# aapt2 and zipalign are x86_64 programs; run them through qemu elsewhere.
if [ "$(uname -m)" = x86_64 ]; then
    x86() { "$@"; }
else
    command -v qemu-x86_64-static >/dev/null || die "qemu-x86_64-static is not installed"
    [ -e "$x86_root/lib64/ld-linux-x86-64.so.2" ] || die "no x86_64 glibc in $x86_root (see docs/PLAYER_APP.md)"
    x86() { qemu-x86_64-static -L "$x86_root" "$@"; }
fi

# ---- Rust -> libdnd_player.so
say "Rust -> libdnd_player.so (arm64-v8a)"
work="$root/target/android-apk"
rm -rf "$work"; mkdir -p "$work"
runtime="$(ls -d "$ndk_llvm"/lib/clang/*/lib/linux/aarch64 | head -n1)"   # libunwind.a
cat > "$work/cc" <<EOF
#!/bin/sh
exec clang --target=aarch64-linux-android$min_sdk --sysroot="$ndk_llvm/sysroot" -fuse-ld=lld -L"$runtime" "\$@"
EOF
chmod +x "$work/cc"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$work/cc"
export CC_aarch64_linux_android="$work/cc"
export AR_aarch64_linux_android=llvm-ar
if [ "$release" = 1 ]; then profile=release; flag=(--release); else profile=debug; flag=(); fi
cargo build "${flag[@]}" --target aarch64-linux-android -p dnd-player --lib
so="$root/target/aarch64-linux-android/$profile/libdnd_player.so"
[ -f "$so" ] || die "cargo did not produce $so"

# ---- Java -> classes.dex
# Same language level as compileOptions in build.gradle.kts. The JDK's own
# java.* classes stand in for Android's (a headless JDK has no --release
# data), so keep to plain java.io / java.util there; android.* comes from
# android.jar. d8 turns the classes into Dalvik code for minSdk.
say "Java -> classes.dex"
java_src="$android/app/src/main/java"
java_level="$(sed -n 's/^[[:space:]]*sourceCompatibility[[:space:]]*=[[:space:]]*JavaVersion\.VERSION_\([0-9]*\).*/\1/p' "$gradle" | head -n1)"
[ -n "$java_level" ] || die "could not read sourceCompatibility from $gradle"
mapfile -t java_files < <(find "$java_src" -name '*.java' | sort)
[ "${#java_files[@]}" -gt 0 ] || die "no Java sources under $java_src"
mkdir -p "$work/classes" "$work/dex"
javac -source "$java_level" -target "$java_level" -Xlint:-options -encoding UTF-8 \
    -classpath "$platform_jar" -d "$work/classes" "${java_files[@]}"
mapfile -t class_files < <(find "$work/classes" -name '*.class' | sort)
# javac 21 and newer give an inner class's constructor a MethodParameters entry
# with no name, and the d8 in build-tools 34 (R8 8.2) stops on it with a
# NullPointerException. The entries only carry parameter names for
# reflection, so take them out of the class files before d8 reads them.
python3 - "${class_files[@]}" <<'PY'
import struct, sys

def strip(path):
    b = open(path, "rb").read()
    pos = 0
    def take(n):
        nonlocal pos
        chunk = b[pos:pos + n]; pos += n
        return chunk
    def u2():
        return struct.unpack(">H", take(2))[0]
    head = take(8)
    if head[:4] != b"\xca\xfe\xba\xbe":
        sys.exit(f"{path}: not a class file")
    count = u2()
    names = {}
    i = 1
    while i < count:
        tag = take(1)[0]
        if tag == 1:                        # Utf8
            names[i] = take(u2())
        elif tag in (3, 4):                 # Integer, Float
            take(4)
        elif tag in (5, 6):                 # Long, Double: two slots
            take(8); i += 1
        elif tag in (7, 8, 16, 19, 20):     # Class, String, MethodType, Module, Package
            take(2)
        elif tag in (9, 10, 11, 12, 17, 18):  # refs, NameAndType, Dynamic, InvokeDynamic
            take(4)
        elif tag == 15:                     # MethodHandle
            take(3)
        else:
            sys.exit(f"{path}: unknown constant pool tag {tag}")
        i += 1
    out = bytearray(b[:pos])
    dropped = 0
    def attributes(drop):
        nonlocal dropped
        kept = []
        for _ in range(u2()):
            name, length = struct.unpack(">HI", b[pos:pos + 6])
            chunk = take(6 + length)
            if drop and names.get(name) == b"MethodParameters":
                dropped += 1
            else:
                kept.append(chunk)
        out.extend(struct.pack(">H", len(kept)) + b"".join(kept))
    out.extend(take(6))                     # access flags, this class, super class
    interfaces = u2()
    out.extend(struct.pack(">H", interfaces) + take(2 * interfaces))
    for drop in (False, True):              # fields, then methods
        members = u2()
        out.extend(struct.pack(">H", members))
        for _ in range(members):
            out.extend(take(6))             # access flags, name, descriptor
            attributes(drop)
    attributes(False)                       # the class's own attributes
    if pos != len(b):
        sys.exit(f"{path}: {len(b) - pos} bytes left over")
    if dropped:
        open(path, "wb").write(out)

for p in sys.argv[1:]:
    strip(p)
PY
dex_mode=--debug; [ "$release" = 1 ] && dex_mode=--release
java -cp "$build_tools/lib/d8.jar" com.android.tools.r8.D8 "$dex_mode" \
    --min-api "$min_sdk" --lib "$platform_jar" --output "$work/dex" "${class_files[@]}"
[ -f "$work/dex/classes.dex" ] || die "d8 did not produce classes.dex"

# ---- resources + manifest -> APK
say "aapt2 -> APK"
# Gradle takes the package name from "namespace"; aapt2 wants it in the manifest.
sed "s|<manifest |<manifest package=\"$app_id\" |" "$android/app/src/main/AndroidManifest.xml" > "$work/AndroidManifest.xml"
grep -q "package=\"$app_id\"" "$work/AndroidManifest.xml" || die "could not add the package name to the manifest"
x86 "$build_tools/aapt2" compile --dir "$android/app/src/main/res" -o "$work/res.zip"
x86 "$build_tools/aapt2" link -o "$work/unaligned.apk" \
    -I "$platform_jar" --manifest "$work/AndroidManifest.xml" \
    --min-sdk-version "$min_sdk" --target-sdk-version "$target_sdk" \
    --version-code "$version_code" --version-name "$version_name" \
    "$work/res.zip"

mkdir -p "$work/lib/arm64-v8a"
llvm-strip --strip-debug -o "$work/lib/arm64-v8a/libdnd_player.so" "$so"
cp "$work/dex/classes.dex" "$work/classes.dex"
(cd "$work" && zip -q -X unaligned.apk classes.dex lib/arm64-v8a/libdnd_player.so)
x86 "$build_tools/zipalign" -f -p 4 "$work/unaligned.apk" "$work/aligned.apk"

# ---- sign (the usual Android debug key, made once; fine for sideloading)
if [ ! -f "$keystore" ]; then
    say "Creating debug key $keystore"
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -keystore "$keystore" -storepass android -keypass android \
        -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10950 \
        -dname "CN=Android Debug,O=Android,C=US" >/dev/null
fi
mkdir -p "$root/dist"
java --enable-native-access=ALL-UNNAMED -jar "$build_tools/lib/apksigner.jar" sign --ks "$keystore" \
    --ks-pass "${ANDROID_KEYSTORE_PASS:-pass:android}" \
    --ks-key-alias "${ANDROID_KEY_ALIAS:-androiddebugkey}" \
    --out "$root/dist/dnd-player.apk" "$work/aligned.apk"
rm -f "$root/dist/dnd-player.apk.idsig"
java --enable-native-access=ALL-UNNAMED -jar "$build_tools/lib/apksigner.jar" verify "$root/dist/dnd-player.apk"

say "Done"
echo "  APK: $root/dist/dnd-player.apk"

if [ "$install" = 1 ]; then
    command -v adb >/dev/null || die "adb is not installed"
    adb install -r "$root/dist/dnd-player.apk"
fi
