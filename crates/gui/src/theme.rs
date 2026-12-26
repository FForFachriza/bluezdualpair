//! Colours of the desktop. DankMaterialShell writes them to a file on every change of
//! wallpaper or mode. Brass is the fallback when no theme is found.

use gpui::Hsla;
use gpui_material::{
    MaterialTheme,
    theme::{Appearance, Argb, ColorRole, ColorScheme, FontFamilies},
};
use serde_json::Value;
use std::borrow::Cow;
use std::path::PathBuf;

/// Three weights cut from Google Sans Flex. GPUI draws a variable font in one weight only.
pub const FONT: &str = "BluezDualPair Sans";

pub fn fonts() -> Vec<Cow<'static, [u8]>> {
    [
        include_bytes!("../fonts/BluezDualPairSans-Regular.ttf").as_slice(),
        include_bytes!("../fonts/BluezDualPairSans-Medium.ttf"),
        include_bytes!("../fonts/BluezDualPairSans-SemiBold.ttf"),
    ]
    .map(Cow::Borrowed)
    .into()
}

const ROLES: [(&str, ColorRole); 34] = [
    ("background", ColorRole::Background),
    ("error", ColorRole::Error),
    ("error_container", ColorRole::ErrorContainer),
    ("inverse_on_surface", ColorRole::InverseOnSurface),
    ("inverse_primary", ColorRole::InversePrimary),
    ("inverse_surface", ColorRole::InverseSurface),
    ("on_background", ColorRole::OnBackground),
    ("on_error", ColorRole::OnError),
    ("on_error_container", ColorRole::OnErrorContainer),
    ("on_primary", ColorRole::OnPrimary),
    ("on_primary_container", ColorRole::OnPrimaryContainer),
    ("on_secondary", ColorRole::OnSecondary),
    ("on_secondary_container", ColorRole::OnSecondaryContainer),
    ("on_surface", ColorRole::OnSurface),
    ("on_surface_variant", ColorRole::OnSurfaceVariant),
    ("on_tertiary", ColorRole::OnTertiary),
    ("on_tertiary_container", ColorRole::OnTertiaryContainer),
    ("outline", ColorRole::Outline),
    ("outline_variant", ColorRole::OutlineVariant),
    ("primary", ColorRole::Primary),
    ("primary_container", ColorRole::PrimaryContainer),
    ("secondary", ColorRole::Secondary),
    ("secondary_container", ColorRole::SecondaryContainer),
    ("surface", ColorRole::Surface),
    ("surface_bright", ColorRole::SurfaceBright),
    ("surface_container", ColorRole::SurfaceContainer),
    ("surface_container_high", ColorRole::SurfaceContainerHigh),
    (
        "surface_container_highest",
        ColorRole::SurfaceContainerHighest,
    ),
    ("surface_container_low", ColorRole::SurfaceContainerLow),
    (
        "surface_container_lowest",
        ColorRole::SurfaceContainerLowest,
    ),
    ("surface_dim", ColorRole::SurfaceDim),
    ("surface_variant", ColorRole::SurfaceVariant),
    ("tertiary", ColorRole::Tertiary),
    ("tertiary_container", ColorRole::TertiaryContainer),
];

const FILE: &str = "dms-colors.json";

const BRASS_DARK: &str = include_str!("brass-dark.json");
const BRASS_LIGHT: &str = include_str!("brass-light.json");

/// Tells `changed` every time the desktop writes a new theme. The thread sleeps until then.
pub fn watch(changed: impl Fn() -> bool + Send + 'static) {
    use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
    let Some(folder) = system_file().and_then(|file| Some(file.parent()?.to_owned())) else {
        return;
    };
    let start = || {
        let queue = inotify::init(CreateFlags::CLOEXEC)?;
        inotify::add_watch(
            &queue,
            &folder,
            WatchFlags::CLOSE_WRITE | WatchFlags::MOVED_TO,
        )?;
        rustix::io::Result::Ok(queue)
    };
    // Fails when the desktop has no such folder. Then there is nothing to follow.
    let Ok(queue) = start() else { return };
    std::thread::spawn(move || {
        let mut buffer = [std::mem::MaybeUninit::uninit(); 1024];
        let mut events = inotify::Reader::new(queue, &mut buffer);
        while let Ok(event) = events.next() {
            let ours = event
                .file_name()
                .is_some_and(|name| name.to_bytes() == FILE.as_bytes());
            if ours && !changed() {
                return;
            }
        }
    });
}

/// The theme to use now, and whether it is the desktop's own.
pub fn current(appearance: Appearance) -> (MaterialTheme, bool) {
    match system() {
        Some(theme) => (theme, true),
        None => (brass(appearance), false),
    }
}

