//! The main window's remembered state: maximized, full screen, or normal with a size and position.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::paths::AppPaths;
use crate::settings::Settings;

static SAVING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Normal,
    Maximized,
    Fullscreen,
}

impl WindowMode {
    pub fn observe(fullscreen: bool, maximized: bool) -> Self {
        if fullscreen {
            Self::Fullscreen
        } else if maximized {
            Self::Maximized
        } else {
            Self::Normal
        }
    }
}

/// A rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Area {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x
            && y >= self.y
            && i64::from(x) < i64::from(self.x) + i64::from(self.width)
            && i64::from(y) < i64::from(self.y) + i64::from(self.height)
    }
}

/// What the window looks like now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowFrame {
    pub mode: WindowMode,
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

/// How to open the window on launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub mode: WindowMode,
    /// Whether the window under a full screen state was maximized.
    pub maximized: bool,
    pub width: u32,
    pub height: u32,
    pub position: Option<(i32, i32)>,
}

/// The monitor a first launch opens on. `scale` is its display scale, such as 2 on a Retina Mac.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub area: Option<Area>,
    pub scale: f64,
}

/// The share of the work area a first-launch window may take, leaving a margin around it.
const FIRST_LAUNCH_SHARE: f64 = 0.9;

pub fn saved_mode(settings: &Settings) -> WindowMode {
    settings
        .window_state
        .unwrap_or(WindowMode::observe(false, settings.window_maximized))
}

/// The default window size in physical pixels, scaled for the display and kept inside it.
fn first_launch_size(area: Option<Area>, chrome: (u32, u32), scale: f64) -> (u32, u32) {
    let defaults = Settings::default();
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let fit = |logical: u32, room: Option<u32>, frame: u32| {
        let wanted = (f64::from(logical) * scale).round() as u32;
        match room {
            Some(room) => {
                let outer = (f64::from(room) * FIRST_LAUNCH_SHARE).round() as u32;
                wanted.min(outer.saturating_sub(frame))
            }
            None => wanted,
        }
    };
    let width = fit(defaults.window_width, area.map(|area| area.width), chrome.0);
    let height = fit(
        defaults.window_height,
        area.map(|area| area.height),
        chrome.1,
    );
    (width.max(640), height.max(480))
}

fn centered(area: Area, size: (u32, u32), chrome: (u32, u32)) -> (i32, i32) {
    let offset = |start: i32, room: u32, inner: u32, frame: u32| {
        let spare = room.saturating_sub(inner.saturating_add(frame)) / 2;
        start.saturating_add(i32::try_from(spare).unwrap_or(0))
    };
    (
        offset(area.x, area.width, size.0, chrome.0),
        offset(area.y, area.height, size.1, chrome.1),
    )
}

