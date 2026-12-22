//! Reconcile a declared specification with one run of assertion evidence.
pub mod application;
pub mod audit;
pub mod challenge;
pub mod design;
pub mod domain;
pub mod implementation;
pub mod infrastructure;
pub mod inspection;
mod junit;
mod plan;
pub mod trace;

#[cfg(test)]
mod tests;
