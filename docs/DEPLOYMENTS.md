# Deployments

This document lists the verifiable smart contract deployments for the Clear-Sign Kit contracts on Stellar Testnet.

## Deployed Contracts

| Contract | Network | Deploy Date | Live Testnet Revision | Contract ID | Live On-Chain Wasm Hash | Local `v0.3.0` Bytecode Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `token` | `testnet` | 2026-12-12 | `v0.3.0` | `CBH6JF43TKYVKWSGJFYO3PSKQV6FBQO54ZOPBXTVK2COGIXJGRPY3S6B` | `7acc735e830812df4b1fdcdf11e110c2f3f411d60bd20d19b338b85af7db8287` | Matches `v0.3.0` bit-for-bit |
| `values` | `testnet` | 2026-12-12 | `v0.3.0` | `CDOWD6WDEGOWTNGIC632ZOKRQ6WW4Z3U7H5E52CMH6T7HDEEPMS4MFVM` | `3f8560cd0972f1d3cf9d91943c04193d6164992033e1c467001f0a50ec7147a7` | Matches `v0.3.0` bit-for-bit |
| `risky` | `testnet` | 2026-11-05 | `v0.3.0` | `CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5` | `7f8443c5e6053695b957d8b7bcbbd4abef9d67139986ef330dddcfb59a13e506` | Matches `v0.3.0` bit-for-bit |
| `fixture` | `testnet` | 2026-12-12 | `v0.3.0` | `CAC23W3CINRB7PZ37K4DZBGRBI755UQHBI2APOQP6EFXBAFSZU4T4TJ4` | `641f9aafc017bab9a2de92b9dd6225e8c170a042c26b0c00bdfa4936bafcb2d6` | Matches `v0.3.0` bit-for-bit |

Machine-readable deployment metadata is stored in [`deployments/testnet.json`](../deployments/testnet.json).

### Automated Live Testnet Verification (Read-Only)

Run the standalone verification script to check Soroban Testnet RPC health, verify all four on-chain contract instances and Wasm hashes, and execute read-only contract simulations (no secret key or XLM required):

```bash
python scripts/verify-testnet.py
# Or also compare against locally compiled target/wasm32v1-none/release/*.wasm:
python scripts/verify-testnet.py --compare-local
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

### 3. Risky Contract (`CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5`)

Verify the contract instance ledger entry:
```bash
stellar contract read \
  --id CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5 \
  --network testnet
```

Execute a read-only query for the configured admin:
```bash
stellar contract invoke \
  --id CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5 \
  --network testnet \
  --source-account GC7MADZCPATFS2YPRDAXHNSO7ZEMKU6N4AIYILZEJ34UYTAPA3P2NKWX \
  --send=no \
  -- get_admin
```

Stellar Explorer:
- [View on StellarExpert](https://stellar.expert/explorer/testnet/contract/CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5)
- [View on Stellar Lab](https://lab.stellar.org/r/testnet/contract/CCEDMGONOW7NGP3BJ3CQXRPTWEFYWDCTVSHOCDOHQKUTZZLPNMEOBGH5)

---

### 4. Fixture Contract (`CAC23W3CINRB7PZ37K4DZBGRBI755UQHBI2APOQP6EFXBAFSZU4T4TJ4`)

Verify the contract instance ledger entry:
```bash
stellar contract read \
  --id CAC23W3CINRB7PZ37K4DZBGRBI755UQHBI2APOQP6EFXBAFSZU4T4TJ4 \
  --network testnet
```

Stellar Explorer:
- [View on StellarExpert](https://stellar.expert/explorer/testnet/contract/CAC23W3CINRB7PZ37K4DZBGRBI755UQHBI2APOQP6EFXBAFSZU4T4TJ4)
- [View on Stellar Lab](https://lab.stellar.org/r/testnet/contract/CAC23W3CINRB7PZ37K4DZBGRBI755UQHBI2APOQP6EFXBAFSZU4T4TJ4)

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