/// Chooses the launch placement. `screens` are monitor work areas and `chrome` is the
/// title bar and border size, so a normal window always fits on its screen. A first launch
/// opens at the default size, centered on `display`.
pub fn placement(
    settings: &Settings,
    screens: &[Area],
    chrome: (u32, u32),
    display: Display,
) -> Placement {
    let mode = saved_mode(settings);
    let position = match (settings.window_x, settings.window_y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    let screen = position
        .and_then(|(x, y)| {
            screens
                .iter()
                .find(|area| area.contains(x.saturating_add(40), y.saturating_add(20)))
        })
        .copied();
    let position = position.filter(|_| screen.is_some() || screens.is_empty());
    let mut width = settings.window_width;
    let mut height = settings.window_height;
    let area = screen.or_else(|| screens.first().copied());
    if settings.window_state.is_none() {
        let defaults = Settings::default();
        let untouched = settings.window_x.is_none()
            && settings.window_y.is_none()
            && (width, height) == (defaults.window_width, defaults.window_height);
        let target = display.area.or(area);
        let fills = screen.or(target).is_some_and(|area| {
            width >= area.width.saturating_sub(chrome.0)
                || height >= area.height.saturating_sub(chrome.1)
        });
        if untouched || fills {
            let size = first_launch_size(target, chrome, display.scale);
            return Placement {
                mode,
                maximized: mode == WindowMode::Maximized,
                width: size.0,
                height: size.1,
                position: target.map(|area| centered(area, size, chrome)),
            };
        }
    }
    if let Some(area) = area {
        let room_width = area.width.saturating_sub(chrome.0).max(640);
        let room_height = area.height.saturating_sub(chrome.1).max(480);
        width = width.min(room_width);
        height = height.min(room_height);
    }
    Placement {
        mode,
        maximized: mode == WindowMode::Maximized
            || (mode == WindowMode::Fullscreen && settings.window_maximized),
        width,
        height,
        position,
    }
}

/// Saves the window's state. The normal size and position are kept while maximized or full screen.
pub fn save(paths: &AppPaths, frame: WindowFrame) -> Result<Settings> {
    let _guard = SAVING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut settings = Settings::load(paths)?;
    let before = settings.clone();
    settings.window_state = Some(frame.mode);
    match frame.mode {
        WindowMode::Fullscreen => {}
        WindowMode::Maximized => settings.window_maximized = true,
        WindowMode::Normal => {
            settings.window_maximized = false;
            settings.window_width = frame.width.max(640);
            settings.window_height = frame.height.max(480);
            if let (Some(x), Some(y)) = (frame.x, frame.y) {
                settings.window_x = Some(x);
                settings.window_y = Some(y);
            }
        }
    }
    if settings != before {
        settings.save(paths)?;
    }
    Ok(settings)
}

/// Records the placement chosen at launch, so a first launch already has a saved state.
pub fn remember_placement(paths: &AppPaths, placement: Placement) -> Result<()> {
    let _guard = SAVING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut settings = Settings::load(paths)?;
    settings.window_state = Some(placement.mode);
    settings.window_maximized = placement.maximized;
    settings.window_width = placement.width.max(640);
    settings.window_height = placement.height.max(480);
    settings.window_x = placement.position.map(|(x, _)| x);
    settings.window_y = placement.position.map(|(_, y)| y);
    settings.save(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };

    const DISPLAY: Display = Display {
        area: Some(SCREEN),
        scale: 1.0,
    };

    #[test]
    fn opens_at_the_default_size_until_a_state_is_saved() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let opened = placement(&Settings::default(), &[SCREEN], (16, 40), DISPLAY);
        assert_eq!(opened.mode, WindowMode::Normal);
        assert!(!opened.maximized);
        assert_eq!(
            (opened.width, opened.height, opened.position),
            (1280, 800, Some((312, 100)))
        );

        remember_placement(&paths, opened).unwrap();
        let saved = Settings::load(&paths).unwrap();
        assert_eq!(saved.window_state, Some(WindowMode::Normal));
        let scaled = Display {
            scale: 2.0,
            ..DISPLAY
        };
        assert_eq!(placement(&saved, &[SCREEN], (16, 40), scaled), opened);

        let legacy = Settings {
            window_width: 1920,
            window_height: 1016,
            window_x: Some(-8),
            window_y: Some(-8),
            ..Settings::default()
        };
        assert_eq!(placement(&legacy, &[SCREEN], (16, 40), DISPLAY), opened);
    }

    #[test]
    fn scales_and_fits_the_default_size_to_the_display() {
        let retina = Area {
            x: 0,
            y: 50,
            width: 3456,
            height: 2000,
        };
        let mac = Display {
            area: Some(retina),
            scale: 2.0,
        };
        let opened = placement(&Settings::default(), &[SCREEN, retina], (0, 56), mac);
        assert_eq!((opened.width, opened.height), (2560, 1600));
        assert_eq!(opened.position, Some((448, 222)));

        let laptop = Area {
            width: 1920,
            height: 1008,
            ..SCREEN
        };
        let windows = Display {
            area: Some(laptop),
            scale: 1.5,
        };
        let opened = placement(&Settings::default(), &[laptop], (24, 60), windows);
        assert_eq!((opened.width, opened.height), (1704, 847));

        let unknown = Display {
            area: None,
            scale: 0.0,
        };
        let opened = placement(&Settings::default(), &[], (0, 0), unknown);
        assert_eq!(
            (opened.width, opened.height, opened.position),
            (1280, 800, None)
        );
        let opened = placement(&Settings::default(), &[SCREEN], (16, 40), unknown);
        assert_eq!(opened.position, Some((312, 100)));
    }

    #[test]
    fn keeps_a_window_saved_before_window_states() {
        let legacy = Settings {
            window_width: 1000,
            window_height: 700,
            window_x: Some(100),
            window_y: Some(80),
            ..Settings::default()
        };
        let opened = placement(&legacy, &[SCREEN], (16, 40), DISPLAY);
        assert_eq!(opened.mode, WindowMode::Normal);
        assert_eq!(
            (opened.width, opened.height, opened.position),
            (1000, 700, Some((100, 80)))
        );

        let maximized = Settings {
            window_maximized: true,
            ..Settings::default()
        };
        let opened = placement(&maximized, &[SCREEN], (16, 40), DISPLAY);
        assert_eq!(opened.mode, WindowMode::Maximized);
        assert!(opened.maximized);
        assert_eq!((opened.width, opened.height), (1280, 800));
    }

    #[test]
    fn keeps_the_normal_frame_across_states() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let normal = WindowFrame {
            mode: WindowMode::observe(false, false),
            width: 1000,
            height: 700,
            x: Some(100),
            y: Some(80),
        };
        save(&paths, normal).unwrap();
        save(&paths, normal).unwrap();
        let opened = placement(
            &Settings::load(&paths).unwrap(),
            &[SCREEN],
            (16, 40),
            DISPLAY,
        );
        assert_eq!(opened.mode, WindowMode::Normal);
        assert_eq!(
            (opened.width, opened.height, opened.position),
            (1000, 700, Some((100, 80)))
        );

        let full = WindowFrame {
            mode: WindowMode::observe(false, true),
            width: 1920,
            height: 1000,
            x: Some(-8),
            y: Some(-8),
        };
        save(&paths, full).unwrap();
        save(
            &paths,
            WindowFrame {
                mode: WindowMode::observe(true, true),
                ..full
            },
        )
        .unwrap();
        let settings = Settings::load(&paths).unwrap();
        let opened = placement(&settings, &[SCREEN], (16, 40), DISPLAY);
        assert_eq!(opened.mode, WindowMode::Fullscreen);
        assert!(opened.maximized);
        assert_eq!((opened.width, opened.position), (1000, Some((100, 80))));

        let lost = placement(&settings, &[Area { x: 5000, ..SCREEN }], (16, 40), DISPLAY);
        assert_eq!(lost.position, None);
        assert_eq!(
            placement(&settings, &[], (0, 0), DISPLAY).position,
            Some((100, 80))
        );
        let small = placement(
            &settings,
            &[Area {
                width: 900,
                height: 600,
                ..SCREEN
            }],
            (16, 40),
            DISPLAY,
        );
        assert_eq!((small.width, small.height), (884, 560));

        save(
            &paths,
            WindowFrame {
                mode: WindowMode::Normal,
                x: None,
                y: None,
                ..normal
            },
        )
        .unwrap();
        let settings = Settings::load(&paths).unwrap();
        assert!(!settings.window_maximized);
        assert_eq!(settings.window_x, Some(100));

        remember_placement(&paths, opened).unwrap();
        let settings = Settings::load(&paths).unwrap();
        assert_eq!(saved_mode(&settings), WindowMode::Fullscreen);
    }
}
