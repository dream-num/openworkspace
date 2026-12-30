//! Keep the private microphone's Chinese request prefixes in step with the page and the host.

fn main() {
    let source = ows_page::read("../../../..", "platform/core/src/wake-name.ts");
    let words = ows_page::between(&source, "const REQUEST_STARTS = ", ";");
    let words: Vec<String> = serde_json::from_str(words).expect("Chinese request prefixes");
    let about = ows_page::text_after(&source, "const ABOUT_STARTS = ").expect("Report prefixes");
    println!("cargo:rustc-env=MEET_REQUEST_STARTS={}", words.join(" "));
    println!("cargo:rustc-env=MEET_ABOUT_STARTS={about}");
}
