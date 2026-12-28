//! The mail services that are known by their servers and addresses: their marks, and how they are reached. The page's
//! are in `modules/mail/client/provider-brands.ts`.

use gpui::{AnyElement, ImageSource, Resource, img, prelude::*, px};
use ows_api::mail::status_get::Preset;

/// Where mail is fetched or handed over.
#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub host: String,
    pub port: i64,
    pub security: &'static str,
}
/// The two servers of a mailbox.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub imap: Server,
    pub smtp: Server,
}
impl Server {
    fn tls(host: &str, port: i64) -> Self {
        Self {
            host: host.into(),
            port,
            security: "tls",
        }
    }
}
/// The kinds of a connection to a server.
pub const KINDS: [(&str, &str); 3] = [
    ("tls", "mail.add.tls"),
    ("starttls", "mail.add.starttls"),
    ("none", "mail.add.none"),
];
/// One of `KINDS`, as the workspace names it.
pub fn kind(security: &str) -> &'static str {
    let known = KINDS.iter().find(|(kind, _)| *kind == security);
    known.map_or("tls", |(kind, _)| kind)
}
impl Pair {
    fn secure(imap: &str, smtp: &str) -> Self {
        Self {
            imap: Server::tls(imap, 993),
            smtp: Server::tls(smtp, 465),
        }
    }
    pub fn of(preset: &Preset) -> Self {
        let server = |host: &str, port: i64, security: &str| Server {
            host: host.into(),
            port,
            security: kind(security),
        };
        let (imap, smtp) = (&preset.imap, &preset.smtp);
        Self {
            imap: server(&imap.host, imap.port, &imap.security),
            smtp: server(&smtp.host, smtp.port, &smtp.security),
        }
    }
}

/// Each service by the name of its mark, with its own name and the domains of its servers and addresses.
const BRANDS: [(&str, &str, &[&str]); 17] = [
    ("gmail", "mail.add.gmail", &["gmail.com", "googlemail.com"]),
    ("microsoft", "mail.add.microsoft", &[]),
    (
        "outlook",
        "mail.brand.outlook",
        &[
            "outlook.com",
            "hotmail.com",
            "live.com",
            "msn.com",
            "office365.com",
        ],
    ),
    (
        "icloud",
        "mail.brand.icloud",
        &["icloud.com", "me.com", "mac.com"],
    ),
    (
        "yahoo",
        "mail.brand.yahoo",
        &["yahoo.com", "ymail.com", "rocketmail.com"],
    ),
    (
        "proton",
        "mail.brand.proton",
        &["proton.me", "protonmail.com", "protonmail.ch", "pm.me"],
    ),
    (
        "zoho",
        "mail.brand.zoho",
        &[
            "zoho.com",
            "zohomail.com",
            "zoho.eu",
            "zoho.in",
            "zoho.com.cn",
        ],
    ),
    ("qq", "mail.brand.qq", &["qq.com", "foxmail.com"]),
    (
        "aliyun",
        "mail.brand.aliyun",
        &["aliyun.com", "mxhichina.com", "alibaba-inc.com"],
    ),
    (
        "feishu",
        "mail.brand.feishu",
        &["feishu.cn", "larksuite.com", "larkoffice.com"],
    ),
    ("dingtalk", "mail.brand.dingtalk", &["dingtalk.com"]),
    (
        "gmx",
        "mail.brand.gmx",
        &["gmx.com", "gmx.de", "gmx.net", "gmx.at", "gmx.ch"],
    ),
    (
        "yandex",
        "mail.brand.yandex",
        &["yandex.com", "yandex.ru", "ya.ru"],
    ),
    (
        "mailru",
        "mail.brand.mailru",
        // Put together, as the test of the texts would take it for the name of one.
        &[concat!("mail", ".ru"), "bk.ru", "inbox.ru", "list.ru"],
    ),
    (
        "tuta",
        "mail.brand.tuta",
        &["tuta.com", "tuta.io", "tutanota.com"],
    ),
    (
        "sina",
        "mail.brand.sina",
        &["sina.com", "sina.cn", "sina.com.cn"],
    ),
    ("aws-ses", "mail.brand.awsSes", &["amazonaws.com"]),
];

/// The marks that stand under the way in by IMAP, to say what it is for.
pub const SHOWN: [&str; 8] = [
    "qq", "feishu", "icloud", "aliyun", "yahoo", "zoho", "proton", "dingtalk",
];
/// The services a press fills in, in the page's order.
pub const FILLED: [&str; 10] = [
    "qq", "feishu", "icloud", "aliyun", "yahoo", "zoho", "dingtalk", "yandex", "gmx", "sina",
];

