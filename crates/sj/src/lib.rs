//! The agent's side of SuperJam: a session shared with the player, the tools
//! an agent calls, and the MCP server that carries them.

pub mod block_spot;
pub mod convert;
pub mod ctx;
pub mod faustdoc;
pub mod guide;
pub mod handoff;
pub mod inst_tools;
pub mod mcp;
pub mod session;
pub mod jam_tools;
pub mod lineup_tool;
pub mod listing;
pub mod song_tools;
pub mod tone_tools;
pub mod tools;
pub mod track_change;
pub mod track_check;
pub mod track_review;
pub mod band_lane_tools;
pub mod split_tool;
pub mod parity_tools;
pub mod adopt;
pub mod library_tools;
pub mod track_measure;
pub mod track_tools;
pub mod master;
pub mod render_notes;
pub mod transport;
