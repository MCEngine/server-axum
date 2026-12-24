//! The open sessions of MCAgentsChat, so a conversation follows a player from one game server
//! to the next. The id of a session is the UUID of the player, or of the server for the
//! console.

mod repository;
mod routes;

pub use routes::routes;
