# 5-Minute End-to-End Clear-Sign Demo

This walkthrough lets any Stellar developer, wallet engineer, or reviewer verify and inspect `scsk-contract` end-to-end in **under 5 minutes** without needing funded accounts, secret keys, or custom configuration.

## Prerequisites

- **Python 3.10+** (standard library only — zero `pip` packages required)
- **Stellar CLI v22+** (optional for `--decode-xdr` and required for live Testnet simulation)

---

## Step 1: Verify All 26 Fixture Checksums, Schemas, and Stellar XDR Envelopes (~5 seconds)

```bash
python scripts/verify-fixtures.py --check --decode-xdr
```

### Expected Output
```text
Verifying 26 fixtures (schema_version=1.0.0)...
  PASS  01_standard_require_auth.json          sha256=0e115f0dd431.. tx= 696B auths=1 events=1 risk=low
  PASS  02_custom_args_auth.json               sha256=cd396109bc4b.. tx= 692B auths=1 events=1 risk=low
  PASS  03_three_level_chain.json              sha256=f9c366f5623c.. tx= 988B auths=1 events=1 risk=medium
  PASS  04_dual_depth_auth.json                sha256=781477315318.. tx= 596B auths=1 events=1 risk=low
  PASS  05_contract_delegation.json            sha256=bb179974b8bf.. tx= 640B auths=1 events=1 risk=review
  PASS  06_custom_smart_account_auth.json      sha256=0a895e9e1c60.. tx= 696B auths=1 events=1 risk=low
  PASS  07_forward_with_meta.json              sha256=ad725d3f4a8a.. tx= 960B auths=1 events=1 risk=low
  PASS  08_sep41_transfer_from.json            sha256=0ace589fd1e0.. tx= 552B auths=1 events=1 risk=low
  PASS  09_sep41_admin_clawback.json           sha256=5680c3a4bf1c.. tx= 376B auths=1 events=1 risk=review
  PASS  10_risky_unlimited_approve.json        sha256=c75b88a3c761.. tx= 704B auths=1 events=2 risk=blocked
  PASS  11_risky_single_step_set_admin.json    sha256=c846791f3ac0.. tx= 344B auths=1 events=1 risk=blocked
  PASS  12_risky_in_place_wasm_upgrade.json    sha256=f9a7c5d8058b.. tx= 336B auths=1 events=1 risk=blocked
  PASS  13_risky_oversize_payload.json         sha256=f9a43cc5ccf8.. tx=4252B auths=0 events=1 risk=medium
  PASS  14_values_struct_four_topic_event.json sha256=9ec5595c687a.. tx= 268B auths=0 events=1 risk=low
  PASS  15_values_nested_map.json              sha256=ea50aab964c2.. tx= 276B auths=0 events=1 risk=low
  PASS  16_values_i256.json                    sha256=0c50c3576afa.. tx= 196B auths=0 events=1 risk=low
  PASS  17_envelope_fee_bump.json              sha256=7960c4daee6a.. tx= 752B auths=1 events=1 risk=low
  PASS  18_envelope_expired_timebounds.json    sha256=5a076c886c6f.. tx= 712B auths=1 events=1 risk=review
  PASS  19_envelope_muxed_source_and_memo.json sha256=9c79684536f6.. tx= 728B auths=1 events=1 risk=low
  PASS  20_values_guarded_mutation_result.json sha256=1e9392c2367c.. tx= 392B auths=1 events=1 risk=low
  PASS  21_multi_party_atomic_swap.json        sha256=6df374be5ced.. tx=1280B auths=2 events=2 risk=low
  PASS  22_multisig_custom_account_auth.json   sha256=f92a2de91145.. tx= 696B auths=1 events=1 risk=low
  PASS  23_risky_fee_on_transfer.json          sha256=aac64b7d95d8.. tx= 488B auths=1 events=1 risk=review
  PASS  24_risky_allowance_sweep.json          sha256=32c5fd211a6f.. tx= 840B auths=1 events=2 risk=review
  PASS  25_envelope_multi_op_classic.json      sha256=2496a97aba3a.. tx= 228B auths=0 events=0 risk=low
  PASS  26_envelope_preconditions_v2.json      sha256=722ceba7dab1.. tx= 756B auths=1 events=1 risk=low

All 26 fixtures passed SHA-256 and schema verification + Stellar XDR decode.
```

*(Omit `--decode-xdr` if Stellar CLI is not installed — SHA-256 and JSON schema validation still run with pure Python.)*

---

## Step 2: Inspect a High-Risk Clear-Sign Scenario (`i128::MAX` Unlimited Approval) (~2 seconds)

List all scenarios or inspect any scenario ID:

```bash
python scripts/verify-fixtures.py --list
python scripts/verify-fixtures.py --inspect 10_risky_unlimited_approve
```

