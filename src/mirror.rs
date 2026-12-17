//! The ArtCraft Fonts index, from the family manifests of craft-font-mirror.
//!
//! Reads `families/*.json` and `removed.toml` and fetches nothing: a manifest holds everything
//! the index needs from a font (axes, instances, PostScript names, character map), so no font
//! bytes are read. Only `accepted` families that no tombstone matches are listed. The index uses
//! the 1.3 fields: `license_spdx`, `extra_files`, `archive`, entry-level `file_urls` and the
//! `{sha256}` template variable. A malformed manifest is a warning and the family is left out;
//! two families with equal names are an error, because a person has to pick one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::lang::LangData;
use crate::sample;
use crate::tags::{Curation, from_category};
use crate::{IndexHeader, VERSION_1_3, finish_index, is_ref, is_repo};

pub const SOURCE_ID: &str = "artcraft-fonts";
/// The name the index shows; the one place to rename the source.
pub const SOURCE_NAME: &str = "ArtCraft Fonts";
pub const HOMEPAGE: &str = "https://fonts.artcraft.build";
/// Where the mirror service serves a font file, by its sha256.
pub const MIRROR_FILES: &str = "https://fonts.artcraft.build/v1/files/{sha256}";
/// Where it serves a licence or notice file, by its sha256.
pub const MIRROR_LICENCES: &str = "https://fonts.artcraft.build/v1/licences/{sha256}";

const JSDELIVR: &str = "https://cdn.jsdelivr.net/gh/{repo}@{ref}/{path}";
const RAW_GITHUB: &str = "https://raw.githubusercontent.com/{repo}/{ref}/{path}";

/// Largest font file listed. The index format's general limit is 64 MiB; the mirror carries
/// a few larger CJK fonts.
const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_LICENCE_BYTES: u64 = 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;

/// What a run read and wrote.
#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub manifests: usize,
    pub not_accepted: usize,
    pub tombstoned: usize,
    pub malformed: usize,
    /// Files left out because another family already lists the same sha256.
    pub duplicate_files: usize,
    pub families: usize,
    pub files: usize,
    /// Files left out because the family has another file with the same style, weight and
    /// width (see [`one_file_per_face`]).
    pub repeated_faces: usize,
    /// Distinct font files, and their bytes.
    pub unique_files: usize,
    pub unique_bytes: u64,
    /// Distinct licence and notice files, and their bytes.
    pub licence_files: usize,
    pub licence_bytes: u64,
}

/// The entries of `removed.toml` (craft-font-mirror's SPEC section 6).
#[derive(Debug, Default)]
pub struct Tombstones {
    families: BTreeSet<String>,
    files: BTreeSet<String>,
    upstreams: BTreeSet<String>,
}

impl Tombstones {
    pub fn parse(text: &str) -> Result<Tombstones, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("removed.toml: {e}"))?;
        let mut t = Tombstones::default();
        let entries = match table.get("removed") {
            None => return Ok(t),
            Some(v) => v
                .as_array()
                .ok_or("removed.toml: `removed` is not a table array")?,
        };
        for e in entries {
            let id = e
                .get("id")
                .and_then(toml::Value::as_str)
                .ok_or("removed.toml: an entry has no `id`")?;
            let (kind, value) = id
                .split_once(':')
                .ok_or_else(|| format!("removed.toml: bad id `{id}`"))?;
            let set = match kind {
                "family" => &mut t.families,
                "file" => &mut t.files,
                "upstream" => &mut t.upstreams,
                _ => return Err(format!("removed.toml: unknown id kind in `{id}`")),
            };
            set.insert(value.to_string());
        }
        Ok(t)
    }

    pub fn load(path: &Path) -> Result<Tombstones, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Tombstones::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Tombstones::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    fn family(&self, m: &Value) -> bool {
        m["slug"]
            .as_str()
            .is_some_and(|s| self.families.contains(s))
            || m["upstream"]["allowlist"]
                .as_str()
                .is_some_and(|u| self.upstreams.contains(u))
    }

    fn file(&self, sha256: &str) -> bool {
        self.files.contains(sha256)
    }
}

/// Reads every `*.json` manifest in `dir`, sorted by file name. Symlinks and oversized or
/// unparseable files are warnings.
pub fn load_manifests(dir: &Path, warnings: &mut Vec<String>) -> Result<Vec<Value>, String> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    let mut out = Vec::new();
    for p in paths {
        let ok = std::fs::symlink_metadata(&p)
            .is_ok_and(|m| m.is_file() && m.len() <= MAX_MANIFEST_BYTES);
        if !ok {
            warnings.push(format!(
                "{}: not a regular file of acceptable size",
                p.display()
            ));
            continue;
        }
        match std::fs::read(&p)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()))
        {
            Ok(v) => out.push(v),
            Err(e) => warnings.push(format!("{}: {e}", p.display())),
        }
    }
    Ok(out)
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn safe_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains(['\\', ':'])
        && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
        && !p.contains(char::is_control)
}

