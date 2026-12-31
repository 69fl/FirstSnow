use crate::scenes::SceneID;
use std::collections::HashSet;

/// Quiet pill hint shown above the taskbar/bottom edge when a scene first appears.
pub struct Coach {
    current_scene: Option<SceneID>,
    settled_at: f64,
    shown_this_run: HashSet<SceneID>,
    pub text: Option<String>,
    pub alpha: f32,
    hide_at: f64,
}

impl Coach {
    pub fn new() -> Self {
        Self {
            current_scene: None,
            settled_at: 0.0,
            shown_this_run: HashSet::new(),
            text: None,
            alpha: 0.0,
            hide_at: 0.0,
        }
    }

    pub fn tick(&mut self, now: f64, dt: f32, scene: SceneID, enabled: bool, fade: f32, alt_held: bool) {
        if !enabled {
            self.alpha = (self.alpha - dt * 3.0).max(0.0);
            if self.alpha <= 0.01 {
                self.text = None;
            }
            return;
        }
        if self.current_scene != Some(scene) {
            self.current_scene = Some(scene);
            self.settled_at = now;
            self.text = None;
            self.alpha = 0.0;
        }
        if fade > 0.9 && self.text.is_none() && !self.shown_this_run.contains(&scene) && now - self.settled_at > 1.2 {
            self.shown_this_run.insert(scene);
            self.text = Some(scene.coach_hint().to_string());
            self.hide_at = now + 8.5;
        }
        if let Some(_) = self.text {
            let want = if now < self.hide_at && !alt_held { 1.0 } else { 0.0 };
            self.alpha += (want - self.alpha) * (dt * 4.0).min(1.0);
            if want == 0.0 && self.alpha < 0.02 {
                self.text = None;
            }
        }
    }
}
