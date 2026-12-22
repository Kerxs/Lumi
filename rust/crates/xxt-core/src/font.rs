//! 超星's encrypted question font.
//!
//! The page embeds a TTF whose glyphs for common characters are shuffled to other code points.
//! Each glyph is hashed (md5 over "{x}{y}{onCurve}" of every
//! point, absolute coordinates) and looked up in the table of the real font.

use crate::error::{Result, TaskError};
use base64::Engine;
use md5::{Digest, Md5};
use once_cell::sync::Lazy;
use std::collections::HashMap;

/// Bytes kept of each glyph's md5: they cannot be compressed, so the rest only made both apps
/// bigger. 48 bits tell the 29,000 glyphs apart (`font_table_bin_matches_json`), and an unknown glyph
/// matches one of them by chance once in 10 thousand million.
const HASH_BYTES: usize = 6;

/// Glyph hash (hex) -> character of the real font. Built from resource/font_map_table.bin:
/// `[count: u32 LE][count gaps between ascending code points, LEB128][count hashes: HASH_BYTES each]`,
/// the `uniXXXX` entries of resource/font_map_table.json (the source, 1.5 MB of JSON; the other glyph
/// names were never used). `font_table_bin_matches_json` checks the two give the same table and
/// rewrites the .bin with XXTPLUS_REGEN_FONT_TABLE=1.
static TABLE: Lazy<HashMap<String, char>> = Lazy::new(|| table_from_bin(include_bytes!("../resource/font_map_table.bin")));

fn table_from_bin(b: &[u8]) -> HashMap<String, char> {
    parse_table(b).unwrap_or_default()
}

fn parse_table(b: &[u8]) -> Option<HashMap<String, char>> {
    let n = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
    let hashes = b.len().checked_sub(n.checked_mul(HASH_BYTES)?)?;
    let mut gaps = b.get(4..hashes)?.iter();
    let mut code = 0u32;
    b[hashes..]
        .as_chunks::<HASH_BYTES>()
        .0
        .iter()
        .map(|h| {
            let (mut gap, mut shift) = (0u32, 0);
            loop {
                let x = *gaps.next()?;
                gap |= u32::from(x & 0x7f).checked_shl(shift)?;
                shift += 7;
                if x < 0x80 {
                    break;
                }
            }
            code = code.checked_add(gap)?;
            Some((hex::encode(h), char::from_u32(code)?))
        })
        .collect()
}

/// Glyphs in the font map table (the selftest checks it loaded).
pub fn table_size() -> usize {
    TABLE.len()
}

const KX_FROM: &str = "⼀⼁⼂⼃⼄⼅⼆⼇⼈⼉⼊⼋⼌⼍⼎⼏⼐⼑⼒⼓⼔⼕⼖⼗⼘⼙⼚⼛⼜⼝⼞⼟⼠⼡⼢⼣⼤⼥⼦⼧⼨⼩⼪⼫⼬⼭⼮⼯⼰⼱⼲⼳⼴⼵⼶⼷⼸⼹⼺⼻⼼⼽⼾⼿⽀⽁⽂⽃⽄⽅⽆⽇⽈⽉⽊⽋⽌⽍⽎⽏⽐⽑⽒⽓⽔⽕⽖⽗⽘⽙⽚⽛⽜⽝⽞⽟⽠⽡⽢⽣⽤⽥⽦⽧⽨⽩⽪⽫⽬⽭⽮⽯⽰⽱⽲⽳⽴⽵⽶⽷⽸⽹⽺⽻⽼⽽⽾⽿⾀⾁⾂⾃⾄⾅⾆⾇⾈⾉⾊⾋⾌⾍⾎⾏⾐⾑⾒⾓⾔⾕⾖⾗⾘⾙⾚⾛⾜⾝⾞⾟⾠⾡⾢⾣⾤⾥⾦⾧⾨⾩⾪⾫⾬⾭⾮⾯⾰⾱⾲⾳⾴⾵⾶⾷⾸⾹⾺⾻⾼髙⾽⾾⾿⿀⿁⿂⿃⿄⿅⿆⿇⿈⿉⿊⿋⿌⿍⿎⿏⿐⿑⿒⿓⿔⿕⺠⻬⻩⻢⻜⻅⺟⻓";
const KX_TO: &str = "一丨丶丿乙亅二亠人儿入八冂冖冫几凵刀力勹匕匚匸十卜卩厂厶又口囗土士夂夊夕大女子宀寸小尢尸屮山巛工己巾干幺广廴廾弋弓彐彡彳心戈戶手支攴文斗斤方无日曰月木欠止歹殳毋比毛氏气水火爪父爻爿片牙牛犬玄玉瓜瓦甘生用田疋疒癶白皮皿目矛矢石示禸禾穴立竹米糸缶网羊羽老而耒耳聿肉臣自至臼舌舛舟艮色艸虍虫血行衣襾見角言谷豆豕豸貝赤走足身車辛辰辵邑酉采里金長門阜隶隹雨青非面革韋韭音頁風飛食首香馬骨高高髟鬥鬯鬲鬼魚鳥鹵鹿麥麻黃黍黑黹黽鼎鼓鼠鼻齊齒龍龜龠民齐黄马飞见母长";

