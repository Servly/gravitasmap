//! The game-theme drawing of the plugin's HUD (hud.py: g_card, g_chip, g_banner) as a list of pieces, then painted.
pub mod anim;
pub mod bootfx;
pub mod fast;
pub mod font;
pub mod gdi;
pub mod paint;
pub mod pieces;
pub mod pieces_db;
pub mod pieces_wp;
pub mod place;
pub mod planes;
pub mod slots;
#[cfg(test)]
mod parity;
