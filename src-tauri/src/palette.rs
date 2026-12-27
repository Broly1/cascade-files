//! The user's own theme colors, for the "Match desktop" style.
//!
//! Cascade's window is drawn in a webview, so it can't use GTK or Qt widgets
//! directly. Instead we read the colors the user picked, default or custom,
//! from wherever their desktop keeps them, and the frontend paints with them:
//!
//! - Plasma: the applied color scheme, which Plasma copies into `kdeglobals`.
//! - COSMIC: its theme files, the user's changes in `~/.config/cosmic` over the
//!   defaults in `/usr/share/cosmic`.
//! - GNOME, XFCE, Cinnamon, MATE and others: the GTK theme's `@define-color`
//!   colors (from `~/.local/share/themes`, `~/.themes` and the system theme
//!   folders), plus the user's own `~/.config/gtk-4.0|3.0/gtk.css` on top.
//!
//! Any color a desktop doesn't expose stays empty, and the frontend falls back
//! to its built-in GNOME or Plasma colors for it.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::home_dir;

/// One light or dark set of theme colors, each as CSS (`#rrggbb` or `rgba()`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThemePalette {
    /// Where it came from: "kde", "cosmic" or "gtk:<theme name>".
    pub source: String,
    pub window_bg: Option<String>,
    pub window_fg: Option<String>,
    /// Content area (file list).
    pub view_bg: Option<String>,
    pub view_fg: Option<String>,
    /// Every other row, when the theme sets one.
    pub view_alt_bg: Option<String>,
    pub sidebar_bg: Option<String>,
    pub header_bg: Option<String>,
    /// Popovers, cards and menus.
    pub card_bg: Option<String>,
    pub button_bg: Option<String>,
    pub border: Option<String>,
    pub dim_fg: Option<String>,
    pub accent: Option<String>,
    /// Text on the accent color.
    pub accent_fg: Option<String>,
    /// How solid a frosted window is, from 0 to 255, when the desktop says.
    pub glass_alpha: Option<u8>,
    /// Corner radius of the desktop's own windows, in pixels, when the desktop says.
    pub window_radius: Option<u8>,
}

impl ThemePalette {
    /// Whether it is a dark palette, judged by its background.
    fn is_dark(&self) -> Option<bool> {
        let bg = self.window_bg.as_deref().or(self.view_bg.as_deref())?;
        Some(Rgba::parse_css(bg)?.luminance() < 0.5)
    }

    /// Usable only with a background and a text color.
    fn usable(&self) -> bool {
        (self.window_bg.is_some() || self.view_bg.is_some())
            && (self.window_fg.is_some() || self.view_fg.is_some())
    }
}

/// The user's light and dark palettes for the running desktop (either may be
/// missing: a desktop usually has only the one in use).
#[derive(Debug, Default, PartialEq)]
pub struct Palettes {
    pub light: Option<ThemePalette>,
    pub dark: Option<ThemePalette>,
    /// Whether the theme the user picked is dark (its main palette, not a
    /// `gtk-dark.css` variant), for desktops that have no light/dark setting.
    pub primary_dark: Option<bool>,
}

impl Palettes {
    /// Files a palette under light or dark by its background; the first one
    /// found for a slot wins. `primary` marks the theme's main palette.
    fn add(&mut self, p: ThemePalette, primary: bool) {
        if !p.usable() {
            return;
        }
        let Some(dark) = p.is_dark() else { return };
        if primary && self.primary_dark.is_none() {
            self.primary_dark = Some(dark);
        }
        let slot = if dark {
            &mut self.dark
        } else {
            &mut self.light
        };
        if slot.is_none() {
            *slot = Some(p);
        }
    }
}

// ---- Colors -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct Rgba {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

impl Rgba {
    fn clamp(self) -> Rgba {
        let c = |v: f64| v.clamp(0.0, 1.0);
        Rgba {
            r: c(self.r),
            g: c(self.g),
            b: c(self.b),
            a: c(self.a),
        }
    }

    fn luminance(&self) -> f64 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    fn to_css(self) -> String {
        let c = self.clamp();
        let byte = |v: f64| (v * 255.0).round() as u8;
        if c.a >= 0.999 {
            format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
        } else {
            format!(
                "rgba({}, {}, {}, {:.3})",
                byte(c.r),
                byte(c.g),
                byte(c.b),
                c.a
            )
        }
    }

