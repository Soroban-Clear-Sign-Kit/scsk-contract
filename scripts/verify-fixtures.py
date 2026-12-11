#!/usr/bin/env python3
"""Standalone fixture integrity verification and clear-sign scenario inspection CLI.

Uses Python 3 standard library only (zero external dependencies) so non-Rust
wallet, frontend, and hardware-signer developers can validate and inspect
SCSK-Contracts fixtures without compiling the Rust workspace.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
FIXTURES_DIR = REPO_ROOT / "fixtures"
MANIFEST_PATH = FIXTURES_DIR / "manifest.json"

REQUIRED_FIXTURE_KEYS = {
    "scenario_id",
    "name",
    "description",
    "tx_envelope_xdr",
    "auth_entries",
    "expected_events",
    "expected_summary",
}

REQUIRED_SUMMARY_KEYS = {
    "intent",
    "call_stack",
    "authorizers",
    "state_effects",
    "risk_level",
    "warnings",
}


def load_manifest() -> dict[str, Any]:
    if not MANIFEST_PATH.exists():
        raise FileNotFoundError(f"Manifest not found at {MANIFEST_PATH}")
    with MANIFEST_PATH.open("r", encoding="utf-8") as fh:
        return json.load(fh)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def validate_base64(value: str, label: str) -> int:
    if not isinstance(value, str) or not value:
        raise ValueError(f"{label} must be a non-empty base64 string")
    raw = base64.b64decode(value, validate=True)
    if not raw:
        raise ValueError(f"{label} decoded to 0 bytes")
    return len(raw)


def decode_xdr_with_stellar_cli(b64_xdr: str, xdr_type: str) -> dict[str, Any] | None:
    stellar_bin = shutil.which("stellar")
    if not stellar_bin:
        return None
    proc = subprocess.run(
        [stellar_bin, "xdr", "decode", "--type", xdr_type, "--output", "json"],
        input=b64_xdr,
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"stellar xdr decode failed for {xdr_type}: {proc.stderr.strip()}"
        )
    return json.loads(proc.stdout)


def cmd_check(decode_xdr: bool = False) -> int:
    manifest = load_manifest()
    files: dict[str, Any] = manifest.get("files", {})
    if not files:
        print("FAIL: manifest.json contains no files.", file=sys.stderr)
        return 1

    print(
        f"Verifying {len(files)} fixtures (schema_version={manifest.get('schema_version')})..."
    )

    errors: list[str] = []
    indexed_names = set(files.keys())

    # Check for orphaned JSON files in fixtures/
    for candidate in sorted(FIXTURES_DIR.glob("*.json")):
        if candidate.name == "manifest.json":
            continue
        if candidate.name not in indexed_names:
            errors.append(
                f"ORPHAN: {candidate.name} exists in fixtures/ but is not indexed in manifest.json"
            )

    stellar_available = bool(shutil.which("stellar"))
    if decode_xdr and not stellar_available:
        print(
            "WARN: --decode-xdr requested, but `stellar` CLI was not found in PATH.",
            file=sys.stderr,
        )

    for filename, meta in sorted(files.items()):
        path = FIXTURES_DIR / filename
        if not path.exists():
            errors.append(f"MISSING: {filename} referenced in manifest.json does not exist")
            continue

        actual_hash = sha256_file(path)
        expected_hash = meta.get("sha256")
        if actual_hash != expected_hash:
            errors.append(
                f"CHECKSUM MISMATCH: {filename} expected {expected_hash}, got {actual_hash}"
            )
            continue

        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            errors.append(f"INVALID JSON: {filename}: {exc}")
            continue

        missing_keys = REQUIRED_FIXTURE_KEYS - set(data.keys())
        if missing_keys:
            errors.append(f"SCHEMA ERROR: {filename} missing keys {sorted(missing_keys)}")
            continue

        if data["scenario_id"] != meta.get("scenario_id"):
            errors.append(
                f"ID MISMATCH: {filename} has scenario_id={data['scenario_id']!r}, manifest has {meta.get('scenario_id')!r}"
            )

        summary_missing = REQUIRED_SUMMARY_KEYS - set(data["expected_summary"].keys())
        if summary_missing:
            errors.append(
                f"SUMMARY SCHEMA ERROR: {filename} missing keys {sorted(summary_missing)}"
            )

        try:
            tx_bytes = validate_base64(data["tx_envelope_xdr"], f"{filename}.tx_envelope_xdr")
            for idx, entry in enumerate(data["auth_entries"]):
                validate_base64(
                    entry.get("entry_xdr", ""),
                    f"{filename}.auth_entries[{idx}].entry_xdr",
                )
            for idx, event in enumerate(data["expected_events"]):
                validate_base64(
                    event.get("event_xdr", ""),
                    f"{filename}.expected_events[{idx}].event_xdr",
                )

            if decode_xdr and stellar_available:
                decode_xdr_with_stellar_cli(data["tx_envelope_xdr"], "TransactionEnvelope")
                for entry in data["auth_entries"]:
                    decode_xdr_with_stellar_cli(
                        entry["entry_xdr"], "SorobanAuthorizationEntry"
                    )
                for event in data["expected_events"]:
                    decode_xdr_with_stellar_cli(event["event_xdr"], "ContractEvent")
        except Exception as exc:
            errors.append(f"XDR ERROR: {filename}: {exc}")
            continue

        risk = data["expected_summary"]["risk_level"]
        print(
            f"  PASS  {filename:<38} sha256={actual_hash[:12]}.. "
            f"tx={tx_bytes:>4}B auths={len(data['auth_entries'])} "
            f"events={len(data['expected_events'])} risk={risk}"
        )

    if errors:
        print("\nVerification FAILED:", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    extra = " + Stellar XDR decode" if (decode_xdr and stellar_available) else ""
    print(f"\nAll {len(files)} fixtures passed SHA-256 and schema verification{extra}.")
    return 0


def cmd_list() -> int:
    manifest = load_manifest()
    files: dict[str, Any] = manifest.get("files", {})
    print(f"{'Scenario ID':<34} {'Risk':<9} {'Auths':>5} {'Events':>6}  Name")
    print("-" * 100)
    for filename in sorted(files.keys()):
        data = json.loads((FIXTURES_DIR / filename).read_text(encoding="utf-8"))
        risk = data["expected_summary"]["risk_level"]
        print(
            f"{data['scenario_id']:<34} {risk:<9} "
            f"{len(data['auth_entries']):>5} {len(data['expected_events']):>6}  {data['name']}"
        )
    return 0


def print_invocation_tree(inv: dict[str, Any], indent: int = 2) -> None:
    prefix = " " * indent
    contract = inv["contract"]
    short_contract = f"{contract[:8]}..{contract[-6:]}" if len(contract) > 18 else contract
    print(f"{prefix}- {short_contract}::{inv['function']}({len(inv['args'])} args)")
    for sub in inv.get("sub_invocations", []):
        print_invocation_tree(sub, indent + 4)


def cmd_inspect(scenario_id: str, decode_xdr: bool = False) -> int:
    filename = scenario_id if scenario_id.endswith(".json") else f"{scenario_id}.json"
    path = FIXTURES_DIR / filename
    if not path.exists():
        print(f"Error: fixture not found: {path}", file=sys.stderr)
        return 1

    data = json.loads(path.read_text(encoding="utf-8"))
    summary = data["expected_summary"]
    tx_len = len(base64.b64decode(data["tx_envelope_xdr"]))

    print("=" * 78)
    print(f"Scenario:    {data['scenario_id']} — {data['name']}")
    print(f"Description: {data['description']}")
    print(f"SHA-256:     {sha256_file(path)}")
    print(f"Tx Envelope: {tx_len} bytes (base64 XDR)")
    print(f"Risk Level:  {summary['risk_level'].upper()}")
    if summary["warnings"]:
        print(f"Warnings:    {', '.join(summary['warnings'])}")
    print("-" * 78)
    print(f"Intent:      {summary['intent']}")
    print("\nCall Stack:")
    for step in summary["call_stack"]:
        print(f"  -> {step}")

    print(f"\nAuthorization Entries ({len(data['auth_entries'])}):")
    if not data["auth_entries"]:
        print("  (none — read-only or unauthenticated call)")
    for idx, entry in enumerate(data["auth_entries"], start=1):
        print(f"  [{idx}] Principal: {entry['address']} ({entry['credentials_type']})")
        print_invocation_tree(entry["root_invocation"], indent=6)

    print(f"\nExpected Events ({len(data['expected_events'])}):")
    for idx, ev in enumerate(data["expected_events"], start=1):
        print(f"  [{idx}] Contract: {ev['contract'][:16]}..")
        print(f"      Topics:   {json.dumps(ev['topics'])}")
        print(f"      Data:     {json.dumps(ev['data'])}")

    print("\nExpected State Effects:")
    for eff in summary["state_effects"]:
        print(f"  * {eff}")

    if decode_xdr:
        decoded = decode_xdr_with_stellar_cli(
            data["tx_envelope_xdr"], "TransactionEnvelope"
        )
        if decoded is not None:
            print("\nDecoded TransactionEnvelope XDR (via stellar CLI):")
            print(json.dumps(decoded, indent=2))
        else:
            print("\n(stellar CLI not found; skipping live XDR decode)", file=sys.stderr)

    print("=" * 78)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Verify SHA-256 integrity and inspect SCSK-Contracts test fixtures."
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument(
        "--check",
        action="store_true",
        help="Verify SHA-256 checksums, manifest completeness, and base64 XDR validity.",
    )
    group.add_argument(
        "--list",
        action="store_true",
        help="List all indexed scenario fixtures with risk levels and counts.",
    )
    group.add_argument(
        "--inspect",
        metavar="SCENARIO_ID",
        help="Print a clear-sign inspection summary for a scenario (e.g. 01_standard_require_auth).",
    )
    parser.add_argument(
        "--decode-xdr",
        action="store_true",
        help="Also decode base64 XDR payloads using `stellar xdr decode` (requires Stellar CLI).",
    )

    args = parser.parse_args()
    if args.check:
        return cmd_check(decode_xdr=args.decode_xdr)
    if args.list:
        return cmd_list()
    return cmd_inspect(args.inspect, decode_xdr=args.decode_xdr)


if __name__ == "__main__":
    sys.exit(main())