/// The longest text the index format allows in one field, in bytes.
const MAX_TEXT: usize = 1024;

/// Collapses runs of white space, so a notice with line breaks is one line, and drops control
/// characters and the direction marks that can reorder the text around them.
fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn one_line(s: &str) -> String {
    let plain: String = s
        .chars()
        .filter(|&c| c.is_whitespace() || !(c.is_control() || is_bidi_control(c)))
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// [`one_line`], cut at a character boundary to [`MAX_TEXT`] bytes. `true` when it was cut.
fn short_text(s: &str) -> (String, bool) {
    let mut t = one_line(s);
    if t.len() <= MAX_TEXT {
        return (t, false);
    }
    let mut end = MAX_TEXT;
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    t.truncate(end);
    (t.trim_end().to_string(), true)
}

/// The index's `license` value for an SPDX expression.
pub fn license_value(spdx: &str) -> String {
    match spdx {
        "OFL-1.1" => "OFL".into(),
        "Apache-2.0" => "APACHE2".into(),
        "Ubuntu-font-1.0" => "UFL".into(),
        "MIT" => "MIT".into(),
        "CC0-1.0" | "LicenseRef-Public-Domain" => "CC0".into(),
        "CC-BY-4.0" => "CC-BY".into(),
        "Bitstream-Vera" => "BITSTREAM-VERA".into(),
        "LicenseRef-DejaVu" => "DEJAVU".into(),
        other => other.trim_start_matches("LicenseRef-").to_uppercase(),
    }
}

/// A Unicode character map as the manifest writes it, canonical hex ranges (`20-7e,a0-17f`).
pub fn parse_cmap(s: &str) -> Result<BTreeSet<u32>, String> {
    let mut set = BTreeSet::new();
    for part in s.split(',').filter(|p| !p.is_empty()) {
        let (lo, hi) = part.split_once('-').unwrap_or((part, part));
        let lo = u32::from_str_radix(lo, 16).map_err(|_| format!("bad cmap `{part}`"))?;
        let hi = u32::from_str_radix(hi, 16).map_err(|_| format!("bad cmap `{part}`"))?;
        if lo > hi || hi > 0x10_FFFF {
            return Err(format!("bad cmap `{part}`"));
        }
        set.extend(lo..=hi);
    }
    Ok(set)
}

/// Where a family's files are published.
struct Home {
    /// `owner/name` and the pinned ref, for a GitHub repository.
    github: Option<(String, String)>,
    /// URL templates that replace the source's list for the family's files.
    font_urls: Option<Vec<String>>,
    /// The same for licence and notice files.
    licence_urls: Vec<String>,
    /// The archive the family's files are in, for `release-zip` and `distro`.
    archive: Option<Archive>,
}

struct Archive {
    url: String,
    sha256: String,
    size: Option<u64>,
}

/// `(host, path)` of an https repository URL, without a trailing slash or `.git`.
fn split_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let ok = !host.is_empty()
        && !path.is_empty()
        && path.split('/').all(|s| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        });
    ok.then_some((host, path))
}

fn mirror_then(rest: &[&str], mirror: &str) -> Vec<String> {
    std::iter::once(mirror)
        .chain(rest.iter().copied())
        .map(str::to_string)
        .collect()
}

fn home(m: &Value) -> Result<Home, String> {
    let u = &m["upstream"];
    let url = u["url"].as_str().ok_or("no upstream url")?;
    let (host, path) = split_url(url).ok_or_else(|| format!("upstream url `{url}`"))?;
    let github = (host == "github.com" && is_repo(path)).then(|| path.to_string());
    match u["kind"].as_str() {
        Some("git") => {
            let commit = u["commit"]
                .as_str()
                .filter(|c| crate::is_commit(c))
                .ok_or("a git upstream needs a 40-character commit")?;
            if let Some(repo) = github {
                return Ok(Home {
                    github: Some((repo, commit.to_string())),
                    font_urls: None,
                    licence_urls: mirror_then(&[JSDELIVR, RAW_GITHUB], MIRROR_LICENCES),
                    archive: None,
                });
            }
            // Hosts with a raw-file URL scheme; any other host is served by the mirror only.
            let raw = match host {
                "gitlab.com" | "gitlab.gnome.org" => {
                    Some(format!("https://{host}/{path}/-/raw/{commit}/{{path}}"))
                }
                "codeberg.org" => Some(format!(
                    "https://{host}/{path}/raw/commit/{commit}/{{path}}"
                )),
                _ => None,
            };
            let font_urls = mirror_then(&[], MIRROR_FILES)
                .into_iter()
                .chain(raw.clone())
                .collect();
            let licence_urls = mirror_then(&[], MIRROR_LICENCES)
                .into_iter()
                .chain(raw)
                .collect();
            Ok(Home {
                github: None,
                font_urls: Some(font_urls),
                licence_urls,
                archive: None,
            })
        }
        Some(kind @ ("release-zip" | "distro")) => {
            let (url, sha) = if kind == "release-zip" {
                let repo = github
                    .as_deref()
                    .ok_or("a release-zip upstream is only supported on GitHub")?;
                let tag = u["tag"]
                    .as_str()
                    .filter(|t| is_ref(t))
                    .ok_or("no release tag")?;
                let asset = u["asset"]
                    .as_str()
                    .filter(|a| is_ref(a))
                    .ok_or("no release asset")?;
                (
                    format!("https://github.com/{repo}/releases/download/{tag}/{asset}"),
                    u["asset_sha256"].as_str(),
                )
            } else {
                (
                    u["archive_url"].as_str().unwrap_or("").to_string(),
                    u["archive_sha256"].as_str(),
                )
            };
            let sha = sha.filter(|s| is_sha256(s)).ok_or("no archive sha256")?;
            if !url.starts_with("https://") {
                return Err("the archive URL is not https".into());
            }
            let github = match (&github, u["tag"].as_str()) {
                (Some(repo), Some(tag)) if is_ref(tag) => Some((repo.clone(), tag.to_string())),
                _ => None,
            };
            Ok(Home {
                github,
                font_urls: Some(vec![MIRROR_FILES.to_string()]),
                licence_urls: vec![MIRROR_LICENCES.to_string()],
                archive: Some(Archive {
                    url,
                    sha256: sha.to_string(),
                    size: u["asset_size"]
                        .as_u64()
                        .or_else(|| u["archive_size"].as_u64()),
                }),
            })
        }
        other => Err(format!("unknown upstream kind {other:?}")),
    }
}

