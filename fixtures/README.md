# Test Fixtures & Scenario Data

This directory contains versioned, reproducible test fixtures generated directly from the smart contract test host in [`contracts/fixture`](../contracts/fixture).

These fixtures serve as the canonical reference data for verifying Soroban Clear-Sign Kit (SCSK) decoders, authorization tree analyzers, risk heuristics, and simulation diffing engines across backend and frontend environments.

---

## Reproducibility & Regeneration

The fixtures in this directory are generated deterministically using the test generator in `contracts/fixture/src/generator.rs`. All transaction envelopes, authorization credentials, event streams, and cryptographic hashes are derived without relying on external network requests or random seeds.

To regenerate and verify all 28 fixtures locally:

```bash
cargo test --package fixture generate_and_verify_reproducible_fixtures
python scripts/verify-fixtures.py --check --decode-xdr
```

For non-Rust integrators, [`scripts/verify-fixtures.py`](../scripts/verify-fixtures.py) requires only Python 3.10+ standard library:

```bash
python scripts/verify-fixtures.py --list
python scripts/verify-fixtures.py --inspect 10_risky_unlimited_approve
python scripts/verify-fixtures.py --check --decode-xdr
```

In CI, any divergence between committed test data and freshly generated fixtures triggers an immediate build failure via:

```bash
cargo test --package fixture generate_and_verify_reproducible_fixtures
git diff --exit-code fixtures/
python3 scripts/verify-fixtures.py --check --decode-xdr
```

---

## Manifest Schema (`manifest.json`)

`fixtures/manifest.json` indexes every generated fixture file alongside its schema version, SHA-256 integrity hash, scenario identifier, and human-readable description:

```json
{
  "schema_version": "1.0.0",
  "files": {
    "01_standard_require_auth.json": {
      "sha256": "0e115f0dd431e6d9406658605549e661563843765c882d4555ba8bc1f89dd995",
      "scenario_id": "01_standard_require_auth",
      "description": "Standard Authorization: require_auth"
    },
    ...
  }
}
```

### Fields

| Field | Type | Description |
| :--- | :--- | :--- |
| `schema_version` | `string` | Semantic version of the fixture format specification (`1.0.0`). |
| `files` | `object` | Map of fixture file names to their metadata and checksums (ordered alphabetically). |
| `files[filename].sha256` | `string` | SHA-256 hexadecimal digest of the exact file contents (including trailing newline). |
| `files[filename].scenario_id` | `string` | Unique identifier matching `docs/SCENARIOS.md`. |
| `files[filename].description` | `string` | Short human-readable summary of the scenario. |

---

## Scenario File Schema (`<scenario_id>.json`)

Each scenario file contains an unsigned transaction envelope, authorization trees, contract events, and expected analysis summaries.

```json
{
  "scenario_id": "01_standard_require_auth",
  "name": "Standard Authorization: require_auth",
  "description": "Baseline Soroban authorization where caller authorizes top-level entry point and nested token transfer",
  "tx_envelope_xdr": "<base64 encoded Stellar TransactionEnvelope XDR>",
  "auth_entries": [
    {
      "address": "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAHK3M",
      "credentials_type": "address",
      "root_invocation": {
        "contract": "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAK3IM",
        "function": "forward",
        "args": [ ... ],
        "sub_invocations": [
          {
            "contract": "CBEPDNVYXQGWB5YUBXKJWYJA7OXTZW5LFLNO5JRRGE6Z6C5OSUZPCCEL",
            "function": "transfer",
            "args": [ ... ],
            "sub_invocations": []
          }
        ]
      },
      "entry_xdr": "<base64 encoded SorobanAuthorizationEntry XDR>"
    }
  ],
  "expected_events": [
    {
      "contract": "48f1b6b8bc0d60f7140dd49b6120fbaf3cdbab2adaeea631313d9f0bae9532f1",
      "topics": [
        "transfer",
        "contract:0000000000000000000000000000000000000000000000000000000000000003",
        "contract:0000000000000000000000000000000000000000000000000000000000000004",
        "aaa:GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAEGWF"
      ],
      "data": "250",
      "event_xdr": "<base64 encoded ContractEvent XDR>"
    }
  ],
  "expected_summary": {
    "intent": "Forward 250 tokens from caller to recipient via standard require_auth",
    "call_stack": [
      "Forwarder.forward(from, token, to, amount)",
      "Token.transfer(from, to, amount)"
    ],
    "authorizers": [
      {
        "address": "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAHK3M",
        "scope": "Top-level invocation and downstream token transfer"
      }
    ],
    "state_effects": [
      "Transfer 250 tokens from sender balance to recipient balance"
    ],
    "risk_level": "low",
    "warnings": []
  }
}
```

