//! Execução de programas do sistema, dentro ou fora do sandbox do Flatpak.

use std::ffi::OsString;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Só o arquivo que o próprio Flatpak monta vale como prova: uma variável de
/// ambiente poderia ser posta por qualquer programa da sessão.
pub(crate) fn is_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Onde o Flatpak (1.17 em diante) mostra a raiz do sistema. Dentro do sandbox,
/// "/" e pastas como /etc e /usr são as dele, não as do computador.
const HOST_ROOT: &str = "/run/host/root";

fn host_root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<&'static Path>> = OnceLock::new();
    *ROOT.get_or_init(|| {
        let root = Path::new(HOST_ROOT);
        (is_flatpak() && root.is_dir()).then_some(root)
    })
}

/// Por onde alcançar daqui um caminho do computador. A interface e os programas de
/// fora só conhecem o caminho real; este é para o que nós mesmos lemos e gravamos.
pub(crate) fn local_path(real: impl AsRef<Path>) -> PathBuf {
    let real = real.as_ref();
    match host_root() {
        Some(root) => reach(real, Path::new("/"), root),
        None => real.to_path_buf(),
    }
}

pub(crate) fn local_paths(real: &[String]) -> Vec<String> {
    let local = |path| local_path(path).to_string_lossy().to_string();
    real.iter().map(local).collect()
}

/// O contrário de `local_path`: o caminho que vale no computador.
pub(crate) fn real_path(local: &Path) -> PathBuf {
    match host_root() {
        Some(root) => outside(local, root),
        None => local.to_path_buf(),
    }
}

pub(crate) fn real_string(local: impl AsRef<Path>) -> String {
    real_path(local.as_ref()).to_string_lossy().to_string()
}

/// O que o sandbox já compartilha, como /home e /run/media, fica como está: por outro
/// caminho seria outra montagem, e mover um arquivo viraria copiar e apagar.
fn reach(real: &Path, sandbox: &Path, root: &Path) -> PathBuf {
    let Ok(inside) = real.strip_prefix("/") else {
        return real.to_path_buf();
    };
    if real.starts_with(root) {
        return real.to_path_buf();
    }
    let id = |path: PathBuf| std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    let mut walked = PathBuf::new();
    for part in inside.components() {
        walked.push(part);
        let here = id(sandbox.join(&walked));
        if here.is_some() && here == id(root.join(&walked)) {
            return real.to_path_buf();
        }
    }
    let (Some(folder), Some(name)) = (walked.parent(), walked.file_name()) else {
        return root.to_path_buf();
    };
    // Só as pastas do caminho: apagar ou renomear um link é com ele mesmo.
    follow(folder, root).join(name)
}

/// O arquivo ou a pasta a que `local` leva, para ler o que há lá. Um link do sistema
/// para "/usr/..." apontaria, daqui, para dentro do sandbox.
pub(crate) fn followed(local: &Path) -> PathBuf {
    match host_root().map(|root| (root, local.strip_prefix(root))) {
        Some((root, Ok(inside))) => follow(inside, root),
        _ => local.to_path_buf(),
    }
}

/// `inside`, a partir de `root`, com os links seguidos como se `root` fosse "/".
fn follow(inside: &Path, root: &Path) -> PathBuf {
    let parts = |path: &Path| -> Vec<OsString> {
        let plain = path
            .components()
            .filter(|c| !matches!(c, Component::RootDir));
        plain.rev().map(|c| c.as_os_str().to_owned()).collect()
    };
    let mut left = parts(inside);
    let mut done = PathBuf::new();
    let mut links = 0;
    while let Some(part) = left.pop() {
        if part == ".." {
            done.pop();
            continue;
        }
        if part == "." {
            continue;
        }
        done.push(part);
        let Ok(target) = std::fs::read_link(root.join(&done)) else {
            continue;
        };
        links += 1;
        // O mesmo limite do Linux, para links em círculo.
        if links > 40 {
            return root.join(inside);
        }
        if target.is_absolute() {
            done = PathBuf::new();
        } else {
            done.pop();
        }
        left.extend(parts(&target));
    }
    if done.as_os_str().is_empty() {
        return root.to_path_buf();
    }
    root.join(done)
}

fn outside(local: &Path, root: &Path) -> PathBuf {
    match local.strip_prefix(root) {
        Ok(inside) => Path::new("/").join(inside),
        Err(_) => local.to_path_buf(),
    }
}

const APPIMAGE_SANITIZE_ENV_VARS: &[&str] = &[
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "GIO_EXTRA_MODULES",
    "GIO_MODULE_DIR",
    "GDK_PIXBUF_MODULE_FILE",
    "GDK_PIXBUF_MODULEDIR",
    "GTK_PATH",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GSETTINGS_SCHEMA_DIR",
    "QT_PLUGIN_PATH",
    "QML2_IMPORT_PATH",
    "GST_PLUGIN_PATH",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SCANNER",
];

pub(crate) fn sanitize_appimage_env(cmd: &mut Command) {
    for var in APPIMAGE_SANITIZE_ENV_VARS {
        cmd.env_remove(var);
    }
    if let Ok(orig) = std::env::var("APPIMAGE_ORIG_LD_LIBRARY_PATH")
        && !orig.is_empty()
    {
        cmd.env("LD_LIBRARY_PATH", orig);
    }
}

