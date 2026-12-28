use super::caches::cache_parts;
use super::measure::measure_dir;
use super::root::{Job, root_outcome, root_script};
use super::*;
use crate::safe_fs::delete::{ReadOnly, remove};
use crate::safe_fs::trash::on_disk;
use crate::test_dir::{TestDir, chmod, write};
use crate::user_error::UserError;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, symlink};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

fn dirs(root: &Path) -> Dirs {
    Dirs {
        home: root.join("home"),
        cache: root.join("home/.cache"),
        data: root.join("home/.local/share"),
        config: root.join("home/.config/cascade-files"),
        var_app: root.join("home/.var/app"),
        tmp: root.join("tmp"),
        // Nunca os discos de quem roda os testes: eles apagam de verdade.
        elsewhere: Vec::new(),
        silent: Vec::new(),
        system: root.join("system"),
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| id.to_string()).collect()
}

fn kinds(issues: &[FsIssue]) -> Vec<IssueKind> {
    issues.iter().map(|issue| issue.kind).collect()
}

fn scan(category: Category, at: &Dirs) -> CleanerCategory {
    scan_category(category, at).unwrap()
}

/// O pedido que a tela faria com tudo o que a análise mostrou.
fn all_seen(at: &Dirs) -> HashMap<String, Vec<String>> {
    let scanned = Category::ALL
        .into_iter()
        .filter_map(|c| scan_category(c, at));
    scanned
        .map(|category| {
            let parts = category.parts.into_iter().map(|part| part.id);
            (category.id, parts.collect())
        })
        .collect()
}

fn clean_without_password(
    at: &Dirs,
    categories: &[&str],
    parts: &HashMap<String, Vec<String>>,
) -> CleanerResult {
    clean(at, &ids(categories), parts, |_| {
        panic!("não era para pedir a senha")
    })
}

fn later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(48 * 3600)
}

// ---------- caches ----------

#[test]
fn removes_only_the_selected_parts() {
    let d = TestDir::new("parts");
    let at = dirs(&d);
    write(at.cache.join("keep/a.bin"), 64);
    write(at.cache.join("drop/b.bin"), 128);
    write(at.cache.join("fontconfig/c.bin"), 16);

    let user = Category::UserCache;
    let names: Vec<String> = scan(user, &at).parts.into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["drop", "keep"]);

    // Os nomes que não são partes são ignorados; "gone" já não existe.
    let selected = ids(&["drop", "fontconfig", "../app", "gone"]);
    let done = clean_cache_parts(user, &at, &selected);
    assert_eq!((done.freed, done.issues), (128, Vec::new()));
    assert!(!at.cache.join("drop").exists());
    assert!(at.cache.join("keep/a.bin").exists());
    assert!(at.cache.join("fontconfig/c.bin").exists());

    let done = clean_cache_parts(user, &at, &[]);
    assert_eq!(kinds(&done.issues), [IssueKind::NoSelection]);
}

#[test]
fn what_appeared_after_the_scan_is_not_deleted() {
    let d = TestDir::new("born");
    let at = dirs(&d);
    write(at.cache.join("old/a"), 5);
    write(at.data.join("Trash/files/old"), 20);
    write(at.data.join("Trash/info/old.trashinfo"), 1);
    let seen = all_seen(&at);
    write(at.cache.join("new/b"), 5);
    write(at.data.join("Trash/files/new"), 20);
    write(at.data.join("Trash/info/new.trashinfo"), 1);

    let result = clean_without_password(&at, &["user_cache", "trash"], &seen);
    assert_eq!((result.freed_bytes, result.errors), (26, Vec::new()));
    assert!(at.cache.join("new/b").exists() && !at.cache.join("old").exists());
    assert!(!at.data.join("Trash/files/old").exists());
    assert!(!at.data.join("Trash/info/old.trashinfo").exists());
    assert!(at.data.join("Trash/files/new").exists());
    assert!(at.data.join("Trash/info/new.trashinfo").exists());

    // Sem dizer o que foi visto, nada da Lixeira sai.
    let result = clean_without_password(&at, &["trash"], &HashMap::new());
    assert_eq!(kinds(&result.errors), [IssueKind::NoSelection]);
    assert!(at.data.join("Trash/files/new").exists());
}

