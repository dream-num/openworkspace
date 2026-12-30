//! The client a workspace gives out (`desktopRoutes.release` of the contract). Nobody is signed in for it, and no
//! cookie goes with it: a package may come from where the project publishes it.

use crate::{
    Address, CallError, Client,
    api::{Answer, STALLED, header},
    transfer,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};
use ureq::{Body, http::Response};

const RELEASE: &str = "/workspace-api/desktop/release";
const PACKAGES: &str = "/workspace-api/desktop/packages";
/// From the workspace to the project's release, and from there to its store.
const REDIRECTS: usize = 4;

/// `DesktopRelease` of the contract: the manifest as it was signed, to the byte, and its signature.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Release {
    pub manifest: String,
    pub signature: Option<String>,
}

impl Client {
    /// What the workspace gives out, or nothing where it gives none.
    pub fn release(&self, address: &Address) -> Answer<Option<Release>> {
        let mut response = self.get(&address.at(RELEASE), 0)?;
        match response.status().as_u16() {
            200 => {}
            404 => return Ok(None),
            status => return Err(CallError::Unreadable(format!("{RELEASE}: {status}"))),
        }
        let text = response.body_mut().with_config().limit(256 * 1024);
        let text = text.read_to_string().map_err(|_| CallError::Offline)?;
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| CallError::Unreadable(format!("{RELEASE}: {error}")))
    }

    /// Fetches a package into a file, from the workspace or from where it leads. What arrives is not yet checked.
    pub fn package(
        &self,
        address: &Address,
        name: &str,
        to: &Path,
        progress: impl FnMut(u64, Option<u64>) -> bool,
    ) -> Answer<bool> {
        let at = address.at(&format!("{PACKAGES}/{name}"));
        let response = self.follow_from(&at, 0)?;
        if !response.status().is_success() {
            return Err(refused(&at, &response));
        }
        let length = header(&response, "content-length").and_then(|text| text.parse().ok());
        transfer::save(response.into_body().into_reader(), length, to, progress)
    }

    /// Reads a small file from where the project publishes its releases, or nothing where there is none.
    pub fn published(&self, at: &str) -> Answer<Option<String>> {
        let mut response = self.follow_from(at, 0)?;
        match response.status().as_u16() {
            200 => {}
            404 => return Ok(None),
            _ => return Err(refused(at, &response)),
        }
        let text = response.body_mut().with_config().limit(256 * 1024);
        let text = text.read_to_string().map_err(|_| CallError::Offline)?;
        Ok(Some(text))
    }

    /// Fetches a large file of a release, and goes on where an earlier try ended. What `to` holds is a part until this
    /// answers `true`, and it is not yet checked. `progress` hears how much is there and answers whether to go on.
    pub fn fetch_on(
        &self,
        at: &str,
        to: &Path,
        size: u64,
        mut progress: impl FnMut(u64) -> bool,
    ) -> Answer<bool> {
        let disk = |error: io::Error| CallError::Unreadable(error.to_string());
        // Not opened for appending: Windows empties no file that is.
        let mut file = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(to)
            .map_err(disk)?;
        let begin_again = |file: &mut File| file.set_len(0).and_then(|()| file.rewind());
        let mut had = file.seek(SeekFrom::End(0)).map_err(disk)?;
        if had > size {
            begin_again(&mut file).map_err(disk)?;
            had = 0;
        }
        while had < size {
            let response = self.follow_from(at, had)?;
            match response.status().as_u16() {
                206 => {}
                // It gives the whole file only.
                200 => {
                    begin_again(&mut file).map_err(disk)?;
                    had = 0;
                }
                _ => return Err(refused(at, &response)),
            }
            let (mut body, mut part) = (response.into_body().into_reader(), vec![0; 256 * 1024]);
            let begun = had;
            loop {
                if !progress(had) {
                    return Ok(false);
                }
                let read = match body.read(&mut part) {
                    Ok(0) => break,
                    Ok(read) => read,
                    // The way broke. What came is kept, and the next try goes on from there.
                    Err(_) => return Err(CallError::Offline),
                };
                file.write_all(&part[..read]).map_err(disk)?;
                had += read as u64;
                if had > size {
                    return Err(CallError::Unreadable(format!("{at}: larger than it says")));
                }
            }
            if had == begun {
                return Err(CallError::Offline);
            }
        }
        file.sync_all().map_err(disk)?;
        Ok(progress(had))
    }

    /// Asks for a file from its byte `from` on, and follows it to where it is kept.
    pub(crate) fn follow_from(&self, at: &str, from: u64) -> Answer<Response<Body>> {
        let mut at = at.to_owned();
        for _ in 0..=REDIRECTS {
            let response = self.get(&at, from)?;
            // Away from where it began only over TLS.
            let next = header(&response, "location").filter(|next| next.starts_with("https://"));
            match next {
                Some(next) if response.status().is_redirection() => at = next,
                _ => return Ok(response),
            }
        }
        Err(CallError::Unreadable(format!("{at}: led elsewhere")))
    }

    fn get(&self, at: &str, from: u64) -> Answer<Response<Body>> {
        let mut request = self.agent().get(at).header("Accept-Encoding", "identity");
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-"));
        }
        let request = request
            .config()
            .timeout_global(None)
            .timeout_recv_response(Some(STALLED))
            .timeout_per_read(Some(STALLED))
            .build();
        request.call().map_err(|_| CallError::Offline)
    }
}

