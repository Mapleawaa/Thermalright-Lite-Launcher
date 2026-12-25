//! Talks to a screen over any byte transport.

use crate::Error;
use crate::protocol::{self, HandshakeReply, PACKET_LEN, Panel};

const CHUNK: usize = 16 * 1024;
const USB_PACKET: usize = 512;

/// One bulk OUT and one bulk IN endpoint. Implemented by the USB backend and
/// by a fake in tests.
pub trait Transport {
    /// Writes all of `data`. An empty slice sends a zero-length packet.
    fn write(&mut self, data: &[u8]) -> Result<(), Error>;
    /// Reads one transfer of at most `max` bytes.
    fn read(&mut self, max: usize) -> Result<Vec<u8>, Error>;
}

pub fn validate_jpeg(bytes: &[u8], panel: Panel) -> Result<(), Error> {
    if !bytes.starts_with(&[255, 216]) || !bytes.ends_with(&[255, 217]) {
        return Err(Error::NotJpeg);
    }
    let size =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Jpeg)
            .into_dimensions()?;
    if size != (panel.width, panel.height) {
        return Err(Error::Config("JPEG 与屏幕尺寸不符".into()));
    }
    Ok(())
}

pub struct Lcd<T: Transport> {
    transport: T,
    info: HandshakeReply,
    panel: Panel,
}

impl<T: Transport> Lcd<T> {
    pub fn connect(mut transport: T) -> Result<Self, Error> {
        transport.write(&protocol::handshake_request())?;
        let reply = transport.read(USB_PACKET)?;
        let info = protocol::parse_handshake(&reply)?;
        let panel = info.panel()?;
        Ok(Self {
            transport,
            info,
            panel,
        })
    }

    pub fn info(&self) -> &HandshakeReply {
        &self.info
    }

    pub fn panel(&self) -> Panel {
        self.panel
    }