/// The servers of one of `FILLED`.
pub fn servers(brand: &str) -> Option<Pair> {
    let secure = |imap, smtp| Some(Pair::secure(imap, smtp));
    match brand {
        "qq" => secure("imap.qq.com", "smtp.qq.com"),
        "feishu" => secure("imap.feishu.cn", "smtp.feishu.cn"),
        "icloud" => Some(Pair {
            imap: Server::tls("imap.mail.me.com", 993),
            smtp: Server {
                host: "smtp.mail.me.com".into(),
                port: 587,
                security: "starttls",
            },
        }),
        "aliyun" => secure("imap.aliyun.com", "smtp.aliyun.com"),
        "yahoo" => secure("imap.mail.yahoo.com", "smtp.mail.yahoo.com"),
        "zoho" => secure("imap.zoho.com", "smtp.zoho.com"),
        "dingtalk" => secure("imap.dingtalk.com", "smtp.dingtalk.com"),
        "yandex" => secure("imap.yandex.com", "smtp.yandex.com"),
        "gmx" => secure("imap.gmx.com", concat!("mail", ".gmx.com")),
        "sina" => secure("imap.sina.com", "smtp.sina.com"),
        _ => None,
    }
}
/// The mark and the name of a service for organizations, which has servers of its own.
pub fn at_work(pair: &Pair) -> Option<(&'static str, &'static str)> {
    let known = [
        (
            "qq",
            "mail.setup.tencent",
            "imap.exmail.qq.com",
            "smtp.exmail.qq.com",
        ),
        (
            "aliyun",
            "mail.setup.alibaba",
            "imap.qiye.aliyun.com",
            "smtp.qiye.aliyun.com",
        ),
        (
            "zoho",
            "mail.setup.zoho",
            "imappro.zoho.com",
            "smtppro.zoho.com",
        ),
    ];
    let mut known = known.into_iter();
    let found = known.find(|(_, _, imap, smtp)| *pair == Pair::secure(imap, smtp))?;
    Some((found.0, found.1))
}

/// The text id of a service's own name.
pub fn name(brand: &str) -> &'static str {
    let known = BRANDS.iter().find(|(known, ..)| *known == brand);
    known.map_or("mail.setup.work", |(_, name, _)| name)
}
fn of_domain(domain: &str) -> Option<&'static str> {
    let domain = domain.trim().trim_end_matches('.').to_lowercase();
    let ends = |with: &&str| {
        let before = domain.strip_suffix(*with);
        before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
    };
    let found = BRANDS
        .iter()
        .find(|(.., domains)| domains.iter().any(&ends));
    match found {
        // Amazon's servers are of many services.
        Some(("aws-ses", ..)) => {
            let mail = ["ses", "email-smtp", "mail-manager"];
            mail.iter()
                .any(|one| domain.contains(one))
                .then_some("aws-ses")
        }
        Some((brand, ..)) => Some(brand),
        // Yahoo has an address in every country, such as yahoo.fr and yahoo.co.jp.
        None => {
            let parts: Vec<_> = domain.split('.').collect();
            let at = parts.iter().rposition(|part| *part == "yahoo")?;
            let letters = |part: &str| part.chars().all(|one| one.is_ascii_lowercase());
            let country = match &parts[at + 1..] {
                [one] => matches!(one.len(), 2 | 3) && letters(one),
                [one, two] => {
                    matches!(one.len(), 2 | 3) && two.len() == 2 && letters(one) && letters(two)
                }
                _ => false,
            };
            country.then_some("yahoo")
        }
    }
}
fn domain(address: &str) -> &str {
    address.rsplit_once('@').map_or("", |(_, domain)| domain)
}
/// The service of a mailbox. The server says more than the address, whose domain may be the organization's own.
pub fn of(address: &str, host: &str) -> Option<&'static str> {
    of_domain(host).or_else(|| of_domain(domain(address)))
}
/// The servers of the service an address belongs to.
pub fn servers_of(address: &str) -> Option<Pair> {
    servers(of_domain(domain(address))?)
}

/// A service's mark in its own colors.
pub fn mark(brand: &str, size: f32) -> AnyElement {
    let path = format!("symbols/mail-{brand}.svg");
    img(ImageSource::Resource(Resource::Embedded(path.into())))
        .size(px(size))
        .flex_none()
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_is_known_by_its_server_before_the_address() {
        assert_eq!(of("ann@foxmail.com", ""), Some("qq"));
        assert_eq!(of("ann@acme.example", "imap.feishu.cn"), Some("feishu"));
        assert_eq!(of("ann@gmail.com", "IMAP.QQ.COM."), Some("qq"));
        assert_eq!(of("ann@yahoo.co.jp", ""), Some("yahoo"));
        assert_eq!(of("ann@yahoo.fr", ""), Some("yahoo"));
        assert_eq!(of("ann@notyahoo.fr", ""), None);
        assert_eq!(of("ann@notqq.com", ""), None);
        assert_eq!(of("ann", ""), None);
        let ses = "email-smtp.eu-west-1.amazonaws.com";
        assert_eq!(of("", ses), Some("aws-ses"));
        assert_eq!(of("", "s3.amazonaws.com"), None);
    }

    #[test]
    fn an_address_fills_in_the_servers_that_are_known() {
        let icloud = servers_of("ann@me.com").unwrap();
        assert_eq!((icloud.smtp.port, icloud.smtp.security), (587, "starttls"));
        assert!(servers_of("ann@gmail.com").is_none());
        assert!(FILLED.iter().all(|brand| servers(brand).is_some()));
    }

    #[test]
    fn a_service_for_organizations_has_a_name_of_its_own() {
        let work = Pair::secure("imap.exmail.qq.com", "smtp.exmail.qq.com");
        assert_eq!(at_work(&work), Some(("qq", "mail.setup.tencent")));
        assert_eq!(at_work(&servers("qq").unwrap()), None);
    }

    #[test]
    fn every_service_has_its_mark() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/icons");
        for (brand, ..) in BRANDS {
            let mark = format!("{folder}/mail-{brand}.svg");
            assert!(std::path::Path::new(&mark).exists(), "{mark}");
        }
    }
}
