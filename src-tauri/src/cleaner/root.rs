//! Categorias que pedem a senha do administrador.

use super::Dirs;
use super::category::Category;
use super::measure::measure_system;
use crate::host::admin_command;
use crate::models::{FsIssue, IssueKind};
use crate::safe_fs::errors::issue;
use std::collections::HashMap;
use std::io;
use std::process::Output;

/// Uma limpeza a rodar como administrador.
#[derive(Clone, Copy)]
pub(super) struct Job {
    pub(super) category: Category,
    pub(super) command: &'static str,
}

/// Roda cada comando mesmo que o anterior falhe, e devolve em stdout, separados
/// por NUL: id, código de saída e o que saiu em stderr.
pub(super) fn root_script(jobs: &[Job]) -> String {
    let mut script = String::from("export LC_ALL=C\n");
    for Job { category, command } in jobs {
        let id = category.id();
        script.push_str(&format!(
            "e=$( {{ {command}; }} 2>&1 >/dev/null ); c=$?; printf '%s\\0%s\\0%s\\0' {id} \"$c\" \"$e\"\n"
        ));
    }
    script
}

fn parse_root_output(stdout: &[u8]) -> HashMap<String, (i32, String)> {
    let text = String::from_utf8_lossy(stdout);
    let fields: Vec<&str> = text.split('\0').collect();
    let (chunks, _) = fields.as_chunks::<3>();
    chunks
        .iter()
        .filter_map(|chunk| {
            let code = chunk[1].parse().ok()?;
            Some((chunk[0].to_string(), (code, chunk[2].trim().to_string())))
        })
        .collect()
}

#[derive(Default)]
pub(super) struct RootOutcome {
    pub(super) freed: u64,
    pub(super) cleaned: Vec<String>,
    pub(super) errors: Vec<FsIssue>,
    pub(super) notices: Vec<FsIssue>,
    /// A pessoa fechou o pedido de senha: não é uma falha.
    pub(super) cancelled: bool,
    /// Nenhum comando chegou a rodar: a limpeza inteira para aqui.
    pub(super) stopped: bool,
}

/// Interpreta o que o pkexec devolveu.
pub(super) fn root_outcome(
    jobs: &[Job],
    exit_code: Option<i32>,
    stdout: &[u8],
    stderr: &str,
) -> RootOutcome {
    let mut outcome = RootOutcome::default();
    let results = parse_root_output(stdout);
    // Sem nenhum resultado, o próprio pkexec falhou: 126 é o pedido fechado,
    // 127 a autorização recusada, e o resto é não ter conseguido pedir a senha.
    if results.is_empty() {
        outcome.stopped = true;
        if exit_code == Some(126) {
            outcome.cancelled = true;
            return outcome;
        }
        let kind = match exit_code {
            Some(127) => IssueKind::Auth,
            _ => IssueKind::Elevation,
        };
        let commands: Vec<&str> = jobs.iter().map(|job| job.command).collect();
        let error = issue(kind, commands.join("; "), stderr.trim());
        outcome.errors.push(error);
        return outcome;
    }
    for Job { category, command } in jobs {
        let message = |kind, detail: &str| -> FsIssue { issue(kind, *command, detail) };
        let failed = |text: &str| {
            let text = text.to_lowercase();
            text.lines()
                .any(|line| category.hidden_failure(line.trim()))
        };
        match results.get(category.id()) {
            Some((0, text)) if !failed(text) => {
                outcome.cleaned.push(category.id().to_string());
                if !text.is_empty() {
                    outcome.notices.push(message(IssueKind::Notice, text));
                }
            }
            Some((code, text)) => {
                let detail = if text.is_empty() {
                    format!("exit status {code}")
                } else {
                    text.clone()
                };
                outcome.errors.push(message(IssueKind::Other, &detail));
            }
            None => outcome
                .errors
                .push(message(IssueKind::Other, stderr.trim())),
        }
    }
    outcome
}

/// Pede a senha e roda o script como administrador.
pub(super) fn run_as_root(script: &str) -> io::Result<Output> {
    admin_command().args(["/bin/sh", "-c", script]).output()
}

/// Roda, com uma única senha, as limpezas que exigem root. `run` recebe o script.
pub(super) fn run_root_cleanup(
    categories: &[Category],
    dirs: &Dirs,
    run: impl FnOnce(&str) -> io::Result<Output>,
) -> RootOutcome {
    let jobs: Vec<Job> = categories
        .iter()
        .filter_map(|&category| {
            let command = category.root_command()?;
            Some(Job { category, command })
        })
        .collect();
    if jobs.is_empty() {
        return RootOutcome::default();
    }
    let size = |job: &Job| {
        let paths = dirs.system_dirs(job.category);
        measure_system(job.category, &paths).0.bytes
    };
    let before: Vec<u64> = jobs.iter().map(size).collect();
    let mut outcome = match run(&root_script(&jobs)) {
        Ok(out) => root_outcome(
            &jobs,
            out.status.code(),
            &out.stdout,
            &String::from_utf8_lossy(&out.stderr),
        ),
        Err(e) => root_outcome(&jobs, None, b"", &format!("pkexec: {e}")),
    };
    if !outcome.stopped {
        for (job, before) in jobs.iter().zip(before) {
            let after = size(job);
            let freed = before.saturating_sub(after);
            outcome.freed = outcome.freed.saturating_add(freed);
            // Se nada saiu e ainda há conteúdo, a categoria não ficou limpa.
            if freed == 0 && after > 0 {
                outcome.cleaned.retain(|id| id != job.category.id());
            }
        }
    }
    outcome
}
