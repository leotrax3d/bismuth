//! Stream Deck MK.2 (VID 0x0FD9, PID 0x0080): 5×3 keys, 72×72 JPEG rotated by 180°.

use super::model::{DeckModel, ImageFormat, KeyLayout};
use image::{RgbImage, codecs::jpeg::JpegEncoder, imageops};

pub const IMAGE_REPORT_LEN: usize = 1024;
pub const IMAGE_HEADER_LEN: usize = 8;
pub const IMAGE_PAYLOAD_LEN: usize = IMAGE_REPORT_LEN - IMAGE_HEADER_LEN;
const FEATURE_LEN: usize = 32;
const INPUT_OFFSET: usize = 4;
const KEYS: usize = 15;

#[derive(Debug, Clone, Copy, Default)]
pub struct Mk2;

/// Split `data` into 1024-byte image reports:
/// `[0x02, 0x07, key, is_last, len_lo, len_hi, page_lo, page_hi] + 1016 bytes payload`.
pub fn paginate(key: u8, data: &[u8]) -> Vec<Vec<u8>> {
    let pages = data.len().div_ceil(IMAGE_PAYLOAD_LEN).max(1);
    (0..pages)
        .map(|page| {
            let start = page * IMAGE_PAYLOAD_LEN;
            let end = (start + IMAGE_PAYLOAD_LEN).min(data.len());
            let chunk = &data[start.min(data.len())..end];
            let len = chunk.len() as u16;
            let page16 = page as u16;
            let mut report = vec![0u8; IMAGE_REPORT_LEN];
            report[..IMAGE_HEADER_LEN].copy_from_slice(&[
                0x02,
                0x07,
                key,
                u8::from(page + 1 == pages),
                len as u8,
                (len >> 8) as u8,
                page16 as u8,
                (page16 >> 8) as u8,
            ]);
            report[IMAGE_HEADER_LEN..IMAGE_HEADER_LEN + chunk.len()].copy_from_slice(chunk);
            report
        })
        .collect()
}

fn feature(bytes: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; FEATURE_LEN];
    r[..bytes.len()].copy_from_slice(bytes);
    r
}

