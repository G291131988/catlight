"""Android linker wrapper: invokes the extracted official NDK clang for aarch64-linux-android29."""
import os
import subprocess
import sys

BASE = os.path.dirname(os.path.abspath(__file__))
PREFIX = os.path.join(BASE, "ndk-sysroot", "android-ndk-r27c",
                      "toolchains", "llvm", "prebuilt", "windows-x86_64")
CLANG = os.path.join(PREFIX, "bin", "clang.exe")
LIB29 = os.path.join(PREFIX, "sysroot", "usr", "lib", "aarch64-linux-android", "29")
CLANG_LIB = os.path.join(PREFIX, "lib", "clang", "18", "lib", "linux")
CLANG_LIB_AARCH64 = os.path.join(CLANG_LIB, "aarch64")

BLOCKED = {"-mfix-cortex-a53-843419", "-Wl,--no-undefined-version"}
args = [a for a in sys.argv[1:] if a not in BLOCKED and not a.startswith("-Wl,--version-script=")]

cmd = [
    CLANG,
    "--target=aarch64-linux-android29",
    "--sysroot=" + os.path.join(PREFIX, "sysroot"),
    "-fuse-ld=lld",
    "-L" + LIB29,
    "-L" + CLANG_LIB,
    "-L" + CLANG_LIB_AARCH64,
] + args
sys.exit(subprocess.call(cmd))
