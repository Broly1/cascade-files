//! Erros que a interface traduz. Os comandos do Tauri devolvem texto, então o
//! código viaja como "error:<código>"; ver src/utils/userError.ts.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum UserError {
    NotInTrash,
    NoRestoreInfo,
    BadRestoreInfo,
    AmbiguousName,
}

impl From<UserError> for String {
    fn from(error: UserError) -> Self {
        let code = serde_json::to_value(error).unwrap_or_default();
        format!("error:{}", code.as_str().unwrap_or_default())
    }
}
