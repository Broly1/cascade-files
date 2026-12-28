//! Copiar e mover o que a interface pede: andamento, cancelamento e as perguntas que
//! só a pessoa pode responder. Como cada item é copiado fica em `fs_ops`.

use crate::fs_ops::{
    about, copy_item, entry_from_path, io_error, move_path_with_progress, unique_dest_path,
};
use crate::host::{local_path, local_paths};
use crate::models::{FileEntry, TransferProgress};
use crate::safe_fs::fsutil::{DiskSpace, disk_size};
use crate::user_error::UserError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tauri::Emitter;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Copy,
    Move,
}

/// O que só a pessoa pode decidir.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "about",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Question {
    /// Um item falhou: ignorar e continuar? `error` já diz de qual item é.
    Failed {
        error: String,
        can_retry: bool,
        /// Há mais do que este item: dá para seguir sem ele.
        multiple: bool,
    },
    /// O que será copiado parece não caber no disco.
    NoSpace { needed: u64, available: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Choice {
    Cancel,
    Proceed,
    Retry,
    Skip,
}

/// O que fazer com um item que falhou, quando a transferência continua.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    Retry,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) struct Answer {
    pub(crate) choice: Choice,
    /// Vale também para as próximas perguntas iguais.
    pub(crate) all: bool,
}

pub(crate) type Ask<'a> = &'a mut dyn FnMut(Question) -> Answer;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Asked {
    id: String,
    number: u64,
    kind: Kind,
    question: Question,
}

/// Por onde a interface alcança uma transferência em andamento.
#[derive(Default)]
struct Control {
    cancel: AtomicBool,
    /// A resposta que chegou e o número da pergunta dela.
    answer: Mutex<Option<(u64, Answer)>>,
    answered: Condvar,
}

impl Control {
    fn wait(&self, number: u64) -> Answer {
        let mut slot = self.answer.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return Answer {
                    choice: Choice::Cancel,
                    all: false,
                };
            }
            if let Some((_, answer)) = slot.take_if(|(of, _)| *of == number) {
                return answer;
            }
            slot = self
                .answered
                .wait(slot)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn reply(&self, number: u64, answer: Answer) {
        *self.answer.lock().unwrap_or_else(PoisonError::into_inner) = Some((number, answer));
        self.answered.notify_all();
    }

    fn cancel(&self) {
        // Com a trava, quem está entre conferir e esperar não perde o aviso.
        let _slot = self.answer.lock().unwrap_or_else(PoisonError::into_inner);
        self.cancel.store(true, Ordering::Relaxed);
        self.answered.notify_all();
    }
}

/// Uma transferência que a interface acompanha.
pub(crate) struct Live<'a> {
    app: &'a tauri::AppHandle,
    id: String,
    control: Arc<Control>,
}

static RUNNING: OnceLock<Mutex<HashMap<String, Arc<Control>>>> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn running() -> std::sync::MutexGuard<'static, HashMap<String, Arc<Control>>> {
    RUNNING
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

impl<'a> Live<'a> {
    fn start(app: &'a tauri::AppHandle) -> Self {
        let id = format!("tr-{}", NEXT_ID.fetch_add(1, Ordering::Relaxed));
        let control = Arc::new(Control::default());
        running().insert(id.clone(), Arc::clone(&control));
        Self { app, id, control }
    }

    /// Pergunta à interface e espera a resposta.
    fn ask(&self, number: u64, kind: Kind, question: Question) -> Answer {
        let asked = Asked {
            id: self.id.clone(),
            number,
            kind,
            question,
        };
        if self.app.emit("transfer-question", asked).is_err() {
            self.control.cancel();
        }
        self.control.wait(number)
    }
}

impl Drop for Live<'_> {
    fn drop(&mut self) {
        running().remove(&self.id);
    }
}

#[tauri::command]
pub fn cancel_transfer(id: String) {
    let control = running().get(&id).cloned();
    if let Some(control) = control {
        control.cancel();
    }
}

