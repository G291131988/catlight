"""Fetch only the required files from the Android NDK zip via HTTP Range requests."""
import io
import os
import struct
import sys
import urllib.request
import zipfile

URL = "https://dl.google.com/android/repository/android-ndk-r27c-windows.zip"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ndk-sysroot")


def fetch_range(start, end):
    req = urllib.request.Request(URL, headers={"Range": f"bytes={start}-{end}"})
    with urllib.request.urlopen(req, timeout=120) as resp:
        return resp.read()


def main():
    head = fetch_range(0, 0)
    total = int(urllib.request.urlopen(urllib.request.Request(URL, method="HEAD")).headers["Content-Length"])
    # EOCD is within last 64KB
    tail = fetch_range(total - 65536, total - 1)
    pos = tail.rfind(b"PK\x05\x06")
    if pos < 0:
        raise RuntimeError("EOCD not found")
    cd_size, cd_offset = struct.unpack_from("<II", tail, pos + 12)
    cd = fetch_range(cd_offset, cd_offset + cd_size - 1)
    # Parse central directory entries directly
    wanted = []
    i = 0
    while i + 46 <= len(cd):
        (sig, _, _, _, method, _, _, crc, comp_size, uncomp_size,
         name_len, extra_len, comment_len, _, _, _, local_off) = struct.unpack_from(
            "<IHHHHHHIIIHHHHHII", cd, i)
        if sig != 0x02014B50:
            break
        name = cd[i + 46:i + 46 + name_len].decode("utf-8", errors="replace")
        i += 46 + name_len + extra_len + comment_len
        if name.endswith("/"):
            continue
        # Select only the minimal arm64 API-29 sysroot pieces needed to link a cdylib
        prefix = "android-ndk-r27c/toolchains/llvm/prebuilt/windows-x86_64/"
        base = prefix + "sysroot/usr/lib/aarch64-linux-android/"
        direct_so = {"libc.so", "libdl.so", "libm.so", "liblog.so", "libunwind.so"}
        if name.startswith(base):
            rel = name[len(base):]
            needed = {"29/crtbegin_so.o", "29/crtend_so.o",
                      "29/crtbegin_dynamic.o", "29/crtend_android.o",
                      "29/libc.so", "29/libdl.so", "29/libm.so", "29/liblog.so"}
            if rel in needed or rel in direct_so:
                wanted.append((name, method, comp_size, uncomp_size, crc, local_off))
        elif name in (prefix + "lib/clang/18/lib/linux/libclang_rt.builtins-aarch64-android.a",
                      prefix + "lib/clang/18/lib/linux/aarch64/libunwind.a",
                      prefix + "bin/clang.exe",
                      prefix + "bin/ld.lld.exe",
                      prefix + "bin/libwinpthread-1.dll",
                      prefix + "bin/libxml2.dll",
                      prefix + "sysroot/usr/include/jni.h"):
            wanted.append((name, method, comp_size, uncomp_size, crc, local_off))

    print(f"NDK total={total}, central dir={cd_size}, selected entries={len(wanted)}")
    for w in wanted[:40]:
        print(f"  {w[0]}  ({w[2]} -> {w[3]} B)")
    if len(sys.argv) > 1 and sys.argv[1] == "--extract":
        total_bytes = sum(w[2] for w in wanted)
        print(f"Downloading compressed bytes: {total_bytes / 1024 / 1024:.2f} MiB")
        for name, method, comp_size, uncomp_size, crc, local_off in wanted:
            loc = fetch_range(local_off, local_off + 30)
            lname_len, lextra_len = struct.unpack_from("<HH", loc, 26)
            data_off = local_off + 30 + lname_len + lextra_len
            comp = fetch_range(data_off, data_off + comp_size - 1) if comp_size else b""
            if method == 0:
                raw = comp
            elif method == 8:
                import zlib
                d = zlib.decompressobj(-15)
                raw = d.decompress(comp) + d.flush()
            else:
                raise RuntimeError(f"unsupported method {method}")
            if len(raw) != uncomp_size or (zlib.crc32(raw) & 0xFFFFFFFF) != crc:
                raise RuntimeError(f"corrupt entry {name}")
            dest = os.path.join(OUT, name)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, "wb") as f:
                f.write(raw)
        print(f"Extracted to {OUT}")


if __name__ == "__main__":
    main()
