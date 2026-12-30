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
            whole: vec![],
        }),
        before: before.iter().map(Into::into).collect(),
        ruled: None,
    }
}

/// The same with these around it, as the person's own terminal has them.
pub fn among(mut program: Program, around: &[(&str, &str)]) -> Program {
    let path = program.around.path.clone();
    let mut whole = vec![("PATH".into(), std::env::join_paths(&path).unwrap())];
    whole.extend(
        around
            .iter()
            .map(|(name, value)| (name.into(), value.into())),
    );
    program.around = Arc::new(Around {
        path,
        said: vec![],
        whole,
    });
    program
}
