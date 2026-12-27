use async_trait::async_trait;
use std::path::{Path, PathBuf};
use tokio::fs;

use domain::ports::{PathSource, StorageVerifier};

/// Verifies media paths against a read-only storage mount (e.g. `/mnt/Storage`).
#[derive(Clone)]
pub struct StorageProbe {
    storage_root: PathBuf,
}

impl StorageProbe {
    pub fn new(storage_root: PathBuf) -> Self {
        Self { storage_root }
    }
}

/// Translates container-specific mount paths into paths under `storage_root`:
/// Jellyfin maps `/media/...` to `<root>/media/...` and *arr maps `/data/...` to `<root>/...`.
pub fn translate_container_path(storage_root: &Path, source: PathSource, raw_path: &Path) -> PathBuf {
    if raw_path.starts_with(storage_root) {
        return raw_path.to_path_buf();
    }

    match source {
        PathSource::Jellyfin => {
            if let Ok(rel) = raw_path.strip_prefix("/media") {
                storage_root.join("media").join(rel)
            } else {
                raw_path.to_path_buf()
            }
        }
        PathSource::Arr => {
            if let Ok(rel) = raw_path.strip_prefix("/data") {
                storage_root.join(rel)
            } else {
                raw_path.to_path_buf()
            }
        }
    }
}

#[async_trait]
impl StorageVerifier for StorageProbe {
    async fn is_mount_ready(&self) -> bool {
        let media_dir = self.storage_root.join("media");
        match fs::metadata(&media_dir).await {
            Ok(meta) => meta.is_dir(),
            Err(_) => false,
        }
    }

    async fn verify_path(&self, source: PathSource, raw_path: &Path) -> Option<bool> {
        let host_path = translate_container_path(&self.storage_root, source, raw_path);
        match fs::try_exists(&host_path).await {
            Ok(exists) => Some(exists),
            Err(err) => {
                tracing::warn!(
                    path = %host_path.display(),
                    error = %err,
                    "failed to check path on storage mount"
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_jellyfin_and_arr_container_paths() {
        let root = Path::new("/mnt/Storage");

        assert_eq!(
            translate_container_path(
                root,
                PathSource::Jellyfin,
                Path::new("/media/movies/Matrix.mkv")
            ),
            PathBuf::from("/mnt/Storage/media/movies/Matrix.mkv")
        );

        assert_eq!(
            translate_container_path(
                root,
                PathSource::Arr,
                Path::new("/data/media/movies/Matrix.mkv")
            ),
            PathBuf::from("/mnt/Storage/media/movies/Matrix.mkv")
        );

        assert_eq!(
            translate_container_path(
                root,
                PathSource::Arr,
                Path::new("/mnt/Storage/media/series/Show")
            ),
            PathBuf::from("/mnt/Storage/media/series/Show")
        );
    }

    #[tokio::test]
    async fn detects_mount_readiness_and_existing_vs_missing_files() {
        let temp_root = std::env::temp_dir().join(format!("hubarr_storage_test_{}", std::process::id()));
        let movies_dir = temp_root.join("media/movies");
        let movie_file = movies_dir.join("Matrix.mkv");

        let _ = fs::remove_dir_all(&temp_root).await;
        fs::create_dir_all(&movies_dir).await.unwrap();
        fs::write(&movie_file, b"ok").await.unwrap();

        let probe = StorageProbe::new(temp_root.clone());
        assert!(probe.is_mount_ready().await);
        assert_eq!(
            probe
                .verify_path(PathSource::Jellyfin, Path::new("/media/movies/Matrix.mkv"))
                .await,
            Some(true)
        );
        assert_eq!(
            probe
                .verify_path(PathSource::Arr, Path::new("/data/media/movies/Missing.mkv"))
                .await,
            Some(false)
        );

        let _ = fs::remove_dir_all(&temp_root).await;
        assert!(!probe.is_mount_ready().await);
    }
}
