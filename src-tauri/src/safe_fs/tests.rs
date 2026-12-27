use super::delete::{Deleted, ReadOnly, clear, clear_open, remove};
use super::errors::io_issue;
use super::fsutil::{current_uid, dir_refusal, fd_path, open_dir_nofollow};
use super::trash::Trash;
use crate::models::IssueKind;
use crate::test_dir::{TestDir, chmod, write};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

fn kinds(done: &Deleted) -> Vec<IssueKind> {
    done.issues.iter().map(|issue| issue.kind).collect()
}

fn freed_and_failures(done: &Deleted) -> (u64, usize) {
    (done.freed, done.issues.len())
}

// ---------- exclusão ----------

#[test]
fn a_link_is_removed_and_its_target_is_not() {
    let d = TestDir::new("links");
    write(d.join("documents/thesis.txt"), 10);
    write(d.join("app/a.bin"), 4);
    symlink(d.join("documents"), d.join("app/inside")).unwrap();
    symlink(d.join("documents"), d.join("loose")).unwrap();

    let refused = clear(&d.join("loose"), ReadOnly::Unlock);
    assert_eq!(kinds(&refused), [IssueKind::Symlink]);
    assert_eq!(
        freed_and_failures(&remove(&d.join("app"), ReadOnly::Keep)),
        (4, 0)
    );
    assert_eq!(kinds(&remove(&d.join("loose"), ReadOnly::Keep)), []);
    assert!(!d.join("app").exists() && !d.join("loose").exists());
    assert!(d.join("documents/thesis.txt").exists());
}

#[test]
fn a_folder_swapped_for_a_link_during_the_delete_protects_the_target() {
    let d = TestDir::new("race");
    let documents = d.join("documents");
    for i in 0..50 {
        write(documents.join(format!("thesis{i}")), 3);
    }
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let (victim, aside) = (d.join("top/victim"), d.join("aside"));
            while !stop.load(Ordering::Relaxed) {
                if fs::rename(&victim, &aside).is_ok() {
                    let _ = symlink(&documents, &victim);
                    let _ = fs::remove_file(&victim);
                    let _ = fs::rename(&aside, &victim);
                }
            }
        });
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(1) {
            for i in 0..5 {
                let _ = fs::create_dir_all(d.join(format!("top/victim/s{i}")));
            }
            clear(&d.join("top"), ReadOnly::Keep);
            remove(&d.join("top/victim"), ReadOnly::Unlock);
        }
        stop.store(true, Ordering::Relaxed);
    });
    // As pastas s0 a s4 podem ter sido criadas ali pelo link; os textos ficam.
    let left = fs::read_dir(&documents).unwrap().flatten();
    let thesis = left.filter(|item| item.file_name().to_string_lossy().starts_with("thesis"));
    assert_eq!(thesis.count(), 50);
}

#[test]
fn very_deep_trees_are_removed() {
    let d = TestDir::new("deep");
    let mut path = d.join("top");
    for _ in 0..700 {
        path.push("d");
    }
    write(path.join("leaf"), 5);
    assert_eq!(
        freed_and_failures(&remove(&d.join("top"), ReadOnly::Keep)),
        (5, 0)
    );
    assert!(!d.join("top").exists());
}

#[test]
fn paths_longer_than_the_system_limit_are_removed() {
    let d = TestDir::new("long");
    let name = "n".repeat(200);
    let mut parent = fs::File::open(&*d).unwrap();
    for _ in 0..30 {
        let next = fd_path(&parent).join(&name);
        fs::create_dir(&next).unwrap();
        parent = fs::File::open(&next).unwrap();
    }
    fs::write(fd_path(&parent).join("leaf"), [1u8; 100]).unwrap();
    assert_eq!(
        freed_and_failures(&remove(&d.join(&name), ReadOnly::Keep)),
        (100, 0)
    );
}

