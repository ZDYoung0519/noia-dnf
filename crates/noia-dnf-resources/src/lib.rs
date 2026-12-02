#![doc = include_str!("../README.md")]
pub mod archive;
mod binary;
mod client;
mod compression;
mod error;
mod render;
pub mod unity;
pub mod wardrobe;

pub use client::{ActionValidation, ClientInfo, DnfResources, OpenOptions, ValidationReport};
pub use error::{Error, Result};
pub use render::{RenderedAnimation, RenderedFrame};
pub use unity::Texture;
pub use wardrobe::{
    ActionInfo, AnimationFrame, AppearanceLayer, AvatarSlot, BlendMode, Character, CharacterId,
    DrawCommand, IconReference, Item, ItemId, ItemQuery, Outfit, PreparedAnimation, SlotSelection,
};