/// A licence or notice file: `path`, `size`, `sha256` (and `kind`), where to get it.
fn support_file(f: &Value, home: &Home) -> Result<Value, String> {
    let path = f["path"]
        .as_str()
        .filter(|p| safe_path(p))
        .ok_or("bad path")?;
    let sha = f["sha256"]
        .as_str()
        .filter(|s| is_sha256(s))
        .ok_or("bad sha256")?;
    let size = f["size"]
        .as_u64()
        .filter(|s| (1..=MAX_LICENCE_BYTES).contains(s))
        .ok_or("bad size")?;
    let mut rec = json!({"path": path, "size": size, "sha256": sha});
    if let Some(k) = f["kind"].as_str() {
        rec["kind"] = json!(k);
    }
    rec["file_urls"] = json!(home.licence_urls);
    if let Some(a) = &home.archive {
        rec["archive"] = archive_json(a, path);
    }
    Ok(rec)
}

fn archive_json(a: &Archive, member: &str) -> Value {
    let mut v = json!({"url": a.url, "sha256": a.sha256});
    if let Some(s) = a.size {
        v["size"] = json!(s);
    }
    v["member"] = json!(member);
    v
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

/// One manifest file as an index file record, and its code points.
fn file_record(f: &Value, home: &Home) -> Result<(Value, BTreeSet<u32>), String> {
    let path = f["path"]
        .as_str()
        .filter(|p| safe_path(p))
        .ok_or("bad path")?;
    if !(path.ends_with(".ttf") || path.ends_with(".otf")) {
        return Err(format!("`{path}` is not a .ttf or .otf file"));
    }
    let sha = f["sha256"]
        .as_str()
        .filter(|s| is_sha256(s))
        .ok_or("bad sha256")?;
    let size = f["size"]
        .as_u64()
        .filter(|s| (1..=MAX_FILE_BYTES).contains(s))
        .ok_or("bad size")?;
    let style = f["style"]
        .as_str()
        .filter(|s| ["normal", "italic"].contains(s))
        .ok_or("bad style")?;
    let weight = number(&f["weight"])
        .map(|w| w.round() as i64)
        .filter(|w| (1..=1000).contains(w))
        .ok_or("bad weight")?;
    let mut axes = Vec::new();
    let mut axis_tags = Vec::new();
    for a in f["axes"].as_array().ok_or("no axes")? {
        let tag = a["tag"]
            .as_str()
            .filter(|t| t.len() == 4 && t.is_ascii())
            .ok_or("bad axis tag")?;
        let (lo, hi) = (number(&a["min"]), number(&a["max"]));
        let (Some(lo), Some(hi)) = (lo, hi) else {
            return Err("bad axis range".into());
        };
        if lo > hi {
            return Err("bad axis range".into());
        }
        axes.push(json!({"tag": tag, "min": lo, "max": hi}));
        axis_tags.push(tag);
    }
    let mut ps: Vec<&str> = f["postscript"]
        .as_array()
        .ok_or("no postscript")?
        .iter()
        .filter_map(Value::as_str)
        .filter(|p| !p.is_empty() && p.len() <= 512 && !p.contains(char::is_control))
        .collect();
    ps.sort_unstable();
    ps.dedup();
    if ps.is_empty() {
        return Err("no PostScript name".into());
    }
    let cmap = parse_cmap(f["cmap"].as_str().ok_or("no cmap")?)?;
    if !cmap.iter().any(|&c| c > 0x20) {
        return Err("it maps no characters, so it has nothing to preview".into());
    }

    let mut rec = json!({
        "path": path,
        "size": size,
        "sha256": sha,
        "style": style,
        "weight": weight,
        "axes": axes,
        "postscript": ps,
    });
    if let Some(w) = f.get("width").and_then(number)
        && (w - 100.0).abs() > 0.01
        && w > 0.0
        && w <= 1000.0
    {
        rec["width"] = json!(w);
    }
    let mut instances: Vec<(String, Vec<(String, f32)>)> = Vec::new();
    let mut instance_json = Vec::new();
    for i in f
        .get("instances")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = i["name"].as_str().ok_or("bad instance name")?;
        // The index lists a coordinate for every axis, in `axes` order.
        let coords: Option<Vec<(String, f64)>> = axis_tags
            .iter()
            .map(|t| Some((t.to_string(), number(&i["coordinates"][*t])?)))
            .collect();
        let coords = coords.ok_or_else(|| format!("instance `{name}` lacks an axis"))?;
        let c: Map<String, Value> = coords.iter().map(|(t, v)| (t.clone(), json!(v))).collect();
        instance_json.push(json!({"name": name, "coordinates": c}));
        instances.push((
            name.to_string(),
            coords.into_iter().map(|(t, v)| (t, v as f32)).collect(),
        ));
    }
    if !instance_json.is_empty() {
        rec["instances"] = json!(instance_json);
    }
    let italic = style == "italic"
        || path
            .rsplit('/')
            .next()
            .is_some_and(|n| n.contains("Italic"));
    if let Some(i) = crate::list_instance(&instances, italic) {
        rec["list_instance"] = json!(i);
    }
    if let Some(a) = &home.archive {
        rec["archive"] = archive_json(a, path);
    }
    Ok((rec, cmap))
}