#[test]
fn a_link_at_any_level_never_reaches_personal_files() {
    for level in [
        "home/.cache",
        "home/.var",
        "home/.var/app",
        "home/.var/app/x",
        "home/.var/app/x/cache",
        "home/.cache/thumbnails",
        "home/.cache/cascade-files",
        "home/.cache/app",
        "home/.cache/app/in",
        "home/.local/share/Trash",
        "home/.local/share/Trash/files",
        "home/.local/share/Trash/info",
        "home/.local/share/Trash/files/item",
    ] {
        let d = TestDir::new("levels");
        let at = dirs(&d);
        let documents = d.join("home/Documentos");
        // A pasta pessoal imita as estruturas que a limpeza procura.
        for file in [
            "thesis.txt",
            "app/thesis.txt",
            "app/x/cache/thesis.txt",
            "x/cache/thesis.txt",
            "cache/thesis.txt",
            "files/thesis.txt",
            "info/thesis.trashinfo",
            "thumbnails/t.png",
            "previews/p.png",
            "in/t",
        ] {
            write(documents.join(file), 7);
        }
        let count = || measure_dir(&documents, &mut Vec::new()).size();
        let before = count();
        let link = d.join(level);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        fs::create_dir_all(&at.tmp).unwrap();
        symlink(&documents, &link).unwrap();
        let guesses = ids(&[
            "x",
            "app",
            "in",
            "thumbnails",
            "cascade-files",
            "files",
            "cache",
        ]);
        let mut parts = all_seen(&at);
        for seen in parts.values_mut() {
            seen.extend(guesses.clone());
        }
        let wanted = [
            "trash",
            "thumbnails",
            "user_cache",
            "flatpak_cache",
            "user_tmp",
        ];
        clean_without_password(&at, &wanted, &parts);
        assert_eq!(count(), before, "arquivos perdidos com o link em {level}");
    }
}

#[test]
fn a_part_swapped_for_a_link_after_the_scan_protects_the_target() {
    let d = TestDir::new("swap");
    let at = dirs(&d);
    write(d.join("documents/thesis"), 9);
    write(at.cache.join("app/a"), 5);
    write(at.cache.join("thumbnails/b"), 5);
    let seen = all_seen(&at);
    for name in ["app", "thumbnails"] {
        fs::remove_dir_all(at.cache.join(name)).unwrap();
        symlink(d.join("documents"), at.cache.join(name)).unwrap();
    }
    let result = clean_without_password(&at, &["user_cache", "thumbnails"], &seen);
    assert_eq!(result.freed_bytes, 0);
    assert_eq!(kinds(&result.notices), [IssueKind::Symlink]);
    assert_eq!(result.errors, []);
    assert!(d.join("documents/thesis").exists());
}

#[test]
fn linked_caches_are_shown_locked() {
    let d = TestDir::new("symlink");
    let at = dirs(&d);
    let documents = d.join("documents");
    write(documents.join("cache/thesis.txt"), 10);
    fs::create_dir_all(at.var_app.join("evil")).unwrap();
    fs::create_dir_all(&at.cache).unwrap();
    // Link no cache/ e link na própria pasta do app.
    symlink(&documents, at.var_app.join("evil/cache")).unwrap();
    symlink(&documents, at.var_app.join("linked")).unwrap();
    symlink(&documents, at.cache.join("thumbnails")).unwrap();
    for (category, id) in [
        (Category::Flatpak, "evil"),
        (Category::Flatpak, "linked"),
        (Category::Thumbnails, "thumbnails"),
    ] {
        let scanned = scan(category, &at);
        assert!(scanned.parts.iter().any(|p| p.id == id && p.locked), "{id}");
        let done = clean_cache_parts(category, &at, &ids(&[id]));
        assert_eq!(
            (done.freed, kinds(&done.issues)),
            (0, vec![IssueKind::Symlink])
        );
    }
    // Em ~/.cache o próprio link sai, então ele não fica travado.
    symlink(&documents, at.cache.join("app")).unwrap();
    assert!(!scan(Category::UserCache, &at).parts[0].locked);
}

#[test]
fn a_cache_folder_linked_to_personal_files_is_left_alone() {
    let d = TestDir::new("cache-link");
    let mut at = dirs(&d);
    write(at.home.join("documents/thesis/a.txt"), 4);
    // Para uma pasta pessoal, e para o próprio HOME com um nome de cache.
    symlink(at.home.join("documents"), &at.cache).unwrap();
    symlink(&at.home, d.join("home-cache")).unwrap();
    for linked in [at.cache.clone(), d.join("home-cache")] {
        at.cache = linked;
        for category in [Category::UserCache, Category::Thumbnails] {
            let (found, errors) = cache_parts(category, &at);
            assert!(found.is_empty());
            assert_eq!(kinds(&errors), [IssueKind::Symlink]);
        }
    }
    // Levado para outro disco com um nome de cache, continua valendo.
    write(d.join("disk/cache/app/a"), 4);
    at.cache = d.join("moved");
    symlink(d.join("disk/cache"), &at.cache).unwrap();
    assert_eq!(cache_parts(Category::UserCache, &at).0.len(), 1);
}

#[test]
fn a_flatpak_folder_linked_to_personal_files_is_left_alone() {
    let d = TestDir::new("var-app-link");
    let at = dirs(&d);
    let thesis = d.join("documents/project/cache/thesis.txt");
    write(&thesis, 9);
    fs::create_dir_all(at.var_app.parent().unwrap()).unwrap();
    symlink(d.join("documents"), &at.var_app).unwrap();
    let flatpak = Category::Flatpak;
    let scanned = scan(flatpak, &at);
    assert!(scanned.parts.is_empty());
    assert_eq!(kinds(&scanned.errors), [IssueKind::Symlink]);
    assert_eq!(clean_cache_parts(flatpak, &at, &ids(&["project"])).freed, 0);
    assert!(thesis.exists());

    // Levada inteira para outro disco, continua valendo.
    fs::remove_file(&at.var_app).unwrap();
    write(d.join("disk/.var/app/org.x/cache/a"), 4);
    symlink(d.join("disk/.var/app"), &at.var_app).unwrap();
    assert_eq!(clean_cache_parts(flatpak, &at, &ids(&["org.x"])).freed, 4);
}

