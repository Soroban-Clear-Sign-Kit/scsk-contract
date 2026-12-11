#!/usr/bin/env python3
"""Scan tracked repository files for leaked Stellar secret seeds (StrKey S...)
and private key material.

Validates candidate Stellar secret seeds with Base32 decoding, version byte
check (18 << 3 = 144 = 'S'), and CRC16-XModem checksum so base64 XDR strings
never trigger false positives.
"""

from __future__ import annotations

import base64
import re
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
STELLAR_SEED_RE = re.compile(r"\bS[A-Z2-7]{55}\b")
PEM_KEY_RE = re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |)PRIVATE KEY-----")


def crc16_xmodem(data: bytes) -> int:
    crc = 0x0000
    for byte in data:
        crc ^= byte << 8
        for _ in range(8):
            if crc & 0x8000:
                crc = ((crc << 1) ^ 0x1021) & 0xFFFF
            else:
                crc = (crc << 1) & 0xFFFF
    return crc


def is_valid_stellar_secret_seed(candidate: str) -> bool:
    if len(candidate) != 56 or not candidate.startswith("S"):
        return False
    try:
        raw = base64.b32decode(candidate)
    except Exception:
        return False
    if len(raw) != 35:
        return False
    # Stellar StrKey version byte for ED25519_SECRET_SEED is 18 << 3 = 144 (0x90)
    if raw[0] != (18 << 3):
        return False
    payload = raw[:-2]
    expected_crc = int.from_bytes(raw[-2:], "little")
    return crc16_xmodem(payload) == expected_crc


def tracked_files() -> list[Path]:
    proc = subprocess.run(
        ["git", "ls-files"],
        cwd=REPO_ROOT,
        text=True,
        capture_output=True,
        check=True,
    )
    return [REPO_ROOT / line for line in proc.stdout.splitlines() if line.strip()]


def main() -> int:
    findings: list[str] = []
    files = tracked_files()

    for path in files:
        if not path.is_file():
            continue
        if path.suffix in {".wasm", ".png", ".jpg", ".gz", ".tar"}:
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue

        rel = path.relative_to(REPO_ROOT)
        for lineno, line in enumerate(text.splitlines(), start=1):
            for match in STELLAR_SEED_RE.finditer(line):
                seed = match.group(0)
                if is_valid_stellar_secret_seed(seed):
                    findings.append(
                        f"{rel}:{lineno}: valid Stellar StrKey secret seed detected ({seed[:4]}...{seed[-4:]})"
                    )
            if PEM_KEY_RE.search(line):
                findings.append(f"{rel}:{lineno}: PEM private key header detected")

    if findings:
        print("SECRET SCAN FAILED:", file=sys.stderr)
        for item in findings:
            print(f"  - {item}", file=sys.stderr)
        return 1

    print(f"Secret scan passed: 0 Stellar secret seeds or PEM keys across {len(files)} tracked files.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
