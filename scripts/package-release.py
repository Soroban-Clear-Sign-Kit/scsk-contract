#!/usr/bin/env python3
"""Package compiled Soroban WASM artifacts and deterministic fixtures into a
verifiable release archive with SHA-256 checksums.

Usage:
    stellar contract build
    python scripts/package-release.py --version v0.2.0
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import sys
import tarfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
WASM_DIR = REPO_ROOT / "target" / "wasm32v1-none" / "release"
FIXTURES_DIR = REPO_ROOT / "fixtures"
DEPLOYMENTS_FILE = REPO_ROOT / "deployments" / "testnet.json"
BUDGET_FILE = REPO_ROOT / "size-budget.json"
DIST_DIR = REPO_ROOT / "dist"


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Build a checksummed scsk-contract release bundle."
    )
    parser.add_argument(
        "--version",
        required=True,
        help="Release version tag (e.g. v0.2.0).",
    )
    args = parser.parse_args()
    version = args.version

    budgets: dict[str, int] = json.loads(BUDGET_FILE.read_text(encoding="utf-8"))
    wasm_files = [REPO_ROOT / rel for rel in sorted(budgets.keys())]
    for wf in wasm_files:
        if not wf.exists():
            print(
                f"Error: missing {wf}. Run `stellar contract build` first.",
                file=sys.stderr,
            )
            return 1

    stage_name = f"scsk-contract-{version}"
    stage_dir = DIST_DIR / stage_name
    if stage_dir.exists():
        shutil.rmtree(stage_dir)
    (stage_dir / "wasm").mkdir(parents=True, exist_ok=True)
    (stage_dir / "fixtures").mkdir(parents=True, exist_ok=True)
    (stage_dir / "deployments").mkdir(parents=True, exist_ok=True)

    checksum_lines: list[str] = []

    for wf in wasm_files:
        dst = stage_dir / "wasm" / wf.name
        shutil.copy2(wf, dst)
        checksum_lines.append(f"{sha256_file(dst)}  wasm/{wf.name}")

    for fx in sorted(FIXTURES_DIR.glob("*.json")):
        dst = stage_dir / "fixtures" / fx.name
        shutil.copy2(fx, dst)
        checksum_lines.append(f"{sha256_file(dst)}  fixtures/{fx.name}")

    if DEPLOYMENTS_FILE.exists():
        dst = stage_dir / "deployments" / DEPLOYMENTS_FILE.name
        shutil.copy2(DEPLOYMENTS_FILE, dst)
        checksum_lines.append(f"{sha256_file(dst)}  deployments/{DEPLOYMENTS_FILE.name}")

    shutil.copy2(REPO_ROOT / "LICENSE", stage_dir / "LICENSE")
    shutil.copy2(REPO_ROOT / "size-budget.json", stage_dir / "size-budget.json")

    sums_path = stage_dir / "SHA256SUMS.txt"
    sums_path.write_text("\n".join(checksum_lines) + "\n", encoding="utf-8")

    archive_path = DIST_DIR / f"{stage_name}.tar.gz"
    with tarfile.open(archive_path, "w:gz") as tar:
        tar.add(stage_dir, arcname=stage_name)

    archive_sha = sha256_file(archive_path)
    (DIST_DIR / f"{stage_name}.tar.gz.sha256").write_text(
        f"{archive_sha}  {archive_path.name}\n", encoding="utf-8"
    )

    print(f"Created release bundle: {archive_path}")
    print(f"Archive SHA-256:        {archive_sha}")
    print(f"Indexed artifacts:      {len(checksum_lines)} files in SHA256SUMS.txt")
    return 0


if __name__ == "__main__":
    sys.exit(main())
