#!/usr/bin/env python3
"""Read-only live Stellar Testnet verification suite for scsk-contract.

Verifies that all deployed testnet contracts listed in deployments/testnet.json:
1. Are reachable on Stellar Testnet via Soroban JSON-RPC (getHealth / getLatestLedger).
2. Exist on-chain with live contract instance entries matching documented Wasm hashes.
3. Pass read-only simulated invocations (`stellar contract invoke --send=no`) with
   expected return values and emitted events, spending zero XLM and requiring no secret key.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
DEPLOYMENTS_PATH = REPO_ROOT / "deployments" / "testnet.json"


def rpc_call(rpc_url: str, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
    payload = {"jsonrpc": "2.0", "id": 1, "method": method}
    if params is not None:
        payload["params"] = params
    req = urllib.request.Request(
        rpc_url,
        data=json.dumps(payload).encode("utf-8"),
        headers={
            "Content-Type": "application/json",
            "User-Agent": "scsk-contract-verify/0.2.0",
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        body = json.loads(resp.read().decode("utf-8"))
    if "error" in body:
        raise RuntimeError(f"RPC {method} error: {body['error']}")
    return body["result"]


def run_stellar(args: list[str]) -> subprocess.CompletedProcess[str]:
    stellar_bin = shutil.which("stellar")
    if not stellar_bin:
        raise RuntimeError("`stellar` CLI not found in PATH (install Stellar CLI v22+)")
    return subprocess.run(
        [stellar_bin, *args],
        text=True,
        capture_output=True,
        check=False,
    )


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Verify live Stellar Testnet deployments for scsk-contract (read-only)."
    )
    parser.add_argument(
        "--compare-local",
        action="store_true",
        help="Also compare live on-chain Wasm hashes against locally built target/wasm32v1-none/release/*.wasm.",
    )
    args = parser.parse_args()

    config = json.loads(DEPLOYMENTS_PATH.read_text(encoding="utf-8"))
    rpc_url = config["rpc_url"]
    network = config["network"]
    source_account = config["source_account"]

    print(f"==> Checking Soroban RPC health ({rpc_url})...")
    health = rpc_call(rpc_url, "getHealth")
    latest = rpc_call(rpc_url, "getLatestLedger")
    print(
        f"    RPC status={health.get('status')} latest_ledger={latest.get('sequence')} "
        f"protocol_version={latest.get('protocolVersion')}"
    )

    failures: list[str] = []

    for name, entry in config["contracts"].items():
        cid = entry["contract_id"]
        expected_hash = entry["wasm_hash"]
        print(f"\n==> Verifying contract `{name}` ({cid})...")

        read_proc = run_stellar(
            ["contract", "read", "--id", cid, "--network", network]
        )
        if read_proc.returncode != 0:
            failures.append(
                f"{name}: `stellar contract read` failed: {read_proc.stderr.strip()}"
            )
            continue

        combined_read = read_proc.stdout + "\n" + read_proc.stderr
        if expected_hash not in combined_read:
            failures.append(
                f"{name}: on-chain instance output did not contain expected wasm hash {expected_hash}"
            )
            continue
        print(f"    PASS  On-chain instance live, Wasm hash matches {expected_hash[:16]}..")

        if args.compare_local:
            local_wasm = REPO_ROOT / entry["wasm_path"]
            if not local_wasm.exists():
                print(
                    f"    SKIP  Local Wasm not found at {entry['wasm_path']} (run `stellar contract build`)"
                )
            else:
                local_hash = sha256_file(local_wasm)
                if local_hash == expected_hash:
                    print(f"    PASS  Local build matches live testnet bytecode bit-for-bit")
                elif entry.get("v0_2_bytecode_updated"):
                    print(
                        f"    NOTE  Local v0.2.0 build ({local_hash[:16]}..) supersedes "
                        f"live v0.1.x deployment ({expected_hash[:16]}..); redeploy pending"
                    )
                else:
                    failures.append(
                        f"{name}: unexpected local vs on-chain Wasm hash mismatch "
                        f"(local={local_hash}, on-chain={expected_hash})"
                    )

        for check in entry.get("read_checks", []):
            invoke_args = [
                "contract",
                "invoke",
                "--id",
                cid,
                "--network",
                network,
                "--source-account",
                source_account,
                "--send=no",
                "--",
                *check["args"],
            ]
            proc = run_stellar(invoke_args)
            combined = proc.stdout + "\n" + proc.stderr
            if proc.returncode != 0:
                failures.append(
                    f"{name} {' '.join(check['args'])}: simulation failed: {combined.strip()}"
                )
                continue
            expected_sub = check["expected_substring"]
            if expected_sub not in combined:
                failures.append(
                    f"{name} {' '.join(check['args'])}: expected {expected_sub!r} in output, got {combined.strip()!r}"
                )
                continue
            print(
                f"    PASS  simulate `{' '.join(check['args'])}` -> matched {expected_sub}"
            )

    if failures:
        print("\nLive Testnet verification FAILED:", file=sys.stderr)
        for item in failures:
            print(f"  - {item}", file=sys.stderr)
        return 1

    print("\nAll live Stellar Testnet deployment checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
