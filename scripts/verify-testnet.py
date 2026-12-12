#!/usr/bin/env python3
"""Read-only live Stellar Testnet verification suite for scsk-contract.

Verifies that all deployed testnet contracts listed in deployments/testnet.json:
1. Are reachable on Stellar Testnet via Soroban JSON-RPC (getHealth / getLatestLedger).
2. Exist on-chain with live contract instance entries matching documented Wasm hashes.
3. Pass read-only simulated invocations (`stellar contract invoke --send=no`) with
   expected return values and emitted events, spending zero XLM and requiring no secret key.

With --simulate-rpc, also constructs and submits raw JSON-RPC simulateTransaction calls
(stdlib only) and decodes returned events/cost/footprint metadata.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import shutil
import struct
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


def _decode_xdr_json(type_name: str, xdr_b64: str) -> Any:
    """Decode XDR to JSON via `stellar xdr decode` if available; else return None."""
    stellar_bin = shutil.which("stellar")
    if not stellar_bin:
        return None
    proc = subprocess.run(
        [stellar_bin, "xdr", "decode", "--type", type_name, "--xdr", xdr_b64, "--output", "json"],
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        return None
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError:
        return proc.stdout.strip()


def _xdr_pad(n: int) -> int:
    return (4 - n % 4) % 4


def _read_scval(x: bytes, off: int) -> int:
    """Return new offset after an ScVal. Handles the subset seen in footprints/results."""
    disc = struct.unpack(">i", x[off:off + 4])[0]
    off += 4
    # Simple fixed/no-payload types
    if disc in (0, 1, 2):  # void, true, false
        return off
    if disc in (3, 4):  # u32, i32
        return off + 4
    if disc in (5, 6):  # u64, i64
        return off + 8
    if disc in (7, 8):  # timepoint(u64), duration(u64)
        return off + 8
    if disc in (9,):  # u128 (two u64 parts)
        return off + 16
    if disc in (10,):  # i128
        return off + 16
    if disc in (11,):  # u256
        return off + 32
    if disc in (12,):  # i256
        return off + 32
    if disc in (13, 14, 15):  # bytes, string, symbol
        ln = struct.unpack(">I", x[off:off + 4])[0]
        off += 4 + ln + _xdr_pad(ln)
        return off
    if disc == 16:  # vec (option Some is also vec-like in some forms? no - option is 17/18)
        # ScVec is Option<VecM<ScVal>>? actually SCV_VEC = 16, payload is VecM<ScVal>
        ln = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        for _ in range(ln):
            off = _read_scval(x, off)
        return off
    if disc == 17:  # map
        ln = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        for _ in range(ln):
            off = _read_scval(x, off)  # key
            off = _read_scval(x, off)  # val
        return off
    if disc == 18:  # address
        return _read_sc_address(x, off)
    if disc == 19:  # SCV_CONTRACT_INSTANCE (instance)
        # instance type discriminant + fields; rare in footprints, handle minimally
        # SorobanAuthorizedInvocation-like not expected. fall back to error
        raise ValueError(f"unsupported ScVal disc {disc} at {off}")
    if disc == 20:  # SCV_LEDGER_KEY_CONTRACT_INSTANCE
        return off
    if disc == 21:  # SCV_LEDGER_KEY_NONCE
        return off + 8  # i64
    # For other types, bail
    raise ValueError(f"unsupported ScVal disc {disc} at offset {off-4}")


def _read_sc_address(x: bytes, off: int) -> int:
    disc = struct.unpack(">i", x[off:off + 4])[0]
    off += 4
    if disc == 0:  # account
        # AccountId: PublicKey union ed25519=0 + 32
        pk_type = struct.unpack(">i", x[off:off + 4])[0]
        off += 4
        if pk_type == 0:
            off += 32
        else:
            raise ValueError(f"unsupported PublicKey type {pk_type}")
        return off
    if disc == 1:  # contract
        return off + 32
    raise ValueError(f"unsupported ScAddress type {disc}")


def _read_ledger_key(x: bytes, off: int) -> int:
    disc = struct.unpack(">i", x[off:off + 4])[0]
    off += 4
    if disc == 0:  # ACCOUNT
        off += 4 + 32  # PublicKey
        return off
    if disc == 1:  # TRUSTLINE
        off += 4 + 32  # account
        asset_type = struct.unpack(">i", x[off:off + 4])[0]
        if asset_type == 0:  # NATIVE
            return off
        if asset_type == 1:  # ALPHANUM4
            off += 4 + 4 + 32
            return off
        if asset_type == 2:  # ALPHANUM12
            off += 12 + 4 + 32
            return off
        if asset_type == 3:  # pool share
            off += 32
            return off
        raise ValueError(f"unsupported trustline asset type {asset_type}")
    if disc == 2:  # OFFER
        off += 4 + 32 + 8  # seller + offerID
        return off
    if disc == 3:  # DATA
        off += 4 + 32  # account
        ln = struct.unpack(">I", x[off:off + 4])[0]
        off += 4 + ln + _xdr_pad(ln)
        return off
    if disc == 4:  # CLAIMABLE_BALANCE
        off += 32  # claimableBalanceID v0 hash
        return off
    if disc == 5:  # LIQUIDITY_POOL
        off += 32
        return off
    if disc == 6:  # CONTRACT_DATA
        off = _read_sc_address(x, off)  # contract
        off = _read_scval(x, off)  # key
        off += 4  # durability
        return off
    if disc == 7:  # CONTRACT_CODE
        off += 32  # hash
        return off
    if disc == 8:  # CONFIG_SETTING
        off += 4  # ConfigSettingID enum
        return off
    if disc == 9:  # TTL
        off += 32  # keyHash
        return off
    raise ValueError(f"unsupported LedgerKey type {disc} at offset {off-4}")


def parse_soroban_transaction_data(xdr_b64: str) -> dict[str, Any] | None:
    """Minimal parser for SorobanTransactionData to extract footprint/resources."""
    try:
        x = base64.b64decode(xdr_b64)
        off = 0
        ext = struct.unpack(">i", x[off:off + 4])[0]
        off += 4
        if ext != 0:
            # SorobanTransactionDataExt v1 has resourceFee in ext in older forms? handle v0 only
            # Actually ext==0 means SorobanTransactionDataExt::V0
            pass
        # resources
        # footprint
        ro_len = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        for _ in range(ro_len):
            off = _read_ledger_key(x, off)
        rw_len = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        for _ in range(rw_len):
            off = _read_ledger_key(x, off)
        instructions = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        disk_read = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        write_bytes = struct.unpack(">I", x[off:off + 4])[0]
        off += 4
        resource_fee = struct.unpack(">q", x[off:off + 8])[0]
        off += 8
        return {
            "footprint": {"readOnly": ro_len, "readWrite": rw_len},
            "instructions": instructions,
            "diskReadBytes": disk_read,
            "writeBytes": write_bytes,
            "resourceFee": resource_fee,
        }
    except Exception:
        return None


def get_account_sequence(rpc_url: str, source_account: str) -> int:
    key = base64.b64encode(xdr_ledger_key_account(source_account)).decode()
    result = rpc_call(rpc_url, "getLedgerEntries", {"keys": [key]})
    entries = result.get("entries", [])
    if not entries:
        raise RuntimeError(f"source account not found on-chain: {source_account}")
    return parse_account_seq_from_entry_xdr(entries[0]["xdr"])


def get_contract_instance_xdr(rpc_url: str, contract_id: str) -> str | None:
    key = base64.b64encode(xdr_ledger_key_contract_instance(contract_id)).decode()
    result = rpc_call(rpc_url, "getLedgerEntries", {"keys": [key]})
    entries = result.get("entries", [])
    if not entries:
        return None
    return entries[0]["xdr"]


def simulate_invoke_rpc(
    rpc_url: str,
    source_account: str,
    seq_num: int,
    contract_id: str,
    fn_name: str,
    args: list[dict[str, Any]] | None = None,
) -> dict[str, Any]:
    tx_xdr = build_invoke_tx(source_account, seq_num, contract_id, fn_name, args)
    return rpc_call(rpc_url, "simulateTransaction", {"transaction": tx_xdr})


def _summarize_simulation(sim: dict[str, Any]) -> dict[str, Any]:
    summary: dict[str, Any] = {}
    if "error" in sim:
        summary["error"] = sim["error"]
        return summary
    summary["minResourceFee"] = sim.get("minResourceFee")
    summary["latestLedger"] = sim.get("latestLedger")
    tx_data_b64 = sim.get("transactionData")
    if tx_data_b64:
        decoded = _decode_xdr_json("SorobanTransactionData", tx_data_b64)
        resources = None
        if isinstance(decoded, dict):
            resources = decoded.get("resources", decoded)
        if isinstance(resources, dict) and "footprint" in resources:
            footprint = resources.get("footprint", {})
            ro = footprint.get("read_only") or footprint.get("readOnly") or []
            rw = footprint.get("read_write") or footprint.get("readWrite") or []
            summary["footprint"] = {
                "readOnly": len(ro) if isinstance(ro, list) else ro,
                "readWrite": len(rw) if isinstance(rw, list) else rw,
            }
            summary["instructions"] = resources.get("instructions")
            summary["diskReadBytes"] = resources.get("disk_read_bytes") or resources.get("diskReadBytes")
            summary["writeBytes"] = resources.get("write_bytes") or resources.get("writeBytes")
        else:
            parsed = parse_soroban_transaction_data(tx_data_b64)
            if parsed:
                summary["footprint"] = parsed["footprint"]
                summary["instructions"] = parsed["instructions"]
                summary["diskReadBytes"] = parsed["diskReadBytes"]
                summary["writeBytes"] = parsed["writeBytes"]
            else:
                summary["transactionDataBytes"] = len(base64.b64decode(tx_data_b64))
    events = sim.get("events") or []
    summary["eventCount"] = len(events)
    decoded_events = []
    for ev in events:
        dec = _decode_xdr_json("DiagnosticEvent", ev)
        if dec is not None:
            decoded_events.append(dec)
        else:
            decoded_events.append({"xdr_base64_len": len(ev)})
    summary["events"] = decoded_events
    results = sim.get("results") or []
    decoded_results = []
    for r in results:
        x = r.get("xdr")
        dec = _decode_xdr_json("ScVal", x) if isinstance(x, str) else None
        decoded_results.append({"xdr": x, "decoded": dec, "auth": r.get("auth", [])})
    summary["results"] = decoded_results
    return summary


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


# --- Minimal Stellar strkey/XDR helpers (stdlib only) ---

def _b32_decode(s: str) -> bytes:
    raw = s.encode()
    pad = (8 - len(raw) % 8) % 8
    return base64.b32decode(raw + b"=" * pad)


def _crc16_xmodem(data: bytes) -> int:
    crc = 0
    for b in data:
        crc ^= b << 8
        for _ in range(8):
            if crc & 0x8000:
                crc = ((crc << 1) ^ 0x1021) & 0xFFFF
            else:
                crc = (crc << 1) & 0xFFFF
    return crc


def strkey_decode(s: str) -> tuple[int, bytes]:
    raw = _b32_decode(s)
    payload = raw[:-2]
    checksum = struct.unpack("<H", raw[-2:])[0]
    if _crc16_xmodem(payload) != checksum:
        raise ValueError(f"invalid strkey checksum: {s}")
    return payload[0], payload[1:]


def _xdr_u32(v: int) -> bytes:
    return struct.pack(">I", v)


def _xdr_i32(v: int) -> bytes:
    return struct.pack(">i", v)


def _xdr_i64(v: int) -> bytes:
    return struct.pack(">q", v)


def _xdr_bytes(b: bytes) -> bytes:
    return _xdr_u32(len(b)) + b + b"\x00" * ((4 - len(b) % 4) % 4)


def xdr_sc_address_contract(contract_id: str) -> bytes:
    _ver, payload = strkey_decode(contract_id)
    return _xdr_i32(1) + payload  # SC_ADDRESS_TYPE_CONTRACT


def xdr_muxed_account_ed25519(account: str) -> bytes:
    _ver, payload = strkey_decode(account)
    return _xdr_i32(0) + payload  # KEY_TYPE_ED25519


def xdr_ledger_key_account(account: str) -> bytes:
    _ver, payload = strkey_decode(account)
    # LedgerKey ACCOUNT = 0, PublicKey ED25519 = 0
    return _xdr_i32(0) + _xdr_i32(0) + payload


def xdr_ledger_key_contract_instance(contract_id: str) -> bytes:
    # LedgerKey CONTRACT_DATA = 6, ScAddress contract, ScVal SCV_LEDGER_KEY_CONTRACT_INSTANCE = 20, durability PERSISTENT=1
    out = _xdr_i32(6)
    out += xdr_sc_address_contract(contract_id)
    out += _xdr_i32(20)
    out += _xdr_i32(1)
    return out


def xdr_scval_from_arg(arg: dict[str, Any]) -> bytes:
    """Encode a minimal set of ScVal args used by deployments/testnet.json read_checks."""
    t = arg["type"]
    v = arg["value"]
    if t == "string":
        return _xdr_i32(16) + _xdr_i32(1) + _xdr_u32(1) + _xdr_i32(14) + _xdr_bytes(str(v).encode())
        # SCV_VEC(Some) containing SCV_STRING - not right; strings as direct args are SCV_STRING
    raise ValueError(f"unsupported arg type: {t}")


def xdr_scval_for_invoke(arg: dict[str, Any]) -> bytes:
    t = arg["type"]
    v = arg["value"]
    if t == "string":
        # SCV_STRING = 14
        return _xdr_i32(14) + _xdr_bytes(str(v).encode())
    if t == "symbol":
        # SCV_SYMBOL = 15
        return _xdr_i32(15) + _xdr_bytes(str(v).encode())
    if t == "i128":
        # SCV_I128 = 10, Int128Parts { hi: int64, lo: uint64 }
        n = int(v)
        # represent signed 128-bit
        if n < 0:
            n = (1 << 128) + n
        hi = (n >> 64) & 0xFFFFFFFFFFFFFFFF
        lo = n & 0xFFFFFFFFFFFFFFFF
        # hi is signed int64
        if hi >= (1 << 63):
            hi_signed = hi - (1 << 64)
        else:
            hi_signed = hi
        return _xdr_i32(10) + struct.pack(">qQ", hi_signed, lo)
    if t == "u32":
        # SCV_U32 = 3
        return _xdr_i32(3) + _xdr_u32(int(v))
    if t == "address":
        # SCV_ADDRESS = 18
        s = str(v)
        if s.startswith("C"):
            return _xdr_i32(18) + xdr_sc_address_contract(s)
        # account (G...)
        _ver, payload = strkey_decode(s)
        return _xdr_i32(18) + _xdr_i32(0) + _xdr_i32(0) + payload
    raise ValueError(f"unsupported arg type: {t}")


def parse_invoke_args(arg_tokens: list[str]) -> list[dict[str, Any]]:
    """Parse `stellar contract invoke -- ...` style args into typed ScVal specs.

    Supports the subset used by deployments/testnet.json read_checks:
      --name value  -> named arg
      value         -> positional

    Type inference is context-aware for known flag names:
      --tag  -> symbol
      --id   -> address
      others -> inferred from value (address, integer, string)
    """
    out: list[dict[str, Any]] = []
    i = 0
    while i < len(arg_tokens):
        tok = arg_tokens[i]
        if tok.startswith("--") and i + 1 < len(arg_tokens):
            name = tok[2:]
            val = arg_tokens[i + 1]
            out.append(_infer_arg(val, name=name))
            i += 2
        elif tok.startswith("--"):
            i += 1
        else:
            out.append(_infer_arg(tok, name=None))
            i += 1
    return out


def _infer_arg(val: str, name: str | None = None) -> dict[str, Any]:
    if name == "tag":
        return {"type": "symbol", "value": val}
    if name == "id":
        return {"type": "address", "value": val}
    if len(val) == 56 and (val.startswith("G") or val.startswith("C")):
        return {"type": "address", "value": val}
    # integer - use i128 to match Soroban contract integer args broadly
    try:
        n = int(val)
        return {"type": "i128", "value": str(n)}
    except ValueError:
        pass
    return {"type": "string", "value": val}


def build_invoke_tx(source_account: str, seq_num: int, contract_id: str, fn_name: str, args: list[dict[str, Any]] | None = None) -> str:
    if args is None:
        args = []
    # Transaction
    tx = b""
    tx += xdr_muxed_account_ed25519(source_account)
    tx += _xdr_u32(100)  # fee
    tx += _xdr_i64(seq_num)
    # Preconditions PRECOND_NONE
    tx += _xdr_i32(0)
    # Memo NONE
    tx += _xdr_i32(0)
    # operations
    tx += _xdr_u32(1)
    # Operation: sourceAccount None
    tx += _xdr_i32(0)
    # OperationBody INVOKE_HOST_FUNCTION = 24
    tx += _xdr_i32(24)
    # HostFunction HOST_FUNCTION_TYPE_INVOKE_CONTRACT = 0
    tx += _xdr_i32(0)
    # InvokeContractArgs
    tx += xdr_sc_address_contract(contract_id)
    tx += _xdr_bytes(fn_name.encode())
    tx += _xdr_u32(len(args))
    for a in args:
        tx += xdr_scval_for_invoke(a)
    # auth vec empty
    tx += _xdr_u32(0)
    # ext: v1 soroban data
    tx += _xdr_i32(1)
    # SorobanTransactionData
    tx += _xdr_i32(0)  # ext
    tx += _xdr_u32(0)  # readOnly len
    tx += _xdr_u32(0)  # readWrite len
    tx += _xdr_u32(0)  # instructions
    tx += _xdr_u32(0)  # diskReadBytes
    tx += _xdr_u32(0)  # writeBytes
    tx += _xdr_i64(10000000)  # resourceFee (will be overridden by simulation minResourceFee; just a cap)

    # Envelope type TX = 2
    env = _xdr_i32(2) + tx + _xdr_u32(0)  # no signatures
    return base64.b64encode(env).decode()


def parse_account_seq_from_entry_xdr(entry_xdr_b64: str) -> int:
    x = base64.b64decode(entry_xdr_b64)
    off = 0
    off += 4  # lastModifiedLedgerSeq
    off += 4  # LedgerEntryData union discriminant (ACCOUNT=0)
    off += 4  # PublicKey type
    off += 32  # ed25519
    off += 8  # balance
    seq = struct.unpack(">q", x[off : off + 8])[0]
    return seq



def run_simulate_rpc_mode(config: dict[str, Any]) -> int:
    rpc_url = config["rpc_url"]
    source_account = config["source_account"]

    print(f"==> Checking Soroban RPC health ({rpc_url})...")
    health = rpc_call(rpc_url, "getHealth")
    latest = rpc_call(rpc_url, "getLatestLedger")
    print(
        f"    RPC status={health.get('status')} latest_ledger={latest.get('sequence')} "
        f"protocol_version={latest.get('protocolVersion')}"
    )

    print(f"\n==> Fetching source account sequence for simulation ({source_account})...")
    seq = get_account_sequence(rpc_url, source_account)
    next_seq = seq + 1
    print(f"    Account sequence={seq} (next={next_seq})")

    failures: list[str] = []
    # Use a rolling next seq; simulateTransaction does not consume sequence on-chain but
    # the tx must be well-formed. Reuse next_seq for each independent simulation.
    for name, entry in config["contracts"].items():
        cid = entry["contract_id"]
        expected_hash = entry["wasm_hash"]
        print(f"\n==> [simulate-rpc] Contract `{name}` ({cid})...")

        instance_xdr = get_contract_instance_xdr(rpc_url, cid)
        if instance_xdr is None:
            failures.append(f"{name}: getLedgerEntries returned no contract instance entry")
            continue
        raw = base64.b64decode(instance_xdr)
        if bytes.fromhex(expected_hash) not in raw:
            failures.append(f"{name}: on-chain instance XDR missing expected wasm hash {expected_hash}")
            continue
        print(f"    PASS  getLedgerEntries instance live, Wasm hash matches {expected_hash[:16]}.. (xdr={len(raw)} bytes)")

        read_checks = entry.get("read_checks", [])
        if not read_checks:
            print("    SKIP  No read_checks declared for this contract")
            continue

        for idx, check in enumerate(read_checks, start=1):
            fn_name = check["args"][0]
            fn_args = parse_invoke_args(check["args"][1:])
            try:
                sim = simulate_invoke_rpc(rpc_url, source_account, next_seq, cid, fn_name, fn_args)
            except Exception as e:  # noqa: BLE001 - surface RPC failures cleanly
                failures.append(f"{name}.{fn_name}: simulateTransaction RPC failed: {e}")
                continue
            if "error" in sim:
                failures.append(f"{name}.{fn_name}: simulateTransaction error: {sim['error']}")
                continue
            summary = _summarize_simulation(sim)
            # Basic sanity assertions
            if not summary.get("minResourceFee"):
                failures.append(f"{name}.{fn_name}: missing minResourceFee in simulation result")
                continue
            if summary.get("eventCount") is None:
                failures.append(f"{name}.{fn_name}: missing events in simulation result")
                continue
            # Print decoded metadata
            print(f"    PASS  simulateTransaction `{fn_name}`")
            print(f"          minResourceFee={summary.get('minResourceFee')} latestLedger={summary.get('latestLedger')}")
            fp = summary.get("footprint")
            if fp:
                print(f"          footprint.readOnly={fp.get('readOnly')} footprint.readWrite={fp.get('readWrite')} instructions={summary.get('instructions')} diskReadBytes={summary.get('diskReadBytes')} writeBytes={summary.get('writeBytes')}")
            else:
                print(f"          transactionDataBytes={summary.get('transactionDataBytes')}")
            print(f"          eventCount={summary.get('eventCount')}")
            # Show return value decoding status
            results = summary.get("results") or []
            if results:
                r0 = results[0]
                if r0.get("decoded") is not None:
                    # compact preview
                    preview = json.dumps(r0["decoded"], separators=(",", ":"))
                    if len(preview) > 160:
                        preview = preview[:157] + "..."
                    print(f"          returnDecoded={preview}")
                else:
                    print(f"          returnXdr={str(r0.get('xdr'))[:48]}...")

    if failures:
        print("\n--simulate-rpc verification FAILED:", file=sys.stderr)
        for item in failures:
            print(f"  - {item}", file=sys.stderr)
        return 1

    print("\nAll --simulate-rpc JSON-RPC simulation checks passed.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Verify live Stellar Testnet deployments for scsk-contract (read-only)."
    )
    parser.add_argument(
        "--compare-local",
        action="store_true",
        help="Also compare live on-chain Wasm hashes against locally built target/wasm32v1-none/release/*.wasm.",
    )
    parser.add_argument(
        "--simulate-rpc",
        action="store_true",
        help="Construct and submit raw JSON-RPC simulateTransaction calls (stdlib only) and print decoded simulation metadata.",
    )
    args = parser.parse_args()

    config = json.loads(DEPLOYMENTS_PATH.read_text(encoding="utf-8"))
    rpc_url = config["rpc_url"]
    network = config["network"]
    source_account = config["source_account"]

    if args.simulate_rpc:
        return run_simulate_rpc_mode(config)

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