### Schema Properties

1. **`scenario_id`** (`string`): Unique machine-readable scenario identifier.
2. **`name`** (`string`): Human-readable scenario name.
3. **`description`** (`string`): Explanation of the pattern exercised.
4. **`tx_envelope_xdr`** (`string`): Standard base64-encoded Stellar `TransactionEnvelope` XDR containing an `InvokeHostFunctionOp` with empty signatures (unsigned).
5. **`auth_entries`** (`array`): List of Soroban authorization credentials:
   - `address` (`string`): The authorizing address.
   - `credentials_type` (`string`): Credentials type (`address` or `source_account`).
   - `root_invocation` (`object`): Hierarchical tree representing the authorized function, its arguments, and recursive `sub_invocations`.
   - `entry_xdr` (`string`): Base64-encoded `SorobanAuthorizationEntry` XDR.
6. **`expected_events`** (`array`): Contract events emitted during simulation/execution:
   - `contract` (`string`): Hexadecimal contract identifier.
   - `topics` (`array`): Decoded topic values (symbols, addresses, strings).
   - `data` (`any`): Decoded event data payload.
   - `event_xdr` (`string`): Base64-encoded `ContractEvent` XDR.
7. **`expected_summary`** (`object`): Expected clear-sign summary:
   - `intent` (`string`): High-level plain English summary of the operation.
   - `call_stack` (`array<string>`): Ordered call stack of contract functions invoked.
   - `authorizers` (`array`): Principals required to sign and their authorization scope.
   - `state_effects` (`array<string>`): Financial or state mutations produced.
   - `risk_level` (`string`): Heuristic risk tier (`low`, `medium`, `review`, `blocked`).
   - `warnings` (`array<string>`): Security or analyzer warning codes (e.g. `MULTI_CONTRACT_DELEGATION`, `CONTRACT_AS_SPENDER`, `SMART_ACCOUNT_INVOCATION`).

---

## Scenario Catalog

