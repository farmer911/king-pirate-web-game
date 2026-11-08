//! `#[repr(C)]` Zero-Allocation Static Game Store (`CRawSkill`, `CRawBuffer`, `CRawTarget`).
//!
//! Ground-Truth References:
//! - `legacy-ref/dwarf/battle-dwarf-clean.hpp` (`L241-L245`, `L316-L320`):
//!   - `CSkill` references `const CRawSkill *mpRawSkill` and `const CRawTarget *mpRawTarget`.
//!   - `CBuffer` references `const CRawBuffer *mpRawBuffer`.
//! - `legacy-ref/battle/data/skill.csv` (`L1-L10`), `buffer.csv` (`L1-L10`), `target.csv` (`L1-L30`).
//! - `legacy-ref/rpcfw/lib/SimpleBtstore.php` (`L103-L148`): replaces `flock(LOCK_EX)` runtime file
//!   parsing with `O(1)` contiguous slice indexing in RAM.

use std::path::Path;

/// Contiguous `#[repr(C)]` static skill definition (`CRawSkill` in `battle-dwarf-clean.hpp:243`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawSkill {
    pub id: u32,
    pub position_type: u8,
    pub effect_type: u8,
    pub attack_number_type: u8,
    pub range_id: u16,
    pub rage_cost: i32,
    pub attacker_rage_gain: i32,
    pub defender_rage_gain: i32,
    /// Damage multiplier in basis points (`10000 = 100%`, `skill.csv` col 35).
    pub damage_rate_bp: u32,
}

/// Contiguous `#[repr(C)]` static buffer/debuff definition (`CRawBuffer` in `battle-dwarf-clean.hpp:318`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawBuffer {
    pub id: u32,
    pub damage_time_type: u8,
    pub add_time_type: u8,
    pub remove_time_type: u8,
    pub prob_bp: u16,
    pub total_rounds: u8,
    pub effect_type: u8,
    pub effect_value: i32,
}

/// Contiguous `#[repr(C)]` target selector (`CRawTarget` in `battle-dwarf-clean.hpp:244` & `target.csv`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTarget {
    pub id: u16,
    /// `1` = Enemy team, `2` = Ally team (`target.csv` col 3).
    pub team_side: u8,
    /// `1` = Single front, `2` = Single back, `3` = Row, `4` = Column, `5` = All (`target.csv` col 4-6).
    pub pattern: u8,
}

/// In-memory `O(1)` lookup store for static combat and game configuration tables.
pub struct StaticBtstore {
    skills: Vec<Option<RawSkill>>,
    buffers: Vec<Option<RawBuffer>>,
    targets: Vec<Option<RawTarget>>,
}

impl StaticBtstore {
    /// Initialize with built-in baseline records from `skill.csv`, `buffer.csv`, and `target.csv` (`L3-L15`).
    pub fn new_baseline() -> Self {
        let mut store = Self {
            skills: vec![None; 64],
            buffers: vec![None; 32],
            targets: vec![None; 32],
        };

        // Ground truth from `legacy-ref/battle/data/target.csv:3-15`
        for (id, side, pat) in [
            (1u16, 1u8, 1u8),
            (2, 1, 2),
            (3, 1, 3),
            (4, 1, 6),
            (5, 1, 4),
            (6, 1, 5),
            (7, 2, 1),
        ] {
            store.insert_target(RawTarget {
                id,
                team_side: side,
                pattern: pat,
            });
        }

        // Ground truth from `legacy-ref/battle/data/skill.csv:3-10`
        for (id, pos_type, range_id, rage_cost, atk_rage, def_rage, dmg_bp) in [
            (1u32, 1u8, 7u16, 0i32, 25i32, 25i32, 10000u32),
            (2, 1, 7, 0, 0, 0, 10000),
            (3, 2, 7, 0, 0, 0, 10000),
            (4, 1, 7, 0, 25, 25, 10000),
            (5, 2, 7, 0, 25, 25, 10000),
            (6, 1, 20, 100, 0, 25, 15000),
            (7, 2, 20, 100, 0, 25, 15000),
            (8, 1, 21, 100, 0, 25, 18000),
        ] {
            store.insert_skill(RawSkill {
                id,
                position_type: pos_type,
                effect_type: 1,
                attack_number_type: 1,
                range_id,
                rage_cost,
                attacker_rage_gain: atk_rage,
                defender_rage_gain: def_rage,
                damage_rate_bp: dmg_bp,
            });
        }

        // Ground truth from `legacy-ref/battle/data/buffer.csv:3-10`
        for (id, d_type, a_type, r_type, prob_bp, rounds, eff_type, eff_val) in [
            (1u32, 2u8, 2u8, 0u8, 10000u16, 1u8, 9u8, 1000i32),
            (2, 2, 2, 1, 10000, 1, 3, 0),
            (3, 2, 2, 1, 5000, 1, 1, 0),
            (4, 3, 2, 3, 10000, 3, 51, 10),
            (5, 2, 2, 1, 10000, 1, 51, -333),
        ] {
            store.insert_buffer(RawBuffer {
                id,
                damage_time_type: d_type,
                add_time_type: a_type,
                remove_time_type: r_type,
                prob_bp,
                total_rounds: rounds,
                effect_type: eff_type,
                effect_value: eff_val,
            });
        }

        store
    }