/// A family's index entry, from its manifest, with the files in `keep` (those another family
/// doesn't already list), and how many files it left out for repeating another's face.
fn family_record(
    m: &Value,
    keep: &BTreeSet<String>,
    lang: &LangData,
    curation: &Curation,
    warnings: &mut Vec<String>,
) -> Result<Option<(Value, usize)>, String> {
    let name = m["family"]
        .as_str()
        .map(one_line)
        .filter(|n| !n.is_empty() && n.len() <= 512)
        .ok_or("no family name")?;
    let slug = m["slug"].as_str().unwrap_or("");
    let home = home(m)?;
    let primary = m["primary_script"]
        .as_str()
        .filter(|s| s.len() == 4 && s.is_ascii())
        .ok_or("no primary_script")?;
    let categories: Vec<&str> = m["categories"]
        .as_array()
        .ok_or("no categories")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let spdx = m["license"]["spdx"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("no licence")?;
    let license_file =
        support_file(&m["license"]["file"], &home).map_err(|e| format!("licence file: {e}"))?;

    let mut records = Vec::new();
    for f in m["files"].as_array().ok_or("no files")? {
        let sha = f["sha256"].as_str().unwrap_or("");
        if !keep.contains(sha) {
            continue;
        }
        match file_record(f, &home) {
            Ok(r) => records.push(r),
            Err(e) => warnings.push(format!(
                "{name}: left out `{}`: {e}",
                f["path"].as_str().unwrap_or("?")
            )),
        }
    }
    let before = records.len();
    one_file_per_face(&mut records);
    let repeated_faces = before - records.len();
    let mut files = Vec::new();
    let mut cmap = BTreeSet::new();
    for (mut rec, c) in records {
        sample::apply(&mut rec, sample::pick(&lang.samples, Some(primary), &c));
        cmap.extend(c);
        files.push(rec);
    }
    if files.is_empty() {
        return Ok(None);
    }
    files.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    let sample_script = sample::settle(&mut files, Some(primary));

    let languages: BTreeSet<String> = lang
        .covered(&cmap)
        .into_iter()
        .map(|l| l.id.clone())
        .collect();
    let mut scripts: BTreeSet<String> = languages
        .iter()
        .filter_map(|id| lang.script_of(id))
        .collect();
    scripts.insert(primary.to_string());

    let tags: Vec<String> = match curation.get(&name) {
        Some(t) => t.to_vec(),
        None => {
            let mut set: BTreeSet<&str> =
                categories.iter().filter_map(|c| from_category(c)).collect();
            if set.len() > 1 && categories.contains(&"MONOSPACE") {
                set.retain(|t| *t == "Monospace");
            }
            set.into_iter().take(1).map(str::to_string).collect()
        }
    };

    let mut notice = None;
    let mut extra = Vec::new();
    for n in m["notice_files"].as_array().into_iter().flatten() {
        let rec = match support_file(n, &home) {
            Ok(rec) => rec,
            // An Apache NOTICE must ship with the font; a missing AUTHORS or FONTLOG need not.
            Err(e) if n["kind"] != "notice" => {
                warnings.push(format!(
                    "{name}: skipped `{}`: {e}",
                    n["path"].as_str().unwrap_or("?")
                ));
                continue;
            }
            Err(e) => return Err(format!("notice file: {e}")),
        };
        if n["kind"] == "notice" && notice.is_none() {
            notice = Some(rec);
        } else {
            extra.push(rec);
        }
    }
    extra.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));

    let mut fam = json!({
        "family": name,
        "source": SOURCE_ID,
        "designer": short_text(m["designer"].as_str().unwrap_or("")).0,
        "categories": categories,
        "subsets": [],
        "languages": languages,
        "scripts": scripts,
        "license": license_value(spdx),
        "license_spdx": spdx,
        "license_path": null,
        "license_file": license_file,
        "tags": tags,
    });
    if let Some((c, cut)) = m["copyright"]
        .as_str()
        .map(short_text)
        .filter(|(c, _)| !c.is_empty())
    {
        if cut {
            warnings.push(format!("{name}: copyright cut to {MAX_TEXT} bytes"));
        }
        fam["copyright"] = json!(c);
    }
    let reserved: BTreeSet<String> = m["reserved_names"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(one_line)
        .filter(|r| !r.is_empty())
        .collect();
    fam["reserved_names"] = json!(reserved);
    if let Some(n) = notice {
        fam["notice_file"] = n;
    }
    if !extra.is_empty() {
        fam["extra_files"] = json!(extra);
    }
    if let Some(u) = m["upstream"]["url"].as_str() {
        fam["upstream"] = json!(u);
    }
    if let Some((repo, r)) = &home.github {
        fam["repo"] = json!(repo);
        fam["ref"] = json!(r);
    }
    if let Some(urls) = &home.font_urls {
        fam["file_urls"] = json!(urls);
    }
    fam["sample_script"] = json!(sample_script);
    fam["files"] = json!(files);
    let _ = slug;
    Ok(Some((fam, repeated_faces)))
}

