//! Keeps the AVE looks (`src/static/themes/ave-*`) complete and readable.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use seelen_core::resource::{ResourceText, SluResource, Theme, ThemeColorScheme};

/// Minimum for texts, same rule as WCAG AA.
const TEXT_CONTRAST: f64 = 4.5;
/// Minimum for signs that aren't texts, like the focus ring.
const SIGN_CONTRAST: f64 = 3.0;

const LOOKS: usize = 42;

type Rgb = [u8; 3];

struct Look {
    name: String,
    folder: PathBuf,
    theme: Theme,
    /// the `--ave-*` variables, without the prefix
    vars: HashMap<String, String>,
}

impl Look {
    async fn load(folder: PathBuf) -> Self {
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        let theme = Theme::load(&folder)
            .await
            .unwrap_or_else(|err| panic!("{name} can't be loaded: {err}"));
        let vars = read_variables(theme.shared_styles.as_deref().unwrap_or_default());
        Self {
            name,
            folder,
            theme,
            vars,
        }
    }

    /// All the colors inside of a variable, a gradient has more than one.
    fn colors(&self, var: &str) -> Vec<Rgb> {
        let value = self.resolve(var);
        let colors: Vec<Rgb> = value
            .split('#')
            .skip(1)
            .filter_map(|part| parse_hex(part.get(..6)?))
            .collect();
        assert!(!colors.is_empty(), "{}: no color in {var}", self.name);
        colors
    }

    fn resolve(&self, var: &str) -> String {
        let value = self
            .vars
            .get(var)
            .unwrap_or_else(|| panic!("{}: --ave-{var} is not set", self.name));
        match value.strip_prefix("var(--ave-") {
            Some(other) => self.resolve(other.trim_end_matches(')')),
            None => value.clone(),
        }
    }

    fn check(&self, texts: &[&str], backgrounds: &[&str], min: f64, problems: &mut Vec<String>) {
        for text in texts {
            for background in backgrounds {
                let contrast = self
                    .colors(background)
                    .into_iter()
                    .flat_map(|bg| self.colors(text).into_iter().map(move |fg| (fg, bg)))
                    .map(|(fg, bg)| contrast(luminance(fg), luminance(bg)))
                    .fold(f64::INFINITY, f64::min);
                if contrast < min {
                    problems.push(format!(
                        "{}: {text} on {background} is {contrast:.2}:1",
                        self.name
                    ));
                }
            }
        }
    }
}

fn read_variables(css: &str) -> HashMap<String, String> {
    css.lines()
        .filter_map(|line| line.trim().strip_prefix("--ave-")?.split_once(':'))
        .map(|(name, value)| {
            let value = value.trim().trim_end_matches(';').to_string();
            (name.to_string(), value)
        })
        .collect()
}

fn parse_hex(hex: &str) -> Option<Rgb> {
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

fn luminance(color: Rgb) -> f64 {
    let [r, g, b] = color.map(|channel| {
        let v = channel as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

async fn load_looks() -> Vec<Look> {
    let themes = Path::new(env!("CARGO_MANIFEST_DIR")).join("static/themes");
    let mut looks = Vec::new();
    for entry in std::fs::read_dir(themes).unwrap().flatten() {
        if entry.file_name().to_string_lossy().starts_with("ave-") {
            looks.push(Look::load(entry.path()).await);
        }
    }
    looks
}

#[test]
fn reads_colors_and_measures_contrast() {
    assert_eq!(parse_hex("ff6a00"), Some([255, 106, 0]));
    assert_eq!(contrast(luminance([0; 3]), luminance([255; 3])), 21.0);

    let vars = read_variables(":root {\n  --ave-text: #ffffff;\n  --ave-bar: var(--ave-text);\n}");
    assert_eq!(vars["text"], "#ffffff");
    assert_eq!(vars["bar"], "var(--ave-text)");
}

#[tokio::test]
async fn every_look_is_complete() {
    let looks = load_looks().await;
    assert_eq!(looks.len(), LOOKS);

    for Look {
        name,
        folder,
        theme,
        ..
    } in &looks
    {
        assert_eq!(*theme.id.to_string(), name.replacen("ave-", "@ave/", 1));

        let scheme = match theme.color_scheme {
            Some(ThemeColorScheme::Light) => "light",
            Some(ThemeColorScheme::Dark) => "dark",
            None => panic!("{name} has no color scheme"),
        };
        let css = theme.shared_styles.as_deref().unwrap_or_default();
        assert!(
            css.contains(&format!("color-scheme: {scheme} !important")),
            "the styles and the metadata of {name} have different color schemes"
        );

        for text in [&theme.metadata.display_name, &theme.metadata.description] {
            let ResourceText::Localized(texts) = text else {
                panic!("{name} is not translated");
            };
            for language in ["en", "tr"] {
                assert!(
                    texts.get(language).is_some_and(|text| !text.is_empty()),
                    "{name} has a missing text in {language}"
                );
            }
        }
        for asset in ["art.webp", "portrait.webp"] {
            assert!(
                folder.join("assets").join(asset).is_file(),
                "{name}: {asset}"
            );
        }
    }
}

#[tokio::test]
async fn every_text_is_readable() {
    let texts = ["text", "text-secondary", "text-muted", "accent-text"];
    let mut problems = Vec::new();

    for look in load_looks().await {
        let mut check = |texts: &[&str], backgrounds: &[&str], min| {
            look.check(texts, backgrounds, min, &mut problems);
        };

        check(&texts, &["surface", "elevated", "bar"], TEXT_CONTRAST);
        check(
            &["warning", "danger"],
            &["surface", "elevated"],
            TEXT_CONTRAST,
        );
        check(&["danger"], &["danger-tint", "hover"], TEXT_CONTRAST);
        check(&["on-danger"], &["danger"], TEXT_CONTRAST);
        check(
            &["text", "text-secondary"],
            &["sunken", "input"],
            TEXT_CONTRAST,
        );

        check(&texts, &["hover", "selected"], TEXT_CONTRAST);
        check(&["text"], &["pressed"], TEXT_CONTRAST);

        check(
            &["on-accent"],
            &["accent", "accent-fill", "accent-hover"],
            TEXT_CONTRAST,
        );
        check(
            &["button-text", "button-text-hover"],
            &["button"],
            TEXT_CONTRAST,
        );

        check(&["mark"], &["surface", "elevated", "bar"], SIGN_CONTRAST);
    }

    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[tokio::test]
async fn the_drawings_never_hide_a_text() {
    let looks = load_looks().await;

    let problems: Vec<String> = std::thread::scope(|scope| {
        let checks: Vec<_> = looks
            .iter()
            .map(|look| {
                scope.spawn(move || {
                    let art = image::open(look.folder.join("assets/art.webp")).unwrap();
                    let (mut darkest, mut lightest) = (f64::INFINITY, 0.0_f64);
                    for pixel in art.to_rgb8().pixels() {
                        let light = luminance(pixel.0);
                        darkest = darkest.min(light);
                        lightest = lightest.max(light);
                    }

                    let mut problems = Vec::new();
                    for text in [
                        "text",
                        "text-secondary",
                        "text-muted",
                        "accent-text",
                        "danger",
                    ] {
                        let text_light = luminance(look.colors(text)[0]);
                        let worst =
                            contrast(text_light, darkest).min(contrast(text_light, lightest));
                        if worst < TEXT_CONTRAST {
                            problems.push(format!("{}: {text} is {worst:.2}:1", look.name));
                        }
                    }
                    problems
                })
            })
            .collect();
        checks.into_iter().flat_map(|c| c.join().unwrap()).collect()
    });

    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
