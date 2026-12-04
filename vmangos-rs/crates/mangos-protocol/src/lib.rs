//! Wire protocol types for the 1.12.1 client protocols.
//!
//! Packet buffer primitives (little-endian reads, NUL-terminated strings),
//! the packed auth packets, and SRP6 server math; [`world`] adds header
//! framing, `AuthCrypt`, `WorldPacket`, and session-entry packets;
//! [`update_fields`] adds the object-update field metadata over the
//! generated [`update_field_table`].

pub mod auth;
pub mod buffer;
pub mod opcode_table;
pub mod opcodes;
pub mod srp;
pub mod update_data;
pub mod update_field_table;
pub mod update_fields;
pub mod update_mask;
pub mod wnl;
pub mod wnl_ac_data;
pub mod world;