### Expected Output (`--inspect 10_risky_unlimited_approve`)
```text
==============================================================================
Scenario:    10_risky_unlimited_approve — Risky Pattern: Unlimited Approval (i128::MAX)
Description: [TEST-ONLY] Grants i128::MAX allowance to trigger wallet UNLIMITED_APPROVAL warnings
SHA-256:     c75b88a3c761bd64b5fd7487cb4cee50b05524084d8f63c9cadc2c28835f404d
Tx Envelope: 704 bytes (base64 XDR)
Risk Level:  BLOCKED
Warnings:    UNLIMITED_APPROVAL
------------------------------------------------------------------------------
Intent:      Grant unlimited (i128::MAX) token allowance via RiskyContract wrapper

Call Stack:
  -> RiskyContract.unlimited_approve(token, from, spender, expiration_ledger)
  -> Token.approve(from, spender, i128::MAX, expiration_ledger)

Authorization Entries (1):
  [1] Principal: CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAFCT4 (address)
      - CAAAAAAA..AAK3IM::unlimited_approve(4 args)
          - CAAAAAAA..AAITA4::approve(4 args)

Expected Events (2):
  [1] Contract: 0000000000000000..
      Topics:   ["approve", "contract:0000000000000000000000000000000000000000000000000000000000000002", "contract:0000000000000000000000000000000000000000000000000000000000000003"]
      Data:     ["170141183460469231731687303715884105727", 10000]
  [2] Contract: 0000000000000000..
      Topics:   ["unlimited_approve", "contract:0000000000000000000000000000000000000000000000000000000000000002", "contract:0000000000000000000000000000000000000000000000000000000000000003"]
      Data:     "170141183460469231731687303715884105727"

Expected State Effects:
  * Set token allowance for spender to i128::MAX (unlimited drain risk)
==============================================================================
```

Add `--decode-xdr` to print the full decoded Stellar `TransactionEnvelope` XDR JSON alongside the clear-sign summary.

---

## Step 3: Verify Live Stellar Testnet Contracts via Read-Only RPC Simulation (~30 seconds)

This queries Soroban Testnet JSON-RPC (`https://soroban-testnet.stellar.org`), verifies all four on-chain contract instances and Wasm hashes from [`deployments/testnet.json`](../../deployments/testnet.json), and runs read-only simulations (`--send=no`, zero XLM spent, no secret key required):

```bash
python scripts/verify-testnet.py
```

### Expected Output
```text
==> Checking Soroban RPC health (https://soroban-testnet.stellar.org)...
    RPC status=healthy latest_ledger=<sequence> protocol_version=<version>

==> Verifying contract `token` (CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B)...
    PASS  On-chain instance live, Wasm hash matches 7acc735e830812df..
    PASS  simulate `name` -> matched SCSK Token
    PASS  simulate `symbol` -> matched SCSK
    PASS  simulate `decimals` -> matched 7
    PASS  simulate `admin` -> matched GBAQ2RNB7M7N4LZRT2XULD4Z3GSGOA2HQHPUTFV2YKVEERHCHEVEMCOW
    PASS  simulate `authorized --id GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX` -> matched true

==> Verifying contract `values` (CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM)...
    PASS  On-chain instance live, Wasm hash matches 3f8560cd0972f1d3..
    PASS  simulate `echo_string --tag verify --val hello` -> matched "hello"
    PASS  simulate `echo_i128 --tag verify --val -42` -> matched "-42"
    PASS  simulate `check_value --val 500` -> matched "500"

==> Verifying contract `risky` (CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB)...
    PASS  On-chain instance live, Wasm hash matches 479a17e89eb1974f..
    PASS  simulate `get_admin` -> matched GABJWEXQTCTKSNLBD6JPY2O2BAXR2RZUM4W6K2KEFKAF2YPNOXFG7XZ4

==> Verifying contract `fixture` (CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L)...
    PASS  On-chain instance live, Wasm hash matches a89aad2a6b876dc6..

All live Stellar Testnet deployment checks passed.
```

### Optional: Raw JSON-RPC simulateTransaction mode (no Stellar CLI)

For a pure-Python JSON-RPC simulation path (stdlib only), run:

```bash
python scripts/verify-testnet.py --simulate-rpc
```

This builds a minimal invoke transaction locally, submits it via Soroban JSON-RPC `simulateTransaction` (read-only, no signature, no fees spent), verifies `getLedgerEntries` contract-instance entries, and prints decoded simulation metadata (footprint size, minResourceFee, event count).

Expected output (ledger numbers/fees vary):

```text
==> Checking Soroban RPC health (https://soroban-testnet.stellar.org)...
    RPC status=healthy latest_ledger=<sequence> protocol_version=<version>

==> Fetching source account sequence for simulation (GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX)...
    Account sequence=<seq> (next=<seq+1>)

==> [simulate-rpc] Contract `token` (CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B)...
    PASS  getLedgerEntries instance live, Wasm hash matches 7acc735e830812df.. (xdr=292 bytes)
    PASS  simulateTransaction `name`
          minResourceFee=<fee> latestLedger=<sequence>
          footprint.readOnly=2 footprint.readWrite=0 instructions=<n> diskReadBytes=0 writeBytes=0
          eventCount=2
          returnXdr=AAAADgAAAApTQ1NLIFRva2VuAAA=...
    ...
==> [simulate-rpc] Contract `fixture` (CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L)...
    PASS  getLedgerEntries instance live, Wasm hash matches a89aad2a6b876dc6.. (xdr=96 bytes)
    SKIP  No read_checks declared for this contract

All --simulate-rpc JSON-RPC simulation checks passed.
```

---

## Step 4 (Optional): Build & Run Rust Contract Tests + Determinism Proof (~1 minute)

```bash
cargo test
stellar contract build
python scripts/check-size-budget.py
python scripts/verify-testnet.py --compare-local
```

This verifies all unit tests, `proptest` invariants, XDR round-trip proofs, bit-for-bit fixture determinism, and WASM size budgets.
