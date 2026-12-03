//! Undo/redo for profile edits. Snapshots are taken when the profiles change; rapid
//! changes (typing a title, dragging a color) are merged into one step.

use crate::profile::Profile;
use std::time::{Duration, Instant};

const MERGE: Duration = Duration::from_millis(700);
const LIMIT: usize = 100;

#[derive(Clone)]
struct Snap {
    profiles: Vec<Profile>,
    profile: usize,
    page: usize,
}

pub struct History {
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    last: Snap,
    last_change: Option<Instant>,
}

/// Toggle states, counters and timers change on device presses; they are runtime state, not edits.
fn same(a: &[Profile], b: &[Profile]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            if x == y {
                return true;
            }
            let strip = |p: &Profile| {
                let mut p = p.clone();
                p.pages.iter_mut().flat_map(|pg| pg.keys.iter_mut().flatten()).for_each(|k| {
                    k.state = false;
                    k.reset_runtime();
                });
                p
            };
            strip(x) == strip(y)
        })
}

impl History {
    pub fn new(profiles: &[Profile], profile: usize, page: usize) -> Self {
        Self { undo: Vec::new(), redo: Vec::new(), last: Snap { profiles: profiles.to_vec(), profile, page }, last_change: None }
    }

    /// Call once per frame after the UI ran.
    pub fn track(&mut self, profiles: &[Profile], profile: usize, page: usize) {
        if same(&self.last.profiles, profiles) {
            self.last.profile = profile;
            self.last.page = page;
            return;
        }
        let merge = self.last_change.is_some_and(|t| t.elapsed() < MERGE);
        if !merge {
            self.undo.push(self.last.clone());
            if self.undo.len() > LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last = Snap { profiles: profiles.to_vec(), profile, page };
        self.last_change = Some(Instant::now());
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Returns (profiles, profile, page) to restore.
    pub fn undo(&mut self) -> Option<(Vec<Profile>, usize, usize)> {
        let s = self.undo.pop()?;
        self.redo.push(std::mem::replace(&mut self.last, s.clone()));
        self.last_change = None;
        Some((s.profiles, s.profile, s.page))
    }

    pub fn redo(&mut self) -> Option<(Vec<Profile>, usize, usize)> {
        let s = self.redo.pop()?;
        self.undo.push(std::mem::replace(&mut self.last, s.clone()));
        self.last_change = None;
        Some((s.profiles, s.profile, s.page))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::KeyConfig;

    #[test]
    fn undo_redo_and_merging() {
        let mut p = vec![Profile::new("A", 15)];
        let mut h = History::new(&p, 0, 0);
        *p[0].key_mut(0, 0).unwrap() = Some(KeyConfig::for_action("media.mute"));
        h.track(&p, 0, 0);
        // A quick second change merges with the first.
        p[0].key_mut(0, 0).unwrap().as_mut().unwrap().title = "x".into();
        h.track(&p, 0, 0);
        assert!(h.can_undo());
        let (back, ..) = h.undo().unwrap();
        assert!(back[0].key(0, 0).is_none());
        assert!(!h.can_undo());
        let (fwd, ..) = h.redo().unwrap();
        assert_eq!(fwd[0].key(0, 0).unwrap().title, "x");
    }

    #[test]
    fn toggle_state_is_not_an_edit() {
        let mut p = vec![Profile::new("A", 15)];
        *p[0].key_mut(0, 0).unwrap() = Some(KeyConfig::for_action(crate::actions::TOGGLE));
        let mut h = History::new(&p, 0, 0);
        p[0].key_mut(0, 0).unwrap().as_mut().unwrap().state = true;
        h.track(&p, 0, 0);
        assert!(!h.can_undo());
    }
}