| File | Scenario ID | Contract | Name | Risk Level |
| :--- | :--- | :--- | :--- | :---: |
| `01_standard_require_auth.json` | `01_standard_require_auth` | `fixture` | Standard Authorization: `require_auth` | `low` |
| `02_custom_args_auth.json` | `02_custom_args_auth` | `fixture` | Custom Arguments Authorization: `require_auth_for_args` | `low` |
| `03_three_level_chain.json` | `03_three_level_chain` | `fixture` | 3+ Level Sub-Invocation Chain | `medium` |
| `04_dual_depth_auth.json` | `04_dual_depth_auth` | `fixture` | Same Address at Multiple Depths | `low` |
| `05_contract_delegation.json` | `05_contract_delegation` | `fixture` | Contract-to-Contract Delegation | `review` |
| `06_custom_smart_account_auth.json` | `06_custom_smart_account_auth` | `fixture` | Custom Smart Account Authorization | `low` |
| `07_forward_with_meta.json` | `07_forward_with_meta` | `fixture` | Forwarding with Custom Types (Struct & Enum) | `low` |
| `08_sep41_transfer_from.json` | `08_sep41_transfer_from` | `token` | SEP-41 Token: Delegated `transfer_from` | `low` |
| `09_sep41_admin_clawback.json` | `09_sep41_admin_clawback` | `token` | SEP-41 Token: Admin Clawback on Frozen Account | `review` |
| `10_risky_unlimited_approve.json` | `10_risky_unlimited_approve` | `risky` | Risky Pattern: Unlimited Approval (`i128::MAX`) | `blocked` |
| `11_risky_single_step_set_admin.json` | `11_risky_single_step_set_admin` | `risky` | Risky Pattern: Single-Step Admin Transfer | `blocked` |
| `12_risky_in_place_wasm_upgrade.json` | `12_risky_in_place_wasm_upgrade` | `risky` | Risky Pattern: In-Place Bytecode Upgrade | `blocked` |
| `13_risky_oversize_payload.json` | `13_risky_oversize_payload` | `risky` | Risky Pattern: Oversize Argument Payload (4096 B) | `medium` |
| `14_values_struct_four_topic_event.json` | `14_values_struct_four_topic_event` | `values` | Values & Events: Struct UDT and 4-Topic Event | `low` |
| `15_values_nested_map.json` | `15_values_nested_map` | `values` | Values & Events: Nested Map with Signed `i128` | `low` |
| `16_values_i256.json` | `16_values_i256` | `values` | Values & Events: Signed 256-bit Integer (`I256`) | `low` |
| `17_envelope_fee_bump.json` | `17_envelope_fee_bump` | `fixture` | Envelope Shape: `FeeBumpTransaction` (Sponsored Fee) | `low` |
| `18_envelope_expired_timebounds.json` | `18_envelope_expired_timebounds` | `fixture` | Envelope Shape: Expired `TimeBounds` Precondition | `review` |
| `19_envelope_muxed_source_and_memo.json` | `19_envelope_muxed_source_and_memo` | `fixture` | Envelope Shape: `MuxedEd25519` Source & `Memo::Text` | `low` |
| `20_values_guarded_mutation_result.json` | `20_values_guarded_mutation_result` | `values` | Values & Errors: Fallible `Result<i128, ValuesError>` Entry Point | `low` |
| `21_multi_party_atomic_swap.json` | `21_multi_party_atomic_swap` | `fixture` | Multi-Party Atomic Token Swap (Dual Root Auth) | `low` |
| `22_multisig_custom_account_auth.json` | `22_multisig_custom_account_auth` | `fixture` | Multisig Smart Account Authorization (2-of-3 Ed25519) | `low` |
| `23_risky_fee_on_transfer.json` | `23_risky_fee_on_transfer` | `risky` | Risky Pattern: Fee-on-Transfer Discrepancy (500 bps) | `review` |
| `24_risky_allowance_sweep.json` | `24_risky_allowance_sweep` | `risky` | Risky Pattern: Delegated Allowance Sweep | `review` |
| `25_envelope_multi_op_classic.json` | `25_envelope_multi_op_classic` | `classic` | Envelope Shape: Multi-Operation Classic (`ChangeTrust` + `Payment`) | `low` |
| `26_envelope_preconditions_v2.json` | `26_envelope_preconditions_v2` | `fixture` | Envelope Shape: `Preconditions::V2` (`LedgerBounds` + `min_seq_num`) | `low` |
| `27_host_function_upload_wasm.json` | `27_host_function_upload_wasm` | `host` | Host Function: `UploadContractWasm` | `blocked` |
| `28_host_function_create_contract_v2.json` | `28_host_function_create_contract_v2` | `host` | Host Function: `CreateContractV2` (Deterministic Deploy) | `blocked` |

---

## Deployment Host Function Scenarios

Unlike the invocation fixtures above, scenarios `27` and `28` wrap deployment host functions instead of `HostFunction::InvokeContract`. They carry no Soroban authorization entries because deployment is authorized by the transaction source account.

### `27_host_function_upload_wasm`

Wraps `HostFunction::UploadContractWasm` with the 6500-byte `contracts/risky/test_fixtures/dummy_upgrade.wasm` module (SHA-256 `300ca0aa66cf4ef644d65745e9cf0bf7d24dc2232e561307e5774d0a8e92676a`). The fixture represents a transaction that only stores executable bytecode in the ledger, without instantiating a contract. Wallets and decoders should surface the `UPLOAD_CONTRACT_WASM` warning and display the Wasm hash and size before signing.

### `28_host_function_create_contract_v2`

Wraps `HostFunction::CreateContractV2` with the same Wasm hash, a deterministic salt (`0x07` repeated 32 times), and three constructor arguments: an admin address, an initial supply of `1000000` (`i128`), and the `SCSK` symbol. The contract address is derived from the deployer address and the salt, so the fixture is reproducible across runs. Wallets and decoders should surface the `CREATE_CONTRACT_DEPLOYMENT` warning and display the Wasm hash, salt, and constructor arguments before signing.

