use serde::{Deserialize, Serialize};
pub mod linux;
pub mod macos;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Linux,
    Macos,
}
impl Platform {
    pub fn current() -> Result<Self, String> {
        match std::env::consts::OS {
            "linux" => Ok(Self::Linux),
            "macos" => Ok(Self::Macos),
            os => Err(format!("unsupported platform: {os}")),
        }
    }
}
