# Deployments

This document lists the verifiable smart contract deployments for the Clear-Sign Kit contracts on Stellar Testnet.

## Deployed Contracts

| Contract | Network | Deploy Date | Live Testnet Revision | Contract ID | Live On-Chain Wasm Hash | Local `v0.4.0` Bytecode Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `token` | `testnet` | 2026-12-12 | `v0.4.0` | `CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B` | `7acc735e830812df4b1fdcdf11e110c2f3f411d60bd20d19b338b85af7db8287` | Matches `v0.4.0` bit-for-bit |
| `values` | `testnet` | 2026-12-12 | `v0.4.0` | `CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM` | `3f8560cd0972f1d3cf9d91943c04193d6164992033e1c467001f0a50ec7147a7` | Matches `v0.4.0` bit-for-bit |
| `risky` | `testnet` | 2026-12-12 | `v0.4.0` | `CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB` | `479a17e89eb1974f6256c4bc94df80f094fe777d166ff977d3be01ee108a1e18` | Matches `v0.4.0` bit-for-bit |
| `fixture` | `testnet` | 2026-12-12 | `v0.4.0` | `CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L` | `a89aad2a6b876dc611010ed95c5cad0e6f7b4256e15f4e4e5767e95e8cf06aeb` | Matches `v0.4.0` bit-for-bit |

Machine-readable deployment metadata is stored in [`deployments/testnet.json`](../deployments/testnet.json).

### Automated Live Testnet Verification (Read-Only)

Run the standalone verification script to check Soroban Testnet RPC health, verify all four on-chain contract instances and Wasm hashes, and execute read-only contract simulations (no secret key or XLM required):

```bash
python scripts/verify-testnet.py
# Or also compare against locally compiled target/wasm32v1-none/release/*.wasm:
python scripts/verify-testnet.py --compare-local
# Or verify via raw JSON-RPC simulateTransaction calls (stdlib only, no stellar CLI required):
python scripts/verify-testnet.py --simulate-rpc
```

`--simulate-rpc` constructs a minimal Soroban invoke transaction locally (stdlib XDR encoding), submits it to Soroban JSON-RPC `simulateTransaction` (read-only; no signature, no fees spent), verifies `getLedgerEntries` contract-instance state, and prints decoded simulation metadata for each declared read check.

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

## On-Chain Verification

Every listed contract ID can be independently verified on-chain via read-only inspection using the Stellar CLI.

### 1. Token Contract (`CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B`)

Verify the contract instance ledger entry and Wasm hash:
```bash
stellar contract read \
  --id CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B \
  --network testnet
```

Execute read-only view simulations (no transaction fee or signature required):
```bash
# Read token name ("SCSK Token")
stellar contract invoke \
  --id CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B \
  --network testnet \
  --source-account GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX \
  --send=no \
  -- name

# Read token symbol ("SCSK")
stellar contract invoke \
  --id CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B \
  --network testnet \
  --source-account GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX \
  --send=no \
  -- symbol

# Read token decimals (7)
stellar contract invoke \
  --id CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B \
  --network testnet \
  --source-account GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX \
  --send=no \
  -- decimals
```

Stellar Explorer:
- [View on StellarExpert](https://stellar.expert/explorer/testnet/contract/CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B)
- [View on Stellar Lab](https://lab.stellar.org/r/testnet/contract/CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B)

---

### 2. Values Contract (`CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM`)

Verify the contract instance ledger entry:
```bash
stellar contract read \
  --id CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM \
  --network testnet
```

Execute a read-only echo invocation simulating type roundtrips and event emission:
```bash
stellar contract invoke \
  --id CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM \
  --network testnet \
  --source-account GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX \
  --send=no \
  -- echo_string --tag test --val hello
```

Stellar Explorer:
- [View on StellarExpert](https://stellar.expert/explorer/testnet/contract/CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM)
- [View on Stellar Lab](https://lab.stellar.org/r/testnet/contract/CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM)

---

### 3. Risky Contract (`CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB`)

Verify the contract instance ledger entry:
```bash
stellar contract read \
  --id CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB \
  --network testnet
```

Execute a read-only query for the configured admin:
```bash
stellar contract invoke \
  --id CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB \
  --network testnet \
  --source-account GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX \
  --send=no \
  -- get_admin
```

Stellar Explorer:
- [View on StellarExpert](https://stellar.expert/explorer/testnet/contract/CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB)
- [View on Stellar Lab](https://lab.stellar.org/r/testnet/contract/CAUNDZJFVJL5UQFV2RYDWVZEJYQ3EZ2ILFBRSPLWK5UEGSBS7BV3SIKB)

---

### 4. Fixture Contract (`CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L`)

Verify the contract instance ledger entry:
```bash
stellar contract read \
  --id CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L \
  --network testnet
```

Stellar Explorer:
- [View on StellarExpert](https://stellar.expert/explorer/testnet/contract/CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L)
- [View on Stellar Lab](https://lab.stellar.org/r/testnet/contract/CBHROQRCFYUKIAQTQOOE5BIOZOVFIXHG2N5JQ6YZ5O6AV3X4DXGZNI5L)

---

## Deployment Process

Deployments are executed via [`scripts/deploy-testnet.sh`](../scripts/deploy-testnet.sh).

```bash
export DEPLOYER_SECRET_KEY="S..."
export ADMIN_ADDRESS="G..."
./scripts/deploy-testnet.sh
```

### Security Posture
- Secret signing keys are supplied **only** through environment variables (`DEPLOYER_SECRET_KEY` or `STELLAR_SECRET_KEY`).
- Secret keys are **never** committed into version control, hardcoded in scripts, or written to build artifacts.
- CI enforces automated secret scanning on the checked-out repository tree via [`scripts/check-secrets.py`](../scripts/check-secrets.py) (CRC16-XModem Stellar StrKey secret-seed and PEM detection) and Gitleaks (`secret-scan` job in `.github/workflows/ci.yml`).

