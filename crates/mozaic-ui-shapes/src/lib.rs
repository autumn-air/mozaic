mod blocks;
mod shape;

pub use blocks::{blocks_page, every_block, named_blocks};
pub use shape::{Case, Def, Field, Named, Shapes, Ty, shapes};

pub const UI_WIT: &str = include_str!("../../../wit/ui.wit");