#[tauri::command]
pub(crate) fn answer_transfer(id: String, number: u64, answer: Answer) {
    let control = running().get(&id).cloned();
    if let Some(control) = control {
        control.reply(number, answer);
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Quanto já foi feito, e o aviso disso à interface.
pub(crate) struct Tracker<'a> {
    live: Option<&'a Live<'a>>,
    kind: Kind,
    pub(crate) bytes_done: u64,
    bytes_total: u64,
    files_done: u64,
    files_total: u64,
    current_file: String,
    started: Instant,
    last_emit: Instant,
}

impl<'a> Tracker<'a> {
    fn new(kind: Kind, live: Option<&'a Live<'a>>) -> Self {
        let now = Instant::now();
        Self {
            live,
            kind,
            bytes_done: 0,
            bytes_total: 0,
            files_done: 0,
            files_total: 0,
            current_file: String::new(),
            started: now,
            last_emit: now.checked_sub(Duration::from_millis(200)).unwrap_or(now),
        }
    }

    pub(crate) fn file_started(&mut self, path: &Path) {
        self.current_file = name_of(path);
        self.emit(false, false, false);
    }

    pub(crate) fn advance(&mut self, bytes: u64) {
        self.bytes_done = self.bytes_done.saturating_add(bytes);
        self.emit(false, false, false);
    }

    pub(crate) fn file_done(&mut self) {
        self.files_done = self.files_done.saturating_add(1);
        self.emit(false, false, false);
    }

    fn emit(&mut self, force: bool, done: bool, cancelled: bool) {
        let Some(live) = self.live else {
            return;
        };
        if !force && self.last_emit.elapsed().as_millis() < 120 {
            return;
        }
        self.last_emit = Instant::now();
        let elapsed = self.started.elapsed().as_secs_f64();
        let bps = if elapsed > 0.05 {
            (self.bytes_done as f64 / elapsed) as u64
        } else {
            0
        };
        let _ = live.app.emit(
            "transfer-progress",
            TransferProgress {
                id: live.id.clone(),
                kind: self.kind,
                current_file: self.current_file.clone(),
                bytes_done: self.bytes_done,
                bytes_total: self.bytes_total,
                files_done: self.files_done,
                files_total: self.files_total,
                bytes_per_sec: bps,
                done,
                cancelled,
            },
        );
    }
}

/// O que há num item, com tudo o que estiver dentro dele.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Size {
    bytes: u64,
    files: u64,
    /// O que ocupa no disco; um arquivo esparso ocupa menos que o tamanho.
    disk: u64,
}

impl Size {
    fn add(&mut self, other: Self) {
        self.bytes = self.bytes.saturating_add(other.bytes);
        self.files = self.files.saturating_add(other.files);
        self.disk = self.disk.saturating_add(other.disk);
    }
}

fn measure_tree(path: &Path, cancel: &AtomicBool) -> Result<Size, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(UserError::TransferCancelled.into());
    }
    let meta = fs::symlink_metadata(path).map_err(io_error)?;
    if meta.is_symlink() {
        return Ok(Size {
            files: 1,
            ..Size::default()
        });
    }
    if !meta.is_dir() {
        return Ok(Size {
            bytes: meta.len(),
            files: 1,
            disk: disk_size(&meta),
        });
    }
    let mut size = Size::default();
    // Sem seguir links, não há como andar em círculo.
    for item in fs::read_dir(path).into_iter().flatten().flatten() {
        if let Ok(inside) = measure_tree(&item.path(), cancel) {
            size.add(inside);
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(UserError::TransferCancelled.into());
    }
    Ok(size)
}

/// Copiar `src` para a pasta `dest` vai ocupar espaço? Mover no mesmo disco não ocupa,
/// nem copiar onde os blocos são divididos com a origem (ver `copy_data`).
fn takes_space(kind: Kind, src: &Path, dest: &Path) -> bool {
    let renamed = || {
        let of = |meta: io::Result<fs::Metadata>| meta.ok().map(|meta| meta.dev());
        let dest = of(fs::metadata(dest));
        dest.is_some() && dest == of(fs::symlink_metadata(src))
    };
    let cloned = || {
        // Num btrfs cada subvolume é um dispositivo: valem o tipo e o tamanho do disco.
        let source = src.parent().and_then(DiskSpace::of);
        DiskSpace::of(dest)
            .is_some_and(|disk| disk.clones && Some(disk.id()) == source.map(|s| s.id()))
    };
    !(kind == Kind::Move && renamed() || cloned())
}