/// The desktop's own theme, or `None` when there is no readable one.
fn system() -> Option<MaterialTheme> {
    let file: Value = serde_json::from_slice(&std::fs::read(system_file()?).ok()?).ok()?;
    let appearance = match file["mode"].as_str()? {
        "light" => Appearance::Light,
        _ => Appearance::Dark,
    };
    let name = match appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    from_roles(&file["colors"][name], appearance)
}

fn brass(appearance: Appearance) -> MaterialTheme {
    let text = match appearance {
        Appearance::Light => BRASS_LIGHT,
        Appearance::Dark => BRASS_DARK,
    };
    let roles = serde_json::from_str(text).unwrap_or_default();
    from_roles(&roles, appearance).unwrap_or_else(|| with_font(ColorScheme::baseline(appearance)))
}

fn system_file() -> Option<PathBuf> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(std::env::home_dir()?.join(".cache")))?;
    Some(cache.join("DankMaterialShell").join(FILE))
}

/// Needs every role: a mix of two themes could put unreadable text on a surface.
fn from_roles(roles: &Value, appearance: Appearance) -> Option<MaterialTheme> {
    let mut colors = ColorScheme::baseline(appearance);
    for (name, role) in ROLES {
        colors.set_color(role, Argb::parse_hex(roles[name].as_str()?)?);
    }
    Some(with_font(colors))
}

fn with_font(colors: ColorScheme) -> MaterialTheme {
    let mut theme = MaterialTheme::default().colors(colors);
    let families = FontFamilies::default().with_primary(FONT);
    theme.typography.brand = families.clone();
    theme.typography.plain = families;
    theme
}

/// The colours this app draws with itself.
#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: Hsla,
    pub panel: Hsla,
    pub panel_hover: Hsla,
    pub row: Hsla,
    pub mark: Hsla,
    pub error: Hsla,
    pub text: Hsla,
    pub text_soft: Hsla,
    pub selected: Hsla,
    pub on_selected: Hsla,
    pub linux: Hsla,
    pub on_linux: Hsla,
    pub windows: Hsla,
    pub on_windows: Hsla,
    pub outline: Hsla,
}

impl Palette {
    pub fn new(theme: &MaterialTheme) -> Self {
        let scheme = &theme.colors;
        let argb = |role| scheme.color(role);
        let role = |role| hsla(argb(role));
        // The Windows key is plain steel. White text on the light outline colour is
        // just under 4.5:1, so light themes get a darker step.
        let (windows, on_windows) = match scheme.appearance() {
            Appearance::Dark => (
                role(ColorRole::Outline),
                role(ColorRole::SurfaceContainerLowest),
            ),
            Appearance::Light => (
                hsla(mix(
                    argb(ColorRole::Outline),
                    argb(ColorRole::OnSurfaceVariant),
                    0.4,
                )),
                gpui::white(),
            ),
        };
        Self {
            surface: role(ColorRole::Surface),
            panel: role(ColorRole::SurfaceContainer),
            panel_hover: role(ColorRole::SurfaceContainerHigh),
            row: role(ColorRole::SurfaceContainerHigh),
            mark: role(ColorRole::SurfaceContainerHighest),
            error: role(ColorRole::Error),
            text: role(ColorRole::OnSurface),
            text_soft: role(ColorRole::OnSurfaceVariant),
            selected: role(ColorRole::SecondaryContainer),
            on_selected: role(ColorRole::OnSecondaryContainer),
            linux: role(ColorRole::Primary),
            on_linux: role(ColorRole::OnPrimary),
            windows,
            on_windows,
            outline: role(ColorRole::Outline),
        }
    }
}

fn hsla(color: Argb) -> Hsla {
    let [a, r, g, b] = color.channels().map(|channel| f32::from(channel) / 255.0);
    gpui::Rgba { r, g, b, a }.into()
}

fn mix(from: Argb, to: Argb, amount: f32) -> Argb {
    let channel =
        |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    Argb::from_rgb(
        channel(from.red(), to.red()),
        channel(from.green(), to.green()),
        channel(from.blue(), to.blue()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brass_has_every_role() {
        for (text, appearance) in [
            (BRASS_DARK, Appearance::Dark),
            (BRASS_LIGHT, Appearance::Light),
        ] {
            let roles = serde_json::from_str(text).unwrap();
            assert!(from_roles(&roles, appearance).is_some());
        }
    }

    #[test]
    fn an_incomplete_theme_is_not_used() {
        let roles = serde_json::json!({ "primary": "#9ecafc" });
        assert!(from_roles(&roles, Appearance::Dark).is_none());
    }
}
