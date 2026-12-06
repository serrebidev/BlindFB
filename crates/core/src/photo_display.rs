//! Decode a downloaded photo into the viewer's display copy, off the UI
//! thread.
//!
//! The viewer used to run `image::open(...).to_rgba8()` inside its
//! results-timer handler: a 50 MP phone photo is hundreds of MB decoded
//! and seconds of frozen UI, with the screen reader silent throughout.
//! [`prepare`] runs on the photo worker thread instead (the download
//! already runs there): it decodes once, caps the long edge at
//! [`MAX_DISPLAY_EDGE`], and writes the pixels as raw RGBA to a sidecar
//! file. The UI then only reads those bytes and hands them to the bitmap
//! constructor — a memory copy, not a decode.
//!
//! The original downloaded file is untouched: Ctrl+S saves it and Ctrl+D
//! describes it, so capping the display copy loses nothing.

use crate::tf;
use patois::t;
use std::path::{Path, PathBuf};

/// Longest edge, in pixels, of the viewer's display copy. A photo at the
/// cap decodes to at most 4096 × 4096 × 4 = 64 MiB of RGBA.
pub const MAX_DISPLAY_EDGE: u32 = 4096;

/// A ready-to-show display copy: raw RGBA pixels in a file, with their size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPhoto {
    /// File holding exactly `width * height * 4` bytes of RGBA, row by row.
    pub rgba_path: PathBuf,
    pub width: u32,
    pub height: u32,
}

/// Dimensions of a `width` × `height` image scaled so its long edge is at
/// most `max_edge`, aspect ratio preserved. Images already within the cap
/// keep their size; a scaled side never drops below 1 px.
pub fn capped_dimensions(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= max_edge || long == 0 || max_edge == 0 {
        return (width, height);
    }
    let scale = f64::from(max_edge) / f64::from(long);
    let scaled = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (scaled(width), scaled(height))
}

/// Decode `source`, downscale it to the display cap, and write the raw
/// RGBA pixels to `rgba_path`. Runs on a worker thread, never the UI.
pub fn prepare(source: &Path, rgba_path: &Path) -> Result<DisplayPhoto, String> {
    let decoded = image::open(source)
        .map_err(|e| tf!("The photo could not be opened: {error}", error = e))?;
    let (width, height) = capped_dimensions(decoded.width(), decoded.height(), MAX_DISPLAY_EDGE);
    let rgba = if (width, height) == (decoded.width(), decoded.height()) {
        decoded.to_rgba8()
    } else {
        // Triangle is a good speed/quality balance for a one-off downscale
        // of a photograph on a worker thread.
        decoded
            .resize_exact(width, height, image::imageops::FilterType::Triangle)
            .to_rgba8()
    };
    debug_assert_eq!((rgba.width(), rgba.height()), (width, height));
    std::fs::write(rgba_path, rgba.as_raw())
        .map_err(|e| tf!("The photo could not be saved: {error}", error = e))?;
    Ok(DisplayPhoto {
        rgba_path: rgba_path.to_path_buf(),
        width,
        height,
    })
}

/// Read back a display copy written by [`prepare`], checking the byte
/// count matches the stated dimensions before the caller builds a bitmap
/// from it (a truncated or stale sidecar must fail, not show garbage).
pub fn read_rgba(display: &DisplayPhoto) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(&display.rgba_path)
        .map_err(|e| tf!("The photo could not be opened: {error}", error = e))?;
    let expected = (display.width as usize)
        .checked_mul(display.height as usize)
        .and_then(|pixels| pixels.checked_mul(4));
    if expected != Some(raw.len()) {
        return Err(t("The photo could not be opened."));
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageBuffer, Rgba};

    #[test]
    fn dimensions_within_cap_are_unchanged() {
        assert_eq!(capped_dimensions(800, 600, MAX_DISPLAY_EDGE), (800, 600));
        assert_eq!(
            capped_dimensions(4096, 4096, MAX_DISPLAY_EDGE),
            (4096, 4096)
        );
        assert_eq!(capped_dimensions(4096, 10, MAX_DISPLAY_EDGE), (4096, 10));
        assert_eq!(capped_dimensions(0, 0, MAX_DISPLAY_EDGE), (0, 0));
    }

    #[test]
    fn landscape_is_capped_on_its_long_edge() {
        assert_eq!(
            capped_dimensions(8192, 4096, MAX_DISPLAY_EDGE),
            (4096, 2048)
        );
        assert_eq!(capped_dimensions(5000, 1000, MAX_DISPLAY_EDGE), (4096, 819));
    }

    #[test]
    fn portrait_is_capped_on_its_long_edge() {
        assert_eq!(
            capped_dimensions(3000, 6000, MAX_DISPLAY_EDGE),
            (2048, 4096)
        );
    }

    #[test]
    fn extreme_panorama_keeps_a_visible_short_edge() {
        let (width, height) = capped_dimensions(100_000, 100, MAX_DISPLAY_EDGE);
        assert_eq!(width, 4096);
        assert_eq!(height, 4);
        let (width, height) = capped_dimensions(u32::MAX, 1, MAX_DISPLAY_EDGE);
        assert_eq!(width, 4096);
        assert_eq!(height, 1);
    }

    fn save_test_image(dir: &Path, name: &str, width: u32, height: u32) -> PathBuf {
        let path = dir.join(name);
        let image = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(
            width,
            height,
            Rgba([10, 20, 30, 255]),
        ));
        image.save(&path).unwrap();
        path
    }

    #[test]
    fn prepare_writes_raw_rgba_at_original_size_when_small() {
        let dir = std::env::temp_dir().join(format!("blindfb-display-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = save_test_image(&dir, "small.png", 64, 32);
        let rgba_path = dir.join("small.rgba");
        let display = prepare(&source, &rgba_path).unwrap();
        assert_eq!((display.width, display.height), (64, 32));
        let raw = read_rgba(&display).unwrap();
        assert_eq!(raw.len(), 64 * 32 * 4);
        assert_eq!(&raw[..4], &[10, 20, 30, 255]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_downscales_over_the_cap() {
        let dir =
            std::env::temp_dir().join(format!("blindfb-display-test-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = save_test_image(&dir, "big.png", 5000, 1000);
        let rgba_path = dir.join("big.rgba");
        let display = prepare(&source, &rgba_path).unwrap();
        assert_eq!((display.width, display.height), (4096, 819));
        assert_eq!(read_rgba(&display).unwrap().len(), 4096 * 819 * 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_rejects_a_missing_or_corrupt_source() {
        let dir = std::env::temp_dir();
        assert!(prepare(&dir.join("blindfb-no-such-photo.png"), &dir.join("x.rgba")).is_err());
        let corrupt = dir.join(format!("blindfb-corrupt-{}.png", std::process::id()));
        std::fs::write(&corrupt, b"not an image").unwrap();
        assert!(prepare(&corrupt, &dir.join("y.rgba")).is_err());
        let _ = std::fs::remove_file(&corrupt);
    }

    #[test]
    fn read_rgba_rejects_a_truncated_display_copy() {
        let path =
            std::env::temp_dir().join(format!("blindfb-truncated-{}.rgba", std::process::id()));
        std::fs::write(&path, [0u8; 12]).unwrap();
        let display = DisplayPhoto {
            rgba_path: path.clone(),
            width: 2,
            height: 2,
        };
        assert!(read_rgba(&display).is_err());
        let _ = std::fs::remove_file(&path);
    }
}