#[test]
fn other_filesystems_are_left_alone() {
    assert_eq!(
        dir_refusal(Path::new("/proc")),
        Some(IssueKind::OtherDevice)
    );
    assert_eq!(
        kinds(&clear(Path::new("/proc"), ReadOnly::Keep)),
        [IssueKind::OtherDevice]
    );
    let d = TestDir::new("device");
    write(d.join("top/inner/a"), 3);
    assert_eq!(dir_refusal(&d.join("top")), None);
    // Com o dispositivo de outro disco, a subpasta é tratada como uma montagem.
    let handle = open_dir_nofollow(&d.join("top")).unwrap();
    let done = clear_open(handle, &d, u64::MAX, ReadOnly::Keep);
    assert_eq!(
        (done.freed, kinds(&done)),
        (0, vec![IssueKind::OtherDevice])
    );
    assert!(d.join("top/inner/a").exists());
}

/// Precisa de montagens feitas de fora, em `$CASCADE_BIND_ROOT`: uma pasta em
/// `app/mnt`, um arquivo em `app/file` e uma pasta em `Trash/files`. O CI monta com
/// sudo; sem ele, `unshare -rm` serve.
#[test]
#[ignore = "precisa de montagens preparadas"]
fn mounts_are_left_alone() {
    let root = PathBuf::from(std::env::var_os("CASCADE_BIND_ROOT").unwrap());
    write(root.join("app/own.bin"), 7);
    let done = remove(&root.join("app"), ReadOnly::Keep);
    assert!(
        root.join("docs/thesis.txt").exists(),
        "o arquivo montado foi apagado"
    );
    assert_eq!(done.freed, 7);
    assert_eq!(
        kinds(&done),
        [IssueKind::OtherDevice; 2],
        "{:?}",
        done.issues
    );

    let trash = Trash::new(root.join("Trash"));
    assert_eq!(kinds(&trash.empty()), [IssueKind::OtherDevice]);
    assert_eq!(
        kinds(&trash.delete(&["thesis.txt".into()])),
        [IssueKind::OtherDevice]
    );
    assert!(
        root.join("docs/thesis.txt").exists(),
        "a pasta montada foi esvaziada"
    );
}

#[test]
fn every_failure_is_reported_and_the_rest_is_removed() {
    let d = TestDir::new("failures");
    let app = d.join("app");
    for name in ["one", "two", "three"] {
        write(app.join(name).join("a.bin"), 8);
        chmod(&app.join(name), 0o500);
    }
    // Sem permissão de busca, não há como olhar dentro.
    write(app.join("blind/a"), 3);
    chmod(&app.join("blind"), 0o400);
    write(app.join("free.bin"), 100);
    // Vazia e sem leitura: é apagada, sem erro.
    fs::create_dir_all(app.join("empty")).unwrap();
    chmod(&app.join("empty"), 0o000);

    let done = remove(&app, ReadOnly::Keep);
    assert_eq!(freed_and_failures(&done), (100, 4), "{:?}", done.issues);
    assert_eq!(kinds(&done), [IssueKind::Permission; 4]);
    assert!(!app.join("empty").exists() && !app.join("free.bin").exists());

    for missing in [
        remove(&d.join("missing"), ReadOnly::Keep),
        clear(&d.join("missing"), ReadOnly::Keep),
    ] {
        assert_eq!(kinds(&missing), [IssueKind::Missing]);
    }
}

#[test]
fn what_fails_deep_down_stays_where_it_was() {
    let d = TestDir::new("deep-fail");
    let mut deep = d.join("item");
    for _ in 0..80 {
        deep.push("d");
    }
    write(deep.join("ro/precious"), 4);
    chmod(&deep.join("ro"), 0o500);
    assert_eq!(
        freed_and_failures(&remove(&d.join("item"), ReadOnly::Keep)),
        (0, 1)
    );
    assert!(deep.join("ro/precious").exists());
}

#[test]
fn hard_links_free_nothing_while_the_content_has_another_name() {
    let d = TestDir::new("hardlink");
    write(d.join("docs/big"), 4096);
    write(d.join("top/own"), 8);
    fs::hard_link(d.join("docs/big"), d.join("top/link")).unwrap();
    let done = remove(&d.join("top"), ReadOnly::Keep);
    assert_eq!((done.freed, done.removed), (8, 3));
}

