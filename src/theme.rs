use gpui_linux_look_and_feel::native_theme_gpui::native_theme;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Svg,
    Raster,
}

#[derive(Debug, Clone)]
pub struct Icon {
    pub name: String,
    pub path: PathBuf,
    pub kind: IconKind,
    pub symbolic: bool,
}

#[derive(Debug, Clone, Default)]
pub struct IconDirs {
    pub bases: Vec<PathBuf>,
}

impl IconDirs {
    pub fn from_env() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let data_home = std::env::var_os("XDG_DATA_HOME");
        let data_dirs = std::env::var_os("XDG_DATA_DIRS");
        Self {
            bases: base_dirs(home.as_deref(), data_home.as_deref(), data_dirs.as_deref()),
        }
    }
}

fn base_dirs(
    home: Option<&Path>,
    data_home: Option<&OsStr>,
    data_dirs: Option<&OsStr>,
) -> Vec<PathBuf> {
    let non_empty = |v: Option<&OsStr>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
    let data_home = non_empty(data_home).or_else(|| home.map(|h| h.join(".local/share")));
    let data_dirs = data_dirs
        .filter(|v| !v.is_empty())
        .unwrap_or(OsStr::new("/usr/local/share:/usr/share"));
    data_home
        .into_iter()
        .map(|d| d.join("icons"))
        .chain(home.map(|h| h.join(".icons")))
        .chain(std::env::split_paths(data_dirs).map(|d| d.join("icons")))
        .collect()
}

pub fn current_theme() -> String {
    native_theme::detect::system_icon_theme().unwrap_or_else(|e| {
        eprintln!("icon theme not detected, using hicolor: {e}");
        HICOLOR.into()
    })
}

const HICOLOR: &str = "hicolor";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirKind {
    Fixed,
    Scalable,
    Threshold,
}

#[derive(Debug)]
struct DirSpec {
    name: String,
    kind: DirKind,
    size: u32,
    min: u32,
    max: u32,
    threshold: u32,
}

impl DirSpec {
    /// DirectorySizeDistance from the icon theme spec, at scale 1.
    fn distance(&self, size: u32) -> u32 {
        let (lo, hi) = match self.kind {
            DirKind::Fixed => (self.size, self.size),
            DirKind::Scalable => (self.min, self.max),
            DirKind::Threshold => (
                self.size.saturating_sub(self.threshold),
                self.size.saturating_add(self.threshold),
            ),
        };
        if size < lo {
            lo - size
        } else {
            size.saturating_sub(hi)
        }
    }
}

#[derive(Debug, Default)]
struct ThemeIndex {
    inherits: Vec<String>,
    dirs: Vec<DirSpec>,
}

type Section<'a> = HashMap<&'a str, &'a str>;

fn parse_sections(text: &str) -> HashMap<&str, Section<'_>> {
    let mut sections: HashMap<&str, Section<'_>> = HashMap::new();
    let mut current: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(name);
        } else if let (Some(section), Some((key, value))) = (current, line.split_once('=')) {
            sections
                .entry(section)
                .or_default()
                .insert(key.trim(), value.trim());
        }
    }
    sections
}

fn parse_dir_spec(name: &str, section: &Section<'_>) -> Option<DirSpec> {
    let number = |key: &str| section.get(key).and_then(|v| v.parse::<u32>().ok());
    let size = number("Size")?;
    if number("Scale").unwrap_or(1) > 1 {
        return None;
    }
    let kind = match section.get("Type").copied() {
        Some("Fixed") => DirKind::Fixed,
        Some("Scalable") => DirKind::Scalable,
        _ => DirKind::Threshold,
    };
    Some(DirSpec {
        name: name.to_owned(),
        kind,
        size,
        min: number("MinSize").unwrap_or(size),
        max: number("MaxSize").unwrap_or(size),
        threshold: number("Threshold").unwrap_or(2),
    })
}

