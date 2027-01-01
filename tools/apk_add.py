"""Append files (STORED/uncompressed) to an existing APK zip."""
import os
import sys
import zipfile

def winpath(p):
    """Convert MSYS-style /c/... paths to Windows C:/... paths."""
    if len(p) >= 3 and p[0] == "/" and p[2] == "/" and p[1].isalpha():
        return p[1].upper() + ":" + p[2:]
    return p


apk = winpath(sys.argv[1])
pairs = [p.split(":", 1) for p in sys.argv[2:]]
with zipfile.ZipFile(apk, "a", compression=zipfile.ZIP_STORED, allowZip64=True) as zf:
    for src, arc in pairs:
        src = winpath(src)
        zi = zipfile.ZipInfo(arc)
        zi.compress_type = zipfile.ZIP_STORED
        zi.external_attr = 0o644 << 16
        with open(src, "rb") as f:
            zf.writestr(zi, f.read())
print("added:", ", ".join(arc for _, arc in pairs))
