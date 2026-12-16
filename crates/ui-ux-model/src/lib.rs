//! Common UI model, adapter API and safe file access.

pub mod adapter;
pub mod model;
pub mod safefs;

pub use adapter::{Adapter, AdapterError, ExtractIssue, Extraction, InputScope};
pub use model::{
    Component, Confirmation, ModelError, Provenance, Screen, SourceLocation, UiModel, Unresolved,
    UI_MODEL_SCHEMA_VERSION,
};
pub use safefs::FsError;
