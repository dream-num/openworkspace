//! The departments of the organization, as a field lists them: `listDepartments` of the page.

use gpui::SharedString;
use ows_api::organization::department_list::Department;
use ows_ui::fields::Offer;

/// Where a department is among the others: "Engineering › Platform". The workspace writes it like the path of a file.
pub fn path(one: &Department) -> String {
    let path = one.display_path.as_deref().unwrap_or(&one.name);
    let path = path.strip_prefix('/').unwrap_or(path);
    path.replace('/', " \u{203a} ")
}

/// All of them to choose one from, after what stands for none.
pub fn offers(all: &[Department], none: SharedString) -> Vec<Offer> {
    let mut offers = vec![Offer::new("", none)];
    offers.extend(all.iter().map(|one| Offer::new(&*one.id, path(one))));
    offers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_department_is_told_with_those_over_it() {
        let named = |path: Option<&str>| Department {
            id: "one".into(),
            name: "Platform".into(),
            display_path: path.map(str::to_owned),
            ..Default::default()
        };
        let told = |given: Option<&str>| path(&named(given));
        assert_eq!(
            told(Some("/Engineering/Platform")),
            "Engineering \u{203a} Platform"
        );
        assert_eq!(told(Some("/Platform")), "Platform");
        assert_eq!(told(None), "Platform");
        let offered = offers(&[named(Some("/Engineering/Platform"))], "None".into());
        let offered: Vec<_> = offered
            .iter()
            .map(|one| (&*one.value, &*one.text))
            .collect();
        assert_eq!(
            offered,
            [("", "None"), ("one", "Engineering \u{203a} Platform")]
        );
    }
}
