//! Sonar anti-bot bypass module for rustmc.
//!
//! Implements the full verification chain required to join servers protected
//! by Sonar (Velocity): gravity check, protocol checks, and the vehicle phase.
//! All wire constants verified against Sonar 2.1.50 at protocol 774.

pub mod gravity;
pub mod vehicle;
pub mod verifier;
pub mod driver;

pub use driver::{SonarBot, SonarBuilder, Outcome};