fn command_for(program: &str, in_flatpak: bool) -> Command {
    if in_flatpak {
        // Caminho completo: por aqui passa também o pedido de senha.
        let mut c = Command::new("/usr/bin/flatpak-spawn");
        c.arg("--host").arg(program);
        return c;
    }
    let mut c = Command::new(program);
    if std::env::var_os("APPIMAGE").is_some() {
        sanitize_appimage_env(&mut c);
    }
    c
}

/// Um programa que roda no nosso próprio ambiente (no Flatpak, dentro do
/// sandbox). No AppImage, sem as bibliotecas embutidas: com elas, programas do
/// sistema como o `ffmpeg` podem nem abrir.
pub(crate) fn local_command(program: &str) -> Command {
    command_for(program, false)
}

pub(crate) fn host_command(program: &str) -> Command {
    command_for(program, is_flatpak())
}

/// O pkexec do sistema. Procurá-lo no PATH deixaria um programa do usuário se
/// passar por ele e pedir a senha.
fn pkexec_path() -> &'static str {
    const USUAL: &str = "/usr/bin/pkexec";
    const NIXOS: &str = "/run/wrappers/bin/pkexec";
    const GUIX: &str = "/run/privileged/bin/pkexec";
    if is_flatpak() {
        // Ele roda fora do sandbox, onde não dá para conferir o caminho.
        let nixos = Path::new("/run/host/etc/NIXOS").exists();
        return if nixos { NIXOS } else { USUAL };
    }
    [USUAL, NIXOS, GUIX]
        .into_iter()
        .find(|path| Path::new(path).exists())
        .unwrap_or(USUAL)
}

/// Um comando que pede a senha do administrador.
pub(crate) fn admin_command() -> Command {
    host_command(pkexec_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_root_is_reached_without_leaving_what_is_shared() {
        let base = std::env::temp_dir().join(format!("cascade-root-{}", std::process::id()));
        let (sandbox, root) = (base.join("sandbox"), base.join("root"));
        for dir in ["etc", "home/me", "run/media/me/usb", "run/lock", "var/tmp"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for dir in ["etc", "run", "var"] {
            std::fs::create_dir_all(sandbox.join(dir)).unwrap();
        }
        // Um link leva à mesma pasta, como a montagem que o Flatpak faz.
        for shared in ["home", "run/media"] {
            std::os::unix::fs::symlink(root.join(shared), sandbox.join(shared)).unwrap();
        }
        let reached = |path: &str| reach(Path::new(path), &sandbox, &root);

        for shared in [
            "/home",
            "/home/me/a.txt",
            "/run/media/me/usb/b",
            "cascade://trash",
        ] {
            assert_eq!(reached(shared), Path::new(shared));
        }
        assert_eq!(reached("/").as_os_str(), root.as_os_str());
        for own in ["/etc", "/etc/new", "/run", "/run/lock", "/var/tmp/x"] {
            let there = root.join(own.trim_start_matches('/'));
            assert_eq!(reached(own), there);
            assert_eq!(reached(&there.to_string_lossy()), there);
            assert_eq!(outside(&there, &root), Path::new(own));
        }
        assert_eq!(outside(&root, &root), Path::new("/"));

        let link = |target: &str, name: &str| {
            std::os::unix::fs::symlink(target, root.join(name)).unwrap();
        };
        std::fs::write(root.join("etc/real"), "x").unwrap();
        link("/etc", "conf");
        link("../../../etc/real", "var/near");
        link("/conf/real", "var/far");
        link("/var/loop", "var/loop");
        for to_real in ["var/near", "var/far", "conf/real", "etc/real"] {
            assert_eq!(follow(Path::new(to_real), &root), root.join("etc/real"));
        }
        assert_eq!(follow(Path::new("var/loop"), &root), root.join("var/loop"));
        // O link em si continua sendo ele; as pastas até lá são seguidas.
        assert_eq!(reached("/var/far"), root.join("var/far"));
        assert_eq!(reached("/conf/new"), root.join("etc/new"));
        assert_eq!(outside(Path::new("/home/me"), &root), Path::new("/home/me"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_password_prompt_never_comes_from_the_path() {
        for command in [admin_command(), command_for("pkexec", true)] {
            assert!(Path::new(command.get_program()).is_absolute());
        }
    }

    #[test]
    fn sanitize_appimage_env_strips_bundled_vars() {
        let mut cmd = Command::new("echo");
        cmd.env("LD_LIBRARY_PATH", "/tmp/.mount_Cascade/usr/lib");
        cmd.env(
            "GIO_EXTRA_MODULES",
            "/tmp/.mount_Cascade/usr/lib/gio/modules",
        );
        cmd.env("GTK_PATH", "/tmp/.mount_Cascade/usr/lib/gtk-3.0");
        sanitize_appimage_env(&mut cmd);
        let envs: Vec<_> = cmd.get_envs().collect();
        for var in ["LD_LIBRARY_PATH", "GIO_EXTRA_MODULES", "GTK_PATH"] {
            assert!(
                envs.iter().any(|(k, v)| *k == var && v.is_none()),
                "expected {var} to be removed"
            );
        }
    }
}
