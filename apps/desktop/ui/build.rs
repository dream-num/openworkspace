//! Reads the color tokens of the interface packs into one table (decision 0139, item 6): the client names roles, and
//! the packs say their colors. The files are those the page is drawn from. What the client has of its own, its first
//! palette and an accent that goes with each frame, lies over them, in `tokens/`.

use serde_json::Value;
use std::{collections::BTreeMap, env, fmt::Write, fs, path::Path};

/// The palettes: the id, the pack, the pack's palette where it is not its first, and the client's own files over them.
/// The first is what a new computer begins with.
const PALETTES: [(&str, &str, Option<&str>, Option<&str>); 6] = [
    ("clear", "slack", None, Some("clear")),
    ("slack", "slack", None, None),
    ("slack.slate", "slack", Some("slate"), Some("slate")),
    ("slack.emerald", "slack", Some("emerald"), Some("emerald")),
    ("slack.plum", "slack", Some("plum"), Some("plum")),
    ("google", "google", None, Some("google")),
];
/// The roles that no pack names, and what they are where the client's own files do not say.
const OWN: [(&str, &str); 2] = [
    // What is open in the list on the left. On the rail it is `chrome-selected`.
    ("side-selected", "chrome-selected"),
    ("on-side-selected", "on-chrome-selected"),
];
/// The roles the client draws with, as the packs name them.
const ROLES: [&str; 70] = [
    "page",
    "surface",
    "surface-hover",
    "on-surface",
    "on-avatar",
    "on-surface-variant",
    "outline",
    "outline-variant",
    "primary",
    "on-primary",
    "primary-container",
    "on-primary-container",
    "focus-ring",
    "error",
    "on-error",
    "error-container",
    "on-error-container",
    "chrome",
    "on-chrome",
    "chrome-container",
    "on-chrome-container",
    "chrome-selected",
    "on-chrome-selected",
    "chrome-hover",
    "side-selected",
    "on-side-selected",
    "surface-container",
    "surface-container-high",
    "secondary-container",
    "on-secondary-container",
    "success",
    "success-container",
    "on-success-container",
    "warning",
    "warning-container",
    "on-warning-container",
    "tertiary-container",
    "on-tertiary-container",
    "tertiary",
    "secondary",
    "content",
    "card",
    "card-outline",
    "card-hover",
    "divider",
    "divider-soft",
    "surface-container-low",
    "surface-tonal",
    "surface-container-highest",
    "on-surface-muted",
    "on-surface-disabled",
    "state-hover",
    "state-active",
    "item-highlight",
    "on-success",
    "inverse-surface",
    "on-inverse-surface",
    "inverse-primary",
    "scrim",
    "file-icon-document",
    "file-icon-sheet",
    "file-icon-slide",
    "file-icon-media",
    "file-icon-pdf",
    "file-icon-archive",
    "call-stage",
    "rich-text-green",
    "rich-text-yellow",
    "rich-text-red",
    "rich-text-blue",
];
/// The shades of a palette's main color, which the editors that the page draws are colored with.
const SHADES: [u16; 10] = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900];
/// How many colors a pack has for the names of people without a picture.
const AVATARS: usize = 8;

