//! Os discos montados, onde pode haver uma Lixeira.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Sistemas do kernel e do ambiente, onde ninguém guarda arquivos.
const VIRTUAL: &[&str] = &[
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fuse.gvfsd-fuse",
    "fuse.portal",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "nsfs",
    "proc",
    "pstore",
    "ramfs",
    "rpc_pipefs",
    "securityfs",
    "selinuxfs",
    "squashfs",
    "sysfs",
    "tracefs",
];

/// Um servidor que sumiu pode prender para sempre quem pergunta por um arquivo.
const REMOTE: &[&str] = &["9p", "afs", "ceph", "cifs", "ncpfs", "nfs", "nfs4", "smb3"];
const QUICK: Duration = Duration::from_millis(800);
/// Por um disco que já respondeu vale esperar mais, mas não tanto que a tela pareça presa.
const KNOWN: Duration = Duration::from_secs(3);
/// Um disco que dormia, ou uma rede ruim, pode levar alguns segundos.
const SLOW: Duration = Duration::from_secs(10);

/// Os caminhos do mountinfo trazem espaços e afins como `\040`.
fn unescape(field: &[u8]) -> PathBuf {
    let mut out = Vec::with_capacity(field.len());
    let mut rest = field;
    while let [byte, tail @ ..] = rest {
        if let [
            b'\\',
            a @ b'0'..=b'3',
            b @ b'0'..=b'7',
            c @ b'0'..=b'7',
            tail @ ..,
        ] = rest
        {
            out.push((a - b'0') * 64 + (b - b'0') * 8 + (c - b'0'));
            rest = tail;
        } else {
            out.push(*byte);
            rest = tail;
        }
    }
    OsString::from_vec(out).into()
}

/// Cada ponto de montagem de `/proc/self/mountinfo` com o seu sistema de arquivos.
fn parse(mountinfo: &[u8]) -> Vec<(PathBuf, String)> {
    let mount = |line: &[u8]| {
        let mut fields = line.split(|b| *b == b' ');
        let point = unescape(fields.nth(4)?);
        // Os campos opcionais acabam num "-", e o tipo vem logo depois.
        let kind = fields.skip_while(|field| *field != b"-").nth(1)?;
        Some((point, String::from_utf8_lossy(kind).to_string()))
    };
    mountinfo.split(|b| *b == b'\n').filter_map(mount).collect()
}

/// Uma pergunta em andamento a um disco, e o que ele respondeu.
struct Question<A> {
    answer: Mutex<Option<A>>,
    answered: Condvar,
}

impl<A: Clone> Question<A> {
    /// A resposta, ou `None` se não veio até `deadline`.
    fn wait(&self, deadline: Instant) -> Option<A> {
        let left = deadline.saturating_duration_since(Instant::now());
        let answer = lock(&self.answer);
        let waited = self
            .answered
            .wait_timeout_while(answer, left, |answer| answer.is_none());
        waited.unwrap_or_else(PoisonError::into_inner).0.clone()
    }
}

/// Os discos de rede. A pergunta faz numa thread à parte tudo o que lê o disco, e só o
/// que ela traz é usado: conferir antes e ler depois não basta, pois o sistema pode
/// responder de memória por um servidor que já sumiu.
pub(crate) struct Network<A> {
    /// Um servidor mudo prende quem pergunta: há no máximo uma pergunta por disco.
    asking: Mutex<HashMap<PathBuf, Arc<Question<A>>>>,
    /// Os que responderam da última vez.
    awake: Mutex<HashSet<PathBuf>>,
    /// O que `wait_missing` trouxe, para a lista refeita em seguida não perguntar de novo.
    fresh: Mutex<HashMap<PathBuf, (Instant, A)>>,
}

impl<A> Default for Network<A> {
    fn default() -> Self {
        Self {
            asking: Mutex::default(),
            awake: Mutex::default(),
            fresh: Mutex::default(),
        }
    }
}

/// O que se soube ao esperar os discos que faltavam na lista.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitedDisks {
    /// Algum respondeu: a lista precisa ser refeita.
    pub arrived: bool,
    /// Os nomes dos que continuam sem responder.
    pub silent: Vec<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn answered<A>(points: Vec<PathBuf>, answers: Vec<Option<A>>) -> Vec<(PathBuf, A)> {
    let pairs = points.into_iter().zip(answers);
    pairs
        .filter_map(|(point, answer)| Some((point, answer?)))
        .collect()
}

