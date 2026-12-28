//! Erros que a interface traduz. Os comandos do Tauri devolvem texto, então o
//! código viaja como "error:<código>"; ver src/utils/userError.ts.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum UserError {
    InvalidName,
    NameTaken,
    NameTooLong,
    InvalidPath,
    InvalidDestination,
    IntoItself,
    TransferCancelled,
    /// Copiado, mas a origem não pôde ser apagada.
    SourceKept,
    /// O disco não confirmou que gravou a cópia, e a origem ficou.
    NotFlushed,
    TrashFailed,
    NotInTrash,
    NoRestoreInfo,
    BadRestoreInfo,
    AmbiguousName,
    Missing,
    NoPermission,
    ReadOnlyDisk,
    DiskFull,
    SpecialFile,
    EjectFailed,
    NoTerminal,
    LaunchFailed,
    BadFormat,
    NothingSelected,
    FileeMissing,
    FileeFailed,
    ConversionCancelled,
    UnsupportedImage,
    RotateFailed,
    UnknownFileType,
    ClipboardFailed,
    DiskInfoFailed,
}

impl From<UserError> for String {
    fn from(error: UserError) -> Self {
        let code = serde_json::to_value(error).unwrap_or_default();
        format!("error:{}", code.as_str().unwrap_or_default())
    }
}