fn main() {
    let packs = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../../interfaces");
    println!("cargo:rerun-if-changed=build.rs");
    let mut out = String::from("#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Colors {\n");
    for role in ROLES {
        writeln!(out, "    pub {}: u32,", role.replace('-', "_")).unwrap();
    }
    // The same as the renderer takes them, for one palette and mode at a time.
    out.push_str("}\n#[derive(Clone, Copy)]\npub struct Paint {\n");
    for role in ROLES {
        writeln!(out, "    pub {}: gpui::Hsla,", role.replace('-', "_")).unwrap();
    }
    out.push_str("}\nimpl From<&Colors> for Paint {\n    fn from(colors: &Colors) -> Self {\n        Self {\n");
    for role in ROLES {
        let role = role.replace('-', "_");
        writeln!(out, "            {role}: gpui::rgba(colors.{role}).into(),").unwrap();
    }
    out.push_str("        }\n    }\n");
    writeln!(
        out,
        "}}\npub const PALETTES: [Palette; {}] = [",
        PALETTES.len()
    )
    .unwrap();
    println!("cargo:rerun-if-changed=tokens");
    for (id, pack, palette, own) in PALETTES {
        writeln!(out, "    Palette {{ id: {id:?},").unwrap();
        let (mut accent, mut worn, mut deep) = (vec![], vec![], false);
        for mode in ["light", "dark"] {
            let mut tokens = BTreeMap::new();
            let mut files = vec!["shared".to_owned(), mode.to_owned()];
            files.extend(palette.map(|palette| {
                if mode == "dark" {
                    format!("palette.{palette}.dark")
                } else {
                    format!("palette.{palette}")
                }
            }));
            let tokens_of = packs.join(pack).join("tokens");
            let mut paths: Vec<_> = files
                .iter()
                .map(|file| tokens_of.join(format!("{file}.tokens.json")))
                .collect();
            // The client's own, of which a palette has as many as it needs.
            let parts = own.iter().flat_map(|own| [(own, "shared"), (own, mode)]);
            for (own, part) in parts {
                let path = Path::new("tokens").join(format!("{own}.{part}.tokens.json"));
                paths.extend(path.exists().then_some(path));
            }
            for (role, like) in OWN {
                let like = Value::String(format!("{{color.{like}}}"));
                tokens.insert(format!("color.{role}"), like);
            }
            for path in paths {
                println!("cargo:rerun-if-changed={}", path.display());
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                collect(&serde_json::from_str(&text).unwrap(), "", &mut tokens);
            }
            accent = SHADES
                .map(|shade| color(&tokens, &format!("palette.primary.{shade}")) >> 8)
                .into();
            writeln!(out, "        {mode}: Colors {{").unwrap();
            for role in ROLES {
                writeln!(
                    out,
                    "            {}: {:#010x},",
                    role.replace('-', "_"),
                    color(&tokens, &format!("color.{role}"))
                )
                .unwrap();
            }
            writeln!(out, "        }},").unwrap();
            worn.push(wears(&tokens, mode == "dark", &mut deep));
        }
        writeln!(out, "        worn: [{}],", worn.join(", ")).unwrap();
        writeln!(out, "        accent: &[").unwrap();
        for (shade, color) in SHADES.iter().zip(accent) {
            writeln!(out, "            ({shade}, {color:#08x}),").unwrap();
        }
        writeln!(out, "        ] }},").unwrap();
    }
    out.push_str("];\n");
    // The same in every palette of a pack, and the client has one arrangement: the first pack's.
    let shared = packs.join(PALETTES[0].1).join("tokens/shared.tokens.json");
    let mut tokens = BTreeMap::new();
    let text = fs::read_to_string(&shared).unwrap();
    collect(&serde_json::from_str(&text).unwrap(), "", &mut tokens);
    writeln!(out, "pub const AVATARS: [u32; {AVATARS}] = [").unwrap();
    for at in 0..AVATARS {
        let ground = color(&tokens, &format!("palette.avatar.{at}"));
        writeln!(out, "    {ground:#010x},").unwrap();
    }
    out.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("palettes.rs"),
        out,
    )
    .unwrap();
    icons();
}