    /// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()` / `rgba()` and a few names.
    fn parse_css(s: &str) -> Option<Rgba> {
        let s = s.trim();
        match s.to_ascii_lowercase().as_str() {
            "white" => {
                return Some(Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                });
            }
            "black" => {
                return Some(Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                });
            }
            "transparent" => {
                return Some(Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                });
            }
            _ => {}
        }
        if let Some(hex) = s.strip_prefix('#') {
            let h = |i: usize, n: usize| u8::from_str_radix(&hex[i..i + n], 16).ok();
            let v = |x: u8, n: usize| {
                if n == 1 {
                    (x * 17) as f64 / 255.0
                } else {
                    x as f64 / 255.0
                }
            };
            let (n, count) = match hex.len() {
                3 => (1, 3),
                4 => (1, 4),
                6 => (2, 3),
                8 => (2, 4),
                _ => return None,
            };
            if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let mut ch = [1.0f64; 4];
            for (i, slot) in ch.iter_mut().enumerate().take(count) {
                *slot = v(h(i * n, n)?, n);
            }
            return Some(Rgba {
                r: ch[0],
                g: ch[1],
                b: ch[2],
                a: ch[3],
            });
        }
        let lower = s.to_ascii_lowercase();
        let inner = lower
            .strip_prefix("rgba(")
            .or_else(|| lower.strip_prefix("rgb("))?
            .strip_suffix(')')?;
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() < 3 || parts.len() > 4 {
            return None;
        }
        let chan = |p: &str| -> Option<f64> {
            match p.strip_suffix('%') {
                Some(pct) => pct.trim().parse::<f64>().ok().map(|v| v / 100.0),
                None => p.parse::<f64>().ok().map(|v| v / 255.0),
            }
        };
        let a = match parts.get(3) {
            Some(p) => match p.strip_suffix('%') {
                Some(pct) => pct.trim().parse::<f64>().ok()? / 100.0,
                None => p.parse::<f64>().ok()?,
            },
            None => 1.0,
        };
        Some(
            Rgba {
                r: chan(parts[0])?,
                g: chan(parts[1])?,
                b: chan(parts[2])?,
                a,
            }
            .clamp(),
        )
    }

    /// GTK's `shade()`: scales lightness and saturation in HLS.
    fn shade(self, f: f64) -> Rgba {
        let (h, l, s) = rgb_to_hls(self.r, self.g, self.b);
        let (r, g, b) = hls_to_rgb(h, (l * f).clamp(0.0, 1.0), (s * f).clamp(0.0, 1.0));
        Rgba { r, g, b, a: self.a }
    }

    fn mix(self, other: Rgba, f: f64) -> Rgba {
        let m = |a: f64, b: f64| a + (b - a) * f;
        Rgba {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: m(self.a, other.a),
        }
    }
}

fn rgb_to_hls(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, l, 0.0);
    }
    let d = max - min;
    let s = if l <= 0.5 {
        d / (max + min)
    } else {
        d / (2.0 - max - min)
    };
    let h = if r == max {
        (g - b) / d
    } else if g == max {
        2.0 + (b - r) / d
    } else {
        4.0 + (r - g) / d
    };
    ((h * 60.0).rem_euclid(360.0), l, s)
}

fn hls_to_rgb(h: f64, l: f64, s: f64) -> (f64, f64, f64) {
    if s == 0.0 {
        return (l, l, l);
    }
    let m2 = if l <= 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let m1 = 2.0 * l - m2;
    let val = |hue: f64| {
        let hue = hue.rem_euclid(360.0);
        if hue < 60.0 {
            m1 + (m2 - m1) * hue / 60.0
        } else if hue < 180.0 {
            m2
        } else if hue < 240.0 {
            m1 + (m2 - m1) * (240.0 - hue) / 60.0
        } else {
            m1
        }
    };
    (val(h + 120.0), val(h), val(h - 120.0))
}

// ---- GTK themes -------------------------------------------------------------------

/// Every `@define-color name value;` in a stylesheet (later ones win).
fn gtk_define_colors(css: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let css = strip_css_comments(css);
    for stmt in css.split(';') {
        let s = stmt.trim();
        let Some(rest) = s
            .rsplit("@define-color")
            .next()
            .filter(|_| s.contains("@define-color"))
        else {
            continue;
        };
        let rest = rest.trim();
        let Some(split) = rest.find(char::is_whitespace) else {
            continue;
        };
        let (name, value) = rest.split_at(split);
        out.insert(name.trim().to_string(), value.trim().to_string());
    }
    out
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Evaluates a GTK color expression: plain colors, `@name` references and the
/// `shade()`, `mix()`, `alpha()`, `lighter()` and `darker()` functions.
fn eval_gtk_color(expr: &str, defs: &HashMap<String, String>, depth: u8) -> Option<Rgba> {
    if depth > 16 {
        return None; // a reference loop
    }
    let e = expr.trim();
    if let Some(name) = e.strip_prefix('@') {
        return eval_gtk_color(defs.get(name)?, defs, depth + 1);
    }
    if let Some(c) = Rgba::parse_css(e) {
        return Some(c);
    }
    let open = e.find('(')?;
    let func = e[..open].trim().to_ascii_lowercase();
    let args = split_args(e[open + 1..].strip_suffix(')')?);
    let num = |s: &str| s.trim().parse::<f64>().ok();
    let color = |s: &str| eval_gtk_color(s, defs, depth + 1);
    let out = match (func.as_str(), args.as_slice()) {
        ("shade", [c, f]) => color(c)?.shade(num(f)?),
        ("lighter", [c]) => color(c)?.shade(1.3),
        ("darker", [c]) => color(c)?.shade(0.7),
        ("alpha", [c, f]) => {
            let c = color(c)?;
            Rgba {
                a: c.a * num(f)?,
                ..c
            }
        }
        ("mix", [a, b, f]) => color(a)?.mix(color(b)?, num(f)?),
        _ => return None,
    };
    Some(out.clamp())
}

/// Splits `a, f(b, c), d` at top-level commas.
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// A palette from GTK's named colors. libadwaita (GTK 4) names come first,
/// then the GTK 3 names most themes define.
fn palette_from_gtk_colors(defs: &HashMap<String, String>, source: &str) -> ThemePalette {
    let pick = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| defs.get(*n).and_then(|v| eval_gtk_color(v, defs, 0)))
            .map(Rgba::to_css)
    };
    ThemePalette {
        source: source.to_string(),
        window_bg: pick(&["window_bg_color", "theme_bg_color", "bg_color"]),
        window_fg: pick(&["window_fg_color", "theme_fg_color", "fg_color"]),
        view_bg: pick(&["view_bg_color", "theme_base_color", "base_color"]),
        view_fg: pick(&["view_fg_color", "theme_text_color", "text_color"]),
        view_alt_bg: None,
        sidebar_bg: pick(&["sidebar_bg_color"]),
        header_bg: pick(&["headerbar_bg_color"]),
        card_bg: pick(&["popover_bg_color", "card_bg_color"]),
        button_bg: None,
        border: pick(&["borders", "border_color", "unfocused_borders"]),
        dim_fg: pick(&["insensitive_fg_color", "theme_unfocused_fg_color"]),
        accent: pick(&[
            "accent_bg_color",
            "accent_color",
            "theme_selected_bg_color",
            "selected_bg_color",
        ]),
        accent_fg: pick(&[
            "accent_fg_color",
            "theme_selected_fg_color",
            "selected_fg_color",
        ]),
        glass_alpha: None,
        window_radius: None,
    }
}

