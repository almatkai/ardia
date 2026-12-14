use std::io::Cursor;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use ardia_fs::opened_file::{Links, read_regular};
use ardia_state::persistence::DataDir;
use ardia_theme::theme_art::ThemePhoto;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, imageops::FilterType};
use sha2::{Digest, Sha256};

const MAX_BYTES: u64 = 30 * 1024 * 1024;
const LONG_EDGE: u32 = 2560;
const FOLDER: &str = "ThemePhotos";

pub(crate) fn path(data_dir: &Path, file: &str) -> Option<PathBuf> {
    ThemePhoto::valid_file(file).then(|| data_dir.join(FOLDER).join(file))
}

pub(crate) fn import(data_dir: &Path, source: &Path) -> Result<String> {
    let input = read_regular(source, MAX_BYTES, Links::Refuse)
        .context("Choose a readable image up to 30 MB")?;
    let mut reader = ImageReader::new(Cursor::new(input)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(32_768);
    limits.max_image_height = Some(32_768);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    ensure!(
        decoder.total_bytes() <= 256 << 20,
        "Image is too large to decode"
    );
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    if image.width().max(image.height()) > LONG_EDGE {
        image = image.resize(LONG_EDGE, LONG_EDGE, FilterType::Triangle);
    }
    image.apply_orientation(orientation);
    let mut encoded = Vec::new();
    JpegEncoder::new_with_quality(&mut encoded, 88).encode_image(&image.into_rgb8())?;
    ensure!(
        encoded.len() as u64 <= MAX_BYTES,
        "Encoded photo is too large"
    );
    let hash = format!("{:x}", Sha256::digest(&encoded));
    let file = format!("{}.jpg", &hash[..16]);
    let folder = data_dir.join(FOLDER);
    crate::private_folder::ensure(&folder)?;
    DataDir::new(folder).write_atomic(&file, &encoded)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn stores_only_a_bounded_content_addressed_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source.png");
        image::RgbaImage::new(3000, 96).save(&source).unwrap();
        let file = import(root, &source).unwrap();
        assert_eq!(import(root, &source).unwrap(), file);
        let stored = path(root, &file).unwrap();
        assert_eq!(stored, root.join("ThemePhotos").join(&file));
        let bytes = fs::read(stored).unwrap();
        assert!(bytes.len() as u64 <= MAX_BYTES);
        let hash = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(file, format!("{}.jpg", &hash[..16]));
        assert_eq!(
            image::guess_format(&bytes).unwrap(),
            image::ImageFormat::Jpeg
        );
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!(decoded.width(), LONG_EDGE);
        assert_eq!(decoded.height(), 82);
        assert!(path(root, "../escape.jpg").is_none());
    }

    #[test]
    fn refuses_invalid_and_oversized_files_before_storing_anything() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let source = root.join("source.png");
        fs::write(&source, b"not a photo").unwrap();
        assert!(import(root, &source).is_err());
        image::RgbImage::new(10, 10).save(&source).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&source)
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert!(import(root, &source).is_err());
        assert!(!root.join(FOLDER).exists());
    }
}