fn refused(at: &str, response: &Response<Body>) -> CallError {
    CallError::Unreadable(format!("{at}: {}", response.status()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{answer, workspace};

    #[test]
    fn a_workspace_says_what_it_gives_out() {
        let (address, asked) = workspace(vec![
            answer(
                "200 OK",
                "",
                r#"{"manifest":"{}","signature":"c2ln","later":1}"#,
            ),
            answer("404 Not Found", "", "{}"),
        ]);
        let client = Client::default();
        let release = client.release(&address).unwrap().unwrap();
        assert_eq!(
            (release.manifest.as_str(), release.signature.as_deref()),
            ("{}", Some("c2ln"))
        );
        assert_eq!(client.release(&address), Ok(None));
        assert!(!asked.recv().unwrap().to_lowercase().contains("cookie"));
    }

    #[test]
    fn a_package_arrives_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!("ows-package-{}", crate::random::<6>()));
        std::fs::create_dir_all(&folder).unwrap();
        let to = folder.join("client.dmg");
        let (address, asked) = workspace(vec![
            answer("200 OK", "", "the package"),
            answer("302 Found", "Location: http://127.0.0.1/another\r\n", ""),
            "HTTP/1.1 200 OK\r\nContent-Length: 90\r\nConnection: close\r\n\r\ncut".into(),
        ]);
        let client = Client::default();
        assert_eq!(
            client.package(&address, "client.dmg", &to, |_, _| true),
            Ok(true)
        );
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "the package");
        assert!(
            asked
                .recv()
                .unwrap()
                .starts_with("GET /workspace-api/desktop/packages/client.dmg ")
        );
        // Another place without TLS is not followed, and half a file is none.
        for _ in 0..2 {
            assert!(
                client
                    .package(&address, "client.dmg", &to, |_, _| true)
                    .is_err()
            );
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_large_file_goes_on_where_it_was_interrupted() {
        let folder = std::env::temp_dir().join(format!("ows-fetch-{}", crate::random::<6>()));
        std::fs::create_dir_all(&folder).unwrap();
        let to = folder.join("workspace.part");
        let cut = "HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123";
        let (address, asked) = workspace(vec![
            cut.into(),
            answer("206 Partial Content", "", "456789"),
            answer("404 Not Found", "", ""),
            answer("200 OK", "", "abcdefghij"),
        ]);
        let (client, at) = (Client::default(), address.at("/workspace.tar.gz"));
        assert!(client.fetch_on(&at, &to, 10, |_| true).is_err());
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "0123");
        let mut heard = vec![];
        let fetched = client.fetch_on(&at, &to, 10, |had| {
            heard.push(had);
            true
        });
        assert_eq!(
            (fetched, heard.first(), heard.last()),
            (Ok(true), Some(&4), Some(&10))
        );
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "0123456789");
        let ranges = asked.recv().unwrap().contains("Range") as u8;
        assert_eq!(ranges, 0);
        let second = asked.recv().unwrap().to_ascii_lowercase();
        assert!(second.contains("range: bytes=4-"), "{second}");
        // What is whole is not asked for again.
        assert_eq!(client.fetch_on(&at, &to, 10, |_| true), Ok(true));
        assert_eq!(client.published(&at), Ok(None));
        // A server that knows no parts gives the whole, and it takes the place of the part.
        std::fs::write(&to, "0123").unwrap();
        assert_eq!(client.fetch_on(&at, &to, 10, |_| true), Ok(true));
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "abcdefghij");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
