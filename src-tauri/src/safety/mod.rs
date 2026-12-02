//! Safety layer: audit ledger, registry backups, restore points and rollback.

pub mod ledger;
pub mod manager;
pub mod registry_backup;
pub mod restore_point;

pub use ledger::{ActionRecord, AuditLedger, SessionRecord};
pub use manager::{NewAction, RollbackExecutor, RollbackItemFailure, RollbackReport, SafetyManager};
pub use registry_backup::{RegistryBackupProvider, WindowsRegExeProvider};
pub use restore_point::{RestorePointProvider, RestorePointResult, WindowsRestorePointProvider};