static KX: Lazy<HashMap<char, char>> = Lazy::new(|| KX_FROM.chars().zip(KX_TO.chars()).collect());

pub fn translate_kx(text: &str) -> String {
    text.chars().map(|c| *KX.get(&c).unwrap_or(&c)).collect()
}

fn be16(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
}
fn be32(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// Hash of one simple glyph ("" for empty / composite glyphs), like `hash_glyph`.
pub fn hash_glyph_data(g: &[u8]) -> Option<String> {
    if g.len() < 10 {
        return Some(String::new());
    }
    let contours = be16(g, 0)? as i16;
    if contours <= 0 {
        return Some(String::new());
    }
    let n = contours as usize;
    let mut ends = Vec::with_capacity(n);
    for i in 0..n {
        ends.push(be16(g, 10 + 2 * i)? as usize);
    }
    let points = ends.last().copied()? + 1;
    let mut o = 10 + 2 * n;
    let ilen = be16(g, o)? as usize;
    o += 2 + ilen;
    let mut flags = Vec::with_capacity(points);
    while flags.len() < points {
        let f = *g.get(o)?;
        o += 1;
        flags.push(f);
        if f & 0x08 != 0 {
            let rep = *g.get(o)?;
            o += 1;
            for _ in 0..rep {
                flags.push(f);
            }
        }
    }
    flags.truncate(points);
    let mut read_axis = |short: u8, same: u8| -> Option<Vec<i32>> {
        let mut out = Vec::with_capacity(points);
        let mut v = 0i32;
        for &f in &flags {
            if f & short != 0 {
                let d = *g.get(o)? as i32;
                o += 1;
                v += if f & same != 0 { d } else { -d };
            } else if f & same == 0 {
                v += be16(g, o)? as i16 as i32;
                o += 2;
            }
            out.push(v);
        }
        Some(out)
    };
    let xs = read_axis(0x02, 0x10)?;
    let ys = read_axis(0x04, 0x20)?;
    let mut s = String::new();
    for i in 0..points {
        s.push_str(&format!("{}{}{}", xs[i], ys[i], flags[i] & 1));
    }
    Some(hex::encode(&Md5::digest(s.as_bytes())[..HASH_BYTES]))
}

/// The characters the font's glyph table covers: 超星's question text uses U+4E00–U+9FFF.
fn is_cjk(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
}

/// code point -> glyph hash, for every outline glyph of the font.
///
/// Found through the font's Unicode cmap (as browsers and the userscripts do). Glyphs named
/// `uniXXXX` count for that code point too: older fonts had names, and fonts without names
/// (post table format 3) used to give an empty map, so nothing was decoded (Kerxs/Lumi#5–#8).
pub fn font_to_map(ttf: &[u8]) -> Result<HashMap<char, String>> {
    let face = ttf_parser::Face::parse(ttf, 0).map_err(|e| TaskError::FontDecode(format!("无法解析字体文件: {e}")))?;
    let raw = face.raw_face();
    let tag = |s: &[u8; 4]| ttf_parser::Tag::from_bytes(s);
    let head = raw
        .table(tag(b"head"))
        .ok_or_else(|| TaskError::FontDecode("字体缺少 head".into()))?;
    let loca = raw
        .table(tag(b"loca"))
        .ok_or_else(|| TaskError::FontDecode("字体缺少 loca".into()))?;
    let glyf = raw
        .table(tag(b"glyf"))
        .ok_or_else(|| TaskError::FontDecode("字体缺少 glyf".into()))?;
    let long = be16(head, 50).unwrap_or(0) == 1;
    let offset = |i: usize| -> Option<usize> {
        if long {
            be32(loca, 4 * i).map(|v| v as usize)
        } else {
            be16(loca, 2 * i).map(|v| v as usize * 2)
        }
    };
    let hash = |gid: u16| -> Option<String> {
        let (a, b) = (offset(gid as usize)?, offset(gid as usize + 1)?);
        if b <= a || b > glyf.len() {
            return None;
        }
        hash_glyph_data(&glyf[a..b]).filter(|h| !h.is_empty())
    };
    let mut out = HashMap::new();
    if let Some(cmap) = face.tables().cmap {
        for sub in cmap.subtables.into_iter().filter(|s| s.is_unicode()) {
            let mut codes = Vec::new();
            sub.codepoints(|cp| codes.push(cp));
            for cp in codes {
                let (Some(c), Some(gid)) = (char::from_u32(cp), sub.glyph_index(cp)) else {
                    continue;
                };
                if let (std::collections::hash_map::Entry::Vacant(e), Some(h)) = (out.entry(c), hash(gid.0)) {
                    e.insert(h);
                }
            }
        }
    }
    for gid in 0..face.number_of_glyphs() {
        let Some(c) = face
            .glyph_name(ttf_parser::GlyphId(gid))
            .and_then(|n| n.strip_prefix("uni"))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .and_then(char::from_u32)
        else {
            continue;
        };
        if let (std::collections::hash_map::Entry::Vacant(e), Some(h)) = (out.entry(c), hash(gid)) {
            e.insert(h);
        }
    }
    Ok(out)
}

/// `text` with every character of the font replaced by the real one `table` knows.
fn decrypt_with(table: &HashMap<String, char>, map: &HashMap<char, String>, text: &str) -> String {
    let out: String = text
        .chars()
        .map(|c| map.get(&c).and_then(|h| table.get(h)).copied().unwrap_or(c))
        .collect();
    translate_kx(&out)
}

pub fn decrypt(map: &HashMap<char, String>, text: &str) -> String {
    decrypt_with(&TABLE, map, text)
}

/// Characters of the page's font that the table can't turn back into real ones.
fn unknown_with(table: &HashMap<String, char>, map: &HashMap<char, String>) -> usize {
    map.iter().filter(|(c, h)| is_cjk(**c) && !table.contains_key(*h)).count()
}

pub struct FontDecoder {
    map: Option<HashMap<char, String>>,
}

impl FontDecoder {
    /// From the page's `<style id="cxSecretStyle">` text.
    pub fn from_style(style_text: &str) -> Self {
        let re = regex::Regex::new(r"base64,([\w\W]+?)'").unwrap();
        let map = (|| -> Result<HashMap<char, String>> {
            let caps = re
                .captures(style_text)
                .ok_or_else(|| TaskError::FontDecode("无法从样式标签中提取字体数据".into()))?;
            let data = base64::engine::general_purpose::STANDARD
                .decode(caps[1].trim())
                .map_err(|e| TaskError::FontDecode(format!("无法解码Base64字体数据: {e}")))?;
            font_to_map(&data)
        })();
        match map {
            Ok(m) => {
                report(&m, unknown_with(&TABLE, &m));
                FontDecoder { map: Some(m) }
            }
            Err(e) => {
                warn!("初始化字体映射失败: {}", e);
                FontDecoder { map: None }
            }
        }
    }

    pub fn decode(&self, text: &str) -> Result<String> {
        match &self.map {
            Some(m) => Ok(decrypt(m, text)),
            None => Err(TaskError::FontDecode("字体映射未初始化，无法解码".into())),
        }
    }
}

/// One line per page when the encrypted font can't be fully decoded (the text would stay garbled).
fn report(map: &HashMap<char, String>, unknown: usize) {
    let total = map.keys().filter(|c| is_cjk(**c)).count();
    if total == 0 {
        warn!("题目字体解密：加密字体里没有可用的字形映射，题目可能显示乱码");
    } else if unknown > 0 {
        warn!("题目字体解密：加密字体有 {} 个字，{} 个没能还原，题目可能显示乱码", total, unknown);
    } else {
        debug!("题目字体解密：加密字体有 {} 个字，全部还原", total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the table reads from the JSON source (serde_json keeps file order;
    /// a later entry with the same hash wins).
    fn table_from_json(text: &str) -> HashMap<String, char> {
        let raw: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text).unwrap();
        let mut out = HashMap::new();
        for (name, hash) in raw {
            let Some(hash) = hash.as_str() else { continue };
            if let Some(hex) = name.strip_prefix("uni") {
                if let Some(c) = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) {
                    out.insert(hash[..2 * HASH_BYTES].to_string(), c);
                }
            }
        }
        out
    }

    fn table_to_bin(table: &HashMap<String, char>) -> Vec<u8> {
        let mut rows: Vec<(u32, &String)> = table.iter().map(|(h, &c)| (c as u32, h)).collect();
        rows.sort();
        let mut out = (rows.len() as u32).to_le_bytes().to_vec();
        let mut last = 0;
        for (c, _) in &rows {
            let mut gap = c - last;
            last = *c;
            while gap >= 0x80 {
                out.push(gap as u8 | 0x80);
                gap >>= 7;
            }
            out.push(gap as u8);
        }
        for (_, h) in &rows {
            out.extend(hex::decode(h).unwrap());
        }
        out
    }

    #[test]
    fn font_table_bin_matches_json() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resource");
        let json = table_from_json(&std::fs::read_to_string(root.join("font_map_table.json")).unwrap());
        assert!(json.len() > 20000);
        // every hash is one character: sorting by code point loses nothing
        let mut seen = std::collections::HashSet::new();
        assert!(json.values().all(|c| seen.insert(*c)), "two glyph hashes for one character");
        if std::env::var_os("XXTPLUS_REGEN_FONT_TABLE").is_some() {
            std::fs::write(root.join("font_map_table.bin"), table_to_bin(&json)).unwrap();
        }
        assert_eq!(*TABLE, json);
        assert_eq!(table_to_bin(&TABLE), std::fs::read(root.join("font_map_table.bin")).unwrap());
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/font")
                .join(name),
        )
        .unwrap()
    }

    /// 岎 屨 岄 (garbled text in the log of Kerxs/Lumi#8) drawn with the glyphs of 己 是 自.
    fn test_table() -> HashMap<String, char> {
        let named = font_to_map(&fixture("named.ttf")).unwrap();
        ['岎', '屨', '岄']
            .iter()
            .zip(['己', '是', '自'])
            .map(|(c, real)| (named[c].clone(), real))
            .collect()
    }

    /// tools/gen_font_fixture.py: the same font with and without glyph names (post format 2 / 3).
    #[test]
    fn fonts_without_glyph_names_are_decoded_through_the_cmap() {
        let table = test_table();
        for name in ["named.ttf", "noname.ttf"] {
            let map = font_to_map(&fixture(name)).unwrap();
            assert_eq!(map.len(), 3, "{name}");
            assert_eq!(
                decrypt_with(&table, &map, "“知岎”就屨对岄身条件的分析"),
                "“知己”就是对自身条件的分析",
                "{name}"
            );
            assert_eq!(unknown_with(&table, &map), 0, "{name}");
        }
    }

    #[test]
    fn characters_the_table_lacks_stay_and_are_counted() {
        let mut table = test_table();
        table.retain(|_, c| *c != '自');
        let map = font_to_map(&fixture("noname.ttf")).unwrap();
        assert_eq!(decrypt_with(&table, &map, "知岎对岄身"), "知己对岄身");
        assert_eq!(unknown_with(&table, &map), 1);
    }

    #[test]
    fn truncated_table_is_empty_not_a_crash() {
        assert!(table_from_bin(&[]).is_empty());
        assert!(table_from_bin(&[5, 0, 0, 0, 1]).is_empty());
        // a count beyond the data, a gap that never ends, a code point out of range
        assert!(table_from_bin(&[0xff; 40]).is_empty());
        assert!(table_from_bin(&[1, 0, 0, 0, 0x80, 1, 2, 3, 4, 5, 6]).is_empty());
        assert!(table_from_bin(&[1, 0, 0, 0, 0xff, 0xff, 0x7f, 1, 2, 3, 4, 5, 6]).is_empty());
        assert_eq!(table_from_bin(&[1, 0, 0, 0, 0x41, 1, 2, 3, 4, 5, 6])["010203040506"], 'A');
    }
}
