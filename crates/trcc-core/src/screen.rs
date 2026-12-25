//! Finds the connected screen's geometry and keeps the settings file in sync.

use std::path::Path;

use crate::config::Config;
use crate::device::Lcd;
use crate::protocol::Panel;
use crate::usb::UsbTransport;

/// Returns the connected panel, or `None` when there is no compatible screen
/// or another process (the tray app) already has it open.
#[must_use]
pub fn probe() -> Option<Panel> {
    let transport = UsbTransport::open().ok()?;
    let lcd = Lcd::connect(transport).ok()?;
    Some(lcd.panel())
}

/// Updates the saved screen size from the connected panel, if it is reachable.
#[must_use]
pub fn remember(settings: &Path) -> Option<Panel> {
    let panel = probe()?;
    let mut cfg = Config::load(settings).ok()?;
    if (cfg.width, cfg.height) != (panel.width, panel.height) {
        cfg.width = panel.width;
        cfg.height = panel.height;
        cfg.save(settings).ok()?;
    }
    Some(panel)
}