/// What each role becomes where an organization brings a color of its own, as a function of its shades: the page's rule,
/// `applyBrand` and `brandFollowers` of `interfaces/tools/tokens.mjs`. What is a shade of the palette's main color is
/// the same shade of the organization's. A frame that is deep in light takes the two darkest shades, and what is chosen
/// the pair that is read on it; a pale frame keeps its grey. Every shade but 600 has one lightness whatever the color,
/// so that a pair is read in every color or in none, and `palette.rs` tests them.
fn wears(tokens: &BTreeMap<String, Value>, dark: bool, deep: &mut bool) -> String {
    const WHITE: &str = "0xffffffff";
    let at = |role: &str| color(tokens, &format!("color.{role}"));
    let shade = |shade: u16, alpha: u32| {
        let at = SHADES.iter().position(|one| *one == shade).unwrap();
        format!("ramp[{at}] << 8 | {alpha:#04x}")
    };
    let channels = |color: u32| [24, 16, 8].map(|shift| color >> shift & 0xff);
    let colored = |color: u32| {
        let channels = channels(color);
        channels.iter().max().unwrap() - channels.iter().min().unwrap() > 20
    };
    let steps = SHADES.map(|step| color(tokens, &format!("palette.primary.{step}")) >> 8);
    // As it is in light, in both modes.
    *deep |= !dark && channels(at("chrome")).iter().sum::<u32>() < 3 * 0x80;
    let (chosen, ink) = if dark {
        (shade(700, 0xff), WHITE.to_owned())
    } else {
        (shade(100, 0xff), shade(900, 0xff))
    };
    let mut out = String::from("|colors, ramp| Colors {");
    for role in ROLES {
        let now = at(role);
        let ground = role.strip_prefix("on-").unwrap_or(role);
        let is_choice = ["chrome-selected", "side-selected"].contains(&ground);
        let follows = steps.iter().position(|step| *step == now >> 8);
        let follows = follows.map(|step| shade(SHADES[step], now & 0xff));
        let worn = match role {
            "chrome" if *deep => Some(shade(900, 0xff)),
            "chrome-container" if *deep => Some(shade(800, 0xff)),
            "on-chrome" if *deep => Some(WHITE.to_owned()),
            "on-chrome-container" if *deep => Some(shade(50, 0xff)),
            "chrome-hover" if *deep => Some("0xffffff1f".to_owned()),
            _ if is_choice && (*deep || colored(at(ground))) => Some(match role == ground {
                true => chosen.clone(),
                false => ink.clone(),
            }),
            // On a ground without a color, the palette's own ink is the main color, or a relative of it.
            _ if is_choice && role != ground && colored(now) && follows.is_none() => {
                Some(shade(if dark { 200 } else { 600 }, 0xff))
            }
            "on-primary-container" if follows.is_none() => {
                Some(shade(if dark { 100 } else { 700 }, 0xff))
            }
            _ => follows,
        };
        if let Some(worn) = worn {
            write!(out, " {}: {worn},", role.replace('-', "_")).unwrap();
        }
    }
    out.push_str(" ..*colors }");
    out
}

/// The icons of `icons/`, built into the client. `scripts/desktop-icons.mjs` copies them from Material Symbols.
fn icons() {
    println!("cargo:rerun-if-changed=icons");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("icons");
    let mut names: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .filter_map(|entry| {
            Some(
                entry
                    .unwrap()
                    .file_name()
                    .to_str()?
                    .strip_suffix(".svg")?
                    .to_owned(),
            )
        })
        .collect();
    names.sort();
    let mut out = String::from("pub static ICONS: &[(&str, &[u8])] = &[\n");
    for name in names {
        let path = folder.join(format!("{name}.svg"));
        writeln!(
            out,
            "    ({name:?}, include_bytes!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\npub static LARGE: &[(&str, &str)] = &[\n");
    let large = fs::read_to_string(folder.join("large.txt")).unwrap();
    for (name, path) in large.lines().filter_map(|line| line.split_once(' ')) {
        writeln!(out, "    ({name:?}, {path:?}),").unwrap();
    }
    out.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("icons.rs"),
        out,
    )
    .unwrap();
}

/// Every token by its path. A later file overrides an earlier one.
fn collect(group: &Value, path: &str, tokens: &mut BTreeMap<String, Value>) {
    for (name, entry) in group
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| !name.starts_with('$'))
    {
        let path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}.{name}")
        };
        match entry.get("$value") {
            Some(value) => drop(tokens.insert(path, value.clone())),
            None => collect(entry, &path, tokens),
        }
    }
}

/// A color as 0xRRGGBBAA, through the references that lead to it.
fn color(tokens: &BTreeMap<String, Value>, name: &str) -> u32 {
    let mut value = tokens
        .get(name)
        .unwrap_or_else(|| panic!("no pack color {name}"));
    for _ in 0..10 {
        let Some(reference) = value.as_str() else {
            break;
        };
        let to = reference.trim_matches(['{', '}']);
        value = tokens
            .get(to)
            .unwrap_or_else(|| panic!("{name} refers to {to}, which is not there"));
    }
    let hex = value["hex"]
        .as_str()
        .unwrap_or_else(|| panic!("{name} is no color"));
    let alpha = (value["alpha"].as_f64().unwrap_or(1.0) * 255.0).round() as u32;
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap() << 8 | alpha
}
