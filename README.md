# Soroban Clear-Sign Kit — Smart Contracts (`scsk-contract`)

[![CI](https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/actions/workflows/ci.yml/badge.svg)](https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

`scsk-contract` provides canonical Soroban smart contracts, authorization harnesses, risk-pattern baselines, and deterministically generated XDR test fixtures for the **Soroban Clear-Sign Kit (SCSK)**.

These contracts and test vectors serve as the foundational reference suite used to benchmark and verify client-side transaction decoders (such as [`@clearsign/core`](https://github.com/Soroban-Clear-Sign-Kit/scsk-backend)), React clear-sign UI previews ([`@clearsign/react`](https://github.com/Soroban-Clear-Sign-Kit/scsk-frontend)), hardware wallet signers, authorization tree visualizers, and simulation diffing engines across the Stellar and Soroban ecosystems.

---

## 5-Minute End-to-End Demo

Want to verify all 26 XDR fixtures, inspect a high-risk `i128::MAX` approval tree, and simulate live calls against the deployed Stellar Testnet contracts in under 5 minutes (no funded wallet or secret key required)?

👉 Follow [**examples/quickstart-demo/README.md**](examples/quickstart-demo/README.md)

```bash
python scripts/verify-fixtures.py --check --decode-xdr
python scripts/verify-fixtures.py --inspect 10_risky_unlimited_approve
python scripts/verify-testnet.py
```

---

## Project Map & Documentation

```text
.
├── ARCHITECTURE.md            # System architecture, contract roles, and clean-clone walkthrough
├── CHANGELOG.md               # Release history (Keep a Changelog)
├── CONTRIBUTING.md            # Contributor guidelines, workflow, and PR rules
├── Cargo.toml                 # Rust workspace configuration (soroban-sdk 27)
├── rust-toolchain.toml        # Pinned Rust toolchain (1.97.1 + wasm32v1-none)
├── size-budget.json           # Per-contract optimized WASM size budgets
├── contracts/
│   ├── fixture/               # Forwarder auth harness, Ed25519 CustomAccount, fixture generator
│   ├── risky/                 # [TEST-ONLY] Benign contracts demonstrating risky patterns & bounds
│   ├── token/                 # SEP-41 token reference implementation + 6 proptest invariants
│   └── values/                # 17 ScVal value types and 3-4 topic event testing suite
├── deployments/
│   └── testnet.json           # Machine-readable Stellar Testnet contract registry & probe checks
├── docs/
│   ├── DEPLOYMENTS.md         # Live Testnet contract IDs, Wasm hashes, and CLI verification
│   ├── RISK-PATTERNS.md       # Risk pattern catalog, detection heuristics, and mitigations
│   ├── SCENARIOS.md           # Authorization scenario catalog and invocation trees
│   ├── SEP41-COMPLIANCE.md    # SEP-41 interface compliance matrix and proptest invariants
│   └── VALUES-TYPES.md        # Soroban ScVal and multi-topic event coverage matrix
├── examples/
│   └── quickstart-demo/       # <5-minute runnable E2E demo with expected terminal outputs
├── fixtures/
│   ├── README.md              # Fixture manifest schema, scenario catalog, and CLI usage
│   ├── manifest.json          # Integrity manifest with SHA-256 hashes of all 16 fixtures
│   └── *.json                 # 16 deterministic scenario fixtures across all 4 contracts
└── scripts/
    ├── check-secrets.py       # Stellar StrKey secret-seed (CRC16) & PEM key scanner
    ├── check-size-budget.py   # Optimized WASM bytecode size budget checker
    ├── deploy-testnet.sh      # Testnet deployment automation (env-var keys only)
    ├── package-release.py     # Checksummed WASM + fixtures release tarball packager
    ├── verify-fixtures.py     # Zero-dependency fixture SHA-256, schema, & XDR inspector CLI
    └── verify-testnet.py      # Read-only live Soroban Testnet RPC & contract verifier
```

### Key Documentation Links

| Resource | Description |
| :--- | :--- |
| [**Integration Guide**](docs/INTEGRATION.md) | Consuming versioned release bundles and live testnet contracts from TypeScript (`@stellar/stellar-sdk`) and Rust (`stellar-xdr`). |
| [**5-Minute E2E Demo**](examples/quickstart-demo/README.md) | Runnable end-to-end verification of offline XDR fixtures and live Stellar Testnet contracts with expected outputs. |
| [**Architecture & Walkthrough**](ARCHITECTURE.md) | System architecture, contract responsibilities, fixture pipeline, and clean-clone contributor walkthrough. |
| [**SEP-41 Token Compliance**](docs/SEP41-COMPLIANCE.md) | Interface mapping, authorization enforcement, property-based invariants, events, and TTL management for `contracts/token`. |
| [**Authorization Scenarios**](docs/SCENARIOS.md) | Breakdown of standard, custom-args, 3-level chain, dual-depth, contract delegation, and Ed25519 `CustomAccount` scenarios. |
| [**Risk Patterns Catalog**](docs/RISK-PATTERNS.md) | Reference catalog of high-risk patterns, bounds tests, analyzer heuristics, and safe alternatives in `contracts/risky`. |
| [**Value Types & Events**](docs/VALUES-TYPES.md) | Coverage matrix of Soroban `ScVal` types, compound UDTs, and 3-4 topic event streams in `contracts/values`. |
| [**Testnet Deployments**](docs/DEPLOYMENTS.md) | Live Stellar Testnet contract IDs, Wasm hashes, and read-only verification commands. |
| [**Test Fixtures Suite**](fixtures/README.md) | Schema specifications for `manifest.json` and all 16 scenario fixtures, plus `verify-fixtures.py` usage. |
| [**Contributing Guide**](CONTRIBUTING.md) | Development standards, Git hygiene, PR checklist, and conventional commit guidelines. |
| [**Changelog**](CHANGELOG.md) | Complete release and change history in Keep a Changelog format. |

---

> [!WARNING]
> **TEST-ONLY CONTRACTS**:
> Contracts in [`contracts/risky/`](contracts/risky/) (and their associated fixtures `10_`–`13_`) are strictly **TEST-ONLY**. They implement patterns intentionally designed to trigger analyzer warnings and wallet risk heuristics (unlimited `i128::MAX` approvals, fresh spenders, single-step admin transfers, in-place bytecode upgrades, very large transfers, and protocol bounds stress tests). Never deploy or use these contracts in production. See [`docs/RISK-PATTERNS.md`](docs/RISK-PATTERNS.md).

---

## Quickstart

### Prerequisites

- [Rust](https://www.rust-lang.org/) and `cargo` (**v1.85+** for Rust edition 2024; `rust-toolchain.toml` pins **1.97.1**)
- `wasm32v1-none` target (`rustup target add wasm32v1-none`)
- [Stellar CLI](https://developers.stellar.org/docs/tools/developer-tools/cli/stellar-cli) (**v22+**, tested with **v27.1.0** matching `soroban-sdk = "27"`)
- Python **3.10+** (standard library only — used for budget, fixture, secret, and testnet scripts)

### Build Optimized Contracts & Check Size Budgets

Use `stellar contract build` to compile and optimize (`wasm-opt`) all four contracts for Soroban:

```bash
stellar contract build
python scripts/check-size-budget.py
```

*(Note: raw `cargo build --target wasm32v1-none --release` compiles without `stellar-cli`'s post-build `wasm-opt` pass, so unoptimized `token.wasm` and `values.wasm` exceed the optimized size thresholds in [`size-budget.json`](size-budget.json).)*

### Run Full Test Suite (Unit, Property, & XDR Round-Trip Tests)

```bash
cargo test
```

Executes 114 tests across all four crates (including 7 `proptest` suites × 256 randomized cases each, SEP-41 vs. SAC v2 parity tests, storage TTL boundary tests, M-of-N Ed25519 multisig tests, and full `ReadXdr`/`WriteXdr` round-trip verification of all 26 fixtures).

### Regenerate & Verify Fixtures

```bash
cargo test --package fixture generate_and_verify_reproducible_fixtures
git diff --exit-code fixtures/
python scripts/verify-fixtures.py --check --decode-xdr
```

### Consuming Prebuilt Artifacts (GitHub Releases)

Non-Rust consumers (TypeScript decoders, wallets, CI suites) can download versioned, checksummed tarballs containing all four optimized `.wasm` files, all 26 `fixtures/*.json` + `manifest.json`, and `deployments/testnet.json` directly from [GitHub Releases](https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/releases) (see [docs/INTEGRATION.md](docs/INTEGRATION.md) for TypeScript and Rust consumer examples):

```bash
curl -sSfLO https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/releases/download/v0.4.0/scsk-contract-v0.4.0.tar.gz
curl -sSfLO https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/releases/download/v0.4.0/scsk-contract-v0.4.0.tar.gz.sha256
sha256sum -c scsk-contract-v0.4.0.tar.gz.sha256
tar -xzf scsk-contract-v0.4.0.tar.gz
```

---

## Deployments

All four contracts are deployed and live on Stellar Testnet. See [**docs/DEPLOYMENTS.md**](docs/DEPLOYMENTS.md) and [`deployments/testnet.json`](deployments/testnet.json), or verify them live with:

```bash
python scripts/verify-testnet.py
```

To deploy fresh instances to testnet using a secret key supplied strictly via environment variable:

```bash
export DEPLOYER_SECRET_KEY="S..."
export ADMIN_ADDRESS="G..."
./scripts/deploy-testnet.sh
```

---

## Known Limitations & Non-Goals

- **Test & benchmark scope only:** None of these contracts are audited for or intended for Stellar Mainnet production use.
- **Offline fixture addresses vs. live accounts:** Offline fixtures generated from `soroban_sdk::Env::default()` use deterministic test contract addresses (`C...`) and unsigned envelopes so output is 100% reproducible without network state. Live `G...` Ed25519 account testing is performed against Stellar Testnet (`scripts/verify-testnet.py`) and in unit tests (`CustomAccount` Ed25519 verification).
- **Remaining roadmap:** Deployment host-function fixtures (`UploadContractWasm` / `CreateContractV2`, `#24`), `secp256r1` passkey verification (`#25`), JSON Schema Draft 2020-12 definitions (`#26`), hidden nested-approval callback fixtures (`#27`), and direct JSON-RPC `simulateTransaction` verification (`#28`) are scoped as open [GitHub Issues](https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/issues).
- **External ecosystem adoption:** Current downstream consumers are within the Soroban Clear-Sign Kit organization ([`@clearsign/core`](https://github.com/Soroban-Clear-Sign-Kit/scsk-backend), [`@clearsign/react`](https://github.com/Soroban-Clear-Sign-Kit/scsk-frontend)); see [docs/INTEGRATION.md](docs/INTEGRATION.md) for adopting `scsk-contract` in external Stellar wallets and decoders.

---

## License

This project is licensed under the Apache 2.0 License. See [LICENSE](LICENSE) for details.
