//! WinTune Studio core library (`wintune_core`).
//!
//! Note: the local module `core` shadows the built-in `core` crate name, so
//! internal paths must always use `crate::core::...` or `super::...`.

pub mod adapters;
pub mod commands;
pub mod core;
pub mod ffi;
pub mod safety;

pub use crate::core::cancellation::CancellationToken;
pub use crate::core::logging::{init_logging, LogGuard};
pub use crate::core::models::{ActionType, CoreError, ModuleId, OperationSummary, RiskLevel};
pub use crate::core::paths::AppPaths;
pub use crate::core::uac::{UacProvider, UacStatus, WindowsUacProvider};