/// Folders that may hold GTK themes, in GTK's search order, plus the host's in
/// a Flatpak sandbox.
fn gtk_theme_bases() -> Vec<PathBuf> {
    let home = home_dir();
    let data_home = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".local/share"));
    let mut bases = vec![data_home.join("themes"), home.join(".themes")];
    let dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    bases.extend(
        dirs.split(':')
            .filter(|d| !d.is_empty())
            .map(|d| Path::new(d).join("themes")),
    );
    for extra in [
        "/usr/share/themes",
        "/run/host/share/themes",
        "/run/host/usr/share/themes",
    ] {
        let p = PathBuf::from(extra);
        if !bases.contains(&p) {
            bases.push(p);
        }
    }
    bases
}

/// The `@define-color`s of a stylesheet, following its `@import`s: plain files,
/// and `resource:///` paths inside the theme's compiled `gtk.gresource` (Arc,
/// Yaru and many other themes keep their colors only there).
fn css_colors(path: &Path, depth: u8) -> HashMap<String, String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    if depth < 4 {
        for target in css_imports(&raw) {
            if let Some(rpath) = target.strip_prefix("resource://") {
                let bundle = path.parent().map(|d| d.join("gtk.gresource"));
                out.extend(
                    bundle
                        .map(|b| gresource_css_colors(&b, rpath))
                        .unwrap_or_default(),
                );
                continue;
            }
            let target = target.strip_prefix("file://").unwrap_or(&target);
            let p = path
                .parent()
                .map(|d| d.join(target))
                .unwrap_or_else(|| PathBuf::from(target));
            out.extend(css_colors(&p, depth + 1));
        }
    }
    out.extend(gtk_define_colors(&raw));
    out
}

fn css_imports(css: &str) -> Vec<String> {
    css.lines()
        .filter(|l| l.trim_start().starts_with("@import"))
        .filter_map(import_target)
        .collect()
}

/// The colors of a stylesheet inside a compiled GTK resource: the theme's own
/// `gtk.gresource`, or else the resources GTK itself carries (Adwaita and
/// Adwaita-dark are built into GTK; their theme folders only point there).
#[cfg(target_os = "linux")]
fn gresource_css_colors(bundle: &Path, rpath: &str) -> HashMap<String, String> {
    use gtk::gio::{self, Resource, ResourceLookupFlags};
    fn lookup(res: Option<&Resource>, rpath: &str) -> Option<String> {
        let bytes = res
            .and_then(|r| r.lookup_data(rpath, ResourceLookupFlags::NONE).ok())
            .or_else(|| gio::resources_lookup_data(rpath, ResourceLookupFlags::NONE).ok())?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
    fn walk(res: Option<&Resource>, rpath: &str, depth: u8, out: &mut HashMap<String, String>) {
        let Some(css) = lookup(res, rpath) else {
            return;
        };
        if depth < 4 {
            let dir = rpath.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            for target in css_imports(&css) {
                let next = match target.strip_prefix("resource://") {
                    Some(abs) => abs.to_string(),
                    None if !target.contains("://") => format!("{dir}/{target}"),
                    None => continue,
                };
                walk(res, &next, depth + 1, out);
            }
        }
        out.extend(gtk_define_colors(&css));
    }
    let res = Resource::load(bundle).ok();
    let mut out = HashMap::new();
    walk(res.as_ref(), rpath, 0, &mut out);
    out
}

#[cfg(not(target_os = "linux"))]
fn gresource_css_colors(_bundle: &Path, _rpath: &str) -> HashMap<String, String> {
    HashMap::new()
}

/// `@import url("x.css");` or `@import "x.css";` → `x.css`.
fn import_target(line: &str) -> Option<String> {
    let l = line.trim();
    let quoted = l.split('"').nth(1).or_else(|| l.split('\'').nth(1));
    let target = match quoted {
        Some(q) => q.to_string(),
        None => {
            let start = l.find("url(")? + 4;
            l[start..].split(')').next()?.trim().to_string()
        }
    };
    (!target.is_empty()).then_some(target)
}

/// The GTK theme name the running desktop has set.
#[cfg(target_os = "linux")]
fn gtk_theme_name(desktop: &str) -> Option<String> {
    use crate::icons::clean_theme_name;
    use crate::system::read_gsetting;
    let home = home_dir();
    let ini = || {
        fs::read_to_string(home.join(".config/gtk-3.0/settings.ini"))
            .ok()
            .and_then(|c| {
                c.lines().find_map(|line| {
                    let (k, v) = line.split_once('=')?;
                    (k.trim() == "gtk-theme-name")
                        .then(|| clean_theme_name(v))
                        .flatten()
                })
            })
    };
    let gsetting = |schema: &str| {
        read_gsetting(schema, "gtk-theme")
            .as_deref()
            .and_then(clean_theme_name)
    };
    let xfconf = || {
        let out = crate::host::host_command("xfconf-query")
            .args(["-c", "xsettings", "-p", "/Net/ThemeName"])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| clean_theme_name(&String::from_utf8_lossy(&out.stdout)))
            .flatten()
    };
    match desktop {
        "xfce" => xfconf().or_else(ini),
        "cinnamon" => gsetting("org.cinnamon.desktop.interface").or_else(ini),
        "mate" => gsetting("org.mate.interface").or_else(ini),
        "kde" | "lxqt" => ini(),
        _ => gsetting("org.gnome.desktop.interface").or_else(ini),
    }
}

