use super::*;
use crate::testing::Folder;
use base64::{Engine, engine::general_purpose::STANDARD};
use ows_client::{Address, Api, Client};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::env;

fn signed(version: &str, editor: &str, protocol: u32) -> (Release, String) {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).unwrap();
    let arch = env::consts::ARCH;
    let hash = "a".repeat(64);
    let manifest = serde_json::json!({
        "product":"open-workspace-preview","protocol":protocol,"version":version,"editorVersion":editor,
        "viewer":{"name":format!("viewer-{hash}.pack"),"sha256":hash,"size":240},
        "packages":[{
            "name":format!("import-{SYSTEM}-{arch}.br"),"system":SYSTEM,"arch":arch,
            "size":200,"sha256":hash,"executableSize":800,"executableSha256":hash
        }]
    })
    .to_string();
    let signature = Some(STANDARD.encode(pair.sign(manifest.as_bytes())));
    (
        Release {
            manifest,
            signature,
        },
        STANDARD.encode(pair.public_key()),
    )
}

#[test]
fn only_matching_signed_components_above_the_floor_can_be_run() {
    let (mut release, key) = signed("1.7.0", "1.7.0", 1);
    assert!(checked(&release, &key, "en-US").is_ok());
    assert!(checked(&release, "other", "en-US").is_err());
    release.manifest.push(' ');
    assert!(checked(&release, &key, "en-US").is_err());
    for (version, editor) in [("1.6.9", "1.6.9"), ("1.7.0", "1.7.1")] {
        assert!(matches!(
            checked(&signed(version, editor, 1).0, &key, "en-US"),
            Err(Stage::Incompatible)
        ));
    }
    assert!(matches!(
        checked(&signed("1.7.1", "1.7.1", 2).0, &key, "en-US"),
        Err(Stage::Incompatible)
    ));
    assert!(checked(&signed("1.7.1", "1.7.1", 1).0, &key, "en-US").is_ok());
}

#[test]
fn clearing_answers_preserves_offline_viewers_and_sign_out_removes_them() {
    let store = Store::in_memory();
    let account = "example someone";
    store.keep_bytes(account, "preview.viewer.code", b"viewer");
    store.keep_bytes(account, "preview.viewer.prior", b"older");
    for n in 0..30 {
        store.keep_bytes(account, &format!("preview.viewer.{n}"), b"L");
    }
    store.trim_viewers(
        account,
        &["preview.viewer.code".into(), "preview.viewer.prior".into()],
    );
    store.keep_bytes(account, "ordinary", b"abc");
    assert_eq!(store.held(), 3);
    store.clear();
    assert_eq!(store.held(), 0);
    assert_eq!(held(&store), 28);
    assert!(store.viewer("code").is_some() && store.viewer("prior").is_some());
    store.sign_out(account);
    assert!(store.viewer("code").is_none());
    store.keep_bytes(account, "preview.viewer.code", b"viewer");
    clear(&store);
    assert_eq!(held(&store), 0);
}

