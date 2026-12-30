// Only unrelated account/presence event dependencies are stand-ins. Message and Id
// below are the real production module, including its wire deserializers.
#[macro_export]
macro_rules! translated { ($en:literal, $ru:literal, $($arg:tt)*) => { std::format!($en, $($arg)*) }; }
pub mod i18n { pub use crate::translated as format; }
pub mod auth { #[derive(Debug, Clone)] pub struct Secret; }
pub mod quests { #[derive(Debug, Clone)] pub enum QuestEvent {} }
#[path = "../../../src/model.rs"]
pub mod model;
#[path = "../../../src/components.rs"]
pub mod components;