fn parse_index_theme(text: &str) -> ThemeIndex {
    let sections = parse_sections(text);
    let header = sections.get("Icon Theme");
    let list = |key: &str| -> Vec<&str> {
        header
            .and_then(|h| h.get(key))
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let dirs = list("Directories")
        .into_iter()
        .chain(list("ScaledDirectories"))
        .filter_map(|name| parse_dir_spec(name, sections.get(name)?))
        .collect();
    ThemeIndex {
        inherits: list("Inherits").into_iter().map(str::to_owned).collect(),
        dirs,
    }
}

fn read_theme_index(theme: &str, dirs: &IconDirs) -> Option<ThemeIndex> {
    if theme.is_empty() || theme.contains('/') || theme == ".." {
        return None;
    }
    dirs.bases
        .iter()
        .find_map(|base| fs::read_to_string(base.join(theme).join("index.theme")).ok())
        .map(|text| parse_index_theme(&text))
}

fn collect_chain(
    theme: &str,
    dirs: &IconDirs,
    seen: &mut HashSet<String>,
    chain: &mut Vec<(String, ThemeIndex)>,
) {
    if !seen.insert(theme.to_owned()) {
        return;
    }
    let Some(index) = read_theme_index(theme, dirs) else {
        return;
    };
    let parents = index.inherits.clone();
    chain.push((theme.to_owned(), index));
    for parent in &parents {
        collect_chain(parent, dirs, seen, chain);
    }
}

fn theme_chain(requested: &str, dirs: &IconDirs) -> Vec<(String, ThemeIndex)> {
    let mut seen = HashSet::new();
    let mut chain = Vec::new();
    collect_chain(requested, dirs, &mut seen, &mut chain);
    if chain.iter().all(|(name, _)| name != requested) {
        eprintln!("icon theme {requested:?} not found, using hicolor");
    }
    collect_chain(HICOLOR, dirs, &mut seen, &mut chain);
    chain
}

fn is_better(candidate: (u32, IconKind), current: (u32, IconKind)) -> bool {
    candidate.0 < current.0
        || (candidate.0 == current.0
            && candidate.1 == IconKind::Svg
            && current.1 == IconKind::Raster)
}

fn scan_theme(
    theme: &str,
    index: &ThemeIndex,
    dirs: &IconDirs,
    size: u32,
) -> HashMap<String, (u32, Icon)> {
    let mut found: HashMap<String, (u32, Icon)> = HashMap::new();
    for spec in &index.dirs {
        let distance = spec.distance(size);
        for base in &dirs.bases {
            let Ok(entries) = fs::read_dir(base.join(theme).join(&spec.name)) else {
                continue;
            };
            for path in entries.filter_map(|e| e.ok()).map(|e| e.path()) {
                let kind = match path.extension().and_then(OsStr::to_str) {
                    Some("svg") => IconKind::Svg,
                    Some("png") => IconKind::Raster,
                    _ => continue,
                };
                // metadata follows symlinks, so broken links drop out here
                if !fs::metadata(&path).is_ok_and(|m| m.is_file()) {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(OsStr::to_str) else {
                    continue;
                };
                let name = stem.strip_suffix(".symbolic").unwrap_or(stem).to_owned();
                let better = found
                    .get(&name)
                    .is_none_or(|(d, old)| is_better((distance, kind), (*d, old.kind)));
                if better {
                    let symbolic = name.ends_with("-symbolic");
                    let icon = Icon {
                        name: name.clone(),
                        path,
                        kind,
                        symbolic,
                    };
                    found.insert(name, (distance, icon));
                }
            }
        }
    }
    found
}

/// Sorted by name, one entry per name.
pub fn load_index(theme: &str, dirs: &IconDirs, size: u32) -> Vec<Icon> {
    let mut icons: HashMap<String, Icon> = HashMap::new();
    for (name, index) in theme_chain(theme, dirs) {
        for (key, (_, icon)) in scan_theme(&name, &index, dirs, size) {
            icons.entry(key).or_insert(icon);
        }
    }
    let mut icons: Vec<Icon> = icons.into_values().collect();
    icons.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    icons
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    fn index(inherits: &str, dirs: &[(&str, &str)]) -> String {
        let names: Vec<&str> = dirs.iter().map(|(n, _)| *n).collect();
        let mut s = format!(
            "[Icon Theme]\nName=x\nInherits={inherits}\nDirectories={}\n",
            names.join(",")
        );
        for (name, body) in dirs {
            s.push_str(&format!("\n[{name}]\n{body}\n"));
        }
        s
    }

    fn theme(base: &Path, name: &str, content: &str) {
        let dir = base.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("index.theme"), content).unwrap();
    }

    fn icon(base: &Path, rel: &str) {
        let path = base.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    fn by_name<'a>(icons: &'a [Icon], name: &str) -> Option<&'a Icon> {
        icons.iter().find(|i| i.name == name)
    }

    fn load(bases: &[&Path]) -> Vec<Icon> {
        let dirs = IconDirs {
            bases: bases.iter().map(|b| b.to_path_buf()).collect(),
        };
        load_index("T", &dirs, 32)
    }

    const FIXED32: (&str, &str) = ("32x32", "Size=32\nType=Fixed");
    const FIXED24: (&str, &str) = ("24x24", "Size=24\nType=Fixed");
    const FIXED48: (&str, &str) = ("48x48", "Size=48\nType=Fixed");

    #[test]
    fn child_overrides_parent() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("P", &[FIXED32]));
        theme(b, "P", &index("", &[FIXED32]));
        icon(b, "T/32x32/a.png");
        icon(b, "P/32x32/a.png");
        let icons = load(&[b]);
        assert!(by_name(&icons, "a").unwrap().path.starts_with(b.join("T")));
    }

    #[test]
    fn inherited_icons_included() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("P", &[FIXED32]));
        theme(b, "P", &index("", &[FIXED32]));
        icon(b, "P/32x32/b.png");
        assert!(by_name(&load(&[b]), "b").is_some());
    }

    #[test]
    fn hicolor_appended_last() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED32]));
        theme(b, "hicolor", &index("", &[FIXED32]));
        icon(b, "hicolor/32x32/c.png");
        let icons = load(&[b]);
        assert!(by_name(&icons, "c").is_some());

        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("P", &[FIXED32]));
        theme(b, "P", &index("", &[FIXED32]));
        theme(b, "hicolor", &index("", &[FIXED32]));
        icon(b, "P/32x32/a.png");
        icon(b, "hicolor/32x32/a.png");
        let icons = load(&[b]);
        assert!(by_name(&icons, "a").unwrap().path.starts_with(b.join("P")));
    }

    #[test]
    fn missing_theme_falls_back_to_hicolor() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "hicolor", &index("", &[FIXED32]));
        icon(b, "hicolor/32x32/a.png");
        let dirs = IconDirs {
            bases: vec![b.to_path_buf()],
        };
        let icons = load_index("Nope", &dirs, 32);
        assert!(by_name(&icons, "a").is_some());
    }

    #[test]
    fn picks_size_closest_to_32() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED24, FIXED48]));
        icon(b, "T/24x24/a.png");
        icon(b, "T/48x48/a.png");
        let icons = load(&[b]);
        assert!(by_name(&icons, "a").unwrap().path.ends_with("24x24/a.png"));

        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED32, FIXED48]));
        icon(b, "T/32x32/a.png");
        icon(b, "T/48x48/a.png");
        let icons = load(&[b]);
        assert!(by_name(&icons, "a").unwrap().path.ends_with("32x32/a.png"));
    }

    #[test]
    fn svg_wins_tie() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        let scalable = ("scalable", "Size=64\nType=Scalable\nMinSize=8\nMaxSize=512");
        theme(b, "T", &index("", &[FIXED32, scalable]));
        icon(b, "T/32x32/a.png");
        icon(b, "T/scalable/a.svg");
        let icons = load(&[b]);
        assert_eq!(by_name(&icons, "a").unwrap().kind, IconKind::Svg);
    }

    #[test]
    fn theme_split_across_bases() {
        let tmp1 = TempDir::new().unwrap();
        let tmp2 = TempDir::new().unwrap();
        let (b1, b2) = (tmp1.path(), tmp2.path());
        theme(b1, "T", &index("", &[FIXED32]));
        icon(b1, "T/32x32/a.png");
        icon(b2, "T/32x32/b.png");
        let icons = load(&[b1, b2]);
        assert!(by_name(&icons, "a").is_some());
        assert!(by_name(&icons, "b").is_some());
    }

    #[test]
    fn scale2_dirs_skipped() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        let hidpi = ("32x32@2", "Size=32\nScale=2\nType=Fixed");
        theme(b, "T", &index("", &[hidpi]));
        icon(b, "T/32x32@2/a.png");
        assert!(by_name(&load(&[b]), "a").is_none());
    }

    #[test]
    fn symbolic_png_suffix_stripped() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED32]));
        icon(b, "T/32x32/foo-symbolic.symbolic.png");
        let icons = load(&[b]);
        let found = by_name(&icons, "foo-symbolic").unwrap();
        assert!(found.symbolic);
    }

    #[test]
    fn xpm_skipped() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED32]));
        icon(b, "T/32x32/a.xpm");
        assert!(by_name(&load(&[b]), "a").is_none());
    }

    #[test]
    fn output_sorted_by_name() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED24, FIXED32]));
        for rel in [
            "T/24x24/z.png",
            "T/32x32/a.png",
            "T/32x32/z.png",
            "T/24x24/m.png",
        ] {
            icon(b, rel);
        }
        let icons = load(&[b]);
        let names: Vec<&str> = icons.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["a", "m", "z"]);
    }

    #[test]
    fn inherits_cycle_terminates() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("P", &[FIXED32]));
        theme(b, "P", &index("T", &[FIXED32]));
        icon(b, "P/32x32/a.png");
        assert!(by_name(&load(&[b]), "a").is_some());
    }

    #[test]
    fn malformed_size_dir_is_skipped() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        let bad = ("bad", "Size=abc\nType=Fixed");
        theme(b, "T", &index("", &[bad, FIXED32]));
        icon(b, "T/bad/x.png");
        icon(b, "T/32x32/a.png");
        let icons = load(&[b]);
        assert!(by_name(&icons, "x").is_none());
        assert!(by_name(&icons, "a").is_some());
    }

    #[test]
    fn theme_without_directories_yields_nothing() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", "[Icon Theme]\nName=x\n");
        icon(b, "T/32x32/a.png");
        assert!(load(&[b]).is_empty());
    }

    #[test]
    fn missing_listed_dir_is_skipped() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED24, FIXED32]));
        icon(b, "T/32x32/a.png");
        assert!(by_name(&load(&[b]), "a").is_some());
    }

    #[test]
    fn symlinks_followed_broken_skipped() {
        let tmp = TempDir::new().unwrap();
        let b = tmp.path();
        theme(b, "T", &index("", &[FIXED32]));
        icon(b, "T/32x32/a.svg");
        let dir = b.join("T/32x32");
        std::os::unix::fs::symlink(dir.join("a.svg"), dir.join("b.svg")).unwrap();
        std::os::unix::fs::symlink(dir.join("missing.svg"), dir.join("c.svg")).unwrap();
        let icons = load(&[b]);
        assert!(by_name(&icons, "b").is_some());
        assert!(by_name(&icons, "c").is_none());
    }

    #[test]
    fn bases_follow_xdg_order() {
        let home = Path::new("/home/u");
        let b = base_dirs(Some(home), Some("/xdg".as_ref()), Some("/a:/b".as_ref()));
        let want: Vec<PathBuf> = ["/xdg/icons", "/home/u/.icons", "/a/icons", "/b/icons"]
            .map(PathBuf::from)
            .to_vec();
        assert_eq!(b, want);
    }

    #[test]
    fn bases_use_xdg_defaults() {
        let b = base_dirs(Some(Path::new("/home/u")), None, None);
        let want: Vec<PathBuf> = [
            "/home/u/.local/share/icons",
            "/home/u/.icons",
            "/usr/local/share/icons",
            "/usr/share/icons",
        ]
        .map(PathBuf::from)
        .to_vec();
        assert_eq!(b, want);
    }

    #[test]
    fn parse_index_theme_reads_fields() {
        let parsed = parse_index_theme(
            "# c\n[Icon Theme]\nInherits=P,hicolor\nDirectories=a,b\n\n[a]\nSize=16\nType=Scalable\nMinSize=8\nMaxSize=64\n\n[b]\nSize=22\n",
        );
        assert_eq!(parsed.inherits, ["P", "hicolor"]);
        let a = &parsed.dirs[0];
        assert_eq!((a.kind, a.min, a.max), (DirKind::Scalable, 8, 64));
        let b = &parsed.dirs[1];
        assert_eq!(
            (b.kind, b.min, b.max, b.threshold),
            (DirKind::Threshold, 22, 22, 2)
        );
    }

    #[test]
    #[ignore = "reads the real system icon theme"]
    fn real_theme_smoke() {
        let start = std::time::Instant::now();
        let icons = load_index(&current_theme(), &IconDirs::from_env(), 32);
        println!("{} icons in {:?}", icons.len(), start.elapsed());
        assert!(!icons.is_empty());
    }
}
