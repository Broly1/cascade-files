//! As categorias da tela e as regras de cada uma. Nenhum `match` aqui tem `_`:
//! uma categoria nova obriga a decidir cada regra.

/// Fecha os logs ativos, guarda 7 dias e apaga as pastas de um machine-id antigo
/// sem nada recente, que o journalctl não alcança.
const CLEAN_LOGS: &str = r#"journalctl --rotate && journalctl --vacuum-time=7d && if [ -r /etc/machine-id ]; then mid=$(tr -d ' \n\r' </etc/machine-id); for d in /var/log/journal/*/; do [ -d "$d" ] || continue; base=$(basename "$d"); if [ -n "$mid" ] && [ "$base" != "$mid" ] && [ -z "$(find "$d" -type f -mtime -7 2>/dev/null)" ]; then rm -rf "$d"; fi; done; fi"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Trash,
    Thumbnails,
    UserCache,
    Flatpak,
    UserTmp,
    FolderIcons,
    Apt,
    Pacman,
    Dnf,
    Logs,
}

impl Category {
    /// Na ordem em que aparecem na tela.
    pub(super) const ALL: [Self; 10] = [
        Self::Trash,
        Self::Thumbnails,
        Self::UserCache,
        Self::Flatpak,
        Self::UserTmp,
        Self::FolderIcons,
        Self::Apt,
        Self::Pacman,
        Self::Dnf,
        Self::Logs,
    ];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Trash => "trash",
            Self::Thumbnails => "thumbnails",
            Self::UserCache => "user_cache",
            Self::Flatpak => "flatpak_cache",
            Self::UserTmp => "user_tmp",
            Self::FolderIcons => "folder_icons",
            Self::Apt => "apt_cache",
            Self::Pacman => "pacman_cache",
            Self::Dnf => "dnf_cache",
            Self::Logs => "system_logs",
        }
    }

    pub(super) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|category| category.id() == id)
    }

    /// Comando das categorias que pedem senha; `None` nas demais.
    pub(super) fn root_command(self) -> Option<&'static str> {
        match self {
            Self::Apt => Some("apt-get clean"),
            Self::Pacman => Some(
                "if command -v paccache >/dev/null 2>&1; then paccache -rk1; else pacman -Sc --noconfirm; fi",
            ),
            Self::Dnf => Some("dnf clean packages"),
            Self::Logs => Some(CLEAN_LOGS),
            Self::Trash
            | Self::Thumbnails
            | Self::UserCache
            | Self::Flatpak
            | Self::UserTmp
            | Self::FolderIcons => {
                None
            }
        }
    }

    /// Esta linha de stderr, em minúsculas, é uma falha que o comando avisa e mesmo
    /// assim sai com 0? Avisos comuns, como os "W:" do APT, não são.
    pub(super) fn hidden_failure(self, line: &str) -> bool {
        match self {
            Self::Apt => line.starts_with("e:") || line.contains("problem unlinking"),
            Self::Pacman => line.starts_with("error:"),
            Self::Dnf => {
                line.starts_with("error:")
                    || line.starts_with("failed to ")
                    || line.starts_with("cannot remove ")
            }
            Self::Logs => line.starts_with("failed to "),
            Self::Trash
            | Self::Thumbnails
            | Self::UserCache
            | Self::Flatpak
            | Self::UserTmp
            | Self::FolderIcons => {
                false
            }
        }
    }

    /// Pastas medidas nas categorias do sistema, a partir da raiz.
    pub(super) fn system_dirs(self) -> &'static [&'static str] {
        match self {
            Self::Apt => &["var/cache/apt/archives"],
            Self::Pacman => &["var/cache/pacman/pkg"],
            Self::Dnf => &["var/cache/dnf", "var/cache/libdnf5"],
            Self::Logs => &["var/log/journal"],
            Self::Trash
            | Self::Thumbnails
            | Self::UserCache
            | Self::Flatpak
            | Self::UserTmp
            | Self::FolderIcons => &[],
        }
    }

    /// O sistema guarda parte do conteúdo (logs recentes, uma versão de cada
    /// pacote), então o tamanho mostrado é o máximo.
    pub(super) fn upper_bound(self) -> bool {
        matches!(self, Self::Logs | Self::Pacman | Self::Dnf)
    }

    /// O que pede senha é opcional. O de /tmp também, porque nem todo programa deixa
    /// ver quais arquivos está usando, e os ícones, que a pessoa escolheu.
    pub(super) fn default_selected(self) -> bool {
        self.root_command().is_none() && !matches!(self, Self::UserTmp | Self::FolderIcons)
    }

    pub(super) fn by_parts(self) -> bool {
        matches!(self, Self::Thumbnails | Self::UserCache | Self::Flatpak)
    }

    /// Em ~/.cache a parte inteira sai; nas demais a pasta fica, vazia.
    pub(super) fn removes_whole_entry(self) -> bool {
        self == Self::UserCache
    }
}