/// A family's files must differ in file name, and its static files in style, weight or width, or
/// a client installing the family writes two files for one name or one face (the `.ttf` and
/// `.otf` of every style, an `old/` directory, build masters). Of each such group the file kept
/// is the `.ttf`, else the one with the shallowest and then the first path. Variable fonts with
/// distinct names stay.
fn one_file_per_face(records: &mut Vec<(Value, BTreeSet<u32>)>) {
    let rank = |r: &Value| {
        let path = r["path"].as_str().unwrap_or("");
        (
            !path.ends_with(".ttf"),
            path.matches('/').count(),
            path.to_string(),
        )
    };
    let is_variable = |r: &Value| r["axes"].as_array().is_some_and(|a| !a.is_empty());
    let face = |r: &Value| {
        let width = r["width"].as_f64().unwrap_or(100.0).to_bits();
        (
            r["style"].as_str().unwrap_or("").to_string(),
            r["weight"].as_i64(),
            width,
        )
    };
    let name = |r: &Value| {
        let path = r["path"].as_str().unwrap_or("");
        path.rsplit('/').next().unwrap_or(path).to_lowercase()
    };
    // Each rule picks the best of a group; a file survives only if it is the best of both.
    let mut by_face: BTreeMap<(String, Option<i64>, u64), usize> = BTreeMap::new();
    let mut by_name: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (r, _)) in records.iter().enumerate() {
        if !is_variable(r) {
            let slot = by_face.entry(face(r)).or_insert(i);
            if rank(r) < rank(&records[*slot].0) {
                *slot = i;
            }
        }
        let slot = by_name.entry(name(r)).or_insert(i);
        if rank(r) < rank(&records[*slot].0) {
            *slot = i;
        }
    }
    let faces: BTreeSet<usize> = by_face.values().copied().collect();
    let names: BTreeSet<usize> = by_name.values().copied().collect();
    let mut i = 0;
    records.retain(|(r, _)| {
        let this = i;
        i += 1;
        names.contains(&this) && (is_variable(r) || faces.contains(&this))
    });
}

