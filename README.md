# craft-font-index

Indexes of the font collections the Craft apps install from. The apps use them to find, download and verify fonts. Each index lists one source's families with their category, languages, scripts, licence and designer. For each font file it gives the location, size, sha256, style, weight, variation axes and PostScript names.

| Source | Index | What it lists |
|---|---|---|
| Google Fonts | `indexes/google-fonts.json` | Every family in [google/fonts](https://github.com/google/fonts) at a pinned commit |
| Noto | `indexes/noto.json` | The [Noto](https://notofonts.github.io) families Google Fonts doesn't carry, or carries in fewer styles: the full CJK fonts from [noto-cjk](https://github.com/notofonts/noto-cjk) releases, and script families, widths and UI variants missing from Google Fonts |
| ArtCraft Fonts | `indexes/artcraft-fonts.json` | The fonts of craft-font-mirror: families from their authors' own repositories and releases, checked against their licences. Fonts under OFL, Apache 2.0, MIT, CC0 and similar licences. |

The repository holds only generated metadata and the generators, no font files. Clients download fonts from the source's repositories at the commit or tag the index records. Every file and licence in an index has a sha256. Only fonts under a licence that allows redistribution are listed: OFL, Apache 2.0 or the Ubuntu Font Licence for Google Fonts, OFL for Noto. ArtCraft Fonts lists the families craft-font-mirror accepted, under the licences its `docs/SPEC.md` allows (OFL, Apache 2.0, MIT, CC0 and a few others).

The design is @kntrttm's, from [storytold/photocraft#1135](https://github.com/storytold/photocraft/issues/1135) and [#2453](https://github.com/storytold/photocraft/pull/2453). The Google Fonts generator is based on that PR's `xtask fonts-index`, and the format extends its schema 1.

## Files

| File | Contents |
|---|---|
| `sources.json` | The built-in indexes, each with its size and sha256 |
| `indexes/<source>.json` | An index. Each language, script and family is on its own line, so a regeneration diffs per family. |
| `indexes/<source>.json.gz` | The same bytes, gzipped. Generated with mtime 0 and best compression, so the output is reproducible. |
| `src/` | The generators (see [Regenerating](#regenerating)) |
| `scripts/regenerate.sh` | Fetches both sources, regenerates every file and runs the tests |
| `scripts/fetch-noto.sh` | Fetches the Noto files the Noto index is generated from |

A client compiles in the sha256 of one `sources.json` and fetches it from a commit of this repository:

- `https://cdn.jsdelivr.net/gh/storytold/craft-font-index@<commit>/sources.json`
- fallback: `https://raw.githubusercontent.com/storytold/craft-font-index/<commit>/sources.json`

It then fetches each index from the same commit, at the `path` (or `gz_path`) `sources.json` gives, and checks it against the sha256 there.

## Format

The indexes and `sources.json` are JSON objects. All lists are sorted, and the same input always gives the same bytes.

### Versioning

`version` is `"MAJOR.MINOR"`. A client:

- rejects an index whose major version it doesn't know;
- ignores fields it doesn't know.

A minor version only adds fields. Any other change (removing or renaming a field, or changing a field's meaning or type) is a new major version. `schema` holds the major version as a number. photocraft#2453's reader checks that field.

The version of the Google Fonts and Noto indexes is `1.2`; the ArtCraft Fonts index and `sources.json` are `1.3`. Version 1.2 had no `license_spdx`, `extra_files`, `archive`, entry-level `file_urls` or `{sha256}` template variable (see [Format 1.3](#format-13)); a 1.2 reader ignores the fields but would fetch the wrong URLs, which is why a client takes `sources.json` from a commit it pins: a build that doesn't know 1.3 never sees the index. Version 1.1 had no `tags`, `copyright`, `reserved_names`, `notice_file`, `upstream`, `samples`, `sample_script`, `sample_text`, `instances` or `list_instance`; a 1.1 reader ignores them. Version 1.0 had no `source_info`, `repo`, `ref`, `license_file` or `width`, and only Google Fonts indexes. A 1.1 reader treats a 1.0 index as the Google Fonts source and builds file URLs from `base_url` and `fallback_base_url`. The Google Fonts index keeps every 1.0 field, so 1.0 readers still read it.

### sources.json

| Field | Type | Meaning |
|---|---|---|
| `schema`, `version` | | As in an index |
| `indexes` | array | The built-in indexes, in the order a client lists them |

Each entry of `indexes`:

| Field | Type | Meaning |
|---|---|---|
| `source` | string | The index's `source` |
| `name` | string | The index's `source_info.name` |
| `curated` | bool | The index's `source_info.curated` |
| `path` | string | The index, relative to `sources.json` |
| `size`, `sha256` | number, string | Of the index at `path` |
| `gz_path` | string | The gzipped index, relative to `sources.json` |
| `gz_size`, `gz_sha256` | number, string | Of the gzipped index |
| `commit` | string | The index's `commit` |
| `families`, `files` | number | How many families and font files the index lists |

### Top level

| Field | Type | Meaning |
|---|---|---|
| `schema` | number | The major version (`1`) |
| `version` | string | `"MAJOR.MINOR"`, see above |
| `source` | string | The source's ID: `google/fonts`, `notofonts` or `artcraft-fonts`. Families from different indexes are told apart by it. |
| `commit` | string | The commit the index was generated from (40 hex characters): of google/fonts, of notofonts/notofonts.github.io, or of craft-font-mirror |
| `base_url` | string | Google Fonts only (format 1.0): `https://cdn.jsdelivr.net/gh/google/fonts@<commit>/`. A file's URL is this plus its `path`. |
| `fallback_base_url` | string | Google Fonts only (format 1.0): `https://raw.githubusercontent.com/google/fonts/<commit>/`, for when jsDelivr fails |
| `source_info` | object | 1.1. The source, see below |
| `repo` | string | 1.1. The default `{repo}` for file URLs: `owner/name` on GitHub. Absent in the ArtCraft Fonts index, where every family names its own. |
| `ref` | string | 1.1. The default `{ref}` for file URLs: a commit or tag. Absent with `repo`. |
| `languages` | array | Every language any family supports, sorted by `id` (see below) |
| `scripts` | array | Every script any family uses, sorted by `id` (see below) |
| `samples` | object | 1.2. The default preview text per script: ISO 15924 code to a sample (see below), for every script a family or file names that has one, sorted by code |
| `families` | array | The families, sorted by name (case-insensitive) |

### Source info

| Field | Type | Meaning |
|---|---|---|
| `id` | string | Same as the top-level `source` |
| `name` | string | Display name (`Google Fonts`, `Noto`) |
| `homepage` | string | https URL |
| `curated` | bool | `true` in the indexes this repository publishes. Clients set it to `false` for an index a user adds, whatever the file says. |
| `file_urls` | string array | URL templates for files, best first. A client tries them in order. |

A template contains `{path}` and may contain `{repo}` and `{ref}`. In 1.3 a template may contain `{sha256}` instead of `{path}`. Both built-in indexes use:

```
https://cdn.jsdelivr.net/gh/{repo}@{ref}/{path}
https://raw.githubusercontent.com/{repo}/{ref}/{path}
```

To get a file's URLs, a client fills each template:

- `{path}`: the entry's `path`, each `/`-separated segment percent-encoded (everything except `A-Z a-z 0-9 - . _ ~`);
- `{repo}` and `{ref}`: from the entry (a file or a `license_file`) if it has them, else from its family, else from the top level.

A `repo` is `owner/name` and a `ref` is made of `A-Z a-z 0-9 . _ -`, so neither needs encoding. A client rejects a path with an empty, `.` or `..` segment, and a URL that isn't https after filling. jsDelivr refuses files over 20 MB (the Noto Serif CJK fonts), so the fallback serves those.

`craft_font_index::file_urls` implements these rules.

### Language

| Field | Type | Meaning |
|---|---|---|
| `id` | string | gflanguages ID: `<ISO 639 language>_<ISO 15924 script>`, sometimes with `_<region>` (`vi_Latn`, `ja_Jpan`, `bsc_Latn_GN`) |
| `name` | string | English name |
| `autonym` | string or null | The name in the language itself |
| `script` | string | ISO 15924 code |
| `population` | number | Speakers, from the lang data; `0` when unknown |
| `historical` | bool | A historical language |

### Script

| Field | Type | Meaning |
|---|---|---|
| `id` | string | ISO 15924 code. `Zmth` (maths), `Zsym` (symbols) and `Zsye` (emoji) cover google/fonts' `math`, `symbols` and `emoji` subsets. |
| `name` | string | English name |

### Sample

| Field | Type | Meaning |
|---|---|---|
| `text` | string | At most 60 characters |
| `method` | string | Where the text comes from: `udhr`, `iroha` or `exemplar` |
| `language` | string | The gflanguages ID of the text's language |

The generator chooses each script's sample from the gflanguages data:

- `udhr`: the language with that script and the largest population (`zh_Hant` for `Hant`, where population ranks Wu first; on a tie, the first ID) gives its UDHR `sample_text`: the `styles` field, the sentence fonts.google.com shows, else the first of `tester`, `specimen_48`, `specimen_36`, `specimen_32`, `specimen_21`, `specimen_16`, `poster_sm`, `poster_md`. `Hira` and `Kana` use `Jpan`'s language, `Hang` uses `Kore`'s and `Hani` uses `Hans`'s.
- `iroha`: `Hira`, for kana-only fonts, gets the Iroha poem in hiragana, since the Japanese UDHR sentence has kanji they lack.
- `exemplar`: a script whose languages have no UDHR text gets the base exemplar characters of the most spoken one, without spaces and braces (`Bamu`).

Scripts with neither (`Zsym`, `Lina`, ...) have no sample; their files carry their own `sample_text`.

### Family

| Field | Type | Meaning |
|---|---|---|
| `family` | string | Family name, unique in the index (case-insensitive). Indexes can share a name: Google Fonts' `Noto Sans JP` is a subset of Noto's `Noto Sans CJK JP`, but a family named the same in two indexes is the same design. |
| `source` | string | 1.1. The index's `source` |
| `designer` | string | Empty when not known |
| `categories` | string array | `SANS_SERIF`, `SERIF`, `DISPLAY`, `HANDWRITING` or `MONOSPACE` |
| `subsets` | string array | google/fonts subsets (`latin`, `latin-ext`, `japanese`, `menu`, ...); empty for other sources |
| `languages` | number array | Positions in the top-level `languages` array |
| `scripts` | string array | ISO 15924 codes, each in the top-level `scripts` array |
| `license` | string | `OFL`, `APACHE2` or `UFL`; in 1.3 also `MIT`, `CC0`, `CC-BY`, `BITSTREAM-VERA`, `DEJAVU`, or the SPDX id uppercased for a licence a reviewer accepted. A client that doesn't know a value shows it as written. |
| `license_spdx` | string | 1.3, optional. The exact SPDX expression (`OFL-1.1`, `LicenseRef-Public-Domain`) |
| `license_path` | string or null | Format 1.0: the licence file in google/fonts (`ofl/lato/OFL.txt`), relative to `base_url`. Null in other sources. |
| `license_file` | object or null | 1.1. The licence file: `path`, `size`, `sha256`, and `repo` and `ref` when it isn't in the family's repository at the family's ref. Located like a font file. Null only when google/fonts has no licence file for the family. |
| `repo`, `ref` | string | 1.1, optional. Where the family's files are, when that isn't the top-level `repo` and `ref` (the Noto CJK families are in notofonts/noto-cjk at a release tag). |
| `tags` | string array | 1.2. Design traits, sorted, each from the vocabulary below. Never empty for a family with a category; see "Tags". |
| `copyright` | string | 1.2, optional. The copyright notice: METADATA.pb's `copyright` of the family's first font, else the lines at the top of the licence file, joined by spaces. |
| `reserved_names` | string array | 1.2. The Reserved Font Names the OFL notice declares (`with Reserved Font Names "Abril" and "Abril Fatface"` gives `Abril`, `Abril Fatface`). Empty when none. A client that modifies a font must rename it if this isn't empty. |
| `notice_file` | object | 1.2, optional. An Apache family's `NOTICE` file: `path`, `size`, `sha256`, located like `license_file`. Absent when the family ships none. |
| `upstream` | string | 1.2, optional. METADATA.pb's `source.repository_url`: where the family is developed. |
| `sample_script` | string | 1.2. The script whose sample previews the family: the script most of its files show (see "Preview text"). |
| `extra_files` | array | 1.3, optional. Other files shipped beside the fonts that the authors ask to keep (`FONTLOG`, `AUTHORS`): `path`, `size`, `sha256`, `kind`, located like `license_file` |
| `file_urls` | string array | 1.3, optional. URL templates that replace the source's list for this family's files: for a host other than GitHub, and for files in an archive |
| `files` | array | The font files, sorted by path |

`languages` holds the languages the source declares (google/fonts METADATA.pb), plus every living language whose base exemplar characters are all in the family's character map. A living language is one with a known speaker population that is not marked historical. Families refer to languages by position because that halves the index size. `scripts` holds the scripts of those languages, plus the family's own script: METADATA.pb's `primary_script` and the scripts of its subsets for Google Fonts, the script of the notofonts repository or CJK region for Noto.

### Tags

A tag is `Group/Trait`, `Monospace`, or a bare `Sans`, `Serif` or `Display` when only the category is known.

| Tag | Google Fonts tag paths (`tags/all/families.csv`) |
|---|---|
| `Sans/Geometric` | `/Sans/Geometric` |
| `Sans/Humanist` | `/Sans/Humanist` |
| `Sans/Grotesque` | `/Sans/Grotesque`, `/Sans/Neo Grotesque` |
| `Sans/Rounded` | `/Sans/Rounded` |
| `Serif/Old style` | `/Serif/Old Style Garalde`, `/Serif/Humanist Venetian` |
| `Serif/Transitional` | `/Serif/Transitional` |
| `Serif/Modern` | `/Serif/Modern`, `/Serif/Fat Face` |
| `Serif/Slab` | `/Slab/*` |
| `Script/Handwritten` | `/Script/Handwritten` |
| `Script/Informal` | `/Script/Informal` |
| `Script/Formal` | `/Script/Formal`, `/Script/Upright Script` |
| `Script/Brush` | `/Theme/Brush` |
| `Display/Playful` | `/Expressive/Playful`, `/Theme/Wacky` |
| `Display/Vintage` | `/Expressive/Vintage`, `/Theme/Woodtype`, `/Theme/Art Nouveau` |
| `Display/Futuristic` | `/Expressive/Futuristic`, `/Theme/Techno` |
| `Display/Blackletter` | `/Theme/Blackletter` |
| `Display/Pixel` | `/Theme/Pixel` |
| `Display/Stencil` | `/Theme/Stencil` |
| `Display/Distressed` | `/Theme/Distressed` |
| `Feeling/Calm` | `/Expressive/Calm` |
| `Feeling/Business` | `/Expressive/Business` |
| `Feeling/Elegant` | `/Expressive/Sophisticated`, `/Expressive/Fancy` |
| `Feeling/Cute` | `/Expressive/Cute` |
| `Feeling/Loud` | `/Expressive/Loud` |
| `Feeling/Artistic` | `/Expressive/Artistic` |
| `Monospace` | `/Monospace/Monospace`, and METADATA.pb category `MONOSPACE` |

Google Fonts: a family gets each tag above that one of its tag rows reaches with a score of at least 50. Only rows with an empty axes column count. When no tag maps, the METADATA.pb `category` gives one: `SANS_SERIF` is `Sans`, `SERIF` is `Serif`, `DISPLAY` is `Display`, `HANDWRITING` is `Script/Handwritten`, `MONOSPACE` is `Monospace`. Noto families that are also in the Google Fonts index take that family's tags; the others get the tag of the category the generator derives from the name: `Monospace` for a `Mono` word, `Serif` for `Serif` (and a few serif scripts), `Sans` for `Sans`, else `Display`.

`curation.toml` in the repository root replaces the computed tags of a family, in every index. It has one line per family, `"Family name" = ["Display/Playful"]`.

### File

| Field | Type | Meaning |
|---|---|---|
| `path` | string | Path in the family's repository, the `{path}` of the URL templates. In google/fonts it is `<ofl\|apache\|ufl>/<family dir>/<file>`, and all of a family's files are in one directory. It can contain `[`, `]` and `,` (`Roboto[wdth,wght].ttf`). |
| `size` | number | Bytes |
| `sha256` | string | 64 lowercase hex characters |
| `style` | string | `normal` or `italic` |
| `weight` | number | CSS weight (1 to 1000), from METADATA.pb for Google Fonts and from the font for Noto. For a variable font, this is the weight of the default instance. |
| `width` | number | 1.1, optional. CSS font-stretch percentage of the default instance, from the `wdth` axis or OS/2 `usWidthClass`. Present only when it isn't 100, so a family can list static files that differ only in width. |
| `axes` | array | Variation axes, `{"tag": "wght", "min": 100.0, "max": 900.0}`, read from the font's `fvar` table. Empty for a static font. |
| `postscript` | string array | PostScript names: METADATA.pb's `post_script_name`, the font's name ID 6 and, for a variable font, each named instance's PostScript name. When an instance has no name of its own, it is the name ID 25 prefix, `-` and the subfamily name without spaces. Missing-font lookup matches on these. |

| `instances` | array | 1.2, optional. The `fvar` named instances, in font order: `{"name": "Bold", "coordinates": {"wght": 700.0}}`, with `name` the instance's subfamily name and a user coordinate for every axis, in `axes` order. Absent for a static font. |
| `list_instance` | number | 1.2, optional. The instance a font list shows, as a position in `instances`: for an italic file (`style` `italic`, `Italic` in the file name, or every instance's name ending in `Italic`) the one named `Italic`, else the one named `Regular`. Absent when there is no such instance: the list shows the default instance (the axis defaults). Many italic variable fonts default to Thin, which is why the default isn't always the right choice. |
| `sample_script` | string | 1.2, optional. The file's own preview script, when it isn't the family's `sample_script` (Rasa's italic has no Gujarati and shows Latin). |
| `sample_text` | string | 1.2, optional. The file's own preview text, at most 60 characters, when no script sample fits it. |
| `archive` | object | 1.3, optional. For a file in a release archive, which has no URL of its own: `url`, `sha256` and, when known, `size` of the archive, and `member`, the file's `path` in it |
| `file_urls` | string array | 1.3, optional. As on a family, for this file only |

A client verifies a downloaded file's size, then its sha256, then that it parses as a font, before writing it. It verifies a licence's size and sha256.

### Format 1.3

Format 1.3 adds optional fields, used by the ArtCraft Fonts index:

- Any entry (a family, a file, a `license_file`, `notice_file` or `extra_files` item) may carry `file_urls`, which replace the source's templates for that entry. The nearest one wins: the entry's, else the family's, else `source_info.file_urls`.
- A template may contain `{sha256}`, filled with the entry's `sha256`, and then needs no `{path}`. The mirror serves fonts at `https://fonts.artcraft.build/v1/files/{sha256}` and licence and notice files at `https://fonts.artcraft.build/v1/licences/{sha256}`, so `source_info.file_urls` starts with the first and every licence entry carries a `file_urls` that starts with the second.
- A file with `archive` is not published on its own. A client gets it from the mirror, or downloads the archive, checks `archive.sha256`, and unpacks `member`. A licence or notice file of such a family carries `archive` too.
- `license_spdx`, `extra_files` and the licence values above.

A client still checks every file's size, sha256 and font parsing before it writes it. Where a client's reader doesn't know 1.3 it must not read the index; `sources.json` is pinned by sha256, so a build only sees the indexes of the commit it was made with.

### Preview text

A file's preview text is its `sample_text` if it has one, else the `samples` entry of its `sample_script`, else of its family's `sample_script`. The family name is shown in the font itself as well. For each file, the generator:

1. Takes the script: METADATA.pb's `primary_script` for Google Fonts, the notofonts repository's script or the CJK region (`JP` `Jpan`, `KR` `Kore`, `SC` `Hans`, `TC` and `HK` `Hant`) for Noto. Without one, it is `Latn` if the file maps 90% of the Latin sample's letters, else the script with the most code points in the file's character map (by Unicode Script property, leaving out Common, Inherited and Latin), else `Zsym`.
2. Uses the script's sample if the file maps at least 80% of its non-space characters.
3. Otherwise, if the file maps at least 10 characters of the script above U+0020, its `sample_text` is the first 60 of them, by code point (historic and supplement fonts: Linear A, Duployan, SignWriting, ...).
4. Otherwise it detects the script again from the character map as in step 1, and uses that script's sample if the file covers 80% of it (Pushster, a Thai family without Thai, shows Latin).
5. Otherwise its `sample_text` is its own characters of the step 1 script, else of the detected one, else its first 60 characters of any script (Noto Emoji, Libre Barcode EAN13 Text).

The family's `sample_script` is the script most of its files end up with (the step 1 script on a tie). A file whose script differs carries its own `sample_script`.

### Example

```json
{"schema":1,"version":"1.2","source":"notofonts","commit":"93fac8a...",
 "source_info":{"id":"notofonts","name":"Noto","homepage":"https://notofonts.github.io","curated":true,
   "file_urls":["https://cdn.jsdelivr.net/gh/{repo}@{ref}/{path}","https://raw.githubusercontent.com/{repo}/{ref}/{path}"]},
 "repo":"notofonts/notofonts.github.io","ref":"93fac8a...",
 "languages":[
{"id":"aa_Latn","name":"Afar","autonym":"Qafar","script":"Latn","population":2119662,"historical":false},
...],
 "scripts":[
{"id":"Cyrl","name":"Cyrillic"},
...],
 "samples":{
"Cyrl":{"text":"Принимая во внимание, что признание достоинства,","method":"udhr","language":"ru_Cyrl"},
...},
 "families":[
{"family":"Noto Sans CJK JP","source":"notofonts","designer":"Ryoko NISHIZUKA ...","categories":["SANS_SERIF"],
 "subsets":[],"languages":[0,4,7,18],"scripts":["Cyrl","Hans","Hant","Jpan","Kore","Latn"],
 "license":"OFL","license_path":null,
 "license_file":{"path":"LICENSE","size":4301,"sha256":"6a73f954..."},
 "repo":"notofonts/noto-cjk","ref":"Sans2.004","sample_script":"Jpan",
 "files":[{"path":"Sans/OTF/Japanese/NotoSansCJKjp-Black.otf","size":17828280,"sha256":"...",
   "style":"normal","weight":900,"axes":[],"postscript":["NotoSansCJKjp-Black"]},
   ...]},
{"family":"Noto Serif Myanmar","source":"notofonts","designer":"Google","categories":["SERIF"],
 "subsets":[],"languages":[0,2,3],"scripts":["Latn","Mymr"],
 "license":"OFL","license_path":null,
 "license_file":{"path":"OFL.txt","size":4383,"sha256":"246a7585...","repo":"notofonts/myanmar","ref":"NotoSerifMyanmar-v2.106"},
 "sample_script":"Mymr",
 "files":[{"path":"fonts/NotoSerifMyanmar/full/variable-ttf/NotoSerifMyanmar[wdth,wght].ttf","size":...,
   "sha256":"...","style":"normal","weight":400,
   "axes":[{"tag":"wght","min":100.0,"max":900.0},{"tag":"wdth","min":62.5,"max":100.0}],
   "postscript":["NotoSerifMyanmar-Black","NotoSerifMyanmar-Bold","..."],
   "instances":[{"name":"Thin","coordinates":{"wght":100.0,"wdth":100.0}},...,{"name":"Regular","coordinates":{"wght":400.0,"wdth":100.0}},...],
   "list_instance":3}]},
...]}
```

The second file's URLs are `https://cdn.jsdelivr.net/gh/notofonts/notofonts.github.io@93fac8a.../fonts/NotoSerifMyanmar/full/variable-ttf/NotoSerifMyanmar%5Bwdth%2Cwght%5D.ttf` and the raw.githubusercontent.com one.

## What the generators read

### Google Fonts

From a checkout of google/fonts (sparse: `ofl/`, `apache/`, `ufl/`, `tags/` and `lang/Lib/gflanguages/data/`):

- every `{ofl,apache,ufl}/*/METADATA.pb`, parsed as protobuf text format;
- every font file a METADATA.pb lists, which it hashes and reads with [skrifa](https://crates.io/crates/skrifa) for axes, named instances, PostScript names and the character map;
- each family's licence file, which it hashes, and the copyright lines and Reserved Font Names at its top;
- each Apache family's `NOTICE` file, if any, which it hashes;
- `tags/all/families.csv`, for the tags;
- the gflanguages data, for language names, scripts, exemplar characters and UDHR sample texts. The Noto generator uses it too.

### Noto

From the mirror `scripts/fetch-noto.sh` makes:

- `state.json` of [notofonts/notofonts.github.io](https://github.com/notofonts/notofonts.github.io) at a commit. It lists every family of every notofonts script repository, its latest release tag and its released files, which that repository's `fonts/` tree holds. The index takes the files from there, at that commit.
- [notofonts/noto-cjk](https://github.com/notofonts/noto-cjk) at the newest `Sans<version>` and `Serif<version>` release tags: the per-region OTFs (`Sans/OTF/<region>/`, `Sans/Mono/`, `Serif/OTF/<region>/`) in every weight, and the licence.
- Each script repository's `OFL.txt` at its family's release tag.

For each family it reads the `full` and `unhinted` TTF builds and groups the files by file name stem, because one state.json family can hold several (`Noto Sans Tamil` holds `Noto Sans Tamil UI`). Each group takes the first build it has of `full/variable-ttf`, `full/ttf`, `unhinted/variable-ttf`, `unhinted/ttf`; `full` adds Latin and common glyphs to the script, so it works without a fallback font. A group is named by the shortest family name its fonts give.

A family is left out when Google Fonts has a family of the same name (ignoring case, spaces and punctuation) whose files cover every style, weight range and width range of the Noto files. Fonts whose name table doesn't name the SIL Open Font License are left out.

Both generators treat a malformed entry, a missing or unparseable font file or an unsafe path as a warning and leave that entry out. They don't follow symlinks or run anything from the checkouts.

### ArtCraft Fonts

From a checkout of craft-font-mirror: `families/*.json`, one manifest per family, and `removed.toml` if present. A manifest holds what the index needs from each font (axes, named instances, PostScript names, character map), so the generator reads no font bytes and fetches nothing. The gflanguages data comes from a google/fonts checkout.

- Only manifests whose `review.state` is `accepted` are listed, and none that a `removed.toml` entry matches (`family:<slug>`, `file:<sha256>`, `upstream:<allowlist id>`).
- Two accepted families whose names are equal ignoring case are an error that names them; a reviewer picks.
- A file whose sha256 another family already lists is left out of the later family (order: allowlist id, then slug) and reported as a warning, so the service stores it once.
- Languages, scripts, sample scripts and texts are computed from the files' character maps as for the other sources. `tags` come from `curation.toml`, else the category's bare tag.
- A static file that repeats another file's style, weight and width in the same family (the `.otf` beside each `.ttf`, an `old/` directory, build masters) is left out: the `.ttf` is kept, else the file with the shallowest and then the first path. Variable fonts are all kept.
- A manifest or file that doesn't pass the checks (unsafe path, bad hash, no PostScript name, unsupported upstream) is a warning and is left out.
- `ArtCraft Fonts` is `SOURCE_NAME` in `src/mirror.rs`.
- Files hosted on GitHub use the source's templates (mirror, jsDelivr, raw.githubusercontent.com) at the manifest's commit. GitLab and Codeberg families carry their own `file_urls`. A `release-zip` family lists `archive` and the mirror only.

## Regenerating

The indexes are regenerated by hand. Nothing runs on a schedule.

```sh
scripts/regenerate.sh                          # the tips of google/fonts and notofonts.github.io
scripts/regenerate.sh <google/fonts commit> <notofonts.github.io commit>
```

The script keeps a sparse, shallow google/fonts checkout (about 4 GB) in `$GOOGLE_FONTS_CHECKOUT` and the Noto mirror (about 4 GB, 1.2 GB downloaded) in `$NOTO_MIRROR`, both by default under `~/.cache/craft-font-index/`. `CJK_SANS_TAG` and `CJK_SERIF_TAG` pin the noto-cjk releases. It writes both indexes and `sources.json`, runs all tests and prints `git diff --stat`. Review the diff, then commit with the commits and tags in the message.

The ArtCraft Fonts index is regenerated apart from those two, from a craft-font-mirror checkout (clean, at the commit to record):

```sh
scripts/regenerate-mirror.sh <craft-font-mirror checkout>
```

It reuses the google/fonts checkout for the gflanguages data (fetching it if missing), writes `indexes/artcraft-fonts.json` and `sources.json`, and runs the tests that need no checkout. `scripts/regenerate.sh` keeps the ArtCraft Fonts index in `sources.json` when it regenerates the other two.

The generator on its own:

```sh
cargo run --release -- google --repo <google/fonts checkout> --out indexes/google-fonts.json
cargo run --release -- noto --mirror <mirror> --repo <google/fonts checkout> \
  --google-index indexes/google-fonts.json --out indexes/noto.json
cargo run --release -- mirror --manifests <craft-font-mirror>/families --repo <google/fonts checkout> \
  --out indexes/artcraft-fonts.json
cargo run --release -- sources --out sources.json indexes/google-fonts.json indexes/noto.json \
  indexes/artcraft-fonts.json
```

## Tests

`cargo test` checks the committed indexes against the format rules above, the Google Fonts index also against format 1.0's, and `sources.json` against the indexes. It checks that the gzipped copies match and that the generators turn broken and hostile checkout entries into warnings.

More tests need the checkouts at the indexes' commits, or the network:

```sh
GOOGLE_FONTS_CHECKOUT=<dir> NOTO_MIRROR=<dir> cargo test --release -- --ignored
```

- `regenerating_google_sample_matches` and `regenerating_noto_sample_matches` regenerate a few families (static and variable, each licence directory, CJK, static widths, sub-families) and compare them with the committed entries.
- `google_sample_files_match_sha256_and_size` checks every 20th Google Fonts file; `noto_sample_files_match_sha256_and_size` checks every 5th Noto file and every Noto licence.
- `downloads_match_index` downloads the three smallest files and a licence of each index from every URL template and checks their sha256.

## Licence

The generators are Apache-2.0 (see `LICENSE`). The Google Fonts index is derived from google/fonts METADATA.pb files and the gflanguages data, both Apache-2.0; the Noto index from notofonts' state.json and the fonts' name tables. Each font is under the licence its family's `license` and `license_file` name.
