//! Operator service: a separate process that never links game rules, seeds or the game server.
pub mod application;
pub mod config;
pub mod domain;
pub mod http;
pub mod infra;
pub mod ports;
