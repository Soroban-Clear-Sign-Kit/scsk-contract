# Integrating `scsk-contract` in Stellar Wallets & Decoders

`scsk-contract` is designed to be consumed by **any** Stellar/Soroban transaction decoder, hardware signer, wallet preview modal, or simulation diffing engine — not only the internal Soroban Clear-Sign Kit packages ([`@clearsign/core`](https://github.com/Soroban-Clear-Sign-Kit/scsk-backend) and [`@clearsign/react`](https://github.com/Soroban-Clear-Sign-Kit/scsk-frontend)).

---

## 1. Consuming the Versioned Release Bundle (No Rust Required)

Every tagged release publishes a checksummed archive (`scsk-contract-<tag>.tar.gz`) containing:
- Optimized Soroban WASM binaries (`wasm/{fixture,risky,token,values}.wasm`)
- All deterministic scenario fixtures (`fixtures/*.json` + `fixtures/manifest.json`)
- Live Stellar Testnet contract registry (`deployments/testnet.json`)
- `SHA256SUMS.txt` covering every file in the bundle

```bash
VERSION="v0.3.0"
curl -sSfLO "https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/releases/download/${VERSION}/scsk-contract-${VERSION}.tar.gz"
curl -sSfLO "https://github.com/Soroban-Clear-Sign-Kit/scsk-contract/releases/download/${VERSION}/scsk-contract-${VERSION}.tar.gz.sha256"
sha256sum -c "scsk-contract-${VERSION}.tar.gz.sha256"
tar -xzf "scsk-contract-${VERSION}.tar.gz"
```

---

## 2. TypeScript / JavaScript Consumer (`@stellar/stellar-sdk`)

Wallet and backend test suites can iterate over `fixtures/manifest.json`, decode every `tx_envelope_xdr` with `@stellar/stellar-sdk`, and assert that their clear-sign decoder matches `expected_summary`:

```ts
import fs from "node:fs";
import path from "node:path";
import { TransactionBuilder, Networks, xdr } from "@stellar/stellar-sdk";

const fixturesDir = path.resolve("scsk-contract-v0.3.0/fixtures");
const manifest = JSON.parse(
  fs.readFileSync(path.join(fixturesDir, "manifest.json"), "utf8"),
);

for (const filename of Object.keys(manifest.files)) {
  const fixture = JSON.parse(
    fs.readFileSync(path.join(fixturesDir, filename), "utf8"),
  );

  // Decode both TransactionV1Envelope and FeeBumpTransactionEnvelope
  const tx = TransactionBuilder.fromXDR(
    fixture.tx_envelope_xdr,
    Networks.TESTNET,
  );

  // Decode every SorobanAuthorizationEntry and ContractEvent
  const authEntries = fixture.auth_entries.map((entry: { entry_xdr: string }) =>
    xdr.SorobanAuthorizationEntry.fromXDR(entry.entry_xdr, "base64"),
  );
  const events = fixture.expected_events.map((ev: { event_xdr: string }) =>
    xdr.ContractEvent.fromXDR(ev.event_xdr, "base64"),
  );

  // Feed (tx, authEntries, events) into your decoder and assert against:
  //   fixture.expected_summary.risk_level
  //   fixture.expected_summary.warnings
  //   fixture.expected_summary.call_stack
  //   fixture.expected_summary.authorizers
  console.log(
    fixture.scenario_id,
    tx.hash().toString("hex").slice(0, 12),
    authEntries.length,
    events.length,
    fixture.expected_summary.risk_level,
  );
}
```

---

## 3. Rust Consumer (`stellar-xdr`)

Rust wallets, hardware-signer companion crates, and CLI tools can decode every fixture envelope, authorization entry, and event directly with `stellar-xdr`:

```rust
use stellar_xdr::curr::{ContractEvent, Limits, ReadXdr, SorobanAuthorizationEntry, TransactionEnvelope};

let envelope = TransactionEnvelope::from_xdr_base64(&fixture.tx_envelope_xdr, Limits::none())?;
for auth in &fixture.auth_entries {
    let _entry = SorobanAuthorizationEntry::from_xdr_base64(&auth.entry_xdr, Limits::none())?;
}
for ev in &fixture.expected_events {
    let _event = ContractEvent::from_xdr_base64(&ev.event_xdr, Limits::none())?;
}
```

---

## 4. Live Stellar Testnet Simulation Consumer

Read contract IDs from [`deployments/testnet.json`](../deployments/testnet.json) and simulate calls against Soroban Testnet RPC (`https://soroban-testnet.stellar.org`) without holding keys or spending XLM:

```bash
python scripts/verify-testnet.py --compare-local
```
