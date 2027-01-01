#!/usr/bin/env bash
# Clean-room Android APK 一键构建脚本（Windows Git Bash + JDK 25 + Zig + Android SDK build-tools）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/android-app"
SDK="$ROOT/tools/android-sdk"
BT="$SDK/build-tools/35.0.0"
JAVA_HOME="/g/Program Files/jdk-25"
ZIG_DIR="$ROOT/tools/zig-windows-x86_64-0.13.0"
WORK="$APP/build"
OUT="$APP/CatLightCore-arm64.apk"

export JAVA_HOME
export PATH="$JAVA_HOME/bin:$ZIG_DIR:$PATH"

echo "==> [1/6] 编译 JNI 胶水 + 交叉编译 Rust 核心 -> libcatlight_core.so (arm64-v8a)"
NDK_PREFIX="$ROOT/tools/ndk-sysroot/android-ndk-r27c/toolchains/llvm/prebuilt/windows-x86_64"
# jni.h 不入库：缺失时从抽取好的 NDK sysroot 自动复制
if [ ! -f "$ROOT/tools/jni-include/jni.h" ]; then
  mkdir -p "$ROOT/tools/jni-include"
  cp "$NDK_PREFIX/sysroot/usr/include/jni.h" "$ROOT/tools/jni-include/jni.h"
fi
"$NDK_PREFIX/bin/clang.exe" --target=aarch64-linux-android29 \
  -I "$ROOT/tools/jni-include" \
  -c -o "$ROOT/tools/jni.o" \
  "$ROOT/rust-core/android-bridge/catlight_jni.c"
(
  cd "$ROOT/rust-core/catlight-core"
  cargo build --offline --release --target aarch64-linux-android
)

echo "==> [2/6] 编译 Android 资源 (aapt2)"
rm -rf "$WORK"
mkdir -p "$WORK/obj" "$WORK/dex" "$WORK/gen" "$WORK/apk/lib/arm64-v8a"
"$BT/aapt2.exe" compile --dir "$APP/res" -o "$WORK/res.zip"
"$BT/aapt2.exe" link \
  -I "$SDK/platforms/android-35/android.jar" \
  --manifest "$APP/AndroidManifest.xml" \
  --java "$WORK/gen" \
  -o "$WORK/apk/base.apk" \
  --auto-add-overlay \
  "$WORK/res.zip"

echo "==> [3/6] 编译 Java 源码 (javac --release 17)"
"$JAVA_HOME/bin/javac.exe" --release 17 \
  -cp "$SDK/platforms/android-35/android.jar" \
  -d "$WORK/obj" \
  "$WORK/gen/com/example/catlight/core/R.java" \
  "$APP/src/com/example/catlight/core/"*.java

echo "==> [4/6] 转换为 DEX (d8)"
"$JAVA_HOME/bin/java.exe" -cp "$BT/lib/d8.jar" com.android.tools.r8.D8 \
  --min-api 29 \
  --lib "$SDK/platforms/android-35/android.jar" \
  --output "$WORK/dex" \
  "$WORK/obj/com/example/catlight/core/"*.class

echo "==> [5/6] 打包 classes.dex + libcatlight_core.so"
cp "$WORK/dex/classes.dex" "$WORK/apk/classes.dex"
cp "$ROOT/rust-core/catlight-core/target/aarch64-linux-android/release/libcatlight_core.so" \
   "$WORK/apk/lib/arm64-v8a/libcatlight_core.so"
cp "$WORK/apk/base.apk" "$WORK/unsigned.apk"
python "$ROOT/tools/apk_add.py" "$WORK/unsigned.apk" \
  "$WORK/apk/classes.dex:classes.dex" \
  "$WORK/apk/lib/arm64-v8a/libcatlight_core.so:lib/arm64-v8a/libcatlight_core.so"
"$BT/zipalign.exe" -f -p 4 "$WORK/unsigned.apk" "$WORK/aligned.apk"

echo "==> [6/6] 生成调试签名并签名 APK"
if [ ! -f "$APP/debug.jks" ]; then
  "$JAVA_HOME/bin/keytool.exe" -genkeypair -v \
    -keystore "$APP/debug.jks" -alias catlight \
    -keyalg RSA -keysize 2048 -validity 3650 \
    -storepass android123 -keypass android123 \
    -dname "CN=CatLight Core, OU=CleanRoom, O=Local, L=Local, ST=Local, C=CN" >/dev/null
fi
"$BT/apksigner.bat" sign \
  --ks "$APP/debug.jks" \
  --ks-key-alias catlight \
  --ks-pass pass:android123 \
  --key-pass pass:android123 \
  --out "$OUT" \
  "$WORK/aligned.apk"

echo "==> 校验签名与结构"
"$BT/apksigner.bat" verify --verbose --print-certs "$OUT"
echo "==> APK 内容"
unzip -l "$OUT" | grep -E "classes.dex|lib/|AndroidManifest|resources.arsc"
echo "==> 完成: $OUT"
ls -lh "$OUT"