#[test]
fn only_what_was_left_on_purpose_is_protective() {
    use IssueKind::*;
    for kind in [Symlink, OtherDevice, LinkedTrash] {
        assert!(kind.is_protective(), "{kind:?}");
    }
    for code in [
        libc::EACCES,
        libc::ENOENT,
        libc::EBUSY,
        libc::EROFS,
        libc::EIO,
    ] {
        let error = io::Error::from_raw_os_error(code);
        assert!(!io_issue(Path::new("/x"), &error).protective, "{error}");
    }
}

// ---------- Lixeira ----------

/// Uma lixeira com um item e o seu .trashinfo.
fn trash(d: &TestDir) -> Trash {
    let trash = Trash::new(d.join("Trash"));
    add(&trash, "item");
    trash
}

fn add(trash: &Trash, name: &str) {
    write(trash.files().join(name), 1);
    write(trash.info_of(name.as_ref()), 1);
}

fn age(path: &Path) {
    let old = SystemTime::now() - Duration::from_secs(48 * 3600);
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(old).unwrap();
}

fn names(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn a_linked_trash_folder_stops_both_ways_of_deleting() {
    for linked in ["", "files", "info"] {
        let d = TestDir::new("trash-linked");
        let trash = trash(&d);
        // Com "", o caminho terminaria em "/" e o link seria seguido.
        let place: PathBuf = d.join("Trash").join(linked).components().collect();
        fs::rename(&place, d.join("real")).unwrap();
        symlink(d.join("real"), &place).unwrap();

        assert_eq!(kinds(&trash.empty()), [IssueKind::LinkedTrash], "{linked}");
        let done = trash.delete(&names(&["item"]));
        assert_eq!(kinds(&done), [IssueKind::LinkedTrash], "{linked}");
        assert!(trash.files().join("item").exists(), "{linked}");
        assert!(trash.info_of("item".as_ref()).exists(), "{linked}");
    }
}

#[test]
fn deleting_from_the_trash_touches_only_what_was_asked() {
    let d = TestDir::new("trash-only");
    let trash = trash(&d);
    add(&trash, "other");
    write(trash.files().join("folder/inner/a"), 1);
    // Uma pasta somente leitura não impede a exclusão.
    chmod(&trash.files().join("folder/inner"), 0o500);
    chmod(&trash.files().join("folder"), 0o500);
    write(d.join("documents/thesis"), 1);
    symlink(d.join("documents"), trash.files().join("link")).unwrap();

    // "gone" já não existe, e isso não impede os demais.
    let done = trash.delete(&names(&["gone", "folder", "item", "link"]));
    assert_eq!(done.issues, []);
    assert!(!trash.files().join("folder").exists());
    assert!(!trash.info_of("item".as_ref()).exists());
    assert!(trash.files().join("other").exists());
    assert!(trash.info_of("other".as_ref()).exists());
    assert!(d.join("documents/thesis").exists());
}

#[test]
fn a_disk_trash_that_is_not_ours_is_ignored() {
    let uid = current_uid();
    let own = format!(".Trash-{uid}");
    let found = |disk: &Path| -> Vec<PathBuf> {
        let home = Trash::new(disk.join("home"));
        let all = Trash::with_disks(home, &[disk.to_path_buf(), disk.to_path_buf()]);
        all.iter().skip(1).map(Trash::files).collect()
    };
    let make = |base: &Path| {
        fs::create_dir_all(base.join("files")).unwrap();
        fs::create_dir_all(base.join("info")).unwrap();
    };

    let d = TestDir::new("disk-trash");
    assert!(found(&d).is_empty());
    make(&d.join(&own));
    make(&d.join(".Trash-1"));
    // Uma vez só, mesmo com o disco montado em dois lugares.
    assert_eq!(found(&d), [d.join(&own).join("files")]);

    // A pasta comum só vale com o sticky bit.
    let shared = d.join(".Trash");
    make(&shared.join(uid.to_string()));
    chmod(&shared, 0o777);
    assert_eq!(found(&d).len(), 1);
    chmod(&shared, 0o1777);
    assert_eq!(found(&d).len(), 2);

    // Um link no lugar da Lixeira, ou dentro dela, levaria a outra pasta.
    for linked in ["", "files", "info"] {
        let d = TestDir::new("disk-trash-link");
        make(&d.join(&own));
        let place: PathBuf = d.join(&own).join(linked).components().collect();
        fs::rename(&place, d.join("real")).unwrap();
        symlink(d.join("real"), &place).unwrap();
        assert!(found(&d).is_empty(), "{linked}");
    }

    // Sem poder escrever, não há o que esvaziar.
    let d = TestDir::new("disk-trash-locked");
    make(&d.join(&own));
    chmod(&d.join(&own), 0o500);
    assert!(found(&d).is_empty());
}

#[test]
fn what_leaves_a_disk_trash_stays_on_that_disk() {
    let d = TestDir::new("disk-origin");
    let base = d.join(format!("usb/.Trash-{}", current_uid()));
    fs::create_dir_all(base.join("files")).unwrap();
    fs::create_dir_all(base.join("info")).unwrap();
    fs::create_dir_all(d.join("documents")).unwrap();
    symlink(d.join("documents"), d.join("usb/link")).unwrap();
    let usb = d.join("usb");
    let all = Trash::with_disks(Trash::new(d.join("Trash")), std::slice::from_ref(&usb));
    let home = Path::new("/home/u");
    let origin = |path: &Path| all[1].origin(path, home);
    assert_eq!(origin(Path::new("a/b")), Some(usb.join("a/b")));
    assert_eq!(origin(&usb.join("a")), Some(usb.join("a")));
    for outside in ["../a", "a/../../b", "/home/u/.bashrc", "link/a", ""] {
        assert_eq!(origin(Path::new(outside)), None, "{outside}");
    }
    // Na pasta pessoal, o caminho completo é o normal.
    let at_home = |path: &str| all[0].origin(Path::new(path), home).unwrap();
    assert_eq!(at_home("/mnt/a"), Path::new("/mnt/a"));
    assert_eq!(at_home("a"), Path::new("/home/u/a"));
}

#[test]
fn only_direct_items_belong_to_the_trash() {
    let d = TestDir::new("trash-contains");
    let trash = trash(&d);
    write(trash.files().join("folder/inner"), 1);
    write(d.join("thesis"), 1);
    assert!(trash.contains(&trash.files().join("item")));
    for outside in [
        d.join("thesis"),
        trash.files(),
        trash.files().join(".."),
        trash.files().join("folder/inner"),
        trash.info_of("item".as_ref()),
        "".into(),
        "/".into(),
    ] {
        assert!(!trash.contains(&outside), "{outside:?}");
    }
    // Sem Lixeira, nada pertence a ela.
    assert!(!Trash::new(d.join("nothing")).contains(Path::new("/nothing/item")));
}

#[test]
fn a_name_the_interface_cannot_send_never_deletes_its_twin() {
    let d = TestDir::new("trash-odd-name");
    let trash = trash(&d);
    let odd = OsString::from_vec(b"a\xff".to_vec());
    write(trash.files().join(&odd), 1);
    let sent = OsString::from(odd.to_string_lossy().to_string());
    assert_eq!(trash.find(&sent), Ok(odd));
    assert_eq!(trash.find("item".as_ref()), Ok("item".into()));

    // Um segundo item que aparece com o mesmo nome: nenhum é escolhido.
    write(trash.files().join(&sent), 1);
    let refused = trash.find(&sent).unwrap_err();
    assert_eq!(refused.kind, IssueKind::AmbiguousName);
}

#[test]
fn restore_info_outlives_a_file_that_could_not_be_deleted() {
    let d = TestDir::new("trash-stuck");
    let trash = trash(&d);
    add(&trash, "other");
    // Sem escrita em files/, nada sai do topo.
    chmod(&trash.files(), 0o500);
    assert_eq!(kinds(&trash.empty()), [IssueKind::Permission; 2]);
    for name in ["item", "other"] {
        assert!(trash.info_of(name.as_ref()).exists(), "{name}");
    }
    chmod(&trash.files(), 0o700);
    let done = trash.empty();
    assert_eq!((done.freed, done.issues), (4, Vec::new()));
    // Pastas que não existem não são erro.
    assert_eq!(Trash::new(d.join("nothing")).empty().issues, []);
}

#[test]
fn an_item_that_is_arriving_keeps_its_restore_info() {
    let d = TestDir::new("trash-arriving");
    let trash = trash(&d);
    // O .trashinfo é gravado antes de o arquivo chegar.
    let arriving = trash.info_of("arriving".as_ref());
    let orphan = trash.info_of("orphan".as_ref());
    write(&arriving, 1);
    write(&orphan, 1);
    age(&orphan);
    assert_eq!(trash.empty().issues, []);
    assert!(arriving.exists());
    assert!(!orphan.exists());
}

#[test]
fn read_only_items_of_any_mode_leave_the_trash() {
    let d = TestDir::new("trash-modes");
    let trash = trash(&d);
    for mode in [0o000, 0o100, 0o200, 0o300, 0o400, 0o500, 0o600] {
        let item = trash.files().join("item");
        fs::remove_file(&item).unwrap_or_default();
        write(item.join("a/b/f"), 2);
        for dir in ["a/b", "a", ""] {
            chmod(&item.join(dir), mode);
        }
        assert_eq!(trash.delete(&names(&["item"])).issues, [], "{mode:o}");
        assert!(!item.exists());
    }
}

#[test]
fn two_requests_to_empty_the_trash_report_no_failure() {
    let d = TestDir::new("trash-twice");
    let trash = trash(&d);
    for i in 0..300 {
        write(trash.files().join(format!("{}/{i}", i % 10)), 1);
    }
    std::thread::scope(|scope| {
        let second = scope.spawn(|| trash.empty().issues);
        assert_eq!(trash.empty().issues, []);
        assert_eq!(second.join().unwrap(), []);
    });
}

#[test]
fn restoring_keeps_everything_when_the_file_cannot_go_back() {
    let d = TestDir::new("trash-restore");
    let trash = trash(&d);
    fs::write(trash.info_of("item".as_ref()), "Path=x").unwrap();
    let failed: Result<(), String> = trash.restore("item".as_ref(), |_, _| Err("cheio".into()));
    assert_eq!(failed, Err("cheio".into()));
    assert!(trash.info_of("item".as_ref()).exists());

    let restored = trash.restore("item".as_ref(), |file, info| {
        assert_eq!(info, "Path=x");
        fs::rename(file, d.join("back")).map_err(|e| e.to_string())
    });
    assert_eq!(restored, Ok(()));
    assert!(d.join("back").exists() && !trash.info_of("item".as_ref()).exists());
    assert!(trash.restore("gone".as_ref(), |_, _| Ok(())).is_err());
}

#[test]
fn only_trashinfo_files_are_removed_as_orphans() {
    let d = crate::test_dir::TestDir::new("orphans");
    let base = d.join("Trash");
    crate::test_dir::write(base.join("info/gone.trashinfo"), 3);
    crate::test_dir::write(base.join("info/notes.txt"), 3);
    crate::test_dir::write(base.join("info/folder.trashinfo/keep"), 3);
    std::fs::create_dir_all(base.join("files")).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    for name in [
        "info/gone.trashinfo",
        "info/notes.txt",
        "info/folder.trashinfo",
    ] {
        std::fs::File::open(base.join(name))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    crate::safe_fs::trash::Trash::new(base.clone()).empty();
    assert!(!base.join("info/gone.trashinfo").exists());
    assert!(base.join("info/notes.txt").exists());
    assert!(base.join("info/folder.trashinfo/keep").exists());
}