#[test]
#[ignore = "requires a signed release under OWS_TOUR/v<desktop-version> and OWS_PREVIEW_SAMPLE"]
fn signed_preview_cold_offline_and_tampered() {
    let folder = Folder::new("local-office");
    let store = Store::open(&folder.0).unwrap();
    let client = Client::default();
    let workspace = Address::parse(&env::var("OWS_TOUR").unwrap()).unwrap();
    let api = Api::new(&client, workspace.clone(), None, "en-US");
    let sample = env::var("OWS_PREVIEW_SAMPLE").unwrap();
    let path = Path::new(&sample);
    let account = "office grace";
    let cold =
        Library::for_account(store.clone(), account.into()).with_downloads(workspace.to_string());
    let downloaded = AtomicBool::new(false);
    let report = |stage| {
        if let Stage::Download(done, total) = stage {
            assert!(done <= total);
            if done == total {
                downloaded.store(true, Relaxed);
            }
        }
        true
    };
    let preview = cold.open(path, "en-US", &report).unwrap();
    assert!(downloaded.load(Relaxed));
    let read = |preview: &Preview| {
        let gate = Api::new(&client, preview.address.clone(), None, "en-US");
        let frame = gate
            .bytes(&format!("/client/local/{}", preview.id), 256 << 20)
            .unwrap()
            .1;
        assert!(frame.starts_with(b"UWIR"));
        assert!(gate.bytes("/client/local/unknown", 100).is_err());
        assert!(gate.bytes("/workspace-api/desktop/converter", 100).is_err());
        assert!(
            gate.bytes(&format!("/{}/index.html", preview.id), 1 << 20)
                .is_ok()
        );
    };
    read(&preview);
    drop(preview);
    let cached = Library::for_account(store.clone(), account.into()).with_downloads(String::new());
    let offline = cached
        .open(path, "en-US", &|stage| stage == Stage::Reading)
        .unwrap();
    read(&offline);
    assert!(matches!(
        cached.open(path, "en-US", &|_| false),
        Err(Stage::Stopped)
    ));
    let bad = folder.0.join("bad.xlsx");
    std::fs::write(&bad, b"broken archive").unwrap();
    assert!(matches!(
        cached.open(&bad, "en-US", &|_| true),
        Err(Stage::Broken)
    ));
    let mut container = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec();
    container.extend("EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&bad, container).unwrap();
    assert!(matches!(
        cached.open(&bad, "en-US", &|_| true),
        Err(Stage::Password)
    ));
    std::fs::File::create(&bad)
        .unwrap()
        .set_len((128 << 20) + 1)
        .unwrap();
    assert!(matches!(
        cached.open(&bad, "en-US", &|_| true),
        Err(Stage::TooLarge)
    ));
    let release = store.answer::<Release>(account, PAIR).unwrap();
    let (_, _, helper) = checked(&release, update::KEY.unwrap(), "en-US").unwrap();
    let exe = run::path(&store.place().unwrap(), &helper);
    let modified = exe.metadata().unwrap().modified().unwrap();
    store.clear();
    let other = cached.open(path, "de-DE", &|_| true).unwrap();
    assert_eq!(other.language, "en-US");
    read(&other);
    assert_eq!(exe.metadata().unwrap().modified().unwrap(), modified);
    let other_file = folder.0.join("changed.xlsx");
    std::fs::write(&other_file, b"new content").unwrap();
    assert!(matches!(
        ows_client::transfer::upload_preview(
            &api.left(),
            &other_file,
            &offline.digest,
            &Default::default(),
            |_, _| true
        ),
        Err(Stage::Changed)
    ));
    std::fs::remove_file(&exe).unwrap();
    std::fs::write(&exe, b"tampered").unwrap();
    assert!(matches!(
        cached.open(path, "en-US", &|_| true),
        Err(Stage::Invalid)
    ));
    assert!(!exe.exists());
    drop(cold.open(path, "en-US", &|_| true).unwrap());
    assert!(
        cached
            .open(path, "en-US", &|stage| stage == Stage::Reading)
            .is_ok()
    );
    let active = store.answer::<Release>(account, PAIR).unwrap();
    store.keep(account, PREVIOUS, &active);
    let mut corrupt = active;
    corrupt.manifest.push(' ');
    store.keep(account, PAIR, &corrupt);
    read(&cached.open(path, "en-US", &|_| true).unwrap());
    cold.stop();
    assert!(matches!(
        cold.open(path, "en-US", &|_| true),
        Err(Stage::Stopped)
    ));
    clear(&store);
    assert_eq!(held(&store), 0);
    assert!(!exe.exists());
    assert!(matches!(
        cached.open(path, "en-US", &|_| true),
        Err(Stage::Unsupported)
    ));
    assert_eq!(held(&store), 0);
}

#[test]
fn the_publisher_is_contacted_only_on_demand_and_a_failed_download_can_be_retried() {
    use ows_client::testing::{answer, workspace};
    let (release, key) = signed("1.7.0", "1.7.0", 1);
    let (address, asked) = workspace(vec![
        answer("404 Not Found", "", ""),
        answer("200 OK", "", &release.manifest),
        answer("200 OK", "", "bad-signature"),
    ]);
    let folder = Folder::new("missing-release");
    let store = Store::open(&folder.0).unwrap();
    let library = Library::for_account(store.clone(), "private-account".into())
        .with_downloads(address.to_string());
    assert!(matches!(
        library.prepare(&key, "en-US", &|_| false),
        Err(Stage::Stopped)
    ));
    assert!(asked.try_recv().is_err());
    assert!(matches!(
        library.prepare(&key, "en-US", &|_| true),
        Err(Stage::DownloadFailed)
    ));
    assert!(matches!(
        library.prepare(&key, "en-US", &|_| true),
        Err(Stage::Invalid)
    ));
    for name in ["converter.json", "converter.json", "converter.json.sig"] {
        let request = asked.recv().unwrap();
        assert!(request.starts_with(&format!("GET /v{}/{name} ", ows_client::VERSION)));
        assert!(!request.to_lowercase().contains("cookie:"));
        assert!(!request.to_lowercase().contains("authorization:"));
        assert!(!request.contains("private-account"));
    }
    assert!(store.answer::<Release>("private-account", PAIR).is_none());
}

#[test]
fn a_published_component_must_have_the_exact_signed_size_and_can_be_cancelled() {
    use ows_client::testing::{answer, workspace};
    let (address, asked) = workspace(vec![answer("200 OK", "", "test"); 4]);
    let client = Client::default();
    let url = address.at("/viewer.pack");
    assert_eq!(
        client.published_preview(&url, 4, |_| true).unwrap(),
        b"test"
    );
    assert!(matches!(
        client.published_preview(&url, 5, |_| true),
        Err(CallError::Offline)
    ));
    assert!(matches!(
        client.published_preview(&url, 3, |_| true),
        Err(CallError::Unreadable(_))
    ));
    assert!(matches!(
        client.published_preview(&url, 4, |_| false),
        Err(CallError::SignedOut)
    ));
    assert_eq!(asked.iter().count(), 4);
}

#[test]
#[ignore = "requires a signed release under OWS_TOUR/v<desktop-version> and OWS_PREVIEW_SAMPLE"]
fn signed_publisher_download_works_with_the_workspace_offline() {
    let folder = Folder::new("publisher");
    let store = Store::open(&folder.0).unwrap();
    let library = Library::for_account(store.clone(), "test reader".into())
        .with_downloads(env::var("OWS_TOUR").unwrap());
    let sample = env::var("OWS_PREVIEW_SAMPLE").unwrap();
    let path = Path::new(&sample);
    let preview = library.open(path, "en-US", &|_| true).unwrap();
    let offline = Library::for_account(store, "test reader".into())
        .with_downloads(String::new())
        .open(path, "en-US", &|stage| stage == Stage::Reading)
        .unwrap();
    assert_eq!(offline.digest, preview.digest);
}
