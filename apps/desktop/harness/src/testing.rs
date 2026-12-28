//! Programs that are pretended, for the tests of this crate and of what is built on it.

use crate::{Kind, Program, find::Around};
use std::{path::Path, sync::Arc};

/// The program at `path` as one of a kind. `before` stands before the arguments of every start.
pub fn program(kind: Kind, path: &Path, version: &str, before: &[&str]) -> Program {
    Program {
        kind,
        version: version.into(),
        path: path.into(),
        stamp: crate::find::stamp(path),
        around: Arc::new(Around {
            path: std::env::var_os("PATH")
                .map(|path| std::env::split_paths(&path).collect())
                .unwrap_or_default(),
            said: vec![],
        }),
        before: before.iter().map(Into::into).collect(),
        ruled: None,
    }
}