/// Uma transferência: o andamento dela e o que já foi decidido.
pub(crate) struct Job<'a> {
    kind: Kind,
    cancel: &'a AtomicBool,
    pub(crate) tracker: Tracker<'a>,
    ask: Option<Ask<'a>>,
    multiple: bool,
    skip_failures: bool,
    /// Os itens da origem que ficaram de fora, por escolha da pessoa.
    pub(crate) skipped: HashSet<PathBuf>,
}

impl Job<'_> {
    /// `None` se não há a quem perguntar.
    fn ask(&mut self, question: Question) -> Result<Option<Answer>, String> {
        let Some(ask) = self.ask.as_mut() else {
            return Ok(None);
        };
        let asked = Instant::now();
        let answer = ask(question);
        // O tempo de decidir não conta na velocidade.
        self.tracker.started += asked.elapsed();
        if answer.choice == Choice::Cancel {
            self.cancel.store(true, Ordering::Relaxed);
            return Err(UserError::TransferCancelled.into());
        }
        Ok(Some(answer))
    }

    /// Um item falhou: tentar de novo, seguir sem ele ou, com `Err`, parar tudo.
    pub(crate) fn failed(&mut self, src: &Path, error: String) -> Result<Next, String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(UserError::TransferCancelled.into());
        }
        if !self.skip_failures {
            // Depois de copiado, tentar de novo faria uma segunda cópia.
            let copied = error.starts_with(&String::from(UserError::SourceKept));
            let question = Question::Failed {
                error: error.clone(),
                can_retry: !copied,
                multiple: self.multiple || self.tracker.files_total > 1,
            };
            let Some(answer) = self.ask(question)? else {
                return Err(error);
            };
            if answer.choice == Choice::Retry {
                self.skipped.retain(|path| !path.starts_with(src));
                return Ok(Next::Retry);
            }
            self.skip_failures = answer.all;
        }
        self.skip(src);
        Ok(Next::Skip)
    }

    /// Deixa um item de fora, também do total que o andamento promete.
    fn skip(&mut self, src: &Path) {
        if let Ok(size) = measure_tree(src, self.cancel) {
            let tracker = &mut self.tracker;
            tracker.bytes_total = tracker.bytes_total.saturating_sub(size.bytes);
            tracker.files_total = tracker.files_total.saturating_sub(size.files);
        }
        self.skipped.insert(src.to_path_buf());
    }

    /// Pergunta antes de começar algo que talvez não caiba. É uma conta por cima: um disco
    /// que comprime ou um item ignorado depois podem fazê-la caber.
    fn check_space(&mut self, needed: u64, available: Option<u64>) -> Result<(), String> {
        let Some(available) = available.filter(|available| needed > *available) else {
            return Ok(());
        };
        match self.ask(Question::NoSpace { needed, available })? {
            Some(_) => Ok(()),
            None => Err(UserError::DiskFull.into()),
        }
    }

    /// Confere um item pedido. `None` se não há o que fazer com ele.
    fn check(&self, src: &Path, dest: &Path) -> Result<Option<String>, String> {
        let meta = fs::symlink_metadata(src).map_err(|e| about(src, io_error(e)))?;
        if src.file_name().is_none() {
            return Err(UserError::InvalidPath.into());
        }
        if self.kind == Kind::Move {
            let parent = src
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok());
            if parent.as_deref() == Some(dest) {
                return Ok(None);
            }
            let inside = || fs::canonicalize(src).is_ok_and(|src| dest.starts_with(src));
            if meta.is_dir() && inside() {
                return Err(UserError::IntoItself.into());
            }
        }
        Ok(Some(name_of(src)))
    }

    fn transfer(&mut self, src: &Path, target: &Path) -> Result<FileEntry, String> {
        let cancel = self.cancel;
        match self.kind {
            Kind::Copy => copy_item(src, target, cancel, Some(self)).map(|_| ())?,
            Kind::Move => move_path_with_progress(src, target, cancel, Some(self))?,
        }
        entry_from_path(target)
    }

    fn run(
        &mut self,
        sources: Vec<String>,
        dest: &Path,
        copy_label: &str,
    ) -> Result<Vec<FileEntry>, String> {
        let real_dest = fs::canonicalize(dest).map_err(io_error)?;
        // Tudo é conferido antes de começar: um pedido errado não fica pela metade.
        let mut items = Vec::with_capacity(sources.len());
        for src in sources.into_iter().map(PathBuf::from) {
            loop {
                match self.check(&src, &real_dest) {
                    Ok(Some(name)) => items.push((src, name)),
                    Ok(None) => {}
                    Err(error) => {
                        if self.failed(&src, error)? == Next::Retry {
                            continue;
                        }
                    }
                }
                break;
            }
        }
        let mut total = Size::default();
        let mut needed = 0u64;
        for (src, _) in &items {
            if let Ok(size) = measure_tree(src, self.cancel) {
                total.add(size);
                if size.disk > 0 && takes_space(self.kind, src, &real_dest) {
                    needed = needed.saturating_add(size.disk);
                }
            }
        }
        self.tracker.bytes_total = total.bytes;
        self.tracker.files_total = total.files;
        self.check_space(needed, DiskSpace::of(&real_dest).map(|disk| disk.available))?;
        self.tracker.emit(true, false, false);

        let mut entries = Vec::with_capacity(items.len());
        for (src, name) in items {
            loop {
                let before = self.tracker.bytes_done;
                let target = unique_dest_path(dest, &name, copy_label);
                match self.transfer(&src, &target) {
                    Ok(entry) => entries.push(entry),
                    Err(error) => {
                        let next = self.failed(&src, error)?;
                        self.tracker.bytes_done = before;
                        if next == Next::Retry {
                            continue;
                        }
                    }
                }
                break;
            }
        }
        Ok(entries)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Transferred {
    pub(crate) entries: Vec<FileEntry>,
    /// Quantos itens a pessoa mandou deixar de fora.
    pub(crate) skipped: usize,
}

/// Copia ou move `sources` para `dest_dir`. Sem `ask`, a primeira falha encerra tudo.
pub(crate) fn run(
    kind: Kind,
    sources: Vec<String>,
    dest_dir: String,
    copy_label: &str,
    live: Option<&Live<'_>>,
    ask: Option<Ask<'_>>,
) -> Result<Transferred, String> {
    let dest = Path::new(&dest_dir);
    if !dest.is_dir() {
        return Err(UserError::InvalidDestination.into());
    }
    let never = AtomicBool::new(false);
    let mut job = Job {
        kind,
        cancel: live.map_or(&never, |live| &live.control.cancel),
        tracker: Tracker::new(kind, live),
        ask: ask.map(|ask| -> Ask<'_> { ask }),
        multiple: sources.len() > 1,
        skip_failures: false,
        skipped: HashSet::new(),
    };
    let result = job.run(sources, dest, copy_label);
    let cancelled = job.cancel.load(Ordering::Relaxed);
    job.tracker.emit(true, true, cancelled);
    Ok(Transferred {
        entries: result?,
        skipped: job.skipped.len(),
    })
}

async fn start(
    kind: Kind,
    app: tauri::AppHandle,
    sources: Vec<String>,
    dest_dir: String,
    copy_label: String,
) -> Result<Transferred, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dest = local_path(dest_dir).to_string_lossy().to_string();
        let live = Live::start(&app);
        let mut number = 0;
        let mut ask = |question| {
            number += 1;
            live.ask(number, kind, question)
        };
        let sources = local_paths(&sources);
        run(
            kind,
            sources,
            dest,
            &copy_label,
            Some(&live),
            Some(&mut ask),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn copy_entries(
    app: tauri::AppHandle,
    sources: Vec<String>,
    dest_dir: String,
    copy_label: String,
) -> Result<Transferred, String> {
    start(Kind::Copy, app, sources, dest_dir, copy_label).await
}

#[tauri::command]
pub async fn move_entries(
    app: tauri::AppHandle,
    sources: Vec<String>,
    dest_dir: String,
    copy_label: String,
) -> Result<Transferred, String> {
    start(Kind::Move, app, sources, dest_dir, copy_label).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_ops::copy_recursive_inner;
    use crate::fs_ops::remove_moved;
    use crate::test_dir::{TestDir, chmod, write};
    use std::fs::File;

    const SKIP: Answer = Answer {
        choice: Choice::Skip,
        all: false,
    };

    fn text(path: PathBuf) -> String {
        path.to_string_lossy().to_string()
    }

    /// Roda com respostas prontas, na ordem, e devolve também o que foi perguntado.
    fn answering(
        kind: Kind,
        sources: &[PathBuf],
        dest: PathBuf,
        answers: &[Answer],
    ) -> (Result<Transferred, String>, Vec<Question>) {
        let mut asked = Vec::new();
        let mut ask = |question| {
            asked.push(question);
            answers[asked.len() - 1]
        };
        let sources = sources.iter().cloned().map(text).collect();
        let result = run(kind, sources, text(dest), "cópia", None, Some(&mut ask));
        (result, asked)
    }

    fn failed(error: &str) -> Question {
        Question::Failed {
            error: error.into(),
            can_retry: true,
            multiple: true,
        }
    }

    /// Uma pasta em que `locked` não pode ser lido, e o resto pode.
    fn partly_unreadable(name: &str) -> TestDir {
        let d = TestDir::new(name);
        for file in ["src/a", "src/locked", "src/sub/b", "src/sub/locked"] {
            write(d.join(file), 3);
        }
        chmod(&d.join("src/locked"), 0);
        chmod(&d.join("src/sub/locked"), 0);
        fs::create_dir(d.join("out")).unwrap();
        d
    }

    #[test]
    fn a_file_that_fails_can_be_skipped() {
        let d = partly_unreadable("transfer-skip");
        write(d.join("last"), 3);
        let sources = [d.join("src"), d.join("gone"), d.join("last")];
        let (result, asked) = answering(Kind::Copy, &sources, d.join("out"), &[SKIP; 4]);
        let done = result.unwrap();
        assert_eq!((done.entries.len(), done.skipped), (2, 3));
        assert_eq!(asked[0], failed("error:missing:gone"));
        assert_eq!(
            asked[1..],
            [
                failed("error:noPermission:locked"),
                failed("error:noPermission:locked")
            ]
        );
        assert!(d.join("out/src/a").exists() && d.join("out/src/sub/b").exists());
        assert!(d.join("out/last").exists());
        assert!(!d.join("out/src/locked").exists());
    }

    #[test]
    fn skipping_all_asks_only_once() {
        let d = partly_unreadable("transfer-skip-all");
        let all = Answer { all: true, ..SKIP };
        let (result, asked) = answering(Kind::Copy, &[d.join("src")], d.join("out"), &[all]);
        assert_eq!((result.unwrap().skipped, asked.len()), (2, 1));
    }

    #[test]
    fn a_failure_can_be_tried_again() {
        let d = partly_unreadable("transfer-retry");
        fs::remove_file(d.join("src/locked")).unwrap();
        let locked = d.join("src/sub/locked");
        let mut asked = 0;
        // Na segunda vez, a pessoa já deu a permissão.
        let mut ask = |_| {
            asked += 1;
            if asked == 2 {
                chmod(&locked, 0o600);
            }
            Answer {
                choice: Choice::Retry,
                all: false,
            }
        };
        let sources = vec![text(d.join("src"))];
        let out = text(d.join("out"));
        let done = run(Kind::Copy, sources, out, "cópia", None, Some(&mut ask)).unwrap();
        assert_eq!((done.entries.len(), done.skipped, asked), (1, 0, 2));
        assert_eq!(fs::read(d.join("out/src/sub/locked")).unwrap(), [1; 3]);
        assert!(d.join("out/src/a").exists());
    }

    #[test]
    fn cancelling_leaves_no_partial_copy() {
        let d = partly_unreadable("transfer-cancel");
        let cancel = Answer {
            choice: Choice::Cancel,
            all: false,
        };
        let (result, _) = answering(Kind::Copy, &[d.join("src")], d.join("out"), &[cancel]);
        assert_eq!(result.unwrap_err(), "error:transferCancelled");
        assert_eq!(fs::read_dir(d.join("out")).unwrap().count(), 0);
    }

    #[test]
    fn without_anyone_to_ask_the_first_failure_ends_it() {
        let d = partly_unreadable("transfer-alone");
        let sources = vec![text(d.join("src"))];
        let result = run(
            Kind::Copy,
            sources,
            text(d.join("out")),
            "cópia",
            None,
            None,
        );
        assert_eq!(result.unwrap_err(), "error:noPermission:locked");
        assert_eq!(fs::read_dir(d.join("out")).unwrap().count(), 0);
    }

    #[test]
    fn what_was_skipped_stays_in_the_source() {
        let d = TestDir::new("transfer-kept");
        write(d.join("src/a"), 3);
        write(d.join("src/half/a"), 3);
        // O mesmo arquivo com dois nomes: um foi copiado, e o outro ignorado.
        fs::hard_link(d.join("src/a"), d.join("src/twin")).unwrap();
        fs::create_dir(d.join("src/empty")).unwrap();
        let (src, dst) = (d.join("src"), d.join("dst"));
        let mut copied = HashSet::new();
        let cancel = AtomicBool::new(false);
        copy_recursive_inner(&src, &dst, &mut HashSet::new(), &mut copied, &cancel, None).unwrap();
        let kept = ["twin", "half", "empty"].map(|name| src.join(name));
        assert_eq!(remove_moved(&src, &copied, &HashSet::from(kept)), Ok(()));
        assert!(!src.join("a").exists());
        assert!(src.join("twin").exists() && src.join("empty").exists());
        assert!(src.join("half/a").exists());
    }

    #[test]
    fn what_may_not_fit_is_asked_before_starting() {
        let check = |needed, available, choice| {
            let cancel = AtomicBool::new(false);
            let mut asked = Vec::new();
            let mut ask = |question| {
                asked.push(question);
                Answer { choice, all: false }
            };
            let mut job = Job {
                kind: Kind::Copy,
                cancel: &cancel,
                tracker: Tracker::new(Kind::Copy, None),
                ask: Some(&mut ask),
                multiple: false,
                skip_failures: false,
                skipped: HashSet::new(),
            };
            let result = job.check_space(needed, available);
            (result, asked)
        };
        let full = Question::NoSpace {
            needed: 11,
            available: 10,
        };
        assert_eq!(check(10, Some(10), Choice::Cancel), (Ok(()), vec![]));
        // Alguns discos de rede não dizem quanto têm.
        assert_eq!(check(10, None, Choice::Cancel), (Ok(()), vec![]));
        assert_eq!(
            check(11, Some(10), Choice::Proceed),
            (Ok(()), vec![full.clone()])
        );
        let cancelled = Err("error:transferCancelled".into());
        assert_eq!(check(11, Some(10), Choice::Cancel), (cancelled, vec![full]));
    }

    #[test]
    fn a_move_within_the_disk_takes_no_space() {
        let d = TestDir::new("transfer-space");
        write(d.join("a"), 100_000);
        assert!(!takes_space(Kind::Move, &d.join("a"), &d));
        assert!(!takes_space(Kind::Copy, &d.join("a"), &d) || !DiskSpace::of(&d).unwrap().clones);
        File::create_new(d.join("b"))
            .unwrap()
            .set_len(1 << 30)
            .unwrap();
        let size = measure_tree(&d, &AtomicBool::new(false)).unwrap();
        assert_eq!((size.bytes, size.files), ((1 << 30) + 100_000, 2));
        assert!(size.disk < 1 << 29);
    }

    #[test]
    fn an_answer_reaches_only_its_question() {
        let control = Arc::new(Control::default());
        control.reply(1, SKIP);
        let waiting = Arc::clone(&control);
        let waiter = std::thread::spawn(move || waiting.wait(2));
        std::thread::sleep(Duration::from_millis(30));
        assert!(!waiter.is_finished());
        control.reply(2, Answer { all: true, ..SKIP });
        assert!(waiter.join().unwrap().all);

        let waiting = Arc::clone(&control);
        let waiter = std::thread::spawn(move || waiting.wait(3));
        control.cancel();
        assert_eq!(waiter.join().unwrap().choice, Choice::Cancel);
    }
}