impl<A: Clone + Send + 'static> Network<A> {
    fn ask(self: &Arc<Self>, point: &Path, look: fn(&Path) -> A) -> Arc<Question<A>> {
        let mut asking = lock(&self.asking);
        if let Some(question) = asking.get(point) {
            return question.clone();
        }
        let question = Arc::new(Question {
            answer: Mutex::new(None),
            answered: Condvar::new(),
        });
        asking.insert(point.to_path_buf(), question.clone());
        let (network, asked, point) = (self.clone(), question.clone(), point.to_path_buf());
        std::thread::spawn(move || {
            let answer = look(&point);
            // Sai da lista antes de responder: quem ouvir já pode perguntar de novo.
            lock(&network.asking).remove(&point);
            *lock(&asked.answer) = Some(answer);
            asked.answered.notify_all();
        });
        question
    }

    /// Pergunta a todos ao mesmo tempo e devolve a resposta de cada um.
    fn ask_all(
        self: &Arc<Self>,
        points: &[PathBuf],
        patience: impl Fn(bool) -> Duration,
        look: fn(&Path) -> A,
    ) -> Vec<Option<A>> {
        let start = Instant::now();
        let asked: Vec<_> = points
            .iter()
            .map(|point| {
                let deadline = start + patience(lock(&self.awake).contains(point));
                (point, self.ask(point, look), deadline)
            })
            .collect();
        asked
            .into_iter()
            .map(|(point, question, deadline)| {
                let answer = question.wait(deadline);
                if answer.is_some() {
                    lock(&self.awake).insert(point.clone());
                } else {
                    lock(&self.awake).remove(point);
                }
                answer
            })
            .collect()
    }

    /// As respostas para a lista, que não pode demorar.
    pub(crate) fn ready(
        self: &Arc<Self>,
        points: &[PathBuf],
        look: fn(&Path) -> A,
    ) -> Vec<(PathBuf, A)> {
        let fresh = std::mem::take(&mut *lock(&self.fresh));
        let (mut ready, mut unknown) = (Vec::new(), Vec::new());
        for point in points {
            match fresh.get(point) {
                Some((when, answer)) if when.elapsed() < KNOWN => {
                    ready.push((point.clone(), answer.clone()));
                }
                _ => unknown.push(point.clone()),
            }
        }
        let patience = |awake| if awake { KNOWN } else { QUICK };
        let answers = self.ask_all(&unknown, patience, look);
        ready.extend(answered(unknown, answers));
        ready
    }

    /// As respostas para agir num item que está à vista: o disco dele respondeu há pouco.
    pub(crate) fn patient(
        self: &Arc<Self>,
        points: &[PathBuf],
        look: fn(&Path) -> A,
    ) -> Vec<(PathBuf, A)> {
        let patience = |awake| if awake { SLOW } else { QUICK };
        let answers = self.ask_all(points, patience, look);
        answered(points.to_vec(), answers)
    }

    /// As respostas que vêm em alguns segundos, e os que não respondem.
    pub(crate) fn sort_out(
        self: &Arc<Self>,
        points: &[PathBuf],
        look: fn(&Path) -> A,
    ) -> (Vec<A>, Vec<PathBuf>) {
        let (mut ready, mut silent) = (Vec::new(), Vec::new());
        let answers = self.ask_all(points, |_| KNOWN, look);
        for (point, answer) in points.iter().zip(answers) {
            match answer {
                Some(answer) => ready.push(answer),
                None => silent.push(point.clone()),
            }
        }
        (ready, silent)
    }

    /// Dá mais tempo aos que ficaram de fora de `ready`.
    pub(crate) fn wait_missing(
        self: &Arc<Self>,
        points: &[PathBuf],
        look: fn(&Path) -> A,
    ) -> WaitedDisks {
        let missing: Vec<PathBuf> = {
            let awake = lock(&self.awake);
            let missing = points.iter().filter(|point| !awake.contains(*point));
            missing.cloned().collect()
        };
        let mut waited = WaitedDisks::default();
        let answers = self.ask_all(&missing, |_| SLOW, look);
        for (point, answer) in missing.iter().zip(answers) {
            if let Some(answer) = answer {
                waited.arrived = true;
                lock(&self.fresh).insert(point.clone(), (Instant::now(), answer));
            } else {
                let name = point.file_name().unwrap_or(point.as_os_str());
                waited.silent.push(name.to_string_lossy().to_string());
            }
        }
        waited
    }
}

