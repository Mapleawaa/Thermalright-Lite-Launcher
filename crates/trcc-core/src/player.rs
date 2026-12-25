//! Keeps the screen showing the current frames. Sleeps until the next send is
//! due, so a still picture costs almost no CPU between sends.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::device::{Lcd, Transport};
use crate::frames::Frame;
use crate::{Error, clip::Clip};
use std::path::PathBuf;

const RETRY_AFTER: Duration = Duration::from_secs(3);

/// The screen falls back to its own default picture about 2 s after the last
/// frame, so the current frame is resent at least this often.
pub const REFRESH: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub enum Command {
    /// Show these frames, looping if there is more than one.
    Show(Vec<Frame>),
    Load(Option<PathBuf>),
    Reconnect,
    Clear,
    Pause,
    Resume,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Idle,
    Showing,
    Paused,
    Disconnected(String),
    Invalid(String),
}

/// `refresh` is the longest gap between sends; pass [`REFRESH`].
#[allow(clippy::too_many_lines)] // Keep scheduling and command transitions in one loop.
pub fn run<T, C, S>(
    mut connect: C,
    commands: &Receiver<Command>,
    refresh: Duration,
    mut on_status: S,
) where
    T: Transport,
    C: FnMut() -> Result<Lcd<T>, Error>,
    S: FnMut(&Status),
{
    let mut frames = Clip::memory(vec![]);
    let mut source = None;
    let mut loaded = None;
    let mut index = 0;
    let mut advance_at: Option<Instant> = None;
    let mut paused = false;
    let mut lcd: Option<Lcd<T>> = None;
    let mut due: Option<Instant> = None;
    let mut status = Status::Idle;
    let mut set_status = |s: Status, on_status: &mut S| {
        if s != status {
            status = s;
            on_status(&status);
        }
    };

    loop {
        let cmd = match due {
            Some(at) => match commands.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match commands.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            },
        };

        match cmd {
            Some(Command::Quit) => return,
            Some(Command::Show(f)) => {
                source = None;
                frames = Clip::memory(f);
                index = 0;
                advance_at = None;
                due = (!paused).then(Instant::now);
                continue;
            }
            Some(Command::Reconnect) => {
                lcd = None;
                due = Some(Instant::now());
                continue;
            }
            Some(Command::Load(path)) => {
                source = path;
                loaded = None;
                frames = Clip::memory(vec![]);
                due = Some(Instant::now());
                continue;
            }
            Some(Command::Clear) => {
                frames = Clip::memory(vec![]);
                source = None;
                due = None;
                set_status(Status::Idle, &mut on_status);
                continue;
            }
            Some(Command::Pause) => {
                paused = true;
                due = None;
                set_status(Status::Paused, &mut on_status);
                continue;
            }
            Some(Command::Resume) => {
                paused = false;
                due = Some(Instant::now());
                continue;
            }
            None => {}
        }

        if lcd.is_none() {
            match connect() {
                Ok(l) => lcd = Some(l),
                Err(e) => {
                    set_status(Status::Disconnected(e.to_string()), &mut on_status);
                    due = Some(Instant::now() + RETRY_AFTER);
                    continue;
                }
            }
        }

        let Some(device) = lcd.as_mut() else { continue };
        let width = device.panel().width;
        if let Some(dir) = &source
            && loaded != Some(width)
        {
            frames = Clip::memory(vec![]);
            match Clip::open(
                &dir.join(format!("{width}.bin")),
                dir.join("video").exists(),
            ) {
                Ok(clip) => {
                    frames = clip;
                    loaded = Some(width);
                    index = 0;
                    advance_at = None;
                }
                Err(e) => {
                    set_status(Status::Invalid(e.to_string()), &mut on_status);
                    due = None;
                    continue;
                }
            }
        }
        if paused || frames.count() == 0 {
            due = None;
            set_status(
                if paused { Status::Paused } else { Status::Idle },
                &mut on_status,
            );
            continue;
        }
        if advance_at.is_some_and(|t| Instant::now() >= t) {
            index = (index + 1) % frames.count();
            advance_at = None;
        }
        let sent = match frames.data(index) {
            Ok(bytes) => device.send_jpeg(bytes),
            Err(e) => {
                set_status(Status::Invalid(e.to_string()), &mut on_status);
                due = None;
                continue;
            }
        };
        match sent {
            Ok(()) => {
                set_status(Status::Showing, &mut on_status);
                let now = Instant::now();
                let mut next = now + refresh;
                if frames.count() > 1 {
                    let at = *advance_at.get_or_insert_with(|| now + frames.delay(index));
                    next = next.min(at);
                }
                due = Some(next);
            }
            Err(e @ (Error::Config(_) | Error::Image(_) | Error::NotJpeg)) => {
                due = None;
                set_status(Status::Invalid(e.to_string()), &mut on_status);
            }
            Err(e) => {
                lcd = None;
                set_status(Status::Disconnected(e.to_string()), &mut on_status);
                due = Some(Instant::now() + RETRY_AFTER);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{self, PACKET_LEN};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[derive(Clone, Default)]
    struct Shared {
        frames: Arc<Mutex<Vec<u8>>>,
        fail_writes: Arc<Mutex<bool>>,
        wide: Arc<Mutex<bool>>,
    }

    struct Fake(Shared);

    impl Transport for Fake {
        fn write(&mut self, data: &[u8]) -> Result<(), Error> {
            if *self.0.fail_writes.lock().unwrap() {
                return Err(Error::NotFound);
            }
            // The header's byte 4 is the command; a JPEG frame header marks one sent frame.
            if data.len() >= PACKET_LEN && data[..4] == protocol::MAGIC && data[4] == 2 {
                self.0.frames.lock().unwrap().push(data[data.len() - 3]);
            }
            Ok(())
        }
        fn read(&mut self, _: usize) -> Result<Vec<u8>, Error> {
            let mut r = vec![0u8; PACKET_LEN];
            r[..4].copy_from_slice(&protocol::MAGIC);
            if *self.0.wide.lock().unwrap() {
                r[24] = 7;
                r[36] = 2;
            } else {
                r[24] = 3;
            }
            Ok(r)
        }
    }

    fn frame(tag: u8, delay_ms: u64) -> Frame {
        Frame {
            jpeg: {
                static SAMPLE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
                let mut j = SAMPLE
                    .get_or_init(|| {
                        crate::render::encode_jpeg(&image::RgbImage::new(480, 480), 75).unwrap()
                    })
                    .clone();
                j.insert(j.len() - 2, tag);
                j
            },
            delay: Duration::from_millis(delay_ms),
        }
    }

    fn start(shared: &Shared) -> (mpsc::Sender<Command>, thread::JoinHandle<Vec<Status>>) {
        let (tx, rx) = mpsc::channel();
        let s = shared.clone();
        let h = thread::spawn(move || {
            let mut seen = Vec::new();
            run(
                || Lcd::connect(Fake(s.clone())),
                &rx,
                Duration::from_millis(30),
                |st| seen.push(st.clone()),
            );
            seen
        });
        (tx, h)
    }

    #[test]
    fn reconnect_selects_the_new_geometry() {
        let dir = std::env::temp_dir().join(format!("tll-reconnect-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (panel, tag) in [(protocol::COMPAT, 48), (protocol::PRIMARY, 64)] {
            let mut file = std::fs::File::create(dir.join(format!("{}.bin", panel.width))).unwrap();
            let mut jpeg =
                crate::render::encode_jpeg(&image::RgbImage::new(panel.width, panel.height), 75)
                    .unwrap();
            jpeg.insert(jpeg.len() - 2, tag);
            crate::clip::append(&mut file, 1000, &jpeg, panel).unwrap();
        }
        let shared = Shared::default();
        let (tx, h) = start(&shared);
        tx.send(Command::Load(Some(dir.clone()))).unwrap();
        for tag in [48, 64] {
            let deadline = Instant::now() + Duration::from_secs(2);
            while !shared.frames.lock().unwrap().contains(&tag) {
                assert!(Instant::now() < deadline, "missing frame {tag}");
                thread::sleep(Duration::from_millis(5));
            }
            if tag == 48 {
                *shared.wide.lock().unwrap() = true;
                tx.send(Command::Reconnect).unwrap();
            }
        }
        tx.send(Command::Quit).unwrap();
        assert_eq!(h.join().unwrap(), [Status::Showing]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn still_picture_is_resent() {
        let shared = Shared::default();
        let (tx, h) = start(&shared);
        tx.send(Command::Show(vec![frame(7, 0)])).unwrap();
        thread::sleep(Duration::from_millis(200));
        tx.send(Command::Quit).unwrap();
        let seen = h.join().unwrap();
        let sent = shared.frames.lock().unwrap().clone();
        assert!(sent.len() >= 3, "{sent:?}");
        assert!(sent.iter().all(|&t| t == 7), "{sent:?}");
        assert_eq!(seen, vec![Status::Showing]);
    }

    #[test]
    fn animation_loops_in_order() {
        let shared = Shared::default();
        let (tx, h) = start(&shared);
        let frames = vec![frame(1, 20), frame(2, 20), frame(3, 20)];
        tx.send(Command::Show(frames)).unwrap();
        thread::sleep(Duration::from_millis(200));
        tx.send(Command::Quit).unwrap();
        h.join().unwrap();
        let sent = shared.frames.lock().unwrap().clone();
        assert!(sent.len() >= 4, "{sent:?}");
        assert!(sent.windows(2).all(|w| w[1] == w[0] % 3 + 1), "{sent:?}");
    }

    #[test]
    fn long_frame_is_resent_until_its_delay() {
        let shared = Shared::default();
        let (tx, h) = start(&shared);
        tx.send(Command::Show(vec![frame(1, 150), frame(2, 150)]))
            .unwrap();
        thread::sleep(Duration::from_millis(100));
        let early = shared.frames.lock().unwrap().clone();
        thread::sleep(Duration::from_millis(150));
        tx.send(Command::Quit).unwrap();
        h.join().unwrap();
        assert!(early.len() >= 2, "{early:?}");
        assert!(early.iter().all(|&t| t == 1), "{early:?}");
        assert!(shared.frames.lock().unwrap().contains(&2));
    }

    #[test]
    fn pause_stops_sending() {
        let shared = Shared::default();
        let (tx, h) = start(&shared);
        tx.send(Command::Show(vec![frame(1, 20), frame(2, 20)]))
            .unwrap();
        thread::sleep(Duration::from_millis(80));
        tx.send(Command::Pause).unwrap();
        thread::sleep(Duration::from_millis(30));
        let at_pause = shared.frames.lock().unwrap().len();
        thread::sleep(Duration::from_millis(120));
        assert_eq!(shared.frames.lock().unwrap().len(), at_pause);
        tx.send(Command::Quit).unwrap();
        assert!(h.join().unwrap().contains(&Status::Paused));
    }

    #[test]
    fn write_failure_reports_disconnected() {
        let shared = Shared::default();
        *shared.fail_writes.lock().unwrap() = true;
        let (tx, h) = start(&shared);
        tx.send(Command::Show(vec![frame(1, 0)])).unwrap();
        thread::sleep(Duration::from_millis(100));
        tx.send(Command::Quit).unwrap();
        let seen = h.join().unwrap();
        assert!(matches!(seen.first(), Some(Status::Disconnected(_))));
    }
}