impl DeckModel for Mk2 {
    fn name(&self) -> &'static str {
        "Stream Deck MK.2"
    }
    fn vendor_id(&self) -> u16 {
        super::ELGATO_VID
    }
    fn product_id(&self) -> u16 {
        0x0080
    }
    fn layout(&self) -> KeyLayout {
        KeyLayout { rows: 3, cols: 5, key_size: 72 }
    }
    fn image_format(&self) -> ImageFormat {
        ImageFormat::Jpeg
    }
    fn image_report_len(&self) -> usize {
        IMAGE_REPORT_LEN
    }
    fn input_report_len(&self) -> usize {
        512
    }
    fn feature_report_len(&self) -> usize {
        FEATURE_LEN
    }

    fn encode_key_image(&self, img: &RgbImage) -> Vec<u8> {
        let size = self.layout().key_size;
        let resized;
        let src = if img.dimensions() != (size, size) {
            resized = imageops::resize(img, size, size, imageops::FilterType::Triangle);
            &resized
        } else {
            img
        };
        let rotated = imageops::rotate180(src);
        let mut out = Vec::with_capacity(4096);
        JpegEncoder::new_with_quality(&mut out, 95)
            .encode_image(&rotated)
            .expect("JPEG encoding into memory cannot fail");
        out
    }

    fn image_reports(&self, key: u8, data: &[u8]) -> Vec<Vec<u8>> {
        paginate(key, data)
    }

    fn parse_input(&self, report: &[u8]) -> Option<Vec<bool>> {
        if report.first() != Some(&0x01) || report.len() < INPUT_OFFSET + KEYS {
            return None;
        }
        Some(report[INPUT_OFFSET..INPUT_OFFSET + KEYS].iter().map(|b| *b != 0).collect())
    }

    fn brightness_report(&self, percent: u8) -> Vec<u8> {
        feature(&[0x03, 0x08, percent.min(100)])
    }
    fn reset_report(&self) -> Vec<u8> {
        feature(&[0x03, 0x02])
    }
    fn firmware_report_id(&self) -> u8 {
        0x05
    }
    fn serial_report_id(&self) -> u8 {
        0x06
    }
    fn parse_string_report(&self, report_id: u8, report: &[u8]) -> String {
        let offset = if report_id == 0x05 { 6 } else { 2 };
        let bytes = report.get(offset..).unwrap_or_default();
        bytes
            .iter()
            .take_while(|b| **b != 0)
            .filter(|b| b.is_ascii_graphic() || **b == b' ')
            .map(|b| *b as char)
            .collect::<String>()
            .trim()
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8 + 1).collect()
    }

    fn reassemble(reports: &[Vec<u8>]) -> Vec<u8> {
        reports
            .iter()
            .flat_map(|r| {
                let len = r[4] as usize | (r[5] as usize) << 8;
                r[IMAGE_HEADER_LEN..IMAGE_HEADER_LEN + len].to_vec()
            })
            .collect()
    }

    #[test]
    fn single_page_exact_fit() {
        let d = data(IMAGE_PAYLOAD_LEN);
        let r = paginate(7, &d);
        assert_eq!(r.len(), 1);
        assert_eq!(&r[0][..8], &[0x02, 0x07, 7, 1, 0xF8, 0x03, 0, 0]);
        assert_eq!(reassemble(&r), d);
    }

    #[test]
    fn multi_page_headers() {
        let d = data(3000);
        let r = paginate(14, &d);
        assert_eq!(r.len(), 3);
        for (i, rep) in r.iter().enumerate() {
            assert_eq!(rep.len(), IMAGE_REPORT_LEN);
            assert_eq!(rep[0], 0x02);
            assert_eq!(rep[1], 0x07);
            assert_eq!(rep[2], 14);
            assert_eq!(rep[3], u8::from(i == 2));
            assert_eq!(rep[6] as usize | (rep[7] as usize) << 8, i);
        }
        // last page: 3000 - 2*1016 = 968 bytes, rest zero padded
        assert_eq!(r[2][4] as usize | (r[2][5] as usize) << 8, 968);
        assert!(r[2][IMAGE_HEADER_LEN + 968..].iter().all(|b| *b == 0));
        assert_eq!(reassemble(&r), d);
    }

    #[test]
    fn boundary_plus_one() {
        let d = data(IMAGE_PAYLOAD_LEN + 1);
        let r = paginate(0, &d);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0][3], r[1][3]), (0, 1));
        assert_eq!((r[1][4], r[1][5]), (1, 0));
        assert_eq!(reassemble(&r), d);
    }

    #[test]
    fn empty_data_is_one_final_page() {
        let r = paginate(3, &[]);
        assert_eq!(r.len(), 1);
        assert_eq!(&r[0][..8], &[0x02, 0x07, 3, 1, 0, 0, 0, 0]);
    }

    #[test]
    fn large_page_index_uses_high_byte() {
        let d = data(IMAGE_PAYLOAD_LEN * 300);
        let r = paginate(1, &d);
        assert_eq!(r.len(), 300);
        assert_eq!((r[299][6], r[299][7]), (299u16 as u8, 1));
        assert_eq!(reassemble(&r), d);
    }

    #[test]
    fn parse_input_reads_15_keys_from_offset_4() {
        let mut rep = vec![0u8; 512];
        rep[0] = 0x01;
        rep[4] = 1;
        rep[18] = 1;
        let keys = Mk2.parse_input(&rep).unwrap();
        assert_eq!(keys.len(), 15);
        assert!(keys[0] && keys[14]);
        assert_eq!(keys.iter().filter(|k| **k).count(), 2);
        rep[0] = 0x02;
        assert!(Mk2.parse_input(&rep).is_none());
    }

    #[test]
    fn feature_reports() {
        assert_eq!(&Mk2.brightness_report(150)[..3], &[0x03, 0x08, 100]);
        assert_eq!(Mk2.brightness_report(50).len(), 32);
        assert_eq!(&Mk2.reset_report()[..2], &[0x03, 0x02]);
    }

    #[test]
    fn encoded_image_is_rotated_jpeg() {
        // top-left red, rest black → after 180° rotation red ends up bottom-right
        let mut img = RgbImage::new(72, 72);
        for y in 0..36 {
            for x in 0..36 {
                img.put_pixel(x, y, image::Rgb([255, 0, 0]));
            }
        }
        let jpeg = Mk2.encode_key_image(&img);
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
        let decoded = image::load_from_memory(&jpeg).unwrap().to_rgb8();
        assert_eq!(decoded.dimensions(), (72, 72));
        assert!(decoded.get_pixel(60, 60)[0] > 200);
        assert!(decoded.get_pixel(10, 10)[0] < 50);
    }

    #[test]
    fn string_reports() {
        let mut fw = vec![0u8; 32];
        fw[0] = 0x05;
        fw[6..12].copy_from_slice(b"1.00.0");
        assert_eq!(Mk2.parse_string_report(0x05, &fw), "1.00.0");
        let mut sn = vec![0u8; 32];
        sn[0] = 0x06;
        sn[2..6].copy_from_slice(b"AB12");
        assert_eq!(Mk2.parse_string_report(0x06, &sn), "AB12");
    }
}
