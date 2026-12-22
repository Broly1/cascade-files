//! Montagem dos avisos e falhas mostrados na tela.

use crate::models::{FsIssue, IssueKind};
use std::io;
use std::path::Path;

pub(crate) fn issue(
    kind: IssueKind,
    path: impl Into<String>,
    detail: impl Into<String>,
) -> FsIssue {
    FsIssue {
        kind,
        path: path.into(),
        detail: detail.into(),
        protective: kind.is_protective(),
    }
}

/// O sistema recusou uma operação em `path`.
pub(crate) fn io_issue(path: &Path, error: &io::Error) -> FsIssue {
    let kind = match error.raw_os_error() {
        Some(libc::EACCES | libc::EPERM) => IssueKind::Permission,
        Some(libc::ENOENT) => IssueKind::Missing,
        Some(libc::EBUSY | libc::ETXTBSY) => IssueKind::Busy,
        Some(libc::EROFS) => IssueKind::ReadOnly,
        _ => IssueKind::Other,
    };
    issue(kind, path.display().to_string(), error.to_string())
}

/// Nós recusamos `path`; o motivo está todo em `kind`.
pub(crate) fn path_issue(kind: IssueKind, path: &Path) -> FsIssue {
    issue(kind, path.display().to_string(), "")
}

/// O que já não existe não é falha: não havia mais o que medir ou apagar.
pub(crate) fn drop_missing(issues: &mut Vec<FsIssue>) {
    issues.retain(|issue| issue.kind != IssueKind::Missing);
}