#[test]
fn empty_entries_odd_names_and_stray_files() {
    let d = TestDir::new("odd");
    let at = dirs(&d);
    let user = Category::UserCache;
    fs::create_dir_all(at.cache.join("empty")).unwrap();
    let first = at.cache.join(OsStr::from_bytes(b"a\xff"));
    let second = at.cache.join(OsStr::from_bytes(b"a\xfe"));
    write(first.join("x"), 1);
    write(second.join("x"), 2);

    let parts = scan(user, &at).parts;
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].name, parts[1].name);
    assert_ne!(parts[0].id, parts[1].id);
    let selected = [parts[0].id.clone(), "empty".to_string()];
    assert_eq!(clean_cache_parts(user, &at, &selected).issues, []);
    assert!(!second.exists() && !at.cache.join("empty").exists());
    assert!(first.exists());

    // Um arquivo solto em ~/.var/app não é um app nem um erro.
    write(at.var_app.join("notes.txt"), 1);
    let (found, errors) = cache_parts(Category::Flatpak, &at);
    assert!(found.is_empty() && errors.is_empty());
}

#[test]
fn unreadable_content_is_reported_by_the_scan() {
    let d = TestDir::new("unreadable");
    let at = dirs(&d);
    write(at.cache.join("secret/a.bin"), 8);
    chmod(&at.cache.join("secret"), 0o000);
    let scanned = scan(Category::UserCache, &at);
    assert_eq!(kinds(&scanned.parts[0].errors), [IssueKind::Permission]);

    for (category, dir) in [
        (Category::Logs, "var/log/journal/machine"),
        (Category::Dnf, "var/cache/dnf/fedora"),
    ] {
        write(at.system.join(dir).join("x"), 8);
        chmod(&at.system.join(dir), 0o000);
        assert_eq!(kinds(&scan(category, &at).errors), [IssueKind::NeedsRoot]);
    }
}

// ---------- o que se promete e o que se libera ----------

#[test]
fn the_scan_promises_what_is_freed() {
    let d = TestDir::new("promise");
    let at = dirs(&d);
    let mut seed = 12345u64;
    let mut random = |limit: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % limit
    };
    for round in 0..20 {
        let _ = fs::remove_dir_all(&*d);
        write(d.join("outside"), 5000);
        let mut made = vec![d.join("outside")];
        for i in 0..60 {
            // Hardlinks dentro de uma parte, entre partes e para fora do cache.
            let path = at.cache.join(format!("p{}/d{}/f{i}", random(3), random(4)));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            match random(6) {
                0 => fs::hard_link(&made[random(made.len() as u64) as usize], &path).unwrap(),
                1 => symlink(d.join("outside"), &path).unwrap(),
                2 => fs::File::create(&path).unwrap().set_len(1 << 25).unwrap(),
                _ => {
                    write(&path, random(20000) as usize);
                    made.push(path);
                }
            }
        }
        let scanned = scan(Category::UserCache, &at);
        let result = clean_without_password(&at, &["user_cache"], &all_seen(&at));
        assert_eq!(scanned.bytes, result.freed_bytes, "rodada {round}");
        assert_eq!(result.errors, []);
        assert_eq!(fs::metadata(d.join("outside")).unwrap().len(), 5000);
    }
}

#[test]
fn content_shared_by_two_caches_counts_only_when_both_go() {
    let d = TestDir::new("shared");
    let at = dirs(&d);
    write(at.cache.join("a/x"), 100_000);
    fs::create_dir_all(at.cache.join("b")).unwrap();
    fs::hard_link(at.cache.join("a/x"), at.cache.join("b/x")).unwrap();
    let scanned = scan(Category::UserCache, &at);
    let alone: Vec<u64> = scanned.parts.iter().map(|part| part.bytes).collect();
    assert_eq!((scanned.bytes, alone), (100_000, vec![0, 0]));
}

#[test]
fn a_single_part_promises_what_it_frees() {
    let d = TestDir::new("part-promise");
    write(d.join("outside"), 4096);
    write(d.join("top/own"), 8);
    write(d.join("top/twice"), 16);
    fs::hard_link(d.join("outside"), d.join("top/shared")).unwrap();
    fs::hard_link(d.join("top/twice"), d.join("top/again")).unwrap();
    let sparse = fs::File::create(d.join("top/sparse")).unwrap();
    sparse.set_len(1 << 30).unwrap();

    let mut errors = Vec::new();
    let size = measure_dir(&d.join("top"), &mut errors).size();
    assert_eq!(
        (size, errors),
        (
            Size {
                bytes: 24,
                items: 5
            },
            Vec::new()
        )
    );
    assert_eq!(remove(&d.join("top"), ReadOnly::Keep).freed, 24);
}

