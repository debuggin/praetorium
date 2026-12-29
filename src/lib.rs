//! Praetorium: a workbench that shows what AI agents have to do, what they know, what they do, and what they asked.

pub mod ask;
pub mod beyond;
pub mod boards;
pub mod container;
pub mod counters;
pub mod eyes;
pub mod held;
pub mod homes;
mod https;
pub mod index;
pub mod install;
pub mod limits;
pub mod live;
pub mod load;
pub mod mirror;
pub mod network;
pub mod office;
#[cfg(windows)]
mod panel;
pub mod plugins;
mod private;
pub mod readers;
pub mod run;
pub mod scan;
pub mod settings;
pub mod spoken;
pub mod tools;
pub mod used;
pub mod web;
#[cfg(windows)]
pub mod webview;
pub mod when;
mod window;
