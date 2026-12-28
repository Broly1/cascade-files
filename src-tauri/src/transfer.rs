//! Copiar e mover o que a interface pede: andamento, cancelamento e as perguntas que
//! só a pessoa pode responder. Como cada item é copiado fica em `fs_ops`.

use crate::fs_ops::{
    about, copy_item, entry_from_path, io_error, move_path_with_progress, remove_moved,
    unique_dest_path,
};
use crate::host::{local_path, local_paths};
use crate::models::{FileEntry, TransferProgress};
use crate::safe_fs::delete::Stamp;
use crate::safe_fs::fsutil::{DiskSpace, disk_size, flush_disk, is_gone};
use crate::user_error::UserError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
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
    /// Já há um item com este nome no destino.
    Conflict {
        name: String,
        source: Side,
        existing: Side,
        can_replace: bool,
        can_merge: bool,
        multiple: bool,
    },
}

/// Um dos dois itens que disputam o mesmo nome.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Side {
    is_dir: bool,
    size: u64,
    modified: Option<i64>,
}

impl Side {
    fn of(meta: &fs::Metadata) -> Self {
        Self {
            is_dir: meta.is_dir(),
            size: meta.len(),
            modified: Some(meta.mtime()),
        }
    }
}

/// Que itens disputam o nome. Uma resposta para todos vale só para casos do mesmo tipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clash {
    Files,
    Folders,
    Mixed,
}

enum Settled {
    /// Este caminho está livre.
    Free(PathBuf),
    Replace,
    Merge,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Choice {
    Cancel,
    Proceed,
    Retry,
    Skip,
    KeepBoth,
    Replace,
    Merge,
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
    flushing: bool,
    started: Instant,
    last_emit: Instant,
}

impl Tracker<'_> {
    fn new(kind: Kind) -> Self {
        let now = Instant::now();
        Self {
            live: None,
            kind,
            bytes_done: 0,
            bytes_total: 0,
            files_done: 0,
            files_total: 0,
            current_file: String::new(),
            flushing: false,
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
                flushing: self.flushing,
                done,
                cancelled,
            },
        );
    }
}