/// Os pontos de montagem de discos, separados pelo risco de não responderem.
#[derive(Default)]
pub(crate) struct Mounted {
    pub(crate) local: Vec<PathBuf>,
    pub(crate) remote: Vec<PathBuf>,
}

/// Lido a cada vez, para notar um pendrive novo.
pub(crate) fn mounted() -> Mounted {
    let mut mounted = Mounted::default();
    let mountinfo = fs::read("/proc/self/mountinfo").unwrap_or_default();
    for (point, kind) in parse(&mountinfo) {
        // No Flatpak, /run/host repete as pastas do sistema.
        if VIRTUAL.contains(&kind.as_str()) || point.starts_with("/run/host") {
            continue;
        }
        if REMOTE.contains(&kind.as_str()) || kind.starts_with("fuse.") {
            mounted.remote.push(point);
        } else {
            mounted.local.push(point);
        }
    }
    mounted
}

#[cfg(test)]
mod tests {
    use super::{Network, Path, PathBuf, parse, unescape};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[test]
    fn mount_points_are_read_with_their_odd_characters() {
        let text = b"36 35 98:0 / / rw,noatime shared:1 - btrfs /dev/sda1 rw\n\
            40 36 8:17 / /run/media/me/My\\040Disk\\134x rw master:1 shared:2 - ntfs3 /dev/sdb1 rw\n\
            41 36 0:5 / /proc rw - proc proc rw\n\
            incompleta\n";
        let found = parse(text);
        let kinds: Vec<_> = found.iter().map(|(_, kind)| kind.as_str()).collect();
        assert_eq!(kinds, ["btrfs", "ntfs3", "proc"]);
        assert_eq!(found[1].0, Path::new("/run/media/me/My Disk\\x"));
        assert_eq!(unescape(b"/a\\04"), Path::new("/a\\04"));
    }

    #[test]
    fn a_silent_server_neither_holds_the_list_nor_is_forgotten() {
        static SERVER: Mutex<()> = Mutex::new(());
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        fn look(point: &Path) -> String {
            if point.ends_with("nas") {
                ASKED.fetch_add(1, Ordering::SeqCst);
                drop(SERVER.lock());
            }
            format!("files of {}", point.display())
        }
        let network = Arc::new(Network::default());
        let points = ["/net/fast", "/net/nas"].map(PathBuf::from);
        let ready = || -> Vec<String> {
            let ready = network.ready(&points, look);
            ready.into_iter().map(|(_, files)| files).collect()
        };

        // O servidor não responde: a lista sai logo, com o que há.
        let stuck = SERVER.lock().unwrap();
        let start = Instant::now();
        assert_eq!(ready(), ["files of /net/fast"]);
        assert_eq!(ready(), ["files of /net/fast"]);
        assert!(start.elapsed() < Duration::from_secs(5));
        // E não se acumulam perguntas presas.
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);

        // Volta a responder: quem esperava fica sabendo, e a lista seguinte o inclui.
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| network.wait_missing(&points, look));
            std::thread::sleep(Duration::from_millis(50));
            drop(stuck);
            let waited = waiting.join().unwrap();
            assert!(waited.arrived && waited.silent.is_empty(), "{waited:?}");
        });
        // Com o que ela trouxe, sem perguntar outra vez.
        let asked = ASKED.load(Ordering::SeqCst);
        assert_eq!(ready().len(), 2);
        assert_eq!(ASKED.load(Ordering::SeqCst), asked);
        assert_eq!(ready(), ["files of /net/fast", "files of /net/nas"]);
        // Ninguém mais falta.
        let nothing = network.wait_missing(&points, look);
        assert!(!nothing.arrived && nothing.silent.is_empty());

        // Um disco lento que já respondeu ganha mais tempo.
        let slow = SERVER.lock().unwrap();
        std::thread::scope(|scope| {
            let listing = scope.spawn(ready);
            std::thread::sleep(Duration::from_millis(1200));
            drop(slow);
            assert_eq!(listing.join().unwrap().len(), 2);
        });

        // Se ele some de vez, a lista não o espera muito, e agir nele também o diz.
        let gone = SERVER.lock().unwrap();
        let start = Instant::now();
        assert_eq!(ready(), ["files of /net/fast"]);
        assert!(start.elapsed() < Duration::from_secs(5));
        assert_eq!(network.patient(&points, look).len(), 1);
        let (awake, silent) = network.sort_out(&points, look);
        assert_eq!(awake, ["files of /net/fast"]);
        assert_eq!(silent, points[1..]);
        drop(gone);
    }
}
