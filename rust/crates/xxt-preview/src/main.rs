//! `lumi-preview <cache folder>`: the Linux video preview host. Reads JSON lines on stdin and puts
//! one web view (WebKitGTK) into the window given by `show`:
//!
//!   {"op":"show","parent":<X11 window>,"url":"…","bounds":{"x":…,"y":…,"w":…,"h":…}}  → ok / error …
//!   {"op":"load","url":"…"}   {"op":"bounds","bounds":{…}}   {"op":"eval","js":"…"}   {"op":"hide"}
//!
//! Prints `ready` once GTK is up. Ends when stdin closes (the window quit or died). Only pages of
//! the window's local proxy (http://127.0.0.1:…) are opened; nothing opens new windows.

#[cfg(target_os = "linux")]
mod host;

fn main() {
    #[cfg(target_os = "linux")]
    std::process::exit(host::run());
    #[cfg(not(target_os = "linux"))]
    {
        eprintln!("lumi-preview is the Linux preview host");
        std::process::exit(2);
    }
}
