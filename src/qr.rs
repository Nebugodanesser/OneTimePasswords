//! QR code decoding from image files and clipboard bitmaps.

use std::path::Path;

use image::DynamicImage;

/// Reads an image file and returns the text of every QR code it contains.
/// An empty vector means the image was readable but no QR code was found.
pub fn decode_file(path: &Path) -> Result<Vec<String>, String> {
    let image = image::open(path).map_err(|error| error.to_string())?;
    Ok(decode_image(image))
}

/// Decodes QR codes from encoded image bytes, such as PNG data read from the
/// clipboard.
pub fn decode_bytes(bytes: &[u8]) -> Result<Vec<String>, String> {
    let image = image::load_from_memory(bytes).map_err(|error| error.to_string())?;
    Ok(decode_image(image))
}

fn decode_image(image: DynamicImage) -> Vec<String> {
    let gray = image.to_luma8();
    let width = gray.width() as usize;
    let height = gray.height() as usize;
    if width == 0 || height == 0 {
        return Vec::new();
    }

    let pixels = gray.into_raw();
    let mut prepared =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| pixels[y * width + x]);
    let grids = prepared.detect_grids();
    let mut contents = Vec::new();
    for grid in grids {
        if let Ok((_meta, content)) = grid.decode() {
            contents.push(content);
        }
    }
    contents
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn qr_png(text: &str) -> Vec<u8> {
        let code = qrcode::QrCode::new(text.as_bytes()).unwrap();
        let image = code
            .render::<image::Luma<u8>>()
            .min_dimensions(240, 240)
            .quiet_zone(true)
            .build();
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(image)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn decodes_qr_from_png_bytes() {
        let text = "otpauth://totp/GitHub:alice?secret=L6M2Q6LTRO5YVJIR&issuer=GitHub";
        let contents = decode_bytes(&qr_png(text)).unwrap();
        assert_eq!(contents, vec![text.to_string()]);
    }

    #[test]
    fn image_without_qr_returns_no_contents() {
        let blank =
            DynamicImage::ImageLuma8(image::GrayImage::from_pixel(64, 64, image::Luma([255])));
        let mut bytes = Cursor::new(Vec::new());
        blank.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        assert!(decode_bytes(&bytes.into_inner()).unwrap().is_empty());
    }
}
