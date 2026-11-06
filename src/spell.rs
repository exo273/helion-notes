use super::*;
use i18n::{LANGUAGES, Preferences};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::{CStr, CString, c_char, c_void},
    fs,
    path::Path,
    ptr,
};

// Each dictionary is owned on the GTK thread. No string returned by Hunspell outlives its list.
#[link(name = "hunspell")]
unsafe extern "C" {
    fn Hunspell_create(aff: *const c_char, dic: *const c_char) -> *mut c_void;
    fn Hunspell_destroy(h: *mut c_void);
    fn Hunspell_get_dic_encoding(h: *mut c_void) -> *const c_char;
    fn Hunspell_spell(h: *mut c_void, w: *const c_char) -> i32;
    fn Hunspell_suggest(h: *mut c_void, list: *mut *mut *mut c_char, w: *const c_char) -> i32;
    fn Hunspell_free_list(h: *mut c_void, list: *mut *mut *mut c_char, n: i32);
}
struct Dictionary(*mut c_void);
impl Drop for Dictionary {
    fn drop(&mut self) {
        unsafe { Hunspell_destroy(self.0) }
    }
}
impl Dictionary {
    fn open(path: &Path) -> Option<Self> {
        let aff = CString::new(path.with_extension("aff").as_os_str().as_encoded_bytes()).ok()?;
        let dic = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
        let h = unsafe { Hunspell_create(aff.as_ptr(), dic.as_ptr()) };
        if h.is_null() {
            return None;
        }
        let d = Self(h);
        let enc = unsafe { Hunspell_get_dic_encoding(h) };
        if enc.is_null()
            || !unsafe { CStr::from_ptr(enc) }
                .to_bytes()
                .eq_ignore_ascii_case(b"UTF-8")
        {
            return None;
        }
        Some(d)
    }
    fn correct(&self, s: &str) -> bool {
        CString::new(s).is_ok_and(|w| unsafe { Hunspell_spell(self.0, w.as_ptr()) != 0 })
    }
    fn suggest(&self, s: &str) -> Vec<String> {
        let Ok(w) = CString::new(s) else {
            return vec![];
        };
        let mut list = ptr::null_mut();
        let mut result = vec![];
        unsafe {
            let n = Hunspell_suggest(self.0, &mut list, w.as_ptr());
            if !list.is_null() && n > 0 {
                for i in 0..n.min(6) {
                    result.push(
                        CStr::from_ptr(*list.add(i as usize))
                            .to_string_lossy()
                            .into_owned(),
                    )
                }
                Hunspell_free_list(self.0, &mut list, n);
            }
        }
        result
    }
}
fn dictionaries() -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![
        glib::user_data_dir().join("meridian-notes/dictionaries"),
        glib::user_data_dir().join("hunspell"),
        PathBuf::from("/usr/share/hunspell"),
        PathBuf::from("/usr/share/myspell/dicts"),
        PathBuf::from("/usr/share/myspell"),
    ];
    dirs.extend(
        fs::read_dir("/opt/onlyoffice/desktopeditors/dictionaries")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path()),
    );
    for dir in dirs {
        for file in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = file.path();
            if p.extension().and_then(|x| x.to_str()) != Some("dic") {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let code = stem.replace('-', "_");
            if !code
                .split('_')
                .all(|s| (2..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic()))
                || code.starts_with("hyph_")
            {
                continue;
            }
            let aff = p.with_extension("aff");
            if std::io::BufRead::lines(std::io::BufReader::new(match fs::File::open(aff) {
                Ok(f) => f,
                Err(_) => continue,
            }))
            .take(80)
            .map_while(Result::ok)
            .any(|line| {
                line.trim_start_matches('\u{feff}')
                    .split_whitespace()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
                    .eq_ignore_ascii_case("SET UTF-8")
            }) {
                out.entry(code).or_insert(p);
            }
        }
    }
    out
}
fn words_path(code: &str) -> PathBuf {
    glib::user_data_dir()
        .join("meridian-notes/words")
        .join(format!("{code}.txt"))
}
struct Checker {
    code: String,
    dict: Dictionary,
    known: HashSet<String>,
    ignored: HashSet<String>,
}
impl Checker {
    fn load(code: &str, path: &Path) -> Option<Self> {
        Some(Self {
            code: code.into(),
            dict: Dictionary::open(path)?,
            known: fs::read_to_string(words_path(code))
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect(),
            ignored: HashSet::new(),
        })
    }
    fn accept(&mut self, word: &str, save: bool) -> std::io::Result<()> {
        let word = word.to_lowercase();
        if save {
            let mut known = self.known.clone();
            known.insert(word);
            let mut entries: Vec<_> = known.iter().cloned().collect();
            entries.sort();
            model::atomic(&words_path(&self.code), entries.join("\n").as_bytes())?;
            self.known = known
        } else {
            self.ignored.insert(word);
        }
        Ok(())
    }
    fn mistakes(&self, s: &str) -> Vec<(i32, i32)> {
        let mut errors = vec![];
        let mut pos = 0;
        let mut cache = std::collections::HashMap::new();
        for token in s.split_inclusive(|c: char| c.is_whitespace() || c == '\u{fffc}') {
            if !token.contains("://")
                && !token.contains('@')
                && !token.contains("www.")
                && !token.contains('_')
            {
                let mut start = 0;
                let mut offset = pos;
                for (i, (byte, c)) in token
                    .char_indices()
                    .chain(std::iter::once((token.len(), ' ')))
                    .enumerate()
                {
                    if c.is_alphabetic() || matches!(c, '\'' | '’' | '\u{300}'..='\u{36f}') {
                        continue;
                    }
                    let word = &token[start..byte];
                    let end = pos + i as i32;
                    if (2..=60).contains(&(end - offset))
                        && !*cache.entry(word).or_insert_with(|| {
                            let key = word.to_lowercase();
                            self.known.contains(&key)
                                || self.ignored.contains(&key)
                                || self.dict.correct(word)
                        })
                    {
                        errors.push((offset, end))
                    }
                    start = byte + c.len_utf8();
                    offset = end + 1;
                }
            }
            pos += token.chars().count() as i32;
        }
        errors
    }
}
type State = Rc<RefCell<Option<Checker>>>;
fn scan(b: &gtk::TextBuffer, tag: &gtk::TextTag, state: &State) {
    let (start, end) = b.bounds();
    b.remove_tag(tag, &start, &end);
    if let Some(c) = state.borrow().as_ref() {
        let code = b.tag_table().lookup("code");
        for (a, z) in c.mistakes(&b.slice(&start, &end, true)) {
            let it = b.iter_at_offset(a);
            if !code.as_ref().is_some_and(|t| it.has_tag(t)) {
                b.apply_tag(tag, &it, &b.iter_at_offset(z))
            }
        }
    }
}
