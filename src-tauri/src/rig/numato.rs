//! A rotary band switch read through a Numato Lab USB GPIO board. The board is a
//! USB serial device that answers text commands such as `gpio read 0`; each pin
//! is one bit of the switch position.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// What the reader last saw, shared with the rig loop.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub code: Option<u8>,
    pub error: Option<String>,
}

pub struct Reader {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Reader {
    /// Poll `pins` inputs on `port`. `changed` is called whenever the reading changes.
    pub fn start(port: String, pins: u8, invert: bool, poll: Duration, changed: Arc<dyn Fn(Reading) + Send + Sync>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = thread::Builder::new()
            .name("openvkcl-numato".into())
            .spawn({
                let stop = Arc::clone(&stop);
                move || run(&port, pins.clamp(1, 8), invert, poll, &stop, &*changed)
            })
            .ok();
        Reader { stop, thread }
    }
}

impl Drop for Reader {
    /// The thread finishes on its own within a read timeout. Waiting for it
    /// here would hold up the window that disconnected the radio.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take();
    }
}

fn run(port: &str, pins: u8, invert: bool, poll: Duration, stop: &AtomicBool, changed: &(dyn Fn(Reading) + Send + Sync)) {
    let last = Mutex::new(Reading::default());
    let report = |r: Reading| {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let mut cur = last.lock().unwrap();
        if *cur != r {
            *cur = r.clone();
            drop(cur);
            changed(r);
        }
    };
    while !stop.load(Ordering::Relaxed) {
        let error = match serialport::new(port, 19_200).timeout(Duration::from_millis(500)).open() {
            Ok(mut dev) => {
                let mut steady = Steady::default();
                let _ = dev.write_all(b"\r");
                let _ = read_reply(&mut *dev);
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match read_code(&mut *dev, pins, invert) {
                        Ok(code) => {
                            if let Some(code) = steady.feed(code) {
                                report(Reading { code: Some(code), error: None });
                            }
                        }
                        Err(e) => break e,
                    }
                    thread::sleep(poll);
                }
            }
            Err(e) => format!("Band switch {port}: {e}"),
        };
        report(Reading { code: None, error: Some(error) });
        for _ in 0..20 {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// A switch caught between positions reads as a code it isn't on; only a code
/// read twice running counts.
#[derive(Default)]
struct Steady {
    last: Option<u8>,
    shown: Option<u8>,
}

impl Steady {
    /// The code to report, once it has settled and differs from the one shown.
    fn feed(&mut self, code: u8) -> Option<u8> {
        let settled = self.last == Some(code);
        self.last = Some(code);
        if settled && self.shown != Some(code) {
            self.shown = Some(code);
            return Some(code);
        }
        None
    }
}

fn read_code(dev: &mut dyn serialport::SerialPort, pins: u8, invert: bool) -> Result<u8, String> {
    let mut code = 0u8;
    for pin in 0..pins {
        dev.write_all(format!("gpio read {pin}\r").as_bytes()).map_err(|e| format!("Band switch: {e}"))?;
        let reply = read_reply(dev)?;
        let high = pin_level(&reply).ok_or_else(|| format!("Band switch: unexpected reply {:?}", reply.trim()))?;
        if high != invert {
            code |= 1 << pin;
        }
    }
    Ok(code)
}

/// Everything up to the board's `>` prompt.
fn read_reply(dev: &mut dyn serialport::SerialPort) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_millis(500);
    let mut out = Vec::new();
    let mut buf = [0u8; 64];
    while Instant::now() < deadline {
        match dev.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                if out.contains(&b'>') {
                    return Ok(String::from_utf8_lossy(&out).into_owned());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => return Err(format!("Band switch: {e}")),
        }
    }
    Err("Band switch: the GPIO board didn't answer".into())
}

/// The level in a `gpio read` reply: the board echoes the command, then prints 0 or 1.
fn pin_level(reply: &str) -> Option<bool> {
    reply
        .split(['\r', '\n', '>'])
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("gpio"))
        .find_map(|l| match l {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_levels() {
        assert_eq!(pin_level("gpio read 3\n\r1\n\r>"), Some(true));
        assert_eq!(pin_level("gpio read 0\r\n0\r\n>"), Some(false));
        assert_eq!(pin_level("gpio read 0\r\n>"), None);
    }

    /// Against scripts/numato-emu.py or a real board:
    /// `NUMATO_PORT=/tmp/numato cargo test --lib numato -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn reads_a_board() {
        let port = std::env::var("NUMATO_PORT").expect("set NUMATO_PORT to the board's port");
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let changed = Arc::new(move |r: Reading| {
            let _ = tx.lock().unwrap().send(r);
        });
        let _reader = Reader::start(port, 4, false, Duration::from_millis(100), changed);
        let reading = rx.recv_timeout(Duration::from_secs(5)).expect("no reading from the board");
        println!("{reading:?}");
        assert!(reading.error.is_none(), "{:?}", reading.error);
    }

    #[test]
    fn a_code_counts_once_it_reads_twice() {
        let mut s = Steady::default();
        assert_eq!(s.feed(3), None);
        assert_eq!(s.feed(3), Some(3));
        assert_eq!(s.feed(3), None);
        assert_eq!(s.feed(1), None);
        assert_eq!(s.feed(2), None);
        assert_eq!(s.feed(2), Some(2));
    }
}