/// The GTK theme's light and dark palettes, with the user's own
/// `~/.config/gtk-4.0|3.0/gtk.css` colors over them.
#[cfg(target_os = "linux")]
fn gtk_palettes(desktop: &str) -> Palettes {
    let home = home_dir();
    let mut user = HashMap::new();
    for ver in ["gtk-3.0", "gtk-4.0"] {
        user.extend(css_colors(
            &home.join(".config").join(ver).join("gtk.css"),
            0,
        ));
    }
    let name = gtk_theme_name(desktop);
    let mut out = Palettes::default();
    let mut found_theme = false;
    if let Some(name) = name.as_deref() {
        'bases: for base in gtk_theme_bases() {
            let dir = base.join(name);
            if !dir.is_dir() {
                continue;
            }
            for file in ["gtk.css", "gtk-dark.css"] {
                // libadwaita names first (GTK 4), then GTK 3's.
                let mut defs = css_colors(&dir.join("gtk-3.0").join(file), 0);
                defs.extend(css_colors(&dir.join("gtk-4.0").join(file), 0));
                if defs.is_empty() {
                    continue;
                }
                found_theme = true;
                let mut merged = defs;
                merged.extend(user.clone());
                out.add(
                    palette_from_gtk_colors(&merged, &format!("gtk:{name}")),
                    file == "gtk.css",
                );
            }
            if found_theme {
                break 'bases;
            }
        }
    }
    // Stock or unreadable theme: the user's own colors alone, if they set any.
    if !found_theme && !user.is_empty() {
        out.add(palette_from_gtk_colors(&user, "gtk:user"), true);
    }
    out
}

// ---- Plasma -----------------------------------------------------------------------

/// The applied color scheme from kdeglobals (`[Colors:Window]` and friends).
fn kde_palette(kdeglobals: &str) -> Option<ThemePalette> {
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut section = String::new();
    for raw in kdeglobals.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            sections
                .entry(section.clone())
                .or_default()
                .insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let color = |sec: &str, key: &str| -> Option<String> {
        let v = sections.get(sec)?.get(key)?;
        let n: Vec<u8> = v
            .split(',')
            .map(|p| p.trim().parse().ok())
            .collect::<Option<_>>()?;
        match n.as_slice() {
            [r, g, b] => Some(format!("#{r:02x}{g:02x}{b:02x}")),
            [r, g, b, a] => Some(
                Rgba {
                    r: *r as f64 / 255.0,
                    g: *g as f64 / 255.0,
                    b: *b as f64 / 255.0,
                    a: *a as f64 / 255.0,
                }
                .to_css(),
            ),
            _ => None,
        }
    };
    sections.get("Colors:Window")?;
    let accent =
        color("General", "AccentColor").or_else(|| color("Colors:Selection", "BackgroundNormal"));
    Some(ThemePalette {
        source: "kde".into(),
        window_bg: color("Colors:Window", "BackgroundNormal"),
        window_fg: color("Colors:Window", "ForegroundNormal"),
        view_bg: color("Colors:View", "BackgroundNormal"),
        view_fg: color("Colors:View", "ForegroundNormal"),
        view_alt_bg: color("Colors:View", "BackgroundAlternate"),
        sidebar_bg: color("Colors:Window", "BackgroundNormal"),
        header_bg: color("Colors:Header", "BackgroundNormal"),
        card_bg: color("Colors:View", "BackgroundNormal"),
        button_bg: color("Colors:Button", "BackgroundNormal"),
        border: None,
        dim_fg: color("Colors:Window", "ForegroundInactive"),
        accent,
        accent_fg: color("Colors:Selection", "ForegroundNormal"),
        glass_alpha: None,
        window_radius: None,
    })
}

// ---- LXQt -------------------------------------------------------------------------

/// LXQt's own palette from lxqt.conf, when the user turned it on
/// (Appearance → Palette, stored as `[Palette]` with `palette_override=true`).
fn lxqt_palette(conf: &str) -> Option<ThemePalette> {
    let mut section = String::new();
    let mut general = HashMap::new();
    let mut pal = HashMap::new();
    for raw in conf.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_ascii_lowercase();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let target = match section.as_str() {
                "general" => &mut general,
                "palette" => &mut pal,
                _ => continue,
            };
            target.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    if general.get("palette_override").map(String::as_str) != Some("true") {
        return None;
    }
    let c = |k: &str| {
        pal.get(k)
            .and_then(|v| Rgba::parse_css(v))
            .map(Rgba::to_css)
    };
    Some(ThemePalette {
        source: "lxqt".into(),
        window_bg: c("window_color"),
        window_fg: c("window_text_color"),
        view_bg: c("base_color"),
        view_fg: c("text_color"),
        view_alt_bg: None,
        sidebar_bg: c("window_color"),
        header_bg: None,
        card_bg: None,
        button_bg: None,
        border: None,
        dim_fg: None,
        accent: c("highlight_color"),
        accent_fg: c("highlighted_text_color"),
        glass_alpha: None,
        window_radius: None,
    })
}

