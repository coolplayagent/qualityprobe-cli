//! Reconcile a declared specification with one run of assertion evidence.
pub mod application;
pub mod audit;
pub mod design;
pub mod domain;
pub mod infrastructure;
mod junit;

#[cfg(test)]
mod tests;
