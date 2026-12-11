# 5-Minute End-to-End Clear-Sign Demo

This walkthrough lets any Stellar developer, wallet engineer, or reviewer verify and inspect `scsk-contract` end-to-end in **under 5 minutes** without needing funded accounts, secret keys, or custom configuration.

## Prerequisites

- **Python 3.10+** (standard library only — zero `pip` packages required)
- **Stellar CLI v22+** (optional for `--decode-xdr` and required for live Testnet simulation)

---

## Step 1: Verify All 16 Fixture Checksums, Schemas, and Stellar XDR Envelopes (~5 seconds)

```bash
python scripts/verify-fixtures.py --check --decode-xdr
```

### Expected Output
```text
Verifying 16 fixtures (schema_version=1.0.0)...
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

All 16 fixtures passed SHA-256 and schema verification + Stellar XDR decode.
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

==> Verifying contract `token` (CBS3VZCJOUIL3XS7B5P2DAHKN27XUCFXJTCVPXOF3U5OXBQLJNJDBQDB)...
    PASS  On-chain instance live, Wasm hash matches 2a1a59c78029e11f..
    PASS  simulate `name` -> matched SCSK Token
    PASS  simulate `symbol` -> matched SCSK
    PASS  simulate `decimals` -> matched 7

==> Verifying contract `values` (CDCKMUH7PKJBTPWSYYO6PJTEGYIMF67KJY6XQN56NOSVUDWNK4TVRJH4)...
    PASS  On-chain instance live, Wasm hash matches 07ac3a93126419b5..
    PASS  simulate `echo_string --tag verify --val hello` -> matched "hello"
    PASS  simulate `echo_i128 --tag verify --val -42` -> matched "-42"

==> Verifying contract `risky` (CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5)...
    PASS  On-chain instance live, Wasm hash matches 7f8443c5e6053695..
    PASS  simulate `get_admin` -> matched GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX

==> Verifying contract `fixture` (CCE4BZWIBMRGK5HPZMKN3BFOV4AKRG4PRYRTFMCDYQYWUXFSLOREBLIB)...
    PASS  On-chain instance live, Wasm hash matches 300ca0aa66cf4ef6..

All live Stellar Testnet deployment checks passed.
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
