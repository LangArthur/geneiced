//! Profile pictures in a GEDZIP archive.

use std::fmt::Write as _;
use std::path::Path;

use geneiced_core::PictureFile;

/// Folder of the pictures in the archive, as GEDCOM 7 recommends.
const MEDIA_DIR: &str = "media/";

/// Name of a picture's entry in the archive.
pub(crate) fn archive_name(picture: &PictureFile) -> String {
    format!("{MEDIA_DIR}{}", picture.as_str())
}

/// The `FILE` payload of a picture: its entry name as a relative URL, with
/// the characters a URL cannot hold percent-encoded (the entry name itself
/// is not encoded).
pub(crate) fn file_path(picture: &PictureFile) -> String {
    let mut out = String::from(MEDIA_DIR);
    for byte in picture.as_str().bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            // Writing to a String cannot fail.
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The media type of a picture, from its extension. Pictures are always PNG
/// or JPEG files.
pub(crate) fn media_type(picture: &PictureFile) -> &'static str {
    let extension = Path::new(picture.as_str())
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(name: &str) -> PictureFile {
        PictureFile::new(name).expect("a valid file name")
    }

    #[test]
    fn pictures_go_in_the_media_folder() {
        let name = picture("3f2a-01.png");
        assert_eq!(archive_name(&name), "media/3f2a-01.png");
        assert_eq!(file_path(&name), "media/3f2a-01.png");
    }

    #[test]
    fn file_paths_are_percent_encoded() {
        let name = picture("été 1 #2.jpg");
        assert_eq!(archive_name(&name), "media/été 1 #2.jpg");
        assert_eq!(file_path(&name), "media/%C3%A9t%C3%A9%201%20%232.jpg");
    }

    #[test]
    fn media_types_follow_the_extension() {
        assert_eq!(media_type(&picture("a.png")), "image/png");
        assert_eq!(media_type(&picture("a.PNG")), "image/png");
        assert_eq!(media_type(&picture("a.jpg")), "image/jpeg");
        assert_eq!(media_type(&picture("a.jpeg")), "image/jpeg");
        assert_eq!(media_type(&picture("a.webp")), "application/octet-stream");
        assert_eq!(media_type(&picture("a")), "application/octet-stream");
    }
}
