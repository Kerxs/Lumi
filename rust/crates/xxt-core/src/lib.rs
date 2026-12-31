//! Lumi 课光 task engine, shared by the desktop and the phone.

#[macro_use]
pub mod log;
pub mod account;
pub mod aichat;
pub mod aiproviders;
pub mod answer;
pub mod captcha;
pub mod chaoxing;
pub mod cipher;
pub mod cloudmodels;
pub mod config;
pub mod cookies;
pub mod courses;
pub mod debugtools;
pub mod decode;
pub mod error;
pub mod event;
pub mod feedback;
pub mod font;
pub mod glasspane;
pub mod greeting;
pub mod homework;
pub mod hotpatch;
pub mod http;
pub mod images;
pub mod live;
pub mod manual;
pub mod matching;
pub mod net;
pub mod notification;
pub mod ocr;
pub mod palette;
pub mod paths;
pub mod pause;
#[cfg(feature = "promo")]
pub mod promo;
pub mod protocol;
pub mod release;
pub mod rules;
pub mod run;
pub mod scheduler;
pub mod schema;
pub mod screenread;
pub mod secret;
pub mod settings;
pub mod stop;
pub mod syskey;
pub mod telemetry;
#[cfg(test)]
pub(crate) mod testsrv;
pub mod util;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The version as people read it: a test build `1.1.0-Beta1` shows as `1.1.0 Beta1`.
pub fn display_version(v: &str) -> String {
    v.replacen('-', " ", 1)
}
