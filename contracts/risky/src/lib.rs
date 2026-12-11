//! [TEST-ONLY] Benign test fixtures demonstrating risky-looking smart contract patterns.
//!
//! WARNING: This contract is strictly for testing, auditing, and clear-sign demonstration
//! in the Soroban Clear-Sign Kit (SCSK). It contains patterns intentionally designed to
//! trigger warning heuristics (e.g. infinite approvals, single-step admin transfers,
//! in-place bytecode upgrades, very large transfers, and protocol bounds stress tests).
//! DO NOT deploy or use these patterns in production contracts without appropriate safeguards!

#![no_std]

mod contract;
pub use contract::*;

#[cfg(test)]
mod test;
