//! Profile pictures, copied into the picture folder of their tree.
//!
//! When a picture is chosen, the original file is copied under a new name
//! (`<uuid>.png` or `<uuid>.jpg`) and never referenced again. A square
//! thumbnail, oriented and cropped to fill a card, is written next to it in
//! `thumbnails/`; the interface only draws thumbnails, so that large photos
//! never reach the graphics memory. Thumbnails are derived data: missing ones
//! are rebuilt when the tree is opened.
//!
//! Pictures are not deleted with the persons that use them, so that undoing
//! the change brings them back. The history is cleared when the tree closes,
//! so unused pictures are removed when the tree is opened again.

use std::collections::HashSet;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use geneiced_core::{FamilyTree, PictureFile};
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use uuid::Uuid;

use crate::error::{Result, StorageError};

/// Larger files are refused: a profile picture never needs this much.
pub const MAX_PICTURE_BYTES: u64 = 64 * 1024 * 1024;
/// Side of the square thumbnails, in pixels: a card picture at the largest
/// zoom.
pub const THUMBNAIL_SIZE: u32 = 160;
/// Larger images are refused rather than decoded.
const MAX_DIMENSION: u32 = 20_000;
const THUMBNAILS_DIR: &str = "thumbnails";
const PARTIAL_SUFFIX: &str = ".partial";

/// Path of the copy of a picture.
pub fn picture_path(pictures_dir: &Path, picture: &PictureFile) -> PathBuf {
    pictures_dir.join(picture.as_str())
}

/// Path of the thumbnail of a picture.
pub fn thumbnail_path(pictures_dir: &Path, picture: &PictureFile) -> PathBuf {
    let stem = Path::new(picture.as_str())
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(picture.as_str());
    pictures_dir
        .join(THUMBNAILS_DIR)
        .join(format!("{stem}.png"))
}

/// Copies the PNG or JPEG image at `source` into `pictures_dir` and writes
/// its thumbnail. Returns the name of the copy.
pub fn import_picture(pictures_dir: &Path, source: &Path) -> Result<PictureFile> {
    let bytes = read_limited(source)?;
    let format = match image::guess_format(&bytes) {
        Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg)) => format,
        _ => return Err(StorageError::UnsupportedPicture(source.to_owned())),
    };
    let image = decode(&bytes, format).map_err(|error| {
        tracing::warn!(path = %source.display(), %error, "picture cannot be decoded");
        StorageError::UnsupportedPicture(source.to_owned())
    })?;
    let extension = match format {
        ImageFormat::Png => "png",
        _ => "jpg",
    };
    let name = format!("{}.{extension}", Uuid::new_v4().hyphenated());
    let picture = PictureFile::new(name)
        .map_err(|error| StorageError::Corrupted(format!("generated picture name: {error}")))?;

    fs::create_dir_all(pictures_dir.join(THUMBNAILS_DIR))
        .map_err(|source| StorageError::io(pictures_dir, source))?;
    write_atomically(&picture_path(pictures_dir, &picture), &bytes)?;
    if let Err(error) = write_thumbnail(pictures_dir, &picture, &image) {
        // Do not leave a copy nobody uses.
        let _ = fs::remove_file(picture_path(pictures_dir, &picture));
        return Err(error);
    }
    tracing::info!(picture = picture.as_str(), "picture imported");
    Ok(picture)
}

fn read_limited(source: &Path) -> Result<Vec<u8>> {
    let file = fs::File::open(source).map_err(|error| StorageError::io(source, error))?;
    let mut bytes = Vec::new();
    file.take(MAX_PICTURE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| StorageError::io(source, error))?;
    if bytes.len() as u64 > MAX_PICTURE_BYTES {
        return Err(StorageError::PictureTooLarge(source.to_owned()));
    }
    Ok(bytes)
}

/// Decodes an image, upright according to its orientation metadata.
fn decode(bytes: &[u8], format: ImageFormat) -> image::ImageResult<DynamicImage> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn write_thumbnail(pictures_dir: &Path, picture: &PictureFile, image: &DynamicImage) -> Result<()> {
    let thumbnail = image.resize_to_fill(THUMBNAIL_SIZE, THUMBNAIL_SIZE, FilterType::CatmullRom);
    let mut encoded = Cursor::new(Vec::new());
    thumbnail
        .write_to(&mut encoded, ImageFormat::Png)
        .map_err(|error| StorageError::Corrupted(format!("thumbnail encoding: {error}")))?;
    write_atomically(&thumbnail_path(pictures_dir, picture), encoded.get_ref())
}

/// Writes a file under a temporary name, then renames it, so that a crash
/// never leaves a truncated picture.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(PARTIAL_SUFFIX);
    let partial = PathBuf::from(partial);
    fs::write(&partial, bytes).map_err(|source| StorageError::io(&partial, source))?;
    fs::rename(&partial, path).map_err(|source| {
        let _ = fs::remove_file(&partial);
        StorageError::io(path, source)
    })
}