/// The index for `manifests`, generated from commit `commit` of the mirror repository.
///
/// The same sha256 in two families is one file: the family of the earlier allowlist entry (then
/// the earlier slug) keeps it and the later one lists the rest, so the service stores it once.
pub fn build_index(
    manifests: &[Value],
    tombstones: &Tombstones,
    lang: &LangData,
    curation: &Curation,
    commit: &str,
    warnings: &mut Vec<String>,
) -> Result<(Value, Stats), String> {
    if !crate::is_commit(commit) {
        return Err(format!("`{commit}` is not a 40-character commit"));
    }
    let mut stats = Stats {
        manifests: manifests.len(),
        ..Stats::default()
    };
    let mut accepted: Vec<&Value> = Vec::new();
    for m in manifests {
        if m["review"]["state"] != "accepted" {
            stats.not_accepted += 1;
        } else if tombstones.family(m) {
            stats.tombstoned += 1;
        } else {
            accepted.push(m);
        }
    }
    accepted.sort_by_key(|m| {
        (
            m["upstream"]["allowlist"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            m["slug"].as_str().unwrap_or("").to_string(),
        )
    });

    // A family name is unique in an index, ignoring case. The mirror never picks between two.
    let mut by_name: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for m in &accepted {
        by_name
            .entry(
                m["family"]
                    .as_str()
                    .map(|n| one_line(n).to_lowercase())
                    .unwrap_or_default(),
            )
            .or_default()
            .push(m["slug"].as_str().unwrap_or("?"));
    }
    let clashes: Vec<String> = by_name
        .iter()
        .filter(|(_, slugs)| slugs.len() > 1)
        .map(|(n, slugs)| format!("`{n}` in {}", slugs.join(", ")))
        .collect();
    if !clashes.is_empty() {
        return Err(format!(
            "{} family names are in more than one accepted manifest; a reviewer must pick:\n  {}",
            clashes.len(),
            clashes.join("\n  ")
        ));
    }

    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut unique_bytes: BTreeMap<String, u64> = BTreeMap::new();
    let mut licence_bytes: BTreeMap<String, u64> = BTreeMap::new();
    let mut families = Vec::new();
    for m in accepted {
        let slug = m["slug"].as_str().unwrap_or("?");
        let mut keep = BTreeSet::new();
        for f in m["files"].as_array().into_iter().flatten() {
            let Some(sha) = f["sha256"].as_str() else {
                continue;
            };
            if tombstones.file(sha) {
                stats.tombstoned += 1;
            } else if taken.contains(sha) {
                stats.duplicate_files += 1;
            } else {
                keep.insert(sha.to_string());
            }
        }
        match family_record(m, &keep, lang, curation, warnings) {
            Ok(Some((fam, repeated))) => {
                stats.repeated_faces += repeated;
                for f in fam["files"].as_array().into_iter().flatten() {
                    if let (Some(sha), Some(size)) = (f["sha256"].as_str(), f["size"].as_u64()) {
                        taken.insert(sha.to_string());
                        unique_bytes.insert(sha.to_string(), size);
                        stats.files += 1;
                    }
                }
                let support = [&fam["license_file"], &fam["notice_file"]]
                    .into_iter()
                    .chain(fam["extra_files"].as_array().into_iter().flatten());
                for s in support {
                    if let (Some(sha), Some(size)) = (s["sha256"].as_str(), s["size"].as_u64()) {
                        licence_bytes.insert(sha.to_string(), size);
                    }
                }
                families.push(fam);
            }
            Ok(None) => warnings.push(format!("{slug}: no files left, left out")),
            Err(e) => {
                stats.malformed += 1;
                warnings.push(format!("{slug}: {e}, left out"));
            }
        }
    }
    stats.families = families.len();
    stats.unique_files = unique_bytes.len();
    stats.unique_bytes = unique_bytes.values().sum();
    stats.licence_files = licence_bytes.len();
    stats.licence_bytes = licence_bytes.values().sum();

    let file_urls = [MIRROR_FILES, JSDELIVR, RAW_GITHUB];
    let header = IndexHeader {
        source: SOURCE_ID,
        name: SOURCE_NAME,
        homepage: HOMEPAGE,
        commit,
        repo: None,
        version: VERSION_1_3,
        file_urls: &file_urls,
        base_urls: None,
    };
    Ok((finish_index(&header, families, lang), stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmap_ranges() {
        let set = parse_cmap("20-22,41,1f600-1f601").unwrap();
        assert_eq!(
            set.into_iter().collect::<Vec<_>>(),
            [0x20, 0x21, 0x22, 0x41, 0x1f600, 0x1f601]
        );
        assert!(parse_cmap("22-20").is_err());
        assert!(parse_cmap("zz").is_err());
        assert!(parse_cmap("110000").is_err());
    }

    #[test]
    fn tombstones_by_family_file_and_upstream() {
        let t = Tombstones::parse(
            "schema = 1\n[[removed]]\nid = \"family:a\"\nreason = \"takedown\"\ndate = \"2026-12-15\"\n\
             [[removed]]\nid = \"file:abc\"\n[[removed]]\nid = \"upstream:u\"\n",
        )
        .unwrap();
        assert!(t.family(&json!({"slug": "a", "upstream": {"allowlist": "x"}})));
        assert!(t.family(&json!({"slug": "b", "upstream": {"allowlist": "u"}})));
        assert!(!t.family(&json!({"slug": "b", "upstream": {"allowlist": "x"}})));
        assert!(t.file("abc") && !t.file("abd"));
        assert!(Tombstones::parse("[[removed]]\nid = \"nope:x\"\n").is_err());
    }

    #[test]
    fn homes() {
        let git =
            |url: &str| json!({"upstream": {"kind": "git", "url": url, "commit": "a".repeat(40)}});
        let h = home(&git("https://github.com/o/n")).unwrap();
        assert_eq!(h.github.unwrap().0, "o/n");
        assert!(h.font_urls.is_none());
        let h = home(&git("https://gitlab.com/g/s/n")).unwrap();
        assert!(h.github.is_none());
        let urls = h.font_urls.unwrap();
        assert_eq!(urls[0], MIRROR_FILES);
        assert_eq!(
            urls[1],
            format!("https://gitlab.com/g/s/n/-/raw/{}/{{path}}", "a".repeat(40))
        );
        assert!(home(&git("http://github.com/o/n")).is_err());
        assert!(home(&git("https://github.com/o/../n")).is_err());
        let zip = json!({"upstream": {"kind": "release-zip", "url": "https://github.com/o/n",
            "tag": "v1", "asset": "n-1.zip", "asset_sha256": "b".repeat(64)}});
        let h = home(&zip).unwrap();
        assert_eq!(h.font_urls.unwrap(), [MIRROR_FILES]);
        assert_eq!(
            h.archive.unwrap().url,
            "https://github.com/o/n/releases/download/v1/n-1.zip"
        );
    }

    use crate::lang::Language;

    const SHA: [&str; 4] = [
        "1111111111111111111111111111111111111111111111111111111111111111",
        "2222222222222222222222222222222222222222222222222222222222222222",
        "3333333333333333333333333333333333333333333333333333333333333333",
        "4444444444444444444444444444444444444444444444444444444444444444",
    ];

    fn lang() -> LangData {
        let languages = vec![Language {
            id: "en_Latn".into(),
            name: "English".into(),
            autonym: None,
            script: "Latn".into(),
            base: "abc".chars().map(u32::from).collect(),
            exemplar: None,
            sample_text: Some("abc abc abc".into()),
            historical: false,
            population: 100,
        }];
        LangData {
            samples: sample::choose(&languages),
            languages,
            script_by_name: BTreeMap::new(),
            scripts: BTreeMap::from([("Latn".to_string(), "Latin".to_string())]),
        }
    }

    fn font(name: &str, sha: &str) -> Value {
        json!({"path": format!("fonts/{name}.ttf"), "sha256": sha, "size": 1000, "style": "normal",
            "weight": 400, "axes": [{"tag": "wght", "min": 100, "max": 900}],
            "instances": [{"name": "Regular", "coordinates": {"wght": 400}}],
            "postscript": [name], "fstype": 0, "cmap": "20-7e"})
    }

    fn manifest(slug: &str, upstream: Value, state: &str, files: Vec<Value>) -> Value {
        json!({"schema": 1, "family": slug.to_uppercase(), "slug": slug, "designer": "D",
            "categories": ["SERIF"], "primary_script": "Latn", "copyright": "(c) X",
            "reserved_names": [], "license": {"spdx": "OFL-1.1",
                "file": {"path": "OFL.txt", "sha256": SHA[3], "size": 4000}},
            "notice_files": [{"path": "AUTHORS.txt", "sha256": SHA[2], "size": 90, "kind": "authors"}],
            "upstream": upstream, "review": {"state": state}, "files": files})
    }

    fn github(allowlist: &str, repo: &str) -> Value {
        json!({"allowlist": allowlist, "kind": "git", "url": format!("https://github.com/{repo}"),
            "commit": "a".repeat(40)})
    }

    fn build(ms: &[Value], tomb: &Tombstones) -> Result<(Value, Stats), String> {
        build_index(
            ms,
            tomb,
            &lang(),
            &Curation::default(),
            &"b".repeat(40),
            &mut Vec::new(),
        )
    }

    #[test]
    fn lists_accepted_families_with_mirror_first_urls() {
        let ms = [
            manifest(
                "alpha",
                github("a", "o/alpha"),
                "accepted",
                vec![font("Alpha-Regular", SHA[0])],
            ),
            manifest(
                "beta",
                github("b", "o/beta"),
                "review",
                vec![font("Beta-Regular", SHA[1])],
            ),
            manifest(
                "gamma",
                json!({"allowlist": "g", "kind": "git", "url": "https://gitlab.com/g/gamma", "commit": "c".repeat(40)}),
                "accepted",
                vec![font("Gamma-Regular", SHA[1])],
            ),
        ];
        let (idx, stats) = build(&ms, &Tombstones::default()).unwrap();
        assert_eq!((stats.families, stats.files, stats.not_accepted), (2, 2, 1));
        assert_eq!(idx["version"], "1.3");
        let fams = idx["families"].as_array().unwrap();
        let (alpha, gamma) = (&fams[0], &fams[1]);
        assert_eq!(alpha["license_spdx"], "OFL-1.1");
        assert_eq!(alpha["extra_files"][0]["kind"], "authors");
        let file = &alpha["files"][0];
        assert_eq!(file["instances"][0]["coordinates"]["wght"], json!(400.0));
        assert_eq!(file["list_instance"], 0);
        let urls = crate::file_urls(&idx, alpha, file).unwrap();
        assert_eq!(
            urls[0],
            format!("https://fonts.artcraft.build/v1/files/{}", SHA[0])
        );
        assert_eq!(
            urls[1],
            format!(
                "https://cdn.jsdelivr.net/gh/o/alpha@{}/fonts/Alpha-Regular.ttf",
                "a".repeat(40)
            )
        );
        let lic = crate::file_urls(&idx, alpha, &alpha["license_file"]).unwrap();
        assert_eq!(
            lic[0],
            format!("https://fonts.artcraft.build/v1/licences/{}", SHA[3])
        );
        let off_github = crate::file_urls(&idx, gamma, &gamma["files"][0]).unwrap();
        assert_eq!(off_github.len(), 2);
        assert!(off_github[1].starts_with("https://gitlab.com/g/gamma/-/raw/"));
    }

    #[test]
    fn a_release_zip_family_lists_its_archive_and_only_the_mirror() {
        let up = json!({"allowlist": "z", "kind": "release-zip", "url": "https://github.com/o/z",
            "tag": "v1", "asset": "z-1.zip", "asset_sha256": "e".repeat(64)});
        let (idx, _) = build(
            &[manifest("zed", up, "accepted", vec![font("Zed", SHA[0])])],
            &Tombstones::default(),
        )
        .unwrap();
        let fam = &idx["families"][0];
        let file = &fam["files"][0];
        assert_eq!(file["archive"]["member"], "fonts/Zed.ttf");
        assert_eq!(
            file["archive"]["url"],
            "https://github.com/o/z/releases/download/v1/z-1.zip"
        );
        assert_eq!(crate::file_urls(&idx, fam, file).unwrap().len(), 1);
        assert!(fam["license_file"]["archive"]["sha256"].is_string());
    }

    #[test]
    fn tombstones_and_shared_files_leave_entries_out() {
        let ms = [
            manifest(
                "alpha",
                github("a", "o/alpha"),
                "accepted",
                vec![font("A", SHA[0]), font("A2", SHA[1])],
            ),
            manifest(
                "beta",
                github("b", "o/beta"),
                "accepted",
                vec![font("B", SHA[0])],
            ),
            manifest(
                "gone",
                github("c", "o/gone"),
                "accepted",
                vec![font("G", SHA[2])],
            ),
        ];
        let tomb = Tombstones::parse(&format!(
            "[[removed]]\nid = \"family:gone\"\n[[removed]]\nid = \"file:{}\"\n",
            SHA[1]
        ))
        .unwrap();
        let mut warnings = Vec::new();
        let (idx, stats) = build_index(
            &ms,
            &tomb,
            &lang(),
            &Curation::default(),
            &"b".repeat(40),
            &mut warnings,
        )
        .unwrap();
        // gone: tombstoned; SHA[1]: tombstoned file; beta's only file is alpha's.
        let names: Vec<_> = idx["families"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["family"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["ALPHA"]);
        assert_eq!(stats.duplicate_files, 1);
        assert_eq!(stats.unique_files, 1);
        assert!(warnings.iter().any(|w| w.contains("beta")));
    }

    #[test]
    fn equal_family_names_are_an_error() {
        let mut other = manifest(
            "alpha-2",
            github("b", "o/other"),
            "accepted",
            vec![font("B", SHA[1])],
        );
        other["family"] = json!("alpha");
        let ms = [
            manifest(
                "alpha",
                github("a", "o/alpha"),
                "accepted",
                vec![font("A", SHA[0])],
            ),
            other,
        ];
        let err = build(&ms, &Tombstones::default()).unwrap_err();
        assert!(
            err.contains("alpha-2") && err.contains("a reviewer"),
            "{err}"
        );
    }

    #[test]
    fn one_file_per_static_face() {
        let mut otf = font("A-Regular", SHA[0]);
        otf["axes"] = json!([]);
        otf["instances"] = json!([]);
        otf["path"] = json!("fonts/otf/A-Regular.otf");
        let mut ttf = otf.clone();
        ttf["sha256"] = json!(SHA[1]);
        ttf["path"] = json!("fonts/ttf/A-Regular.ttf");
        let mut bold = otf.clone();
        bold["sha256"] = json!(SHA[2]);
        bold["weight"] = json!(700);
        bold["path"] = json!("fonts/otf/A-Bold.otf");
        let variable = font("AVF", SHA[3]);
        let m = manifest(
            "a",
            github("a", "o/a"),
            "accepted",
            vec![otf, ttf, bold, variable],
        );
        let (idx, stats) = build(&[m], &Tombstones::default()).unwrap();
        let paths: Vec<_> = idx["families"][0]["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .collect();
        assert_eq!(
            paths,
            [
                "fonts/AVF.ttf",
                "fonts/otf/A-Bold.otf",
                "fonts/ttf/A-Regular.ttf"
            ]
        );
        assert_eq!(stats.repeated_faces, 1);
    }
}
