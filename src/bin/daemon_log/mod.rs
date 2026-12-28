//! Private, per-process output files for Unix daemon mode.
use std::{
    fs::{File, OpenOptions, remove_file},
    io,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

pub(super) struct LogPath(PathBuf);

impl LogPath {
    pub(super) fn create(extension: &str) -> io::Result<(Self, File)> {
        Self::open_with(|| PathBuf::from(format!("/tmp/overtls-{}.{extension}", uuid::Uuid::new_v4())))
    }

    fn open_with(mut next: impl FnMut() -> PathBuf) -> io::Result<(Self, File)> {
        for _ in 0..16 {
            let path = next();
            match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
                Ok(file) => return Ok((Self(path), file)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

impl Drop for LogPath {
    fn drop(&mut self) {
        let _ = remove_file(&self.0);
    }
}

#[test]
fn skips_existing_links_and_cleans_up() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (target, file) = LogPath::create("test").unwrap();
    file.set_len(12).unwrap();
    let link = target.0.with_extension("link");
    symlink(&target.0, &link).unwrap();
    let link = LogPath(link);
    let fresh = target.0.with_extension("out");
    let mut paths = [link.0.clone(), fresh.clone()].into_iter();
    let (guard, output) = LogPath::open_with(|| paths.next().unwrap()).unwrap();
    assert_eq!(file.metadata().unwrap().len(), 12);
    assert_eq!(output.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    drop(guard);
    assert!(!fresh.exists());
    assert!(link.0.is_symlink());
}
