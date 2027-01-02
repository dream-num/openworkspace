use super::*;
use crate::testing::Folder;
use base64::{Engine, engine::general_purpose::STANDARD};
use ows_client::testing::{answer, workspace};
use ring::{
    digest,
    signature::{Ed25519KeyPair, KeyPair},
};

/// An isolated installation, without a client session or a system service.
fn installed_server() -> (Folder, Local) {
    let folder = Folder::new("local-maintenance");
    let local = Local::at(folder.0.join("server"));
    fs::create_dir_all(local.program()).unwrap();
    fs::write(local.program().join("start.mjs"), "").unwrap();
    fs::create_dir_all(local.data().join("team/files")).unwrap();
    fs::write(local.data().join("team/files/one"), "content").unwrap();
    fs::write(local.data().join("local.json"), "{}").unwrap();
    fs::write(local.team_marker(), "{}").unwrap();
    (folder, local)
}

#[test]
fn an_offline_backup_leaves_out_host_state_and_never_overwrites_a_previous_copy() {
    let (folder, local) = installed_server();
    let backup = Maintenance::Backup(folder.0.clone());
    assert!(local.maintain(&Maintenance::Backup(local.data())).is_err());
    local.maintain(&backup).unwrap();
    let copy = folder.0.join("Open Workspace Backup");
    assert!(copy.join("local.json").is_file());
    assert!(!copy.join("lock").exists());
    assert!(!copy.join("team/team-access.json").exists());
    assert!(local.sharing());
    fs::write(local.data().join("team/files/one"), "changed").unwrap();
    assert_eq!(
        local.maintain(&backup).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        fs::read_to_string(copy.join("team/files/one")).unwrap(),
        "content"
    );
}

