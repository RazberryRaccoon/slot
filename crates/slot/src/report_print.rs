//! Printing a game's play report from the back of its cart: the Game Boy Printer scene with a
//! long receipt that scrolls along the desk once it's down.

use slot_input::Millis;

use crate::print_scene::{
    Cue, PaperJob, PrintArtState, PrintArtWorker, PrintFrame, PrintScene, PrintTextures,
};

/// How far one press of up or down moves the receipt, and how often a held press repeats.
pub const SCROLL_STEP: f32 = 150.0;
pub const SCROLL_REPEAT: Millis = 170;
const SCROLL_FIRST: Millis = 320;

pub struct ReportPrint {
    art: Option<PrintArtWorker>,
    tex: Option<PrintTextures>,
    len: Option<f32>,
    scene: Option<PrintScene>,
    stop_asked: bool,
    failed: bool,
    /// Up (−1) or down (+1) held, and when it next repeats.
    held: (i8, Millis),
}

impl ReportPrint {
    pub fn open(report: slot_ui::PlayReport) -> ReportPrint {
        ReportPrint {
            art: Some(PrintArtWorker::spawn(PaperJob::Report(Box::new(report)))),
            tex: None,
            len: None,
            scene: None,
            stop_asked: false,
            failed: false,
            held: (0, 0),
        }
    }

    pub fn take_art(&mut self) -> PrintArtState {
        let Some(art) = &mut self.art else {
            return PrintArtState::Pending;
        };
        let state = art.take();
        if !matches!(state, PrintArtState::Pending) {
            self.art = None;
        }
        state
    }

    pub fn set_tex(&mut self, tex: PrintTextures) {
        self.tex = Some(tex);
    }

    /// The receipt is on its texture: printing can start.
    pub fn paper_up(&mut self, len: f32) {
        self.len = Some(len);
    }

    pub fn fail(&mut self) {
        self.failed = true;
        self.stop_asked = true;
    }

    pub fn poll(&mut self, now: Millis) {
        if self.scene.is_none() && !self.stop_asked && self.tex.is_some() {
            if let Some(len) = self.len {
                self.scene = Some(PrintScene::sheet(now, len));
            }
        }
        let (dir, at) = self.held;
        if dir != 0 && now >= at {
            self.held.1 = now + SCROLL_REPEAT;
            if let Some(scene) = &mut self.scene {
                scene.scroll_by(now, f32::from(dir) * SCROLL_STEP);
            }
        }
    }

    /// A skips the printing, B puts the receipt away.
    pub fn skip(&mut self, now: Millis) {
        if let Some(scene) = &mut self.scene {
            scene.skip(now);
        }
    }

    pub fn stop(&mut self, now: Millis) {
        self.stop_asked = true;
        self.art = None;
        self.held = (0, 0);
        if let Some(scene) = &mut self.scene {
            scene.stop(now);
        }
    }

    /// Up or down pressed (−1 / +1) or let go (0).
    pub fn hold_scroll(&mut self, now: Millis, dir: i8) {
        if dir == 0 {
            self.held = (0, 0);
            return;
        }
        if let Some(scene) = &mut self.scene {
            scene.scroll_by(now, f32::from(dir) * SCROLL_STEP);
        }
        self.held = (dir, now + SCROLL_FIRST);
    }

    pub fn cues(&mut self, now: Millis) -> Vec<Cue> {
        self.scene.as_mut().map(|s| s.cues(now)).unwrap_or_default()
    }

    pub fn frame(&self, now: Millis) -> Option<(PrintFrame, PrintTextures)> {
        Some((self.scene.as_ref()?.frame(now), self.tex?))
    }

    pub fn finished(&self, now: Millis) -> bool {
        match &self.scene {
            Some(scene) => scene.done(now),
            None => self.stop_asked,
        }
    }

    pub fn failed(&self) -> bool {
        self.failed
    }
}