/// O caminho sem links nas pastas até o item, que pode ele mesmo ser um link.
fn real_place(path: &Path) -> PathBuf {
    let real = path
        .parent()
        .and_then(|parent| fs::canonicalize(parent).ok());
    match (real, path.file_name()) {
        (Some(parent), Some(name)) => parent.join(name),
        _ => path.to_path_buf(),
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

/// Uma origem que só pode sair depois que o disco gravar a cópia.
struct Moved {
    src: PathBuf,
    /// `None` numa pasta mesclada: o que havia nela já saiu, e ela só sai se ficou vazia.
    copied: Option<HashSet<Stamp>>,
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
    /// Onde estão de verdade os itens pedidos.
    sources: HashSet<PathBuf>,
    /// As respostas que valem para todos, por `Clash`.
    decided: [Option<Choice>; 3],
    copy_label: &'a str,
    /// O que já foi copiado para outro disco, na ordem em que deve sair da origem.
    moved: Vec<Moved>,
    /// Uma pasta aberta em cada disco que recebeu alguma cópia de `moved`.
    disks: HashMap<u64, File>,
}

impl<'a> Job<'a> {
    fn new(kind: Kind, cancel: &'a AtomicBool, copy_label: &'a str) -> Self {
        Self {
            kind,
            cancel,
            tracker: Tracker::new(kind),
            ask: None,
            multiple: false,
            skip_failures: false,
            skipped: HashSet::new(),
            sources: HashSet::new(),
            decided: [None; 3],
            copy_label,
            moved: Vec::new(),
            disks: HashMap::new(),
        }
    }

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

    /// Um item mudou de lugar sem ser copiado.
    pub(crate) fn renamed(&mut self, dst: &Path) {
        if let Ok(meta) = fs::symlink_metadata(dst)
            && meta.is_file()
        {
            self.tracker.advance(meta.len());
        }
        self.tracker.file_done();
    }

    /// Um item foi copiado para outro disco; a origem espera por `finish`.
    pub(crate) fn copied(&mut self, src: &Path, copied: HashSet<Stamp>, disk: File) {
        self.moved.push(Moved {
            src: src.to_path_buf(),
            copied: Some(copied),
        });
        let device = disk.metadata().map_or(u64::MAX, |meta| meta.dev());
        // A primeira aberta sabe de todos os erros desde então.
        self.disks.entry(device).or_insert(disk);
    }

    /// Apaga as origens do que foi movido, depois que o disco gravar as cópias. Como no
    /// Dolphin, é uma espera só, no fim, e vale também para o que ficou pronto antes de
    /// uma falha ou de um cancelamento.
    fn finish<T>(
        &mut self,
        mut result: Result<T, String>,
        flush: impl Fn(&File) -> io::Result<()>,
    ) -> Result<T, String> {
        let disks = std::mem::take(&mut self.disks);
        if !disks.is_empty() {
            self.tracker.flushing = true;
            self.tracker.emit(true, false, false);
        }
        let mut flushed = true;
        for disk in disks.values() {
            flushed &= flush(disk).is_ok();
        }
        if !flushed {
            // Tentar de novo não adianta: o disco só avisa do erro uma vez.
            return result.and(Err(UserError::NotFlushed.into()));
        }
        for Moved { src, copied } in std::mem::take(&mut self.moved) {
            // Pode ter saído com a pasta em que estava, também escolhida.
            if is_gone(&src) {
                continue;
            }
            let removed = match copied {
                Some(copied) => remove_moved(&src, &copied, &self.skipped),
                // Com algo ignorado dentro, a pasta de origem continua.
                None if fs::remove_dir(&src).is_ok()
                    || self.skipped.iter().any(|path| path.starts_with(&src)) =>
                {
                    Ok(())
                }
                None => Err(about(&src, UserError::SourceKept.into())),
            };
            if let Err(error) = removed
                && result.is_ok()
                && let Err(error) = self.failed(&src, error)
            {
                result = Err(error);
            }
        }
        result
    }

    /// Confere um item pedido: há o que fazer com ele?
    fn check(&self, src: &Path, dest: &Path) -> Result<bool, String> {
        let meta = fs::symlink_metadata(src).map_err(|e| about(src, io_error(e)))?;
        if src.file_name().is_none() {
            return Err(UserError::InvalidPath.into());
        }
        if self.kind == Kind::Move {
            let parent = src
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok());
            if parent.as_deref() == Some(dest) {
                return Ok(false);
            }
            let inside = || fs::canonicalize(src).is_ok_and(|src| dest.starts_with(src));
            if meta.is_dir() && inside() {
                return Err(UserError::IntoItself.into());
            }
        }
        Ok(true)
    }

    /// O que fazer se já houver algo em `target`. Como no Dolphin, só um arquivo
    /// substitui um arquivo, e uma pasta nunca é apagada: o conteúdo se junta ao dela.
    fn settle(&mut self, src: &Path, target: &Path, nested: bool) -> Result<Settled, String> {
        let Ok(there) = fs::symlink_metadata(target) else {
            return Ok(Settled::Free(target.to_path_buf()));
        };
        let here = fs::symlink_metadata(src).map_err(|e| about(src, io_error(e)))?;
        let parent = target.parent().ok_or(UserError::InvalidPath)?;
        let label = self.copy_label;
        let both = || Settled::Free(unique_dest_path(parent, &name_of(target), label));
        // Copiar na mesma pasta é pedir uma segunda cópia.
        if self.ask.is_none() || real_place(src) == real_place(target) {
            return Ok(both());
        }
        let into_folder = there.is_dir() || fs::metadata(target).is_ok_and(|meta| meta.is_dir());
        let clash = match here.is_dir() {
            true if into_folder => Clash::Folders,
            false if !there.is_dir() => Clash::Files,
            _ => Clash::Mixed,
        };
        // Quem mandou juntar duas pastas já respondeu pelas que há dentro delas. Um link
        // leva a outro lugar, e por ele se pergunta.
        if nested && clash == Clash::Folders && there.is_dir() {
            return Ok(Settled::Merge);
        }
        // Substituir algo que também será copiado perderia a origem.
        let can_replace = clash == Clash::Files && !self.sources.contains(&real_place(target));
        let can_merge = clash == Clash::Folders;
        let allowed = |choice: &Choice| match choice {
            Choice::Replace => can_replace,
            Choice::Merge => can_merge,
            Choice::Skip | Choice::KeepBoth => true,
            _ => false,
        };
        let decided = self.decided[clash as usize].filter(allowed);
        let choice = match decided {
            Some(choice) => choice,
            None => {
                let question = Question::Conflict {
                    name: name_of(target),
                    source: Side::of(&here),
                    existing: Side::of(&there),
                    can_replace,
                    can_merge,
                    multiple: self.multiple || self.tracker.files_total > 1,
                };
                let answer = self.ask(question)?.filter(|answer| allowed(&answer.choice));
                let Some(answer) = answer else {
                    return Err(about(target, UserError::NameTaken.into()));
                };
                if answer.all {
                    self.decided[clash as usize] = Some(answer.choice);
                }
                answer.choice
            }
        };
        Ok(match choice {
            Choice::Replace => Settled::Replace,
            Choice::Merge => Settled::Merge,
            Choice::KeepBoth => both(),
            _ => Settled::Skip,
        })
    }

    /// Leva um item até `target` e diz onde ele ficou; `None` se foi ignorado.
    fn place(
        &mut self,
        src: &Path,
        target: &Path,
        nested: bool,
    ) -> Result<Option<PathBuf>, String> {
        let (target, replace) = match self.settle(src, target, nested)? {
            Settled::Free(free) => (free, false),
            Settled::Replace => (target.to_path_buf(), true),
            Settled::Merge => {
                self.merge(src, target)?;
                return Ok(Some(target.to_path_buf()));
            }
            Settled::Skip => {
                self.skip(src);
                return Ok(None);
            }
        };
        let cancel = self.cancel;
        match self.kind {
            Kind::Copy => copy_item(src, &target, replace, cancel, Some(self)).map(|_| ())?,
            Kind::Move => move_path_with_progress(src, &target, replace, cancel, Some(self))?,
        }
        Ok(Some(target))
    }

    /// Como `place`, mas uma falha só encerra tudo se a pessoa quiser.
    fn deliver(
        &mut self,
        src: &Path,
        target: &Path,
        nested: bool,
    ) -> Result<Option<PathBuf>, String> {
        loop {
            let before = self.tracker.bytes_done;
            match self.place(src, target, nested) {
                Ok(placed) => return Ok(placed),
                Err(error) => {
                    let next = self.failed(src, error)?;
                    self.tracker.bytes_done = before;
                    if next == Next::Skip {
                        return Ok(None);
                    }
                }
            }
        }
    }

    /// Leva o que há em `src` para a pasta `target`, que já existe e mantém o que tem.
    fn merge(&mut self, src: &Path, target: &Path) -> Result<(), String> {
        let failed = |error| about(src, io_error(error));
        let id = |path| fs::metadata(path).map(|meta| (meta.dev(), meta.ino()));
        let into = fs::canonicalize(target).map_err(failed)?;
        if into.starts_with(fs::canonicalize(src).map_err(failed)?)
            || id(src).map_err(failed)? == id(target).map_err(failed)?
        {
            return Err(UserError::IntoItself.into());
        }
        let items: Vec<_> = fs::read_dir(src)
            .and_then(Iterator::collect)
            .map_err(failed)?;
        for item in items {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(UserError::TransferCancelled.into());
            }
            self.deliver(&item.path(), &target.join(item.file_name()), true)?;
        }
        if self.kind == Kind::Move {
            self.moved.push(Moved {
                src: src.to_path_buf(),
                copied: None,
            });
        }
        Ok(())
    }

    fn run(&mut self, sources: Vec<String>, dest: &Path) -> Result<Vec<FileEntry>, String> {
        let real_dest = fs::canonicalize(dest).map_err(io_error)?;
        // Tudo é conferido antes de começar: um pedido errado não fica pela metade.
        let mut items = Vec::with_capacity(sources.len());
        for src in sources.into_iter().map(PathBuf::from) {
            loop {
                match self.check(&src, &real_dest) {
                    Ok(true) => items.push(src),
                    Ok(false) => {}
                    Err(error) => {
                        if self.failed(&src, error)? == Next::Retry {
                            continue;
                        }
                    }
                }
                break;
            }
        }
        self.sources = items.iter().map(|src| real_place(src)).collect();
        // Numa busca dá para escolher uma pasta e algo de dentro dela, que já vai com ela.
        items.retain(|src| {
            let place = real_place(src);
            !place
                .ancestors()
                .skip(1)
                .any(|dir| self.sources.contains(dir))
        });
        let mut total = Size::default();
        let mut needed = 0u64;
        for src in &items {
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
        for src in items {
            let target = dest.join(src.file_name().unwrap_or_default());
            if let Some(placed) = self.deliver(&src, &target, false)? {
                entries.push(entry_from_path(&placed)?);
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

/// Copia ou move `sources` para `dest_dir`. Sem `ask`, a primeira falha encerra tudo, e
/// um nome em uso fica com os dois itens.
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
    let mut job = Job::new(
        kind,
        live.map_or(&never, |live| &live.control.cancel),
        copy_label,
    );
    job.tracker.live = live;
    job.ask = ask.map(|ask| -> Ask<'_> { ask });
    job.multiple = sources.len() > 1;
    let result = job.run(sources, dest);
    let result = job.finish(result, flush_disk);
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

    fn choose(choice: Choice) -> Answer {
        Answer { choice, all: false }
    }

    /// Diz o que há num arquivo; cada um é criado com um conteúdo diferente.
    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// `src/album` e `out/album`, com `same` e `sub/same` nos dois.
    fn two_albums(name: &str) -> TestDir {
        let d = TestDir::new(name);
        for (place, only) in [("src", "new"), ("out", "old")] {
            for file in ["same", "sub/same", only] {
                let path = d.join(place).join("album").join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, place).unwrap();
            }
        }
        d
    }

    fn names(dir: PathBuf) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|item| item.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn merging_keeps_what_was_there_and_asks_about_each_file() {
        for kind in [Kind::Copy, Kind::Move] {
            let d = two_albums("transfer-merge");
            let answers = [Choice::Merge, Choice::Replace, Choice::Replace].map(choose);
            let (result, asked) = answering(kind, &[d.join("src/album")], d.join("out"), &answers);
            assert_eq!(result.unwrap().skipped, 0);
            // A pasta de dentro não é perguntada outra vez.
            let merges = |q: &Question| {
                matches!(
                    q,
                    Question::Conflict {
                        can_merge: true,
                        ..
                    }
                )
            };
            assert_eq!(asked.iter().filter(|q| merges(q)).count(), 1);
            assert_eq!(names(d.join("out/album")), ["new", "old", "same", "sub"]);
            assert_eq!(read(d.join("out/album/same")), "src");
            assert_eq!(read(d.join("out/album/sub/same")), "src");
            assert_eq!(read(d.join("out/album/old")), "out");
            assert_eq!(d.join("src/album").exists(), kind == Kind::Copy);
        }
    }

    #[test]
    fn a_skipped_conflict_changes_neither_side() {
        for kind in [Kind::Copy, Kind::Move] {
            let d = two_albums("transfer-skip-conflict");
            let all = Answer { all: true, ..SKIP };
            let answers = [choose(Choice::Merge), all];
            let (result, asked) = answering(kind, &[d.join("src/album")], d.join("out"), &answers);
            assert_eq!((result.unwrap().skipped, asked.len()), (2, 2));
            assert_eq!(read(d.join("out/album/same")), "out");
            assert_eq!(read(d.join("src/album/same")), "src");
            assert_eq!(read(d.join("src/album/sub/same")), "src");
            assert!(d.join("out/album/new").exists());
            assert_eq!(d.join("src/album/new").exists(), kind == Kind::Copy);
        }
    }

    #[test]
    fn keeping_both_gives_the_new_one_another_name() {
        let d = two_albums("transfer-both");
        let sources = [d.join("src/album"), d.join("src/same")];
        fs::write(d.join("src/same"), "src").unwrap();
        fs::write(d.join("out/same"), "out").unwrap();
        let answers = [choose(Choice::KeepBoth); 2];
        let (result, _) = answering(Kind::Copy, &sources, d.join("out"), &answers);
        assert_eq!(result.unwrap().entries.len(), 2);
        assert_eq!(
            names(d.join("out")),
            ["album", "album (cópia)", "same", "same (cópia)"]
        );
        assert_eq!(read(d.join("out/same")), "out");
    }

    #[test]
    fn what_is_inside_a_chosen_folder_goes_with_it() {
        for kind in [Kind::Copy, Kind::Move] {
            let d = two_albums("transfer-inside");
            let sources = ["src/album/sub/same", "src/album", "src/album/new"];
            let sources = sources.map(|path| d.join(path));
            let answers = [choose(Choice::KeepBoth)];
            let (result, asked) = answering(kind, &sources, d.join("out"), &answers);
            assert_eq!((result.unwrap().entries.len(), asked.len()), (1, 1));
            assert_eq!(names(d.join("out")), ["album", "album (cópia)"]);
            assert_eq!(names(d.join("out/album (cópia)")), ["new", "same", "sub"]);
            assert_eq!(d.join("src/album").exists(), kind == Kind::Copy);
        }
    }

    #[test]
    fn a_folder_and_a_file_never_replace_each_other() {
        let d = TestDir::new("transfer-mixed");
        write(d.join("src/folder/a"), 3);
        write(d.join("src/file"), 3);
        write(d.join("out/folder"), 5);
        write(d.join("out/file/b"), 5);
        // Nem se a resposta pedir.
        for choice in [Choice::Replace, Choice::Merge] {
            let answers = [choose(choice), SKIP, choose(choice), SKIP];
            let sources = [d.join("src/folder"), d.join("src/file")];
            let (result, asked) = answering(Kind::Move, &sources, d.join("out"), &answers);
            assert_eq!(result.unwrap().skipped, 2);
            assert!(asked.iter().step_by(2).all(|q| matches!(
                q,
                Question::Conflict {
                    can_replace: false,
                    can_merge: false,
                    ..
                }
            )));
        }
        assert!(d.join("out/folder").is_file() && d.join("out/file/b").exists());
        assert!(d.join("src/folder/a").exists() && d.join("src/file").exists());
    }

    #[test]
    fn what_is_also_being_copied_is_not_replaced() {
        let d = TestDir::new("transfer-both-sources");
        write(d.join("a/x"), 3);
        write(d.join("out/x"), 5);
        let sources = [d.join("a/x"), d.join("out/x")];
        let answers = [choose(Choice::KeepBoth)];
        let (result, asked) = answering(Kind::Copy, &sources, d.join("out"), &answers);
        // O segundo já está na pasta: ganha uma cópia, sem pergunta.
        assert_eq!((result.unwrap().entries.len(), asked.len()), (2, 1));
        assert!(matches!(
            asked[0],
            Question::Conflict {
                can_replace: false,
                ..
            }
        ));
        assert_eq!(fs::metadata(d.join("out/x")).unwrap().len(), 5);
    }

    #[test]
    fn a_replacement_that_fails_keeps_the_old_file() {
        let d = TestDir::new("transfer-replace-fails");
        write(d.join("src/x"), 3);
        write(d.join("out/x"), 5);
        chmod(&d.join("src/x"), 0);
        let answers = [choose(Choice::Replace), choose(Choice::Cancel)];
        let (result, _) = answering(Kind::Copy, &[d.join("src/x")], d.join("out"), &answers);
        assert_eq!(result.unwrap_err(), "error:transferCancelled");
        assert_eq!(names(d.join("out")), ["x"]);
        assert_eq!(fs::metadata(d.join("out/x")).unwrap().len(), 5);
    }

    #[test]
    fn replacing_a_link_leaves_what_it_points_to() {
        let d = TestDir::new("transfer-links");
        write(d.join("src/x"), 3);
        write(d.join("real"), 5);
        fs::create_dir(d.join("out")).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("out/x")).unwrap();
        let answers = [choose(Choice::Replace)];
        let (result, _) = answering(Kind::Copy, &[d.join("src/x")], d.join("out"), &answers);
        result.unwrap();
        assert_eq!(fs::metadata(d.join("real")).unwrap().len(), 5);
        assert!(!fs::symlink_metadata(d.join("out/x")).unwrap().is_symlink());

        // Dois nomes do mesmo arquivo: mover um sobre o outro deixa um só.
        fs::hard_link(d.join("src/x"), d.join("twin")).unwrap();
        fs::remove_file(d.join("out/x")).unwrap();
        fs::rename(d.join("twin"), d.join("out/x")).unwrap();
        let (result, _) = answering(Kind::Move, &[d.join("src/x")], d.join("out"), &answers);
        result.unwrap();
        assert!(!d.join("src/x").exists() && d.join("out/x").exists());
    }

    #[test]
    fn a_folder_is_not_merged_into_itself() {
        let d = TestDir::new("transfer-merge-self");
        write(d.join("x/a"), 3);
        std::os::unix::fs::symlink(d.join("x"), d.join("link")).unwrap();
        fs::create_dir(d.join("out")).unwrap();
        std::os::unix::fs::symlink(d.join("x"), d.join("out/x")).unwrap();
        let answers = [choose(Choice::Merge), choose(Choice::Cancel)];
        let (_, asked) = answering(Kind::Move, &[d.join("x")], d.join("out"), &answers);
        assert_eq!(asked.len(), 2);
        assert!(matches!(&asked[1], Question::Failed { error, .. } if error == "error:intoItself"));
        assert!(d.join("x/a").exists());
    }

    /// Uma pasta num disco diferente do de `TestDir`; `None` se este computador não tem.
    fn other_disk(name: &str) -> Option<TestDir> {
        let here = fs::metadata(std::env::temp_dir()).unwrap().dev();
        let shm = Path::new("/dev/shm");
        fs::metadata(shm)
            .is_ok_and(|meta| meta.dev() != here)
            .then(|| TestDir::inside(shm, name))
    }

    #[test]
    fn the_original_stays_until_the_disk_has_the_copy() {
        for flushes in [true, false] {
            let d = two_albums("transfer-flush");
            let Some(out) = other_disk("transfer-flush-out") else {
                return;
            };
            write(d.join("one"), 3);
            write(out.join("album/old"), 3);
            let cancel = AtomicBool::new(false);
            let mut ask = |_| choose(Choice::Merge);
            let mut job = Job::new(Kind::Move, &cancel, "cópia");
            job.ask = Some(&mut ask);
            let sources = vec![text(d.join("one")), text(d.join("src/album"))];
            let result = job.run(sources, &out);
            assert!(out.join("one").exists() && out.join("album/sub/same").exists());
            assert!(d.join("one").exists() && d.join("src/album/sub/same").exists());

            let result = job.finish(result, |_| {
                assert!(d.join("one").exists());
                flushes.then_some(()).ok_or(io::ErrorKind::Other.into())
            });
            assert_eq!(d.join("one").exists(), !flushes);
            assert_eq!(d.join("src/album").exists(), !flushes);
            let error = result.map(|entries| entries.len());
            assert_eq!(
                error,
                if flushes {
                    Ok(2)
                } else {
                    Err("error:notFlushed".into())
                }
            );
        }
    }

    #[test]
    fn what_was_moved_before_cancelling_leaves_the_source() {
        let d = TestDir::new("transfer-flush-cancel");
        let Some(out) = other_disk("transfer-flush-cancel-out") else {
            return;
        };
        write(d.join("a"), 3);
        write(d.join("b"), 3);
        write(d.join("c"), 3);
        write(out.join("b"), 5);
        let sources = ["a", "b", "c"].map(|name| d.join(name));
        let answers = [choose(Choice::Cancel)];
        let (result, _) = answering(Kind::Move, &sources, out.to_path_buf(), &answers);
        assert_eq!(result.unwrap_err(), "error:transferCancelled");
        assert_eq!(names(d.to_path_buf()), ["b", "c"]);
        assert_eq!(names(out.to_path_buf()), ["a", "b"]);
    }

    #[test]
    fn a_skipped_file_stays_when_its_folder_goes_to_another_disk() {
        let d = partly_unreadable("transfer-flush-skip");
        let Some(out) = other_disk("transfer-flush-skip-out") else {
            return;
        };
        // Também um item que já vai com a pasta dele.
        let sources = [d.join("src"), d.join("src/a")];
        let (result, asked) = answering(Kind::Move, &sources, out.to_path_buf(), &[SKIP; 2]);
        assert_eq!((result.unwrap().skipped, asked.len()), (2, 2));
        assert_eq!(names(d.join("src")), ["locked", "sub"]);
        assert_eq!(names(d.join("src/sub")), ["locked"]);
        assert_eq!(names(out.join("src")), ["a", "sub"]);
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
            let mut job = Job::new(Kind::Copy, &cancel, "cópia");
            job.ask = Some(&mut ask);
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
