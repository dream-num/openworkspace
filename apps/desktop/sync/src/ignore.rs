//! What the person does not want in step, by name: `node_modules`, `*.log`, `Team/build`. A rule keeps what is new on
//! one side from going to the other. What both sides have already goes on, as Dropbox does it: a rule never removes.

use crate::names::{self, System};

/// The person's rules, ready to be asked. `*` stands for any letters of a name and `?` for one.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    system: Option<System>,
    rules: Vec<Vec<Vec<char>>>,
}

/// A rule as it is kept: without what surrounds it, and none where nothing is left.
pub fn tidy(rule: &str) -> Option<String> {
    let names = rule.trim().split(['/', '\\']).map(str::trim);
    let names: Vec<&str> = names.filter(|name| !name.is_empty()).collect();
    (!names.is_empty()).then(|| names.join("/"))
}

impl Rules {
    pub fn new(rules: &[String], system: System) -> Self {
        let read = |rule: &String| {
            let rule = tidy(rule)?;
            let names = rule.split('/');
            Some(names.map(|name| letters(name, system)).collect())
        };
        Self {
            system: Some(system),
            rules: rules.iter().filter_map(read).collect(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
    /// Whether a rule is about the entry at this path itself. A rule of several names is about the last names of a
    /// path, wherever they stand.
    pub fn hold_back(&self, path: &str) -> bool {
        let Some(system) = self.system.filter(|_| !self.rules.is_empty()) else {
            return false;
        };
        let names: Vec<Vec<char>> = path.split('/').map(|name| letters(name, system)).collect();
        self.rules.iter().any(|rule| {
            let Some(first) = names.len().checked_sub(rule.len()) else {
                return false;
            };
            let mut pairs = rule.iter().zip(&names[first..]);
            pairs.all(|(rule, name)| fits(rule, name))
        })
    }
}

fn letters(name: &str, system: System) -> Vec<char> {
    names::key(name, system).chars().collect()
}

/// Whether a name fits a rule. Where letters after a `*` do not fit, the star takes one more.
fn fits(rule: &[char], name: &[char]) -> bool {
    let (mut at, mut read) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while read < name.len() {
        match rule.get(at) {
            Some('*') => {
                star = Some((at, read));
                at += 1;
            }
            Some(letter) if *letter == '?' || *letter == name[read] => {
                at += 1;
                read += 1;
            }
            _ => {
                let Some((from, taken)) = star else {
                    return false;
                };
                star = Some((from, taken + 1));
                (at, read) = (from + 1, taken + 1);
            }
        }
    }
    rule[at..].iter().all(|letter| *letter == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_is_about_names_wherever_they_stand() {
        let rules: Vec<String> = [
            "node_modules/",
            "*.log",
            "Team/build",
            "draft ?.txt",
            " ",
            "/",
        ]
        .map(Into::into)
        .to_vec();
        let mac = Rules::new(&rules, System::Mac);
        for path in [
            "My files/web/node_modules",
            "My files/a.LOG",
            "My files/.log",
            "My files/Team/Build",
            "Team/build",
            "My files/Draft 2.txt",
        ] {
            assert!(mac.hold_back(path), "{path}");
        }
        for path in [
            "My files/node_modules2",
            // What is in a folder follows the folder. The rule itself is not about it.
            "My files/node_modules/a.js",
            "My files/a.log.txt",
            "My files/build",
            "build",
            "My files/draft 12.txt",
            "",
        ] {
            assert!(!mac.hold_back(path), "{path}");
        }
        assert!(!Rules::new(&rules, System::Linux).hold_back("a.LOG"));
        assert!(!Rules::new(&[], System::Mac).hold_back("a.log"));
        assert!(!Rules::default().hold_back("a.log"));
        assert_eq!(tidy(r" \Team\ build / "), Some("Team/build".into()));
    }

    #[test]
    fn stars_take_as_much_as_they_have_to() {
        let fits = |rule: &str, name: &str| {
            let letters = |text: &str| text.chars().collect::<Vec<_>>();
            super::fits(&letters(rule), &letters(name))
        };
        for (rule, name, expected) in [
            ("*", "", true),
            ("a*c*e", "abcde", true),
            ("a*c*e", "acbce", true),
            ("*aab", "aaaab", true),
            ("*aab", "aaaa", false),
            ("a**b", "ab", true),
            ("?", "", false),
            ("", "a", false),
        ] {
            assert_eq!(fits(rule, name), expected, "{rule} {name}");
        }
    }
}