    /// Optionally enrich from `legacy-ref/battle/data/skill.csv` if present on disk.
    /// Column mapping verified from `CSkillParser::onColumn` (`legacy-ref/battle/bin/battle:0x433504`,
    /// jump table `0x4edf58`, REA `ev_7b0bbadc8154acb456fc95d3fcd82fe766753da2cb8eb339f7ff0caaeba74688`).
    pub fn load_skills_csv(&mut self, csv_path: &Path) -> usize {
        let Ok(content) = std::fs::read_to_string(csv_path) else {
            return 0;
        };
        let mut count = 0;
        for line in content.lines().skip(2) {
            let cols = parse_csv_line_quoted(line);
            if cols.len() < 45 {
                continue;
            }
            let Ok(id) = cols[0].trim().parse::<u32>() else {
                continue;
            };
            let position_type = cols[4].trim().parse::<u8>().unwrap_or(1);
            let effect_type = cols[16].trim().parse::<u8>().unwrap_or(1);
            let attack_number_type = cols[17].trim().parse::<u8>().unwrap_or(1);
            let rage_cost = cols[21].trim().parse::<i32>().unwrap_or(0);
            let range_id = cols[22].trim().parse::<u16>().unwrap_or(1);
            let attacker_rage_gain = cols[24].trim().parse::<i32>().unwrap_or(25);
            let defender_rage_gain = cols[27].trim().parse::<i32>().unwrap_or(25);
            let phys_dmg = cols[38].trim().parse::<u32>().unwrap_or(0);
            let kill_dmg = cols[41].trim().parse::<u32>().unwrap_or(0);
            let mag_dmg = cols[44].trim().parse::<u32>().unwrap_or(0);
            let damage_rate_bp = if phys_dmg > 0 {
                phys_dmg
            } else if kill_dmg > 0 {
                kill_dmg
            } else if mag_dmg > 0 {
                mag_dmg
            } else {
                10000
            };
            self.insert_skill(RawSkill {
                id,
                position_type,
                effect_type,
                attack_number_type,
                range_id,
                rage_cost,
                attacker_rage_gain,
                defender_rage_gain,
                damage_rate_bp,
            });
            count += 1;
        }
        count
    }

    pub fn insert_skill(&mut self, skill: RawSkill) {
        let idx = skill.id as usize;
        if idx >= self.skills.len() {
            self.skills.resize(idx + 1, None);
        }
        self.skills[idx] = Some(skill);
    }

    pub fn insert_buffer(&mut self, buffer: RawBuffer) {
        let idx = buffer.id as usize;
        if idx >= self.buffers.len() {
            self.buffers.resize(idx + 1, None);
        }
        self.buffers[idx] = Some(buffer);
    }

    pub fn insert_target(&mut self, target: RawTarget) {
        let idx = target.id as usize;
        if idx >= self.targets.len() {
            self.targets.resize(idx + 1, None);
        }
        self.targets[idx] = Some(target);
    }

    /// `O(1)` slice index lookup for `CRawSkill` (`0` hashing or heap allocation).
    #[inline]
    pub fn get_skill(&self, id: u32) -> Option<&RawSkill> {
        self.skills.get(id as usize).and_then(|s| s.as_ref())
    }

    /// `O(1)` slice index lookup for `CRawBuffer`.
    #[inline]
    pub fn get_buffer(&self, id: u32) -> Option<&RawBuffer> {
        self.buffers.get(id as usize).and_then(|b| b.as_ref())
    }

