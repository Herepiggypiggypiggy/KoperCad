//! Puts the loading screen on the screen the main window will open on.
//!
//! The loading screen centres itself on the primary screen. The main window
//! opens where it was left, which on a PC with two screens may be the other
//! one. Its place is in eframe's settings file, in screen pixels.

use eframe::egui::{Pos2, Vec2};

/// Where the main window was left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Saved {
    /// Top left of the window's frame, in pixels of the whole desktop.
    pub(super) position: Pos2,
    /// Inner size in points.
    pub(super) size: Vec2,
    pub(super) maximized: bool,
}

/// Windows puts the frame of a maximized window this far outside its screen.
const FRAME: f32 = 8.0;

impl Saved {
    /// Reads the text of eframe's `app.ron`. `None` when it holds no place.
    pub(super) fn parse(text: &str) -> Option<Saved> {
        // The window's settings are a string inside the file, so strip what
        // quoting and pretty printing add.
        let text: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '\\')
            .collect();
        let pair = |key: &str| -> Option<(f32, f32)> {
            let rest = text.split(&format!("{key}:Some((x:")).nth(1)?;
            let (x, rest) = rest.split_once(",y:")?;
            let (y, _) = rest.split_once(')')?;
            let (x, y): (f32, f32) = (x.parse().ok()?, y.parse().ok()?);
            (x.is_finite() && y.is_finite()).then_some((x, y))
        };
        let (x, y) = pair("outer_position_pixels")?;
        let (w, h) = pair("inner_size_points")?;
        Some(Saved {
            position: Pos2::new(x, y),
            size: Vec2::new(w, h),
            maximized: text.contains("maximized:true"),
        })
    }

    /// The command line form: `x,y,width,height,maximized`.
    pub(super) fn argument(self) -> String {
        format!(
            "{},{},{},{},{}",
            self.position.x,
            self.position.y,
            self.size.x,
            self.size.y,
            u8::from(self.maximized)
        )
    }

    pub(super) fn from_argument(text: &str) -> Option<Saved> {
        let mut n = text.split(',').map(|v| v.parse::<f32>().ok());
        let mut next = || n.next().flatten().filter(|v| v.is_finite());
        Some(Saved {
            position: Pos2::new(next()?, next()?),
            size: Vec2::new(next()?, next()?),
            maximized: next()? != 0.0,
        })
    }

    /// A pixel that is surely on the main window's screen: just inside its
    /// top left corner.
    pub(super) fn inside(self) -> Pos2 {
        self.position + Vec2::splat(5.0 * FRAME)
    }

    /// The top left, in pixels, that centres a window of `splash` points over
    /// the main window. `monitor` (points) and `scale` are those of the screen
    /// [`Saved::inside`] is on.
    pub(super) fn centred(self, splash: Vec2, monitor: Vec2, scale: f32) -> Pos2 {
        let centre = if self.maximized {
            self.position + Vec2::splat(FRAME) + monitor * scale / 2.0
        } else {
            self.position + self.size * scale / 2.0
        };
        centre - splash * scale / 2.0
    }
}

/// The saved place of the main window, from its settings file.
pub(super) fn saved_window() -> Option<Saved> {
    let folder = match novo_storage::profile::root() {
        Some(root) => root.join("roaming").join(crate::DATA_DIR_NAME),
        None => eframe::storage_dir(crate::DATA_DIR_NAME)?,
    };
    Saved::parse(&std::fs::read_to_string(folder.join("app.ron")).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{
    "egui": "()",
    "window": "(inner_position_pixels:Some((x:-3840.0,y:45.0)),outer_position_pixels:Some((x:-3848.0,y:-8.0)),fullscreen:false,maximized:true,inner_size_points:Some((x:2560.0,y:1377.0)))",
}"#;

    #[test]
    fn a_saved_window_is_read_and_survives_the_command_line() {
        let saved = Saved::parse(FILE).unwrap();
        assert_eq!(saved.position, Pos2::new(-3848.0, -8.0));
        assert_eq!(saved.size, Vec2::new(2560.0, 1377.0));
        assert!(saved.maximized);
        assert_eq!(Saved::from_argument(&saved.argument()), Some(saved));
        assert_eq!(Saved::parse("{}"), None);
        assert_eq!(Saved::from_argument("1,2,3"), None);
    }

    #[test]
    fn the_loading_screen_is_centred_on_the_main_windows_screen() {
        let saved = Saved::parse(FILE).unwrap();
        // A 3840 x 2160 screen at 150 % to the left of the primary one.
        let at = saved.centred(Vec2::new(780.0, 440.0), Vec2::new(2560.0, 1440.0), 1.5);
        assert_eq!(at, Pos2::new(-1920.0 - 585.0, 1080.0 - 330.0));
        let small = Saved {
            maximized: false,
            position: Pos2::new(100.0, 100.0),
            size: Vec2::new(1000.0, 600.0),
        };
        let at = small.centred(Vec2::new(780.0, 440.0), Vec2::new(1920.0, 1080.0), 1.0);
        assert_eq!(at, Pos2::new(210.0, 180.0));
    }

    #[test]
    fn a_main_window_left_of_a_portrait_primary_screen_gets_the_loading_screen() {
        // Seen on a PC: the primary screen is upright (1440 x 2560), so a
        // screen centred on it sits at 330,1060, and KoperCAD opens maximized
        // on a 2560 x 1440 screen to its left. Only that screen's size counts.
        let left = Saved {
            position: Pos2::new(-2568.0, -8.0),
            size: Vec2::new(2560.0, 1369.0),
            maximized: true,
        };
        assert_eq!(Saved::from_argument(&left.argument()), Some(left));
        assert_eq!(left.inside(), Pos2::new(-2528.0, 32.0));
        let splash = Vec2::new(780.0, 440.0);
        let at = left.centred(splash, Vec2::new(2560.0, 1440.0), 1.0);
        assert_eq!(at, Pos2::new(-1670.0, 500.0));
        // The other way round: the main window on an upright screen that
        // starts above and left of the primary one.
        let upright = Saved {
            position: Pos2::new(-1448.0, -568.0),
            size: Vec2::new(1440.0, 2489.0),
            maximized: true,
        };
        let at = upright.centred(splash, Vec2::new(1440.0, 2560.0), 1.0);
        assert_eq!(at, Pos2::new(-1110.0, 500.0));
    }
}
