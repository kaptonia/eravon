#![forbid(unsafe_code)]

pub mod address;
pub mod b64;
pub mod blossom;
pub mod book;
pub mod event;
pub mod file;
pub mod halt;
pub mod host;
pub mod hexs;
pub mod hidden;
#[cfg(feature = "net")]
pub mod http;
pub mod json;
pub mod key;
pub mod letter;
pub mod listen;
pub mod member;
pub mod moving;
#[cfg(feature = "net")]
pub mod net;
pub mod nip44;
pub mod observe;
pub mod outbox;
pub mod post;
pub mod refuse;
pub mod relay;
pub mod resting;
#[cfg(feature = "net")]
pub mod sha1;
pub mod table;
#[cfg(test)]
mod testkeys;
pub mod transcript;
pub mod wire;
pub mod wrap;
#[cfg(feature = "net")]
pub mod ws;

pub use refuse::Refusal;

pub const PROTOCOL: &str = "casepost/1";
pub const KEY_INFO: &str = "casepost/1 key";
pub const BINDING_HEAD: &str = "casepost/1 binding";
pub const KIND_LETTER: u32 = 1087;
pub const KIND_BINDING: u32 = 30047;
pub const KIND_WRAP: u32 = 1059;
pub const KIND_INBOX: u32 = 10050;
pub const KIND_FILES: u32 = 10063;
pub const KIND_AUTH: u32 = 22242;
pub const KIND_FILE_AUTH: u32 = 24242;
pub const TEXT_MAX: usize = 65535;
pub const MESSAGE_MAX: usize = 131072;
pub const FILE_MAX: u64 = 16 * 1024 * 1024;
pub const BACKDATE_MAX: u64 = 2 * 86_400;
pub const REPUBLISH_AFTER: u64 = 86_400;
