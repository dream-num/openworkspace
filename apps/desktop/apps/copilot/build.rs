//! Takes the words of the page's app from its catalogs, as `page.json` names them, so that both say the same and
//! nothing is written twice: the assistant's own texts without those of the administration, and the names of the
//! capabilities its steps call, which are thousands. What only this client says is in `texts/`.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for language in ows_page::LANGUAGES {
        ows_page::write(language, ows_page::taken("../../../..", "texts", language));
    }
}
