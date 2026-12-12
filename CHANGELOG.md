# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-12-12

### Added
- `feat(fixture)`: Added multi-party atomic token swap (`Forwarder::swap`) with dual root authorization trees and unit tests (Closes #15).
- `feat(fixture)`: Extended `CustomAccount` to support M-of-N Ed25519 multisig thresholds (`init_multisig`, `account_signers`, `account_threshold`, `AccountSignature::Multisig`) rejecting below-threshold, duplicate-signer, and invalid-signer attempts (Closes #20).
- `feat(risky)`: Added `[TEST-ONLY]` `fee_on_transfer` (Closes #17) and `sweep_allowance` (Closes #23) risk patterns with multi-topic events and unit tests.
- `test(token)`: Added storage TTL archival threshold boundary tests verifying instance, balance, active/expired allowance, and authorization-state TTL behavior via `env.as_contract` (Closes #22).
- `feat(fixtures)`: Expanded deterministic fixture suite from 20 to **26 scenarios**, adding multi-party swap (`21_`), 2-of-3 multisig smart account (`22_`), fee-on-transfer (`23_`), allowance sweep (`24_`), multi-operation classic `ChangeTrust` + `Payment` (`25_`), and `Preconditions::V2` (`26_`, Closes #21).
- `feat(deploy)`: Redeployed `v0.4.0` `fixture` and `risky` contracts to Stellar Testnet and updated `deployments/testnet.json` and `docs/DEPLOYMENTS.md` so all 4 live testnet deployments match local `v0.4.0` WASM hashes bit-for-bit.

## [0.3.0] - 2026-12-12

### Added
- `feat(values)`: Added structured `#[contracterror]` enum (`ValuesError`) and fallible `Result<i128, ValuesError>` entry points (`check_value`, `guarded_mutation`) with `ResultOkEvent` and 3 unit tests (Closes #16).
- `test(token)`: Added side-by-side SEP-41 vs. native Stellar Asset Contract (SAC v2) state and error parity test suite (`mod parity`) with `AccountFlags::RevocableFlag` and `AccountFlags::ClawbackEnabledFlag` (Closes #19).
- `feat(fixtures)`: Expanded deterministic fixture suite from 16 to 20 scenarios, adding `TransactionEnvelope::TxFeeBump` (fee-sponsored), expired `TimeBounds`, `MuxedEd25519` source + `Memo::Text`, and `ValuesContract.guarded_mutation` (`Result<i128, ValuesError>`), and updated `verify_all_fixture_xdrs_roundtrip_and_match_json` to validate both `Tx` and `TxFeeBump` envelopes losslessly (Closes #18).
- `feat(deploy)`: Deployed `v0.3.0` `token`, `values`, and `fixture` contracts to Stellar Testnet and updated `deployments/testnet.json` and `docs/DEPLOYMENTS.md` so all 4 live testnet deployments match local `v0.3.0` WASM hashes bit-for-bit (`python scripts/verify-testnet.py --compare-local`).
- `docs(integration)`: Added `docs/INTEGRATION.md` with TypeScript (`@stellar/stellar-sdk`) and Rust (`stellar-xdr`) consumer examples for versioned release bundles and live testnet verification.

## [0.2.0] - 2026-12-11

### Added
- `feat(fixture)`: Upgraded `CustomAccount` to real on-chain Ed25519 signature verification (`env.crypto().ed25519_verify`), adding `init_account`, `account_signer`, and `AccountError::{NotInitialized, EmptyAuthContexts}` with real `ed25519-dalek` verification and rejection tests.
- `feat(fixtures)`: Expanded deterministic XDR fixture suite from 7 to 16 scenarios covering all four contracts (`token`, `risky`, `values`, and `fixture`), plus lossless `ScVal::I256`, `ScVal::U256`, and `ScVal::Error` JSON encoding.
- `feat(testnet)`: Added machine-readable deployment registry (`deployments/testnet.json`) and zero-dependency live read-only Soroban Testnet verifier (`scripts/verify-testnet.py`) checking RPC health, on-chain instance Wasm hashes, and simulated invocations.
- `feat(demo)`: Added standalone fixture verification & clear-sign inspection CLI (`scripts/verify-fixtures.py` with `--check`, `--list`, `--inspect`, and `--decode-xdr`) and a <5-minute runnable walkthrough in `examples/quickstart-demo/README.md`.
- `test(xdr,token,risky)`: Added `ReadXdr`/`WriteXdr` round-trip verification across all 16 fixtures, `proptest` fuzzing for `ScVal` XDR round-trips (256 cases), two new token admin property tests (`prop_clawback_conserves_supply`, `prop_deauthorized_account_isolation`), and 6 authorization/bounds failure-path tests in `contracts/risky` (101 total workspace tests).
- `ci(security,release)`: Added `secret-scan` CI job (`scripts/check-secrets.py` CRC16 Stellar StrKey seed scanner + Gitleaks working-tree scan), fixture CLI gate in CI, checksummed release packager (`scripts/package-release.py`), and `.github/workflows/release.yml`.

### Fixed
- `fix(token)`: Enforced `set_authorized` account freeze across `transfer`, `transfer_from`, `mint`, `burn`, and `burn_from` (while keeping admin `clawback` permitted on frozen accounts); added previously documented `admin()` and `authorized()` view functions; enforced `decimals <= 18` and checked balance overflow; fixed `spend_allowance` on non-zero ledgers so missing allowances report `"insufficient allowance"` instead of `"expired allowance"` and zero-amount calls do not spuriously panic.
- `chore(fixtures)`: Removed broken legacy TypeScript scripts (`fixtures/scripts/*`, dual lockfiles, `TODO` stubs) and stale `fixtures/testnet.example.json`.
- `docs`: Corrected repository URLs/badges (`scsk-contract`), Rust 1.85+ / `stellar contract build` prerequisites, `CONTRIBUTING.md` broken link, `scripts/deploy-testnet.sh` token name, and added an honest Known Limitations & Non-Goals section.

### Prior Foundation (included in `v0.2.0`)
- `docs(architecture)`: Added comprehensive architecture documentation and contributor clean-clone walkthrough in `ARCHITECTURE.md`:
  - Detailed system objectives, contract architecture, and execution roles for `contracts/token`, `contracts/fixture`, `contracts/risky`, and `contracts/values`.
  - Documented fixture generation and integrity verification pipeline (`generator.rs`, JSON scenario outputs, and `manifest.json` SHA-256 checks).
  - Provided a step-by-step clean-clone walkthrough enabling new contributors to clone, build, test, check size budgets, and regenerate fixtures without external guidance.
  - Added repository project map and navigation table in `README.md`.
- `feat(deploy)`: Published verifiable Stellar testnet deployments and automation:
  - Deployed `token`, `values`, `risky`, and `fixture` contracts to Stellar Testnet.
  - Implemented `scripts/deploy-testnet.sh` reading signing keys strictly from environment variables (`DEPLOYER_SECRET_KEY` / `STELLAR_SECRET_KEY`).
  - Added `docs/DEPLOYMENTS.md` documenting live contract IDs, Wasm bytecode hashes, deployment dates, and CLI read-only verification queries.
  - Enforced strict repository secret detection ensuring 0 secret keys exist in the working tree or commit history.
- `feat(fixtures)`: Implemented deterministic test fixture generation suite in `contracts/fixture/src/generator.rs`:
  - Produces versioned, reproducible test data covering 7 authorization scenarios and user-defined types.
  - Generates unsigned Stellar transaction envelope XDR (base64), authorization credentials, expected contract event streams, and human-readable analysis summaries.
  - Computes exact SHA-256 integrity checksums for each fixture in `fixtures/manifest.json` (`schema_version: "1.0.0"`).
  - Added CI verification step in `.github/workflows/ci.yml` that regenerates fixtures and asserts zero git diff.
- `docs(fixtures)`: Added `fixtures/README.md` documenting fixture reproducibility, schema definitions for `manifest.json` and scenario files, and scenario catalog.
- `test(token)`: Added property-based test suite using `proptest` proving token invariants across 256 cases per property:
  - Total supply conservation across arbitrary `transfer`, `burn`, and `transfer_from` sequences.
  - Balances never go negative under arbitrary operations and amounts.
  - Allowance never increases on `transfer_from` calls.
  - Failed calls leave contract state completely unchanged (atomic rollback).
- `docs(token)`: Updated `docs/SEP41-COMPLIANCE.md` with property-based testing invariant matrix and verification details.
- `feat(risky)`: Implemented benign test-only contract `contracts/risky` demonstrating high-risk patterns and bounds testing:
  - Functions exercising unlimited approval (`i128::MAX`), fresh spender approvals, single-step admin transfers (`set_admin`), in-place contract bytecode upgrades (`update_current_contract_wasm`), very large transfers, and oversize/deeply-nested arguments for protocol bounds.
  - Multi-topic events emitted for every pattern invocation.
  - Complete unit test suite with 8 tests asserting outcomes, state updates, and event payloads.
- `docs(risky)`: Added `docs/RISK-PATTERNS.md` describing each pattern, why it is risky, SCSK detection heuristics, and recommended safe alternatives.
- `chore(budget)`: Updated `size-budget.json` with a 7016-byte budget for `risky.wasm`.
- `feat(values)`: Implemented comprehensive Soroban value types and multi-topic events in `contracts/values`:
  - Functions accepting and returning nested `Vec`, nested `Map`, tuples, `Option`, enums with data, `Bytes`, `BytesN<32>`, `String`, `Symbol`, `Address`, `i128`, `u128`, `I256`, `U256`, `Duration`, and `Timepoint`.
  - Emitted multi-topic events (3 to 4 topics) for every value type call.
  - Comprehensive unit test suite with 18 tests asserting roundtrip values and emitted events.
- `docs(values)`: Added `docs/VALUES-TYPES.md` documenting type coverage matrix, ScVal discriminants, event topic structures, and test verifications.
- `chore(budget)`: Updated `size-budget.json` with a 9226-byte budget for `values.wasm`.
- `feat(token)`: Implemented full SEP-41 token compliance for `contracts/token`:
  - Adopted standard `soroban-token-sdk` event definitions and topics (`Approve` with Vec payload `[amount, expiration_ledger]`, `TransferWithAmountOnly`, `Burn`, `MintWithAmountOnly`, `Clawback`).
  - Added strict error handling for negative amounts and expired allowances (`"expired allowance"`).
  - Added automatic TTL extension for instance storage and persistent balance/allowance storage.
  - Implemented safe self-transfer handling and zero-amount edge cases.
  - Expanded unit test coverage with 40 tests covering all 10 SEP-41 interface functions and edge cases.
- `docs(compliance)`: Added `docs/SEP41-COMPLIANCE.md` mapping every SEP-41 interface function to its primary unit tests, edge case tests, event structures, and storage TTL strategies.
- `chore(budget)`: Updated `size-budget.json` to allocate an 8882-byte budget (+10% margin on 8074 bytes) for `token.wasm`.
- `feat(fixture)`: Covered common Soroban authorization shapes with contract entry points and exact `env.auths()` assertion tests:
  - `forward_for_args`: Custom argument authorization via `require_auth_for_args`.
  - `chain_call` and `chain_step`: 3+ level sub-invocation chain cascading across two Forwarder contracts and the Token contract.
  - `dual_depth_auth` and `inner_action`: Same address authorizing at two distinct tree depths (Depth 1 and Depth 2).
  - `contract_transfer` and `execute_transfer`: Contract-to-contract authorization using `env.authorize_as_current_contract`.
  - `CustomAccount` and `__check_auth`: Custom smart account contract implementing `CustomAccountInterface`.
- `docs(scenarios)`: Added `docs/SCENARIOS.md` documenting each authorization scenario, its purpose, entry points, and expected authorization tree structure.
- `chore(budget)`: Updated `size-budget.json` to accommodate new fixture scenarios within the 10% safety margin.