/// Removes the pictures no person uses and rebuilds missing thumbnails.
/// Problems are logged: they never prevent a tree from opening.
pub(crate) fn tidy(pictures_dir: &Path, tree: &FamilyTree) {
    let used: HashSet<&str> = tree
        .persons()
        .filter_map(|person| person.picture.as_ref())
        .map(PictureFile::as_str)
        .collect();
    let thumbnails: HashSet<String> = used
        .iter()
        .filter_map(|name| PictureFile::new(*name).ok())
        .filter_map(|picture| {
            thumbnail_path(pictures_dir, &picture)
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
        })
        .collect();
    remove_unused(pictures_dir, |name| used.contains(name));
    remove_unused(&pictures_dir.join(THUMBNAILS_DIR), |name| {
        thumbnails.contains(name)
    });

    for name in used {
        let Ok(picture) = PictureFile::new(name) else {
            continue;
        };
        let original = picture_path(pictures_dir, &picture);
        if thumbnail_path(pictures_dir, &picture).is_file() {
            continue;
        }
        if !original.is_file() {
            tracing::warn!(picture = name, "picture file is missing");
            continue;
        }
        let rebuilt = fs::create_dir_all(pictures_dir.join(THUMBNAILS_DIR))
            .map_err(|source| StorageError::io(pictures_dir, source))
            .and_then(|()| read_limited(&original))
            .and_then(|bytes| {
                let format = image::guess_format(&bytes)
                    .map_err(|_| StorageError::UnsupportedPicture(original.clone()))?;
                decode(&bytes, format)
                    .map_err(|_| StorageError::UnsupportedPicture(original.clone()))
            })
            .and_then(|image| write_thumbnail(pictures_dir, &picture, &image));
        match rebuilt {
            Ok(()) => tracing::info!(picture = name, "thumbnail rebuilt"),
            Err(error) => tracing::warn!(picture = name, %error, "thumbnail cannot be rebuilt"),
        }
    }
}

/// Removes the files of `dir` whose name `keep` rejects.
fn remove_unused(dir: &Path, keep: impl Fn(&str) -> bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !is_file || keep(name) {
            continue;
        }
        match fs::remove_file(entry.path()) {
            Ok(()) => tracing::info!(file = name, "unused picture removed"),
            Err(error) => tracing::warn!(file = name, %error, "cannot remove an unused picture"),
        }
    }
}

#[cfg(test)]
mod tests {
    use geneiced_core::{Operation, Person, PersonId};
    use image::{Rgb, RgbImage};

    use super::*;

    fn write_png(path: &Path, width: u32, height: u32) {
        RgbImage::from_fn(width, height, |x, _| Rgb([(x % 256) as u8, 40, 90]))
            .save_with_format(path, ImageFormat::Png)
            .unwrap();
    }

    #[test]
    fn pictures_are_copied_with_a_square_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let pictures = dir.path().join("pictures");
        fs::create_dir_all(&pictures).unwrap();
        let source = dir.path().join("portrait.png");
        write_png(&source, 300, 200);

        let picture = import_picture(&pictures, &source).unwrap();
        assert!(picture.as_str().ends_with(".png"));
        assert_eq!(
            fs::read(picture_path(&pictures, &picture)).unwrap(),
            fs::read(&source).unwrap()
        );
        let thumbnail = image::open(thumbnail_path(&pictures, &picture)).unwrap();
        assert_eq!(
            (thumbnail.width(), thumbnail.height()),
            (THUMBNAIL_SIZE, THUMBNAIL_SIZE)
        );

        let jpeg = dir.path().join("photo.jpg");
        RgbImage::from_pixel(40, 60, Rgb([200, 10, 10]))
            .save_with_format(&jpeg, ImageFormat::Jpeg)
            .unwrap();
        let picture = import_picture(&pictures, &jpeg).unwrap();
        assert!(picture.as_str().ends_with(".jpg"));
    }

    #[test]
    fn other_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let text = dir.path().join("notes.png");
        fs::write(&text, "not a picture").unwrap();
        assert!(matches!(
            import_picture(dir.path(), &text),
            Err(StorageError::UnsupportedPicture(_))
        ));
        // A PNG signature followed by garbage cannot be decoded.
        let broken = dir.path().join("broken.png");
        fs::write(&broken, b"\x89PNG\r\n\x1a\nbroken").unwrap();
        assert!(matches!(
            import_picture(dir.path(), &broken),
            Err(StorageError::UnsupportedPicture(_))
        ));
        assert!(matches!(
            import_picture(dir.path(), &dir.path().join("missing.png")),
            Err(StorageError::Io { .. })
        ));
    }

    #[test]
    fn unused_pictures_are_removed_and_thumbnails_rebuilt() {
        let dir = tempfile::tempdir().unwrap();
        let pictures = dir.path().join("pictures");
        fs::create_dir_all(&pictures).unwrap();
        let source = dir.path().join("portrait.png");
        write_png(&source, 50, 50);
        let used = import_picture(&pictures, &source).unwrap();
        let unused = import_picture(&pictures, &source).unwrap();
        fs::write(pictures.join("leftover.png.partial"), b"x").unwrap();
        fs::remove_file(thumbnail_path(&pictures, &used)).unwrap();

        let mut tree = FamilyTree::new("Test", Person::new(PersonId::from_raw(1)));
        let root = tree.person(tree.root()).unwrap().clone();
        tree.apply(&Operation::UpdatePerson {
            new: Person {
                picture: Some(used.clone()),
                ..root.clone()
            },
            old: root,
        })
        .unwrap();
        tidy(&pictures, &tree);

        assert!(picture_path(&pictures, &used).is_file());
        assert!(thumbnail_path(&pictures, &used).is_file());
        assert!(!picture_path(&pictures, &unused).exists());
        assert!(!thumbnail_path(&pictures, &unused).exists());
        assert!(!pictures.join("leftover.png.partial").exists());
    }
}
