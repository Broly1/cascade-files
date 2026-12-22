//! Execução de programas do sistema, dentro ou fora do sandbox do Flatpak.

use std::path::Path;
use std::process::Command;

/// Só o arquivo que o próprio Flatpak monta vale como prova: uma variável de
/// ambiente poderia ser posta por qualquer programa da sessão.
pub(crate) fn is_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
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