    /// `O(1)` slice index lookup for `CRawTarget`.
    #[inline]
    pub fn get_target(&self, id: u16) -> Option<&RawTarget> {
        self.targets.get(id as usize).and_then(|t| t.as_ref())
    }
}

/// Quote-aware CSV line parser matching `CCsvReader::parse<CSkillParser>`
/// (`legacy-ref/battle/bin/battle:0x434a3c`, REA `ev_7b0bbadc8154acb456fc95d3fcd82fe766753da2cb8eb339f7ff0caaeba74688`).
pub fn parse_csv_line_quoted(line: &str) -> Vec<String> {
    let mut cols = Vec::with_capacity(72);
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    cur.push('"');
                    let _ = chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                cols.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    cols.push(cur);
    cols
}

/// Unserialized PHP value from `legacy-ref/rpcfw/data/btstore/*` (`SimpleBtstore.php:103-148`).
#[derive(Debug, Clone, PartialEq)]
pub enum PhpValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<u8>),
    Array(Vec<(PhpValue, PhpValue)>),
}

impl PhpValue {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            Self::Bool(b) => Some(i64::from(*b)),
            Self::Str(bytes) => std::str::from_utf8(bytes).ok()?.trim().parse::<i64>().ok(),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(bytes) => std::str::from_utf8(bytes).ok(),
            _ => None,
        }
    }

    pub fn get_int_key(&self, key: i64) -> Option<&PhpValue> {
        match self {
            Self::Array(entries) => entries.iter().find_map(|(k, v)| {
                if k.as_i64() == Some(key) {
                    Some(v)
                } else {
                    None
                }
            }),
            _ => None,
        }
    }

    pub fn get_str_key(&self, key: &str) -> Option<&PhpValue> {
        match self {
            Self::Array(entries) => entries.iter().find_map(|(k, v)| {
                if k.as_str() == Some(key) {
                    Some(v)
                } else {
                    None
                }
            }),
            _ => None,
        }
    }

    pub fn entries(&self) -> Option<&[(PhpValue, PhpValue)]> {
        match self {
            Self::Array(entries) => Some(entries),
            _ => None,
        }
    }
}

/// Parse PHP `serialize()` format (`a:N:{...}`, `s:N:"...";`, `i:N;`, `d:N;`, `b:N;`, `N;`)
/// used by all 184 files in `legacy-ref/rpcfw/data/btstore/`.
pub fn parse_php_serialized(bytes: &[u8]) -> Option<PhpValue> {
    let mut pos = 0;
    parse_php_value(bytes, &mut pos)
}

/// Load and unserialize a static table from `legacy-ref/rpcfw/data/btstore/<name>`.
pub fn load_btstore_table(name: &str) -> Option<PhpValue> {
    let path = Path::new("legacy-ref/rpcfw/data/btstore").join(name);
    let bytes = std::fs::read(path).ok()?;
    parse_php_serialized(&bytes)
}

