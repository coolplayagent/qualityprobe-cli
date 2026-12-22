//! Reconcile a declared specification with one run of assertion evidence.
pub mod application;
pub mod domain;
pub mod infrastructure;

// Keep the library's original entry points independent of its internal layout.
pub use application::{audit, challenge, implementation, inspection, trace};
pub use infrastructure::design;

#[cfg(test)]
mod tests;