    pub fn send_jpeg(&mut self, jpeg: &[u8]) -> Result<(), Error> {
        if jpeg.len() < 4 || jpeg[..2] != [0xFF, 0xD8] {
            return Err(Error::NotJpeg);
        }
        let header = protocol::frame_header(self.panel, jpeg.len())?;
        validate_jpeg(jpeg, self.panel)?;
        let mut wire = Vec::with_capacity(PACKET_LEN + jpeg.len());
        wire.extend_from_slice(&header);
        wire.extend_from_slice(jpeg);
        for chunk in wire.chunks(CHUNK) {
            self.transport.write(chunk)?;
        }
        // A transfer that ends exactly on a packet boundary needs a zero-length
        // packet, or the device keeps waiting for more data.
        if wire.len() % USB_PACKET == 0 {
            self.transport.write(&[])?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    #[derive(Default)]
    pub struct FakeScreen {
        pub writes: Vec<Vec<u8>>,
        pub reply: Vec<u8>,
    }

    impl FakeScreen {
        pub fn new(pm: u8) -> Self {
            let mut reply = vec![0u8; PACKET_LEN];
            reply[..4].copy_from_slice(&protocol::MAGIC);
            reply[4..12].copy_from_slice(b"SSCRM-V1");
            reply[24] = pm;
            reply[36] = 1;
            Self {
                writes: Vec::new(),
                reply,
            }
        }
    }

    impl Transport for &mut FakeScreen {
        fn write(&mut self, data: &[u8]) -> Result<(), Error> {
            self.writes.push(data.to_vec());
            Ok(())
        }
        fn read(&mut self, max: usize) -> Result<Vec<u8>, Error> {
            Ok(self.reply.iter().copied().take(max).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeScreen;
    use super::*;

    fn jpeg(len: usize) -> Vec<u8> {
        let mut j = crate::render::encode_jpeg(&image::RgbImage::new(480, 480), 70).unwrap();
        j.resize(len, 0);
        j[len - 2..].copy_from_slice(&[255, 217]);
        j
    }

    #[test]
    fn connect_sends_handshake_and_reads_panel() {
        let mut fake = FakeScreen::new(3);
        let lcd = Lcd::connect(&mut fake).unwrap();
        assert_eq!(lcd.info().model, "SSCRM-V1");
        assert_eq!(lcd.panel().width, 480);
        drop(lcd);
        assert_eq!(fake.writes, vec![protocol::handshake_request().to_vec()]);
    }

    #[test]
    fn pm7_only_accepts_sub2() {
        for sub in 0..=u8::MAX {
            let mut fake = FakeScreen::new(7);
            fake.reply[36] = sub;
            assert_eq!(Lcd::connect(&mut fake).is_ok(), sub == 2, "SUB {sub}");
            assert_eq!(fake.writes.len(), 1);
        }
    }

    #[test]
    fn panel_header_matches_encoded_picture() {
        use crate::render::{self, Fit, Rotation};
        let source = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            80,
            40,
            image::Rgb([255, 0, 0]),
        ));
        for (pm, sub, width) in [(3, 1, 480_u32), (7, 2, 640)] {
            for fit in [Fit::Fill, Fit::Fit, Fit::Stretch] {
                for rotation in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
                    let mut fake = FakeScreen::new(pm);
                    fake.reply[36] = sub;
                    let mut lcd = Lcd::connect(&mut fake).unwrap();
                    let panel = lcd.panel();
                    let rgb = render::prepare(&source, panel.width, panel.height, fit, rotation);
                    let jpeg = render::encode_jpeg(&rgb, 90).unwrap();
                    lcd.send_jpeg(&jpeg).unwrap();
                    let wire = fake.writes[1..].concat();
                    assert_eq!(&wire[8..12], &width.to_le_bytes());
                    assert_eq!(&wire[12..16], &480_u32.to_le_bytes());
                    assert_eq!(
                        &wire[60..64],
                        &u32::try_from(jpeg.len()).unwrap().to_le_bytes()
                    );
                    let decoded = render::decode(&wire[PACKET_LEN..]).unwrap().to_rgb8();
                    assert_eq!(decoded.dimensions(), (width, 480));
                    assert!(decoded.get_pixel(width / 2, 240)[0] > 240);
                    let sideways = matches!(rotation, Rotation::R90 | Rotation::R270);
                    assert_eq!(
                        decoded.get_pixel(4, 240)[0] < 10,
                        fit == Fit::Fit && sideways
                    );
                    assert_eq!(
                        decoded.get_pixel(width / 2, 4)[0] < 10,
                        fit == Fit::Fit && !sideways
                    );
                }
            }
        }
    }

    #[test]
    fn stale_square_frame_must_not_reach_wide_panel() {
        use crate::{config::Config, render};
        let cfg = Config::parse("width = 480").unwrap();
        let src = image::DynamicImage::ImageRgb8(image::RgbImage::new(8, 8));
        let cached = render::prepare(&src, cfg.width, cfg.height, cfg.fit, cfg.rotation());
        let mut fake = FakeScreen::new(7);
        fake.reply[36] = 2;
        let mut lcd = Lcd::connect(&mut fake).unwrap();
        let jpeg = render::encode_jpeg(&cached, 90).unwrap();
        assert!(lcd.send_jpeg(&jpeg).is_err());
        assert_eq!(fake.writes.len(), 1);
    }

    #[test]
    fn connect_refuses_unknown_panel() {
        let mut fake = FakeScreen::new(42);
        assert!(matches!(
            Lcd::connect(&mut fake),
            Err(Error::UnsupportedPanel { .. })
        ));
    }

    #[test]
    fn frame_is_header_plus_payload_in_chunks() {
        let mut fake = FakeScreen::new(3);
        let mut lcd = Lcd::connect(&mut fake).unwrap();
        let payload = jpeg(40_000);
        lcd.send_jpeg(&payload).unwrap();
        drop(lcd);
        let frame: Vec<u8> = fake.writes[1..].concat();
        assert_eq!(frame.len(), PACKET_LEN + payload.len());
        assert_eq!(&frame[PACKET_LEN..], payload.as_slice());
        assert!(fake.writes[1..].iter().all(|w| w.len() <= CHUNK));
        assert!(fake.writes.last().is_some_and(|w| !w.is_empty()));
    }

    #[test]
    fn zero_length_packet_on_exact_boundary() {
        let mut fake = FakeScreen::new(3);
        let mut lcd = Lcd::connect(&mut fake).unwrap();
        lcd.send_jpeg(&jpeg(USB_PACKET * 32 - PACKET_LEN)).unwrap();
        drop(lcd);
        assert!(fake.writes.last().is_some_and(Vec::is_empty));
    }

    #[test]
    fn non_jpeg_payload_is_refused() {
        let mut fake = FakeScreen::new(3);
        let mut lcd = Lcd::connect(&mut fake).unwrap();
        assert!(matches!(lcd.send_jpeg(b"PNG data"), Err(Error::NotJpeg)));
    }
}