#[test]
fn the_trash_counts_items_and_promises_what_it_frees() {
    let d = TestDir::new("trash-scan");
    let at = dirs(&d);
    let trash = at.data.join("Trash");
    write(trash.join("files/b"), 20);
    write(trash.join("files/folder/one"), 4);
    write(trash.join("files/folder/two"), 4);
    write(trash.join("info/b.trashinfo"), 2);
    let scanned = scan(Category::Trash, &at);
    assert_eq!((scanned.item_count, scanned.bytes), (2, 30));
    assert!(!scanned.by_parts);
    let result = clean_without_password(&at, &["trash"], &all_seen(&at));
    assert_eq!((result.freed_bytes, result.errors), (30, Vec::new()));
    assert_eq!(result.cleaned_ids, ["trash"]);

    // Com files/ sendo um link nada sai, então nada é prometido.
    fs::remove_dir(trash.join("files")).unwrap();
    symlink(d.join("elsewhere"), trash.join("files")).unwrap();
    let scanned = scan(Category::Trash, &at);
    assert_eq!((scanned.item_count, scanned.bytes), (0, 0));
    assert_eq!(kinds(&scanned.errors), [IssueKind::LinkedTrash]);
    let result = clean_without_password(&at, &["trash"], &HashMap::new());
    assert_eq!(kinds(&result.notices), [IssueKind::LinkedTrash]);
    assert!(result.errors.is_empty() && result.cleaned_ids.is_empty());
}

#[test]
fn package_caches_count_only_packages() {
    let d = TestDir::new("packages");
    let at = dirs(&d);
    let system = |path: &str| at.system.join(path);
    assert!(scan_category(Category::Apt, &at).is_none());
    write(system("var/cache/apt/archives/a.deb"), 10);
    write(system("var/cache/apt/archives/lock"), 3);
    write(system("var/cache/apt/archives/partial/b.deb"), 5);
    write(system("var/cache/pacman/pkg/a.pkg.tar.zst"), 10);
    write(system("var/cache/libdnf5/fedora/packages/a.rpm"), 10);
    write(system("var/cache/libdnf5/fedora/repodata/primary.xml"), 500);
    for category in [Category::Apt, Category::Pacman, Category::Dnf] {
        let scanned = scan(category, &at);
        assert_eq!((scanned.bytes, scanned.item_count), (10, 1), "{category:?}");
        assert!(!scanned.default_selected);
    }
    // O sistema guarda parte destes, então o tamanho é um máximo.
    let bounded = Category::ALL.into_iter().filter(|c| c.upper_bound());
    let expected = [Category::Pacman, Category::Dnf, Category::Logs];
    assert_eq!(bounded.collect::<Vec<_>>(), expected);
}

// ---------- /tmp ----------

