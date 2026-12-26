//! What the command line tool prints with `--json`, and what the app reads.

use crate::change::{Backup, Changed};
use crate::scan::Report;
use crate::{Error, Problem};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reply {
    Ok(Answer),
    Error(Failure),
}

/// The state after the command, so nobody has to ask for the password twice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Answer {
    pub changed: Option<Changed>,
    pub report: Report,
    pub backups: Vec<Backup>,
    /// Whether keys are synced when the computer starts. `None` when the service for it
    /// is not installed.
    pub startup: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Failure {
    pub kind: Problem,
    /// In English, for the details.
    pub message: String,
}

impl From<&Error> for Failure {
    fn from(error: &Error) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}