fn parse_php_value(bytes: &[u8], pos: &mut usize) -> Option<PhpValue> {
    if *pos >= bytes.len() {
        return None;
    }
    match bytes[*pos] {
        b'N' => {
            if bytes.get(*pos + 1) != Some(&b';') {
                return None;
            }
            *pos += 2;
            Some(PhpValue::Null)
        }
        b'b' => {
            if bytes.get(*pos + 1) != Some(&b':') {
                return None;
            }
            *pos += 2;
            let semi = find_byte(bytes, *pos, b';')?;
            let val = std::str::from_utf8(&bytes[*pos..semi]).ok()?.trim() != "0";
            *pos = semi + 1;
            Some(PhpValue::Bool(val))
        }
        b'i' => {
            if bytes.get(*pos + 1) != Some(&b':') {
                return None;
            }
            *pos += 2;
            let semi = find_byte(bytes, *pos, b';')?;
            let val = std::str::from_utf8(&bytes[*pos..semi])
                .ok()?
                .trim()
                .parse::<i64>()
                .ok()?;
            *pos = semi + 1;
            Some(PhpValue::Int(val))
        }
        b'd' => {
            if bytes.get(*pos + 1) != Some(&b':') {
                return None;
            }
            *pos += 2;
            let semi = find_byte(bytes, *pos, b';')?;
            let val = std::str::from_utf8(&bytes[*pos..semi])
                .ok()?
                .trim()
                .parse::<f64>()
                .ok()?;
            *pos = semi + 1;
            Some(PhpValue::Float(val))
        }
        b's' => {
            if bytes.get(*pos + 1) != Some(&b':') {
                return None;
            }
            *pos += 2;
            let colon = find_byte(bytes, *pos, b':')?;
            let byte_len = std::str::from_utf8(&bytes[*pos..colon])
                .ok()?
                .trim()
                .parse::<usize>()
                .ok()?;
            if bytes.get(colon + 1) != Some(&b'"') {
                return None;
            }
            let start = colon + 2;
            let end = start.checked_add(byte_len)?;
            if bytes.get(end) != Some(&b'"') || bytes.get(end + 1) != Some(&b';') {
                return None;
            }
            let s = bytes[start..end].to_vec();
            *pos = end + 2;
            Some(PhpValue::Str(s))
        }
        b'a' => {
            if bytes.get(*pos + 1) != Some(&b':') {
                return None;
            }
            *pos += 2;
            let colon = find_byte(bytes, *pos, b':')?;
            let count = std::str::from_utf8(&bytes[*pos..colon])
                .ok()?
                .trim()
                .parse::<usize>()
                .ok()?;
            if bytes.get(colon + 1) != Some(&b'{') {
                return None;
            }
            *pos = colon + 2;
            let mut entries = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                let k = parse_php_value(bytes, pos)?;
                let v = parse_php_value(bytes, pos)?;
                entries.push((k, v));
            }
            if bytes.get(*pos) != Some(&b'}') {
                return None;
            }
            *pos += 1;
            Some(PhpValue::Array(entries))
        }
        _ => None,
    }
}

fn find_byte(bytes: &[u8], start: usize, needle: u8) -> Option<usize> {
    bytes[start..]
        .iter()
        .position(|&b| b == needle)
        .map(|i| start + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_o1_static_btstore_lookup_matches_battle_csv() {
        let mut store = StaticBtstore::new_baseline();
        let s1 = store.get_skill(1).expect("skill 1 missing");
        assert_eq!(s1.attacker_rage_gain, 25);
        assert_eq!(s1.defender_rage_gain, 25);
        assert_eq!(s1.damage_rate_bp, 10000);

        let b1 = store.get_buffer(1).expect("buffer 1 missing");
        assert_eq!(b1.effect_type, 9);
        assert_eq!(b1.effect_value, 1000);

        let csv_path = Path::new("legacy-ref/battle/data/skill.csv");
        if csv_path.exists() {
            let loaded = store.load_skills_csv(csv_path);
            assert!(loaded > 1000);
            // `CSkillParser::onColumn` (`legacy-ref/battle/bin/battle:0x433504`, jump table `0x4edf58`,
            // REA `ev_7b0bbadc8154acb456fc95d3fcd82fe766753da2cb8eb339f7ff0caaeba74688`):
            // Col 38 (0-based quote-aware) is `mPhysicalDamageRatio` (`13000` for skill `10001`),
            // Col 41 is `mKillDamageRatio` (`21875` for skill `10002`).
            let s10001 = store.get_skill(10001).expect("skill 10001 missing");
            assert_eq!(s10001.damage_rate_bp, 13000);
            let s10002 = store.get_skill(10002).expect("skill 10002 missing");
            assert_eq!(s10002.damage_rate_bp, 21875);
        }

        if Path::new("legacy-ref/rpcfw/data/btstore/FESTIVALMALL").exists() {
            let fmall = load_btstore_table("FESTIVALMALL").expect("FESTIVALMALL parse failed");
            let items = fmall
                .get_int_key(1)
                .and_then(|v| v.get_str_key("festival_exchangeitems"))
                .expect("missing festival_exchangeitems");
            assert_eq!(items.get_int_key(70751).and_then(|v| v.as_i64()), Some(8888));
            assert!(items.entries().map_or(0, |e| e.len()) >= 150);

            let g_reward = load_btstore_table("GROW_REWARD").expect("GROW_REWARD parse failed");
            assert_eq!(g_reward.get_int_key(0).and_then(|v| v.as_i64()), Some(500));

            let active_p = load_btstore_table("ACTIVE_PRIZE").expect("ACTIVE_PRIZE parse failed");
            assert_eq!(
                active_p
                    .get_int_key(0)
                    .and_then(|v| v.get_str_key("prize_id"))
                    .and_then(|v| v.as_i64()),
                Some(1001)
            );
        }
    }
}