fn old_names(dir: &Path, uid: u32, now: SystemTime) -> Vec<String> {
    let (files, _) = old_user_tmp_files(dir, uid, now);
    let mut names: Vec<String> = files
        .iter()
        .map(|(path, _)| path.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// Um programa Python com o arquivo aberto, até a entrada dele ser fechada.
fn holder(before: &str, file: &Path) -> Child {
    let code = format!(
        "import sys,ctypes\n{before}\nf=open(sys.argv[1])\nprint('ok',flush=True)\nsys.stdin.read()"
    );
    let mut child = Command::new("python3")
        .args(["-c", &code])
        .arg(file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let stdout = child.stdout.take().unwrap();
    BufReader::new(stdout).read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "ok");
    child
}

fn release(mut child: Child) {
    drop(child.stdin.take());
    child.wait().unwrap();
}

#[test]
fn tmp_is_not_selected_by_default() {
    // Nem todo programa deixa ver os arquivos que usa: quem marca é a pessoa.
    assert!(!Category::UserTmp.default_selected());
    let d = TestDir::new("tmp-hidden");
    write(d.join("database"), 4);
    let hide = "assert ctypes.CDLL(None).prctl(4,0,0,0,0)==0";
    let child = holder(hide, &d.join("database"));
    let hidden = fs::read_dir(format!("/proc/{}/fd", child.id())).is_err();
    let found = old_names(&d, current_uid(), later());
    release(child);
    // Se um dia der para ver estes arquivos, o aviso da confirmação pode sair.
    assert!(!hidden || found == ["database"]);
}

#[test]
fn tmp_keeps_files_that_are_open() {
    let d = TestDir::new("tmp-open");
    for name in ["database", "elsewhere", "idle"] {
        write(d.join(name), 4);
    }
    let held = fs::File::open(d.join("database")).unwrap();
    let child = holder("", &d.join("elsewhere"));
    let found = old_names(&d, current_uid(), later());
    release(child);
    assert_eq!(found, ["idle"]);
    assert_eq!(old_names(&d, current_uid(), later()), ["elsewhere", "idle"]);
    drop(held);
}

#[test]
fn tmp_keeps_files_mapped_in_memory() {
    let d = TestDir::new("tmp-mapped");
    write(d.join("library"), 4096);
    let file = fs::File::open(d.join("library")).unwrap();
    // SAFETY: mapeamento só de leitura, desfeito no fim do teste.
    let address = unsafe {
        let null = std::ptr::null_mut();
        let (prot, flags) = (libc::PROT_READ, libc::MAP_PRIVATE);
        libc::mmap(null, 4096, prot, flags, file.as_raw_fd(), 0)
    };
    assert_ne!(address, libc::MAP_FAILED);
    drop(file);
    assert!(old_names(&d, current_uid(), later()).is_empty());
    unsafe { libc::munmap(address, 4096) };
    assert_eq!(old_names(&d, current_uid(), later()), ["library"]);
}

#[test]
fn tmp_touches_only_old_loose_files() {
    let d = TestDir::new("tmp-kinds");
    let tmp = d.join("tmp");
    write(d.join("documents/thesis"), 4);
    let kept = [".X0-lock", "app.lock", "daemon.pid", "folder/old", "future"];
    for name in kept {
        write(tmp.join(name), 4);
    }
    write(tmp.join("old"), 4);
    symlink(d.join("documents/thesis"), tmp.join("link")).unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(tmp.join("socket")).unwrap();
    let modify = |name: &str, time: SystemTime| {
        let file = fs::File::options()
            .write(true)
            .open(tmp.join(name))
            .unwrap();
        file.set_modified(time).unwrap();
    };
    modify("future", later() + Duration::from_secs(3600));
    // mtime antigo, mas o arquivo acabou de chegar.
    modify(
        "old",
        SystemTime::now() - Duration::from_secs(90 * 24 * 3600),
    );
    assert!(old_names(&tmp, current_uid(), SystemTime::now()).is_empty());

    let done = clear_old_user_tmp(&tmp, current_uid(), later());
    assert_eq!((done.freed, done.removed, done.issues), (4, 1, Vec::new()));
    for name in kept.into_iter().chain(["link", "socket"]) {
        assert!(fs::symlink_metadata(tmp.join(name)).is_ok(), "{name}");
    }
    let missing = clear_old_user_tmp(&d.join("missing"), current_uid(), later());
    assert_eq!(kinds(&missing.issues), [IssueKind::Missing]);
}

#[test]
fn tmp_waits_the_full_day_and_respects_the_owner() {
    let d = TestDir::new("tmp-limit");
    write(d.join("file"), 4);
    let meta = fs::metadata(d.join("file")).unwrap();
    let changed = Duration::new(meta.ctime() as u64, meta.ctime_nsec() as u32);
    let arrived = (SystemTime::UNIX_EPOCH + changed).max(meta.modified().unwrap());
    let day = Duration::from_secs(24 * 3600);
    let found = |uid, now| old_names(&d, uid, now).len();
    let uid = current_uid();
    assert_eq!(found(uid, arrived + day - Duration::from_nanos(1)), 0);
    assert_eq!(found(uid, arrived + day), 1);
    assert_eq!(found(uid + 1, arrived + day), 0);
}

#[test]
fn a_file_replaced_after_the_analysis_is_kept() {
    let d = TestDir::new("tmp-replaced");
    write(d.join("report"), 4);
    let (files, _) = old_user_tmp_files(&d, current_uid(), later());
    let same = |path: &Path| tmp::unchanged(&files[0].1, &fs::symlink_metadata(path).unwrap());
    assert!(same(&d.join("report")));
    // Outro arquivo no mesmo nome, e o mesmo arquivo com outro conteúdo.
    write(d.join("fresh"), 4);
    assert!(!same(&d.join("fresh")));
    fs::write(d.join("report"), "novo conteúdo").unwrap();
    assert!(!same(&d.join("report")));
}

#[test]
fn hard_links_in_tmp_promise_what_they_free() {
    let d = TestDir::new("tmp-links");
    let at = dirs(&d);
    write(d.join("outside"), 4096);
    write(at.tmp.join("one"), 16);
    fs::hard_link(at.tmp.join("one"), at.tmp.join("two")).unwrap();
    fs::hard_link(d.join("outside"), at.tmp.join("linked")).unwrap();
    let (files, _) = old_user_tmp_files(&at.tmp, current_uid(), later());
    let mut total = Total::default();
    files.iter().for_each(|(_, meta)| total.add(meta));
    assert_eq!(
        total.size(),
        Size {
            bytes: 16,
            items: 3
        }
    );
    let done = clear_old_user_tmp(&at.tmp, current_uid(), later());
    assert_eq!((done.freed, done.removed), (16, 3));
}

// ---------- senha ----------

fn job(category: Category, command: &'static str) -> Job {
    Job { category, command }
}

#[test]
fn root_commands_all_run_and_report_separately() {
    let jobs = [
        job(Category::Logs, "echo 'Vacuuming done, freed 0B' >&2"),
        job(Category::Trash, "echo boom >&2; false"),
        job(Category::UserTmp, "cascade_no_such_command"),
        job(Category::Apt, "echo 'W: Problem unlinking the file x' >&2"),
        job(Category::Pacman, "true"),
    ];
    let out = Command::new("sh")
        .args(["-c", &root_script(&jobs)])
        .output()
        .unwrap();
    let outcome = root_outcome(&jobs, out.status.code(), &out.stdout, "");
    assert_eq!(outcome.cleaned, ["system_logs", "pacman_cache"]);
    assert_eq!(kinds(&outcome.errors), [IssueKind::Other; 3]);
    assert_eq!(kinds(&outcome.notices), [IssueKind::Notice]);
    assert!(!outcome.stopped);
}

#[test]
fn a_harmless_warning_is_not_a_failure() {
    let answer = |category: Category, stderr: &str| {
        let stdout = format!("{}\0{}\0{stderr}\0", category.id(), 0);
        let outcome = root_outcome(&[job(category, "x")], Some(0), stdout.as_bytes(), "");
        (
            outcome.cleaned.len(),
            outcome.notices.len(),
            outcome.errors.len(),
        )
    };
    for (category, text) in [
        (
            Category::Apt,
            "W: Target Packages is configured multiple times",
        ),
        (
            Category::Apt,
            "W: Download is performed unsandboxed as root, permission denied",
        ),
        (Category::Apt, "Removing /var/cache/x/error-failed.deb"),
        (
            Category::Logs,
            "Vacuuming done, freed 0B of archived journals",
        ),
        (Category::Pacman, "warning: database file does not exist"),
    ] {
        assert_eq!(answer(category, text), (1, 1, 0), "{text}");
    }
    for (category, text) in [
        (Category::Apt, "E: Unable to lock the download directory"),
        (
            Category::Logs,
            "Failed to delete archived journal x: Read-only",
        ),
        (Category::Pacman, "ok\nerror: could not remove x"),
        (Category::Dnf, "Cannot remove x"),
    ] {
        assert_eq!(answer(category, text), (0, 0, 1), "{text}");
    }
}

/// Uma home com algo para apagar em cada categoria que não pede senha.
fn full_home(d: &TestDir) -> Dirs {
    let at = dirs(d);
    write(at.cache.join("app/a"), 10);
    write(at.data.join("Trash/files/b"), 20);
    write(at.var_app.join("org.x/cache/c"), 30);
    fs::create_dir_all(&at.tmp).unwrap();
    at
}

#[test]
fn the_trash_of_another_disk_is_counted_and_emptied_too() {
    let d = TestDir::new("cleaner-disks");
    let mut at = full_home(&d);
    let base = d.join(format!("usb/.Trash-{}", current_uid()));
    write(base.join("files/c"), 30);
    write(base.join("info/c.trashinfo"), 0);
    at.elsewhere = on_disk(&d.join("usb"), current_uid());
    let scanned = scan_trash(&at.trashes(), &[d.join("nas")]);
    // Um disco mudo é avisado, e não impede os outros.
    let kinds: Vec<_> = scanned
        .errors
        .iter()
        .map(|e| (e.kind, e.protective))
        .collect();
    assert_eq!(kinds, [(IssueKind::Silent, true)]);
    assert_eq!((scanned.size.items, scanned.size.bytes), (2, 50));
    // Só o que foi visto na análise sai.
    write(base.join("files/late"), 1);
    let seen: Vec<String> = scanned.parts.into_iter().map(|part| part.id).collect();
    assert_eq!(clean_trash(&at.trashes(), &seen).issues, []);
    assert!(!base.join("files/c").exists() && !at.data.join("Trash/files/b").exists());
    assert!(base.join("files/late").exists());
}

fn answer(code: i32, stdout: &[u8]) -> io::Result<Output> {
    Ok(Output {
        status: ExitStatus::from_raw(code << 8),
        stdout: stdout.to_vec(),
        stderr: b"detalhe".to_vec(),
    })
}

#[test]
fn nothing_is_deleted_when_the_password_step_does_not_happen() {
    type Answer = fn() -> io::Result<Output>;
    let killed = || {
        Ok(Output {
            status: ExitStatus::from_raw(9),
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    };
    let missing = || Err(io::Error::from_raw_os_error(libc::ENOENT));
    let cases: [(&str, Answer, &[IssueKind]); 6] = [
        ("fechado", || answer(126, b""), &[]),
        ("recusado", || answer(127, b""), &[IssueKind::Auth]),
        ("falhou", || answer(1, b""), &[IssueKind::Elevation]),
        ("lixo", || answer(1, b"sem nul"), &[IssueKind::Elevation]),
        ("ausente", missing, &[IssueKind::Elevation]),
        ("morto", killed, &[IssueKind::Elevation]),
    ];
    let d = TestDir::new("no-password");
    let at = full_home(&d);
    let wanted = ids(&["trash", "user_cache", "flatpak_cache", "system_logs"]);
    for (case, reply, expected) in cases {
        let result = clean(&at, &wanted, &all_seen(&at), |_| reply());
        assert!(result.stopped, "{case}");
        assert_eq!(result.cancelled, expected.is_empty(), "{case}");
        assert_eq!(kinds(&result.errors), expected, "{case}");
        assert_eq!((result.freed_bytes, result.cleaned_ids.len()), (0, 0));
        assert!(at.cache.join("app/a").exists(), "{case}");
        assert!(at.data.join("Trash/files/b").exists(), "{case}");
        assert!(at.var_app.join("org.x/cache/c").exists(), "{case}");
    }
    let refused = clean(&at, &wanted, &all_seen(&at), |_| answer(127, b""));
    assert_eq!(refused.errors[0].detail, "detalhe");
}

#[test]
fn the_password_is_asked_once_and_before_everything() {
    let d = TestDir::new("one-password");
    let at = full_home(&d);
    let journal = at.system.join("var/log/journal/old");
    write(&journal, 40);
    // Um id repetido roda uma vez; um desconhecido é relatado sem parar o resto.
    let asked = Cell::new(0);
    let wanted = ids(&[
        "system_logs",
        "user_cache",
        "system_logs",
        "nope",
        "user_cache",
    ]);
    let result = clean(&at, &wanted, &all_seen(&at), |script| {
        asked.set(asked.get() + 1);
        assert!(at.cache.join("app/a").exists());
        assert_eq!(script.matches("--vacuum-time").count(), 1);
        fs::remove_file(&journal).unwrap();
        answer(0, b"system_logs\x000\x00\x00")
    });
    assert_eq!(asked.get(), 1);
    assert_eq!(result.freed_bytes, 50);
    assert_eq!(result.cleaned_ids, ["system_logs", "user_cache"]);
    assert_eq!(kinds(&result.errors), [IssueKind::UnknownCategory]);
    assert!(!at.cache.join("app").exists());
    assert!(at.var_app.join("org.x/cache/c").exists());
}

#[test]
fn a_system_category_that_freed_nothing_is_not_reported_as_clean() {
    let d = TestDir::new("nothing-freed");
    let at = full_home(&d);
    write(at.system.join("var/log/journal/kept"), 40);
    let result = clean(&at, &ids(&["system_logs"]), &all_seen(&at), |_| {
        answer(0, b"system_logs\x000\x00\x00")
    });
    assert_eq!(result.freed_bytes, 0);
    assert!(result.cleaned_ids.is_empty());
    assert!(result.errors.is_empty());
}

#[test]
fn a_script_that_dies_midway_does_not_stop_the_rest() {
    let d = TestDir::new("half-script");
    let at = full_home(&d);
    let wanted = ids(&["user_cache", "apt_cache", "system_logs"]);
    let result = clean(&at, &wanted, &all_seen(&at), |_| {
        answer(1, b"apt_cache\x000\x00\x00")
    });
    assert_eq!(result.cleaned_ids, ["apt_cache", "user_cache"]);
    assert_eq!(kinds(&result.errors), [IssueKind::Other]);
}

#[test]
fn a_category_with_failures_is_not_reported_as_clean() {
    let d = TestDir::new("partial");
    let at = full_home(&d);
    write(at.cache.join("app/locked/x"), 5);
    chmod(&at.cache.join("app/locked"), 0o500);
    let result = clean_without_password(&at, &["user_cache", "trash"], &all_seen(&at));
    assert_eq!(result.freed_bytes, 30);
    assert_eq!(result.cleaned_ids, ["trash"]);
    assert_eq!(result.partial_ids, ["user_cache"]);
    assert_eq!(kinds(&result.errors), [IssueKind::Permission]);
}

// ---------- contrato com o TypeScript ----------

/// As opções de um tipo de files.ts, na ordem.
fn typescript_union(name: &str) -> Vec<&'static str> {
    let types = include_str!("../../../src/types/files.ts");
    let start = format!("export type {name} =");
    let union = types.split(&start).nth(1).expect(name);
    let union = union.split(';').next().unwrap();
    union.split('"').skip(1).step_by(2).collect()
}

/// Nomes dos campos de uma interface de files.ts.
fn typescript_fields(interface: &str) -> BTreeSet<String> {
    let types = include_str!("../../../src/types/files.ts");
    let start = format!("export interface {interface} {{");
    let body = types.split(&start).nth(1).expect(interface);
    let lines = body.split("\n}").next().unwrap().lines().map(str::trim);
    lines
        .filter(|line| !line.starts_with('/') && !line.starts_with('*'))
        .filter_map(|line| Some(line.split_once(':')?.0.to_string()))
        .collect()
}

fn rust_fields(value: &impl serde::Serialize) -> BTreeSet<String> {
    let value = serde_json::to_value(value).unwrap();
    value.as_object().unwrap().keys().cloned().collect()
}

/// Percorre um enum: `next` é um `match` sem `_`, então uma variante nova não compila
/// até entrar aqui.
fn walk_enum<T: Copy>(first: T, next: fn(T) -> Option<T>) -> Vec<T> {
    std::iter::successors(Some(first), |&variant| next(variant)).collect()
}

#[test]
fn typescript_knows_every_category() {
    use Category::*;
    let all = walk_enum(Trash, |category| match category {
        Trash => Some(Thumbnails),
        Thumbnails => Some(UserCache),
        UserCache => Some(Flatpak),
        Flatpak => Some(UserTmp),
        UserTmp => Some(FolderIcons),
        FolderIcons => Some(Apt),
        Apt => Some(Pacman),
        Pacman => Some(Dnf),
        Dnf => Some(Logs),
        Logs => None,
    });
    assert_eq!(all, Category::ALL);
    assert_eq!(
        typescript_union("CleanerCategoryId"),
        Category::ALL.map(Category::id)
    );
}

#[test]
fn typescript_knows_every_issue_kind() {
    use IssueKind::*;
    let all = walk_enum(Auth, |kind| match kind {
        Auth => Some(Elevation),
        Elevation => Some(Permission),
        Permission => Some(Missing),
        Missing => Some(Busy),
        Busy => Some(ReadOnly),
        ReadOnly => Some(Symlink),
        Symlink => Some(NoSelection),
        NoSelection => Some(UnknownCategory),
        UnknownCategory => Some(NeedsRoot),
        NeedsRoot => Some(OtherDevice),
        OtherDevice => Some(LinkedTrash),
        LinkedTrash => Some(Silent),
        Silent => Some(AmbiguousName),
        AmbiguousName => Some(Notice),
        Notice => Some(Other),
        Other => None,
    });
    let sent = all.iter().map(|kind| serde_json::to_value(kind).unwrap());
    assert_eq!(typescript_union("IssueKind"), sent.collect::<Vec<_>>());
}

#[test]
fn typescript_knows_every_user_error() {
    use UserError::*;
    let all = walk_enum(InvalidName, |error| match error {
        InvalidName => Some(NameTaken),
        NameTaken => Some(NameTooLong),
        NameTooLong => Some(InvalidPath),
        InvalidPath => Some(InvalidDestination),
        InvalidDestination => Some(IntoItself),
        IntoItself => Some(TransferCancelled),
        TransferCancelled => Some(SourceKept),
        SourceKept => Some(NotFlushed),
        NotFlushed => Some(TrashFailed),
        TrashFailed => Some(NotInTrash),
        NotInTrash => Some(NoRestoreInfo),
        NoRestoreInfo => Some(BadRestoreInfo),
        BadRestoreInfo => Some(AmbiguousName),
        AmbiguousName => Some(Missing),
        Missing => Some(NoPermission),
        NoPermission => Some(ReadOnlyDisk),
        ReadOnlyDisk => Some(DiskFull),
        DiskFull => Some(SpecialFile),
        SpecialFile => Some(EjectFailed),
        EjectFailed => Some(NoTerminal),
        NoTerminal => Some(LaunchFailed),
        LaunchFailed => Some(BadFormat),
        BadFormat => Some(NothingSelected),
        NothingSelected => Some(FileeMissing),
        FileeMissing => Some(FileeFailed),
        FileeFailed => Some(ConversionCancelled),
        ConversionCancelled => Some(UnsupportedImage),
        UnsupportedImage => Some(RotateFailed),
        RotateFailed => Some(UnknownFileType),
        UnknownFileType => Some(ClipboardFailed),
        ClipboardFailed => Some(DiskInfoFailed),
        DiskInfoFailed => None,
    });
    let known = typescript_union("UserErrorCode");
    let sent: Vec<String> = all.into_iter().map(String::from).collect();
    let expected: Vec<String> = known.iter().map(|code| format!("error:{code}")).collect();
    assert_eq!(sent, expected);
}

/// Um campo renomeado só de um lado chegaria à tela como `undefined`.
#[test]
fn typescript_knows_every_field() {
    let d = TestDir::new("fields");
    let at = full_home(&d);
    let category = scan(Category::UserCache, &at);
    let result = clean_without_password(&at, &["user_cache"], &HashMap::new());
    assert_eq!(rust_fields(&category), typescript_fields("CleanerCategory"));
    assert_eq!(
        rust_fields(&category.parts[0]),
        typescript_fields("CleanerPart")
    );
    assert_eq!(rust_fields(&result), typescript_fields("CleanerResult"));
    assert_eq!(rust_fields(&result.errors[0]), typescript_fields("FsIssue"));
}

#[test]
fn a_trash_item_replaced_by_one_with_the_same_name_is_kept() {
    let d = TestDir::new("trash-replaced");
    let at = dirs(&d);
    let item = at.data.join("Trash/files/report");
    write(&item, 8);
    write(at.data.join("Trash/info/report.trashinfo"), 8);
    let seen = all_seen(&at);
    // O novo nasce antes de o antigo sair, então não reaproveita o inode.
    write(d.join("other"), 8);
    fs::rename(d.join("other"), &item).unwrap();
    clean_without_password(&at, &["trash"], &seen);
    assert!(item.exists());
}

#[test]
fn folder_icons_are_listed_only_when_there_are_images_and_go_with_their_index() {
    let d = TestDir::new("folder-icons");
    let at = dirs(&d);
    assert!(scan_category(Category::FolderIcons, &at).is_none());

    let image = at.config.join("folder-icons/a.png");
    let index = at.config.join("folder-icons.json");
    let pinned = at.config.join("pinned.json");
    write(&image, 64);
    write(&index, 2);
    write(&pinned, 2);
    let found = scan(Category::FolderIcons, &at);
    assert_eq!((found.item_count, found.default_selected), (1, false));

    let result = clean_without_password(&at, &["folder_icons"], &HashMap::new());
    assert_eq!(result.cleaned_ids, ["folder_icons"]);
    assert!(!image.exists() && !index.exists() && pinned.exists());
}
