//! Runs the command line tool as root. pkexec asks for the password, the app itself never
//! sees it and never runs as root.

use bluezdualpair_core::Problem;
use bluezdualpair_core::reply::{Answer, Reply};
use std::process::Command;
use std::sync::Arc;

/// Does one command and gives the state after it. Tests put a made-up one here.
pub type Helper = Arc<dyn Fn(&[String]) -> Result<Answer, Trouble> + Send + Sync>;

#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    pub kind: Kind,
    /// In English, from the tool or the system.
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The user closed the password window.
    Cancelled,
    Denied,
    RolledBack,
    Service,
    Other,
}

pub fn system() -> Helper {
    Arc::new(run)
}

fn run(arguments: &[String]) -> Result<Answer, Trouble> {
    let other = |detail: String| Trouble {
        kind: Kind::Other,
        detail,
    };
    let tool = std::env::current_exe()
        .map_err(|e| other(e.to_string()))?
        .with_file_name("bluezdualpair");
    if !tool.exists() {
        return Err(other(format!("{} is missing", tool.display())));
    }
    let output = Command::new("pkexec")
        // Its own agent would ask in a terminal nobody may be looking at.
        .arg("--disable-internal-agent")
        .arg(&tool)
        .arg("--json")
        .args(arguments)
        .output()
        .map_err(|e| other(format!("pkexec: {e}")))?;
    let errors = String::from_utf8_lossy(&output.stderr);
    understand(output.status.code(), &output.stdout, errors.trim())
}

fn understand(code: Option<i32>, output: &[u8], errors: &str) -> Result<Answer, Trouble> {
    match (serde_json::from_slice(output), code) {
        (Ok(Reply::Ok(answer)), _) => Ok(answer),
        (Ok(Reply::Error(failure)), _) => Err(Trouble {
            kind: match failure.kind {
                Problem::RolledBack => Kind::RolledBack,
                Problem::Service => Kind::Service,
                Problem::Other => Kind::Other,
            },
            detail: failure.message,
        }),
        // These two numbers are pkexec's own.
        (Err(_), Some(126)) => Err(Trouble {
            kind: Kind::Cancelled,
            detail: errors.to_owned(),
        }),
        (Err(_), Some(127)) => Err(Trouble {
            kind: Kind::Denied,
            detail: errors.to_owned(),
        }),
        (Err(error), _) => Err(Trouble {
            kind: Kind::Other,
            detail: if errors.is_empty() {
                format!("unexpected answer: {error}")
            } else {
                errors.to_owned()
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_failures() {
        let good = br#"{"ok":{"changed":null,"report":{"windows":[],"skipped":[]},"backups":[],"startup":null}}"#;
        assert!(understand(Some(0), good, "").is_ok());
        let kind = |code, output: &[u8], errors| understand(code, output, errors).unwrap_err().kind;
        let failed = br#"{"error":{"kind":"rolled-back","message":"x"}}"#;
        assert_eq!(kind(Some(1), failed, ""), Kind::RolledBack);
        assert_eq!(kind(Some(126), b"", "dismissed"), Kind::Cancelled);
        assert_eq!(kind(Some(127), b"", "Not authorized"), Kind::Denied);
        assert_eq!(kind(None, b"", ""), Kind::Other);
    }
}