#[test]
fn an_uninstall_cannot_take_the_backup_with_the_client() {
    let (folder, local) = installed_server();
    let client = folder.0.join("client");
    let package = folder.0.join("application");
    let destination = |path: &Path| local.backup_outside(path, &client, Some(&package));
    for path in [&local.root, &client, &package] {
        let nested = path.join("nested");
        fs::create_dir_all(&nested).unwrap();
        for unsafe_folder in [path, &nested] {
            assert_eq!(
                destination(unsafe_folder).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }
    assert_eq!(
        destination(&folder.0).unwrap(),
        folder.0.canonicalize().unwrap().join(BACKUP_FOLDER)
    );
}

#[test]
fn uninstall_keeps_content_but_never_restores_team_access_without_consent() {
    let (folder, local) = installed_server();
    let other = folder.0.join("standalone");
    fs::write(&other, "unrelated").unwrap();
    fs::write(local.data().join("local-host.json"), "old process").unwrap();
    local.maintain(&Maintenance::Stop).unwrap();
    assert!(!local.has_host() && local.sharing());
    assert!(local.program().exists());
    local
        .maintain(&Maintenance::Remove { data: false })
        .unwrap();
    assert!(!local.sharing() && !local.program().exists());
    assert!(local.data().join("team/files/one").is_file());
    local.maintain(&Maintenance::Remove { data: true }).unwrap();
    assert!(!local.root.exists());
    assert_eq!(fs::read_to_string(other).unwrap(), "unrelated");
}

#[test]
fn removal_waits_for_the_current_server_to_drain_before_touching_its_files() {
    let (_folder, local) = installed_server();
    let lock = rusqlite::Connection::open(local.data().join("lock")).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let id = "d43cb485-973e-43af-b6b9-641cdbdf8148";
    let host = serde_json::json!({ "stop": id });
    fs::write(local.data().join("local-host.json"), host.to_string()).unwrap();
    let request = local.data().join(format!("stop-{id}"));
    let retiring = local.clone();
    let remove = thread::spawn(move || retiring.maintain(&Maintenance::Remove { data: false }));
    let until = Instant::now() + Duration::from_secs(5);
    while !request.exists() && Instant::now() < until {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(request.exists() && local.sharing() && local.program().exists());
    drop(lock);
    remove.join().unwrap().unwrap();
    assert!(!request.exists() && !local.has_host());
    assert!(!local.program().exists() && local.has_data());
}

/// Stands in for Node.js and for `start.mjs`, and says what the first line of the data says it should.
#[cfg(unix)]
const NODE: &str = r#"#!/bin/sh
while [ $# -gt 0 ]; do
  case "$1" in --data) data="$2" ;; --port) port="$2" ;; --sample) sample=yes ;; esac
  shift
done
[ "$(cat "$data/taken" 2>/dev/null)" = "$port" ] && { echo '{"failed":"port"}'; exit 1; }
[ -e "$data/newer" ] && { echo '{"failed":"data"}'; exit 1; }
[ -e "$data/broken" ] && { echo '{"failed":"other","detail":"no such table"}'; exit 1; }
echo '{"step":"starting"}'
echo 'something else'
[ -n "$sample" ] && { echo '{"step":"sample"}'; echo sample >> "$data/made"; }
echo "{\"ready\":{\"address\":\"http://127.0.0.1:$port\",\"version\":\"1\"}}"
cat > /dev/null
echo ended >> "$data/made"
"#;

fn key() -> (Ed25519KeyPair, String) {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let public = STANDARD.encode(pair.public_key().as_ref());
    (pair, public)
}

/// A description of an archive with these bytes, and its signature.
fn described(bytes: &[u8]) -> (String, String) {
    let hash = digest::digest(&digest::SHA256, bytes);
    let hash = hash.as_ref().iter().map(|byte| format!("{byte:02x}"));
    let package = |arch: &str| {
        serde_json::json!({
            "name": "open-workspace-local.tar.gz", "system": ows_client::SYSTEM, "arch": arch,
            "size": bytes.len(), "unpacked": 4096, "sha256": hash.clone().collect::<String>(),
        })
    };
    let manifest = serde_json::json!({
        "product": "open-workspace-local", "version": ows_client::VERSION,
        "packages": [package("another"), package(std::env::consts::ARCH)],
    })
    .to_string();
    let signature = STANDARD.encode(key().0.sign(manifest.as_bytes()).as_ref());
    (manifest, signature)
}

#[cfg(unix)]
fn archive(folder: &Path) -> Vec<u8> {
    use std::os::unix::fs::PermissionsExt;
    let made = folder.join("made");
    fs::create_dir_all(made.join("runtime")).unwrap();
    fs::write(made.join("runtime/node"), NODE).unwrap();
    let runs = fs::Permissions::from_mode(0o755);
    fs::set_permissions(made.join("runtime/node"), runs).unwrap();
    fs::write(made.join("start.mjs"), "").unwrap();
    let to = folder.join("made.tar.gz");
    let mut tar = Command::new("tar");
    tar.arg("-czf").arg(&to).arg("-C").arg(&made);
    assert!(
        tar.args(["runtime", "start.mjs"])
            .status()
            .unwrap()
            .success()
    );
    fs::read(to).unwrap()
}

/// Bytes as an answer with text has them: the stand-in for a server writes text.
fn offer(local: &Local, bytes: &[u8]) -> Offer {
    let (manifest, signature) = described(bytes);
    let (address, _asked) = workspace(vec![
        answer("200 OK", "", &manifest),
        answer("200 OK", "", &signature),
    ]);
    local
        .offer_of(&Client::default(), &address.at("/releases"), &key().1)
        .unwrap()
}

#[test]
fn only_what_was_signed_for_this_version_and_computer_is_offered() {
    let folder = Folder::new("local-offer");
    let local = Local::at(folder.0.join("local"));
    let (manifest, signature) = described(b"the workspace");
    let ask = |answers: Vec<(&str, &str)>, places: usize| {
        let answers = answers
            .iter()
            .map(|(status, body)| answer(status, "", body));
        let (address, asked) = workspace(answers.collect());
        let place = address.at("/releases");
        let offered = local.offer_of(
            &Client::default(),
            &[place.as_str()].repeat(places).join(" "),
            &key().1,
        );
        (offered, asked)
    };
    let good = [
        ("200 OK", manifest.as_str()),
        ("200 OK", signature.as_str()),
    ];
    let (offered, asked) = ask(good.into(), 1);
    let offered = offered.unwrap();
    assert_eq!((offered.size, offered.unpacked), (13, 4096));
    let first = asked.recv().unwrap();
    let place = format!("GET /releases/v{}/local.json ", ows_client::VERSION);
    assert!(first.starts_with(&place), "{first}");

    // Another place is asked where the first has none.
    let missing = ("404 Not Found", "");
    let (offered, _asked) = ask(vec![missing, missing, good[0], good[1]], 2);
    assert!(offered.is_ok());
    assert!(matches!(
        ask(vec![missing, missing], 1).0,
        Err(Failed::Missing)
    ));
    let other = manifest.replace(ows_client::VERSION, "0.0.7");
    let forged = [("200 OK", other.as_str()), good[1]];
    assert!(matches!(ask(forged.into(), 1).0, Err(Failed::Altered)));
}

#[test]
fn a_disk_without_room_is_told_before_anything_is_fetched() {
    let folder = Folder::new("local-full");
    let local = Local::at(folder.0.join("local"));
    let mut offer = offer(&local, b"the workspace");
    offer.unpacked = 1 << 60;
    let fetched = local.fetch(&Client::default(), &offer, |_| true);
    assert!(matches!(fetched, Err(Failed::Full { needs }) if needs > 1 << 60));
}

#[cfg(unix)]
#[test]
fn it_is_put_in_place_started_ended_and_taken_away() {
    let folder = Folder::new("local-run");
    let local = Local::at(folder.0.join("a local \u{5de5}\u{4f5c}\u{533a}"));
    assert!(local.here().is_none() && !local.has_data());
    let bytes = archive(&folder.0);
    let offer = offer(&local, &bytes);
    // The stand-in for a server writes text, so the archive is put there as an earlier try would have left it.
    fs::create_dir_all(&local.root).unwrap();
    fs::write(local.part(), &bytes).unwrap();
    local.fetch(&Client::default(), &offer, |_| true).unwrap();
    let mut told = vec![];
    let progress = |done| {
        told.push(done);
        true
    };
    local.install(&offer, true, progress).unwrap();
    assert_eq!(told.last(), Some(&(bytes.len() as u64)));
    assert_eq!(
        local.here().unwrap().version.to_string(),
        ows_client::VERSION
    );
    assert!(!local.part().exists());

    let steps = |local: &Local| {
        let mut steps = vec![];
        let running = local.start("zh-CN", "Asia/Shanghai", |step| {
            steps.push(step);
            true
        });
        running.map(|running| (running, steps))
    };
    let (mut running, said) = steps(&local).unwrap();
    assert_eq!(said, [Step::Starting, Step::Sample]);
    assert!(!running.has_ended());
    let address = running.address().clone();
    drop(running);
    let made = || fs::read_to_string(local.data().join("made")).unwrap();
    // It ended by itself, because nobody was there any more, and was not cut off.
    assert_eq!(made(), "sample\nended\n");

    // The sample is made once, and the address stays.
    let (running, said) = steps(&local).unwrap();
    assert_eq!((said, running.address()), (vec![Step::Starting], &address));
    drop(running);
    // Another program has its port by now.
    let port = address.name().rsplit_once(':').unwrap().1.to_owned();
    fs::write(local.data().join("taken"), port).unwrap();
    let (running, _) = steps(&local).unwrap();
    assert_ne!(*running.address(), address);
    let address = running.address().clone();
    drop(running);
    assert_eq!(*steps(&local).unwrap().0.address(), address);

    for (mark, why) in [("newer", "Data"), ("broken", "Ended(\"no such table\")")] {
        fs::write(local.data().join(mark), "").unwrap();
        assert_eq!(format!("{:?}", steps(&local).map(|_| ()).unwrap_err()), why);
        fs::remove_file(local.data().join(mark)).unwrap();
    }

    // A newer program leaves the work as it is, and brings no sample into it.
    fs::write(local.part(), &bytes).unwrap();
    local.install(&offer, true, |_| true).unwrap();
    assert_eq!(steps(&local).unwrap().1, [Step::Starting]);
    let held = local.held();
    assert!(held.program > 0 && held.data > 0);

    local
        .maintain(&Maintenance::Remove { data: false })
        .unwrap();
    assert!(local.here().is_none() && local.has_data());
    local.maintain(&Maintenance::Remove { data: true }).unwrap();
    assert!(!local.root.exists());
    local.maintain(&Maintenance::Remove { data: true }).unwrap();
}

#[cfg(unix)]
#[test]
fn what_is_no_archive_leaves_nothing_behind() {
    let folder = Folder::new("local-broken");
    let local = Local::at(folder.0.join("local"));
    let offer = offer(&local, b"the workspace");
    fs::create_dir_all(&local.root).unwrap();
    fs::write(local.part(), b"the workspace").unwrap();
    let installed = local.install(&offer, false, |_| true);
    assert!(
        matches!(installed, Err(Failed::Computer(_))),
        "{installed:?}"
    );
    assert!(local.here().is_none() && !local.root.join("program.new").exists());
    // One the person stopped is left as it was fetched.
    let stopped = local.install(&offer, false, |_| false);
    assert!(matches!(stopped, Err(Failed::Stopped)));
    assert!(local.part().exists());
    // Other bytes than those that were signed are thrown away.
    fs::write(local.part(), b"the workspacE").unwrap();
    let fetched = local.fetch(&Client::default(), &offer, |_| true);
    assert!(matches!(fetched, Err(Failed::Altered)) && !local.part().exists());
}
