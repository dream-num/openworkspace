//! A release names its version, which is the workspace's, in `OWS_VERSION`. Any other build has the crate's.
//!
//! The release of the editors' SDK is the page's, so that raising it there raises it here.
fn main() {
    println!("cargo::rerun-if-env-changed=OWS_VERSION");
    let version = std::env::var("OWS_VERSION")
        .ok()
        .filter(|version| !version.is_empty());
    let version = version.unwrap_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap());
    println!("cargo::rustc-env=OWS_VERSION={version}");

    let files = "../../../platform/core/src/files.ts";
    println!("cargo::rerun-if-changed={files}");
    let page = std::fs::read_to_string(files).expect("the client is built inside its repository");
    let (_, after) = page
        .split_once("UNIVER_RELEASE = \"")
        .expect("the page names the release of its editors");
    let (release, _) = after.split_once('"').unwrap();
    println!("cargo::rustc-env=OWS_UNIVER_RELEASE={release}");
}