// ---- COSMIC -----------------------------------------------------------------------

/// A tiny reader for the RON values COSMIC writes: nested `( key: value, … )`
/// structs whose leaves are numbers, booleans or names.
#[derive(Debug, Clone, PartialEq)]
enum Ron {
    Num(f64),
    Word(String),
    Struct(Vec<(Option<String>, Ron)>),
}

impl Ron {
    fn parse(src: &str) -> Option<Ron> {
        let tokens = ron_tokens(src);
        let mut pos = 0;
        let v = ron_value(&tokens, &mut pos)?;
        Some(v)
    }

    fn get(&self, key: &str) -> Option<&Ron> {
        match self {
            Ron::Struct(fields) => fields
                .iter()
                .find(|(k, _)| k.as_deref() == Some(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    fn path(&self, keys: &[&str]) -> Option<&Ron> {
        keys.iter().try_fold(self, |v, k| v.get(k))
    }

    fn num(&self) -> Option<f64> {
        match self {
            Ron::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// `(red: .., green: .., blue: .., alpha: ..)` (theme v1) or `"#RRGGBBAA"`
    /// (theme v2) as CSS.
    fn color(&self) -> Option<String> {
        if let Ron::Word(w) = self {
            return hex_color(w.trim_matches('"')).map(Rgba::to_css);
        }
        Some(
            Rgba {
                r: self.get("red")?.num()?,
                g: self.get("green")?.num()?,
                b: self.get("blue")?.num()?,
                a: self.get("alpha").and_then(Ron::num).unwrap_or(1.0),
            }
            .to_css(),
        )
    }
}

/// `#RRGGBB` or `#RRGGBBAA`.
fn hex_color(s: &str) -> Option<Rgba> {
    let h = s.strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| {
        u8::from_str_radix(&h[i..i + 2], 16)
            .ok()
            .map(|v| f64::from(v) / 255.0)
    };
    Some(Rgba {
        r: byte(0)?,
        g: byte(2)?,
        b: byte(4)?,
        a: if h.len() == 8 { byte(6)? } else { 1.0 },
    })
}

fn ron_tokens(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(std::mem::take(cur));
        }
    };
    for ch in src.chars() {
        match ch {
            '(' | ')' | ',' | ':' | '[' | ']' => {
                flush(&mut cur, &mut out);
                out.push(ch.to_string());
            }
            c if c.is_whitespace() => flush(&mut cur, &mut out),
            c => cur.push(c),
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn ron_value(t: &[String], pos: &mut usize) -> Option<Ron> {
    let tok = t.get(*pos)?.clone();
    *pos += 1;
    if tok == "(" || tok == "[" {
        let close = if tok == "(" { ")" } else { "]" };
        let mut fields = Vec::new();
        loop {
            match t.get(*pos).map(String::as_str) {
                Some(c) if c == close => {
                    *pos += 1;
                    break;
                }
                Some(",") => {
                    *pos += 1;
                    continue;
                }
                None => return None,
                _ => {}
            }
            // `key: value` or a bare value.
            let key = if t.get(*pos + 1).map(String::as_str) == Some(":") {
                let k = t[*pos].clone();
                *pos += 2;
                Some(k)
            } else {
                None
            };
            fields.push((key, ron_value(t, pos)?));
        }
        return Some(Ron::Struct(fields));
    }
    // `Some(x)`-style wrappers: keep the inner value.
    if t.get(*pos).map(String::as_str) == Some("(")
        && tok.chars().all(|c| c.is_alphanumeric() || c == '_')
    {
        if let Some(Ron::Struct(mut f)) = ron_value(t, pos) {
            return if f.len() == 1 && f[0].0.is_none() {
                Some(f.remove(0).1)
            } else {
                Some(Ron::Struct(f))
            };
        }
        return None;
    }
    Some(tok.parse::<f64>().map(Ron::Num).unwrap_or(Ron::Word(tok)))
}

/// One COSMIC theme setting: the user's file, else the installed default.
/// COSMIC's current theme format (v2, colors as `"#RRGGBBAA"`) wins over the
/// old one (v1), which newer COSMIC leaves behind with stale defaults.
#[cfg(target_os = "linux")]
fn cosmic_setting(theme: &str, key: &str) -> Option<Ron> {
    let mut bases = vec![home_dir().join(".config/cosmic")];
    let dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    bases.extend(
        dirs.split(':')
            .filter(|d| !d.is_empty())
            .map(|d| Path::new(d).join("cosmic")),
    );
    bases.push(PathBuf::from("/usr/share/cosmic"));
    bases.push(PathBuf::from("/run/host/usr/share/cosmic"));
    ["v2", "v1"]
        .iter()
        .flat_map(|v| bases.iter().map(move |b| b.join(theme).join(v).join(key)))
        .find_map(|f| fs::read_to_string(f).ok())
        .and_then(|s| Ron::parse(&s))
}

/// The radius COSMIC gives its windows, from the Round, Slightly round or Square
/// style. Its compositor widens the theme's small radius, unless it is nearly square.
fn cosmic_window_radius(radii: &Ron) -> Option<u8> {
    let Some(Ron::Struct(corners)) = radii.get("radius_s") else {
        return None;
    };
    let small = corners.first()?.1.num()?;
    let radius = if small < 4.0 { small } else { small + 4.0 };
    Some(radius.round() as u8)
}

/// Which windows COSMIC's compositor cuts to the corners of its style ("Match system
/// corners" in its settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowClip {
    pub floating: bool,
    pub tiled: bool,
}

/// Both are on until the user turns them off, and nothing is written until then.
fn cosmic_window_clip(settings: Option<&Ron>) -> WindowClip {
    let on = |key| !matches!(settings.and_then(|s| s.get(key)), Some(Ron::Word(w)) if w == "false");
    WindowClip {
        floating: on("clip_floating_windows"),
        tiled: on("clip_tiled_windows"),
    }
}

#[cfg(target_os = "linux")]
pub fn detect_window_clip(desktop: &str) -> Option<WindowClip> {
    (desktop == "cosmic").then(|| {
        cosmic_window_clip(
            cosmic_setting("com.system76.CosmicComp", "appearance_settings").as_ref(),
        )
    })
}

#[cfg(not(target_os = "linux"))]
pub fn detect_window_clip(_desktop: &str) -> Option<WindowClip> {
    None
}

/// COSMIC's light or dark theme as a palette.
fn cosmic_palette(get: impl Fn(&str) -> Option<Ron>) -> Option<ThemePalette> {
    let background = get("background")?;
    let primary = get("primary");
    let secondary = get("secondary");
    let accent = get("accent");
    // Set by the Frosty, Glassy or Custom mode in COSMIC Settings.
    let glass = get("transparent_background");
    let c =
        |v: &Option<Ron>, keys: &[&str]| v.as_ref().and_then(|r| r.path(keys)).and_then(Ron::color);
    let bg = Some(background);
    Some(ThemePalette {
        source: "cosmic".into(),
        window_bg: c(&bg, &["base"]),
        window_fg: c(&bg, &["on"]),
        view_bg: c(&primary, &["base"]),
        view_fg: c(&primary, &["on"]),
        view_alt_bg: None,
        sidebar_bg: c(&bg, &["base"]),
        header_bg: c(&bg, &["base"]),
        card_bg: c(&secondary, &["base"]),
        button_bg: c(&primary, &["component", "base"]),
        border: c(&primary, &["divider"]),
        dim_fg: None,
        accent: c(&accent, &["base"]),
        accent_fg: c(&accent, &["on"]),
        glass_alpha: c(&glass, &["base"])
            .and_then(|css| Rgba::parse_css(&css))
            .map(|color| (color.a * 255.0).round() as u8),
        window_radius: get("corner_radii").as_ref().and_then(cosmic_window_radius),
    })
}

// ---- Entry point ------------------------------------------------------------------

/// The user's palettes for the running desktop.
#[cfg(target_os = "linux")]
pub fn detect_palettes(desktop: &str) -> Palettes {
    match desktop {
        "kde" => {
            let mut out = Palettes::default();
            if let Some(p) = fs::read_to_string(home_dir().join(".config/kdeglobals"))
                .ok()
                .and_then(|c| kde_palette(&c))
            {
                out.add(p, true);
            }
            out
        }
        "cosmic" => {
            let mut out = Palettes::default();
            for theme in [
                "com.system76.CosmicTheme.Dark",
                "com.system76.CosmicTheme.Light",
            ] {
                // COSMIC reports its light/dark mode itself (settings portal).
                if let Some(p) = cosmic_palette(|k| cosmic_setting(theme, k)) {
                    out.add(p, false);
                }
            }
            out
        }
        "lxqt" => {
            let home = home_dir();
            let user = fs::read_to_string(home.join(".config/lxqt/lxqt.conf"))
                .ok()
                .and_then(|c| lxqt_palette(&c));
            match user {
                Some(p) => {
                    let mut out = Palettes::default();
                    out.add(p, true);
                    out
                }
                None => gtk_palettes(desktop),
            }
        }
        _ => gtk_palettes(desktop),
    }
}

#[cfg(not(target_os = "linux"))]
pub fn detect_palettes(_desktop: &str) -> Palettes {
    Palettes::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn parses_css_colors() {
        assert_eq!(Rgba::parse_css("#2e3440").unwrap().to_css(), "#2e3440");
        assert_eq!(Rgba::parse_css("#fff").unwrap().to_css(), "#ffffff");
        assert_eq!(
            Rgba::parse_css("rgb(46, 52, 64)").unwrap().to_css(),
            "#2e3440"
        );
        assert_eq!(
            Rgba::parse_css("rgba(0, 0, 0, 0.5)").unwrap().to_css(),
            "rgba(0, 0, 0, 0.500)"
        );
        assert_eq!(Rgba::parse_css("white").unwrap().to_css(), "#ffffff");
        assert!(Rgba::parse_css("#zzzzzz").is_none());
        assert!(Rgba::parse_css("@theme_bg_color").is_none());
    }

    #[test]
    fn reads_define_colors_without_comments() {
        let css = "/* @define-color old #000000; */\n@define-color theme_bg_color #2e3440;\n\
                   @define-color theme_fg_color @fg_color;\n.button { color: red; }";
        let d = gtk_define_colors(css);
        assert_eq!(d.get("theme_bg_color").map(String::as_str), Some("#2e3440"));
        assert_eq!(
            d.get("theme_fg_color").map(String::as_str),
            Some("@fg_color")
        );
        assert!(!d.contains_key("old"));
    }

    #[test]
    fn evaluates_gtk_color_functions() {
        let d = defs(&[("bg", "#808080"), ("fg", "@bg"), ("loop", "@loop")]);
        assert_eq!(eval_gtk_color("@fg", &d, 0).unwrap().to_css(), "#808080");
        assert_eq!(
            eval_gtk_color("alpha(@bg, 0.5)", &d, 0).unwrap().to_css(),
            "rgba(128, 128, 128, 0.500)"
        );
        assert_eq!(
            eval_gtk_color("mix(#000000, #ffffff, 0.5)", &d, 0)
                .unwrap()
                .to_css(),
            "#808080"
        );
        assert_eq!(
            eval_gtk_color("shade(#808080, 0.5)", &d, 0)
                .unwrap()
                .to_css(),
            "#404040"
        );
        assert_eq!(
            eval_gtk_color("mix(@bg, shade(#ffffff, 1.0), 1.0)", &d, 0)
                .unwrap()
                .to_css(),
            "#ffffff"
        );
        assert!(eval_gtk_color("@loop", &d, 0).is_none());
        assert!(eval_gtk_color("@missing", &d, 0).is_none());
    }

    #[test]
    fn gtk3_theme_becomes_a_dark_palette() {
        let d = gtk_define_colors(
            "@define-color theme_bg_color #2e3440; @define-color theme_fg_color #d8dee9;\
             @define-color theme_base_color #3b4252; @define-color theme_selected_bg_color #88c0d0;\
             @define-color borders shade(@theme_bg_color, 0.8);",
        );
        let p = palette_from_gtk_colors(&d, "gtk:Nordic");
        assert_eq!(p.window_bg.as_deref(), Some("#2e3440"));
        assert_eq!(p.view_bg.as_deref(), Some("#3b4252"));
        assert_eq!(p.accent.as_deref(), Some("#88c0d0"));
        assert!(p.border.is_some());
        let mut all = Palettes::default();
        all.add(p, true);
        assert!(all.dark.is_some() && all.light.is_none());
        assert_eq!(all.primary_dark, Some(true));
    }

    #[test]
    fn a_darker_variant_does_not_make_a_light_theme_dark() {
        // Arc-Darker: light gtk.css (the user's pick) plus a dark gtk-dark.css.
        let light = ThemePalette {
            window_bg: Some("#f5f6f7".into()),
            window_fg: Some("#5c616c".into()),
            ..Default::default()
        };
        let dark = ThemePalette {
            window_bg: Some("#383c4a".into()),
            window_fg: Some("#d3dae3".into()),
            ..Default::default()
        };
        let mut all = Palettes::default();
        all.add(light, true);
        all.add(dark, false);
        assert_eq!(all.primary_dark, Some(false));
        assert!(all.light.is_some() && all.dark.is_some());
    }

    #[test]
    fn libadwaita_names_win_over_gtk3_names() {
        let d = defs(&[
            ("window_bg_color", "#fafafa"),
            ("theme_bg_color", "#000000"),
            ("window_fg_color", "#222222"),
        ]);
        let p = palette_from_gtk_colors(&d, "gtk:x");
        assert_eq!(p.window_bg.as_deref(), Some("#fafafa"));
    }

    #[test]
    fn kde_color_scheme_from_kdeglobals() {
        let k = "[Colors:Window]\nBackgroundNormal=32,35,38\nForegroundNormal=252,252,252\nForegroundInactive=161,169,177\n\
                 [Colors:View]\nBackgroundNormal=20,22,24\nForegroundNormal=252,252,252\nBackgroundAlternate=29,31,34\n\
                 [Colors:Selection]\nBackgroundNormal=61,174,233\nForegroundNormal=255,255,255\n\
                 [General]\nAccentColor=233,100,61\n";
        let p = kde_palette(k).unwrap();
        assert_eq!(p.window_bg.as_deref(), Some("#202326"));
        assert_eq!(p.view_alt_bg.as_deref(), Some("#1d1f22"));
        assert_eq!(p.accent.as_deref(), Some("#e9643d"));
        assert_eq!(p.accent_fg.as_deref(), Some("#ffffff"));
        assert_eq!(p.is_dark(), Some(true));
        assert!(kde_palette("[General]\nAccentColor=1,2,3\n").is_none());
    }

    const COSMIC_BG: &str = "(\n    base: (\n        red: 0.10588235,\n        green: 0.10588235,\n        blue: 0.10588235,\n        alpha: 1.0,\n    ),\n    component: (\n        base: (red: 0.2, green: 0.2, blue: 0.2, alpha: 1.0),\n    ),\n    divider: (red: 0.75, green: 0.75, blue: 0.75, alpha: 0.2),\n    on: (red: 0.75294, green: 0.75294, blue: 0.75294, alpha: 1.0),\n    small_widget: (red: 0.1, green: 0.1, blue: 0.1, alpha: 0.25),\n)";

    #[test]
    fn reads_cosmic_ron() {
        let r = Ron::parse(COSMIC_BG).unwrap();
        assert_eq!(
            r.path(&["base"]).and_then(Ron::color).as_deref(),
            Some("#1b1b1b")
        );
        assert_eq!(
            r.path(&["component", "base"])
                .and_then(Ron::color)
                .as_deref(),
            Some("#333333")
        );
        assert_eq!(
            r.path(&["divider"]).and_then(Ron::color).as_deref(),
            Some("rgba(191, 191, 191, 0.200)")
        );
        assert_eq!(Ron::parse("true"), Some(Ron::Word("true".into())));
        assert_eq!(
            Ron::parse("Some((red: 1.0, green: 0.0, blue: 0.0))")
                .unwrap()
                .color()
                .as_deref(),
            Some("#ff0000")
        );
    }

    #[test]
    fn reads_cosmic_v2_hex_colors() {
        // COSMIC's theme v2 writes colors as "#RRGGBBAA" strings
        let r = Ron::parse(
            "(\n    base: \"#CBC5B5FF\",\n    component: (\n        base: \"#E7E1D0FF\",\n    ),\n    divider: \"#22160933\",\n    on: \"#040100FF\",\n)",
        )
        .unwrap();
        assert_eq!(
            r.path(&["base"]).and_then(Ron::color).as_deref(),
            Some("#cbc5b5")
        );
        assert_eq!(
            r.path(&["component", "base"])
                .and_then(Ron::color)
                .as_deref(),
            Some("#e7e1d0")
        );
        assert_eq!(
            r.path(&["divider"]).and_then(Ron::color).as_deref(),
            Some("rgba(34, 22, 9, 0.200)")
        );
        assert_eq!(Ron::parse("\"#123\"").unwrap().color(), None);
    }

    #[test]
    fn cosmic_cuts_windows_unless_told_not_to() {
        let clip = |settings: Option<&str>| {
            let parsed = settings.map(|s| Ron::parse(s).unwrap());
            let clip = cosmic_window_clip(parsed.as_ref());
            (clip.floating, clip.tiled)
        };
        assert_eq!(clip(None), (true, true));
        assert_eq!(
            clip(Some(
                "(clip_floating_windows: false, clip_tiled_windows: true, shadow_tiled_windows: false)"
            )),
            (false, true)
        );
    }

    #[test]
    fn cosmic_windows_follow_the_corner_style() {
        let radius = |small: &str| {
            let radii = format!(
                "(radius_0: (0.0, 0.0, 0.0, 0.0), radius_s: ({small}, {small}, {small}, {small}),)"
            );
            cosmic_window_radius(&Ron::parse(&radii).unwrap())
        };
        assert_eq!(radius("8.0"), Some(12)); // Round
        assert_eq!(radius("2.0"), Some(2)); // Square
        assert_eq!(
            cosmic_window_radius(&Ron::parse("(radius_s: 8.0)").unwrap()),
            None
        );
    }

    #[test]
    fn cosmic_theme_becomes_a_palette() {
        let accent = "(base: (red: 0.388, green: 0.816, blue: 0.875, alpha: 1.0), on: (red: 0.0, green: 0.0, blue: 0.0, alpha: 1.0))";
        let p = cosmic_palette(|k| match k {
            "background" => Ron::parse(COSMIC_BG),
            "accent" => Ron::parse(accent),
            "transparent_background" => Ron::parse("(base: \"#1B1B1B71\")"),
            _ => None,
        })
        .unwrap();
        assert_eq!(p.glass_alpha, Some(0x71));
        assert_eq!(p.window_bg.as_deref(), Some("#1b1b1b"));
        assert_eq!(p.window_fg.as_deref(), Some("#c0c0c0"));
        assert_eq!(p.accent_fg.as_deref(), Some("#000000"));
        assert_eq!(p.is_dark(), Some(true));
        assert!(cosmic_palette(|_| None).is_none());
    }

    #[test]
    fn lxqt_palette_only_when_turned_on() {
        let on = "[General]\npalette_override=true\n[Palette]\nwindow_color=#2b2b2b\nwindow_text_color=#eeeeee\n\
                  base_color=#1e1e1e\ntext_color=#ffffff\nhighlight_color=#ff8800\n";
        let p = lxqt_palette(on).unwrap();
        assert_eq!(p.window_bg.as_deref(), Some("#2b2b2b"));
        assert_eq!(p.accent.as_deref(), Some("#ff8800"));
        assert!(lxqt_palette(&on.replace("=true", "=false")).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_colors_built_into_gtk() {
        // Adwaita-dark's theme folder only imports GTK's built-in stylesheet.
        // GTK registers those resources when it starts (the app always has);
        // skip where there is no display to start it on.
        if gtk::init().is_err() {
            return;
        }
        let colors = gresource_css_colors(
            Path::new("/nonexistent/gtk.gresource"),
            "/org/gtk/libgtk/theme/Adwaita/gtk-contained-dark.css",
        );
        let p = palette_from_gtk_colors(&colors, "gtk:Adwaita-dark");
        assert_eq!(p.is_dark(), Some(true), "{colors:?}");
    }

    #[test]
    fn import_targets() {
        assert_eq!(
            import_target("@import url(\"colors.css\");").as_deref(),
            Some("colors.css")
        );
        assert_eq!(
            import_target("@import 'a/b.css';").as_deref(),
            Some("a/b.css")
        );
        assert_eq!(
            import_target("@import url(x.css);").as_deref(),
            Some("x.css")
        );
    }

    /// Prints what this machine's desktop gives, for checking a theme by hand:
    /// `cargo test --lib palette::tests::show_this_desktop -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn show_this_desktop() {
        let desktop = crate::system::detect_desktop();
        println!("desktop: {desktop}\n{:#?}", detect_palettes(desktop));
        let prefs = crate::system::collect_system_preferences();
        println!(
            "color scheme: {}\nicon theme: {:?}\nlight palette: {:?}\ndark palette: {:?}",
            prefs.color_scheme,
            prefs.icon_theme,
            prefs.palette_light.as_ref().map(|p| &p.source),
            prefs.palette_dark.as_ref().map(|p| &p.source),
        );
    }
}
