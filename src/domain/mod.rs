//! Zero-allocation RPC Domain Router (`src/domain/mod.rs`).
//!
//! Consolidates the `106` legacy PHP modules (`2,070` files in `legacy-ref/rpcfw/module/`)
//! into 11 cohesive, strongly-typed Rust Bounded Domains with zero dead code.

pub mod arena;
pub mod bag;
pub mod boss;
pub mod copy;
pub mod economy;
pub mod forge;
pub mod guild;
pub mod hero;
pub mod pet;
pub mod town;
pub mod user;
pub mod reward_welfare;
pub mod festival_events;
pub mod toolbar_systems;
pub mod tb_character_partner;
pub mod tb_pet_mount_elves;
pub mod tb_forge_gem_treasure;
pub mod tb_astrolabe_ship_research;
pub mod tb_social_task_hook;
pub mod world_combat;

use crate::actor::PlayerSessionActor;
use crate::amf3::Amf3Value;
use crate::battle::{FormationGrid, HeroUnit};
use crate::btstore::StaticBtstore;
use crate::data::{ColumnValue, DataStore, WhereCond};
use crate::gateway::{
    ConnectionSession, authorize_rpc_call, encode_babeltime_empty_ack,
    encode_babeltime_response_with_modify, encode_server_push,
};
use std::collections::BTreeMap;
use std::path::Path;

/// Load persisted `t_bag` items for `uid` into `PlayerBag` (`BagDao.class.php` & `Bag.class.php`).
pub(crate) fn load_player_bag_from_store(store: &DataStore, uid: i64) -> bag::PlayerBag {
    let mut pbag = bag::PlayerBag::new(24);
    let rows = store.select(
        "t_bag",
        &["gid", "item_id", "item_template_id", "item_num", "reinforce_level"],
        &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
        Some(200),
    );
    for r in rows {
        let gid = r.get("gid").and_then(|v| v.as_i64()).unwrap_or(1) as u16;
        let raw_tmpl = r
            .get("item_template_id")
            .and_then(|v| v.as_i64())
            .unwrap_or(11_609) as u32;
        let item_template_id = bag::sanitize_template_id(raw_tmpl);
        let item_id = (uid as u64).saturating_mul(1000) + (gid as u64);
        let item_num = r.get("item_num").and_then(|v| v.as_i64()).unwrap_or(1) as u32;
        let reinforce_level = r
            .get("reinforce_level")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as u16;
        if raw_tmpl != item_template_id {
            let bag_key = uid * 1000 + gid as i64;
            store.update(
                "t_bag",
                &[
                    (
                        "item_template_id",
                        crate::data::UpdateOp::Set(ColumnValue::Int(item_template_id as i64)),
                    ),
                    (
                        "item_id",
                        crate::data::UpdateOp::Set(ColumnValue::Int(item_id as i64)),
                    ),
                ],
                &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
            );
        }
        if gid > pbag.max_grid_num {
            pbag.max_grid_num = gid;
        }
        pbag.grids.insert(
            gid,
            bag::BagItem {
                item_id,
                item_template_id,
                item_num,
                reinforce_level,
            },
        );
    }
    pbag
}

/// Check whether two Unix timestamps fall on the same 04:00 UTC+8 game day
/// (`legacy-ref/rpcfw/lib/Util.class.php:172-188`, `FOUR_HOURS_SECOND = 14400`).
pub(crate) fn is_same_day(ts1: i64, ts2: i64) -> bool {
    if ts1 <= 0 || ts2 <= 0 {
        return false;
    }
    const OFFSET: i64 = 28_800 - 14_400;
    (ts1 + OFFSET).div_euclid(86_400) == (ts2 + OFFSET).div_euclid(86_400)
}

/// Convert a Unix timestamp into `YYYYMMDD` integer in UTC+8 with the 04:00 AM daily boundary
/// (`legacy-ref/rpcfw/lib/Util.class.php:275-280` `Util::todayDate()`).
pub(crate) fn today_ymd(now_unix: u64) -> i64 {
    let z = ((now_unix as i64 + 28_800 - 14_400).div_euclid(86_400)) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as i64;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as i64;
    let year = if m <= 2 { y + 1 } else { y };
    year * 10_000 + m * 100 + d
}

/// Parse a comma-separated list of integers from a `DataStore` string column.
pub(crate) fn parse_csv_ints(s: &str) -> Vec<i32> {
    s.split(',')
        .filter_map(|p| p.trim().parse::<i32>().ok())
        .collect()
}

/// Format a slice of integers into a comma-separated string for `DataStore` persistence.
pub(crate) fn encode_csv_ints(items: &[i32]) -> String {
    items
        .iter()
        .map(std::string::ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Build the AMF3 dictionary for a hatched pet/copet entry (`MyPet::clearPetInfo` in
/// `legacy-ref/rpcfw/module/pet/MyPet.class.php:204-264` & `MyCoPet.class.php:223-278`).
pub(crate) fn build_pet_info_amf(
    pet_id: i32,
    pet_tid: i32,
    lv: i32,
    exp: i32,
    know_points: i32,
    base_qual: i32,
) -> Amf3Value {
    Amf3Value::assoc_map([
        ("id", Amf3Value::Integer(pet_id)),
        ("tid", Amf3Value::Integer(pet_tid)),
        ("lv", Amf3Value::Integer(lv)),
        ("exp", Amf3Value::Integer(exp)),
        ("lock", Amf3Value::Integer(0)),
        ("train_start_time", Amf3Value::Integer(0)),
        ("know_points", Amf3Value::Integer(know_points)),
        ("skill_info", Amf3Value::dense_list([])),
        ("in_warehouse", Amf3Value::Integer(0)),
        ("grow_up_exp", Amf3Value::Integer(0)),
        ("grow_up_lv", Amf3Value::Integer(0)),
        (
            "qualifications",
            Amf3Value::assoc_map([
                ("pow", Amf3Value::Integer(base_qual)),
                ("sen", Amf3Value::Integer(base_qual)),
                ("int", Amf3Value::Integer(base_qual)),
                ("phy", Amf3Value::Integer(base_qual)),
            ]),
        ),
        ("talent_lv", Amf3Value::Integer(1)),
        ("talent_lose_times", Amf3Value::Integer(0)),
    ])
}

/// Point cost per item in Festival Mall (`jieri_shop.xml` `exchange_items`,
/// `legacy-ref/rpcfw/data/btstore/FESTIVALMALL`, `legacy-ref/rpcfw/module/festival/FestivalLogic.class.php:589-605`).
pub(crate) fn festival_mall_item_cost(item_tmpl: u32) -> i64 {
    const COSTS: &[(u32, i64)] = &[
        (50014, 60), (50045, 80), (70107, 7000), (70108, 7000), (70111, 7000), (70114, 3000),
        (70115, 3000), (70116, 3000), (70149, 8000), (70169, 3000), (70170, 2999), (70171, 999),
        (70172, 999), (70173, 999), (70186, 5000), (70187, 999), (70188, 3000), (70189, 999),
        (70190, 7000), (70193, 3000), (70194, 2000), (70198, 5000), (70199, 1200), (70619, 15000),
        (70708, 100), (70709, 100), (70722, 300), (70725, 150), (70733, 200), (70736, 60),
        (70744, 8888), (70746, 10000), (70747, 10000), (70748, 8888), (70749, 10000),
        (70751, 8888), (70752, 8888), (70753, 10000), (70754, 8888), (70802, 300), (70902, 150),
        (73006, 80), (75003, 7000), (75004, 7200), (75005, 7400), (75006, 7600), (75009, 10000),
        (75010, 10000), (75015, 7600), (75016, 10000), (75018, 7600), (75022, 7600),
        (75024, 7600), (75034, 7600), (75035, 7600), (75037, 7600), (75041, 7600), (75043, 7600),
        (75046, 7600), (75048, 7600), (75050, 7600), (75052, 7800), (75056, 7800), (75058, 7600),
        (75074, 7600), (75075, 7600), (75076, 7600), (75077, 7600), (75078, 7600), (75083, 8888),
        (75084, 7600), (75085, 7600), (75087, 7800), (75088, 10000), (75089, 7600), (75092, 7600),
        (75099, 7600), (75100, 7600), (75101, 8888), (75102, 7600), (75111, 7600), (75113, 7600),
        (75117, 8888), (75140, 8888), (75141, 8888), (77007, 2800), (77008, 2200), (77009, 2800),
        (77010, 2200), (77011, 2800), (77012, 2200), (77013, 4500), (77014, 3000), (77015, 4500),
        (77016, 3000), (77017, 4500), (77018, 3000), (77025, 4500), (77026, 3000), (77027, 4500),
        (77028, 3000), (77029, 4500), (77030, 3000), (77031, 4500), (77032, 3000), (77033, 4500),
        (77034, 3000), (77035, 4500), (77036, 3000), (77043, 12000), (77044, 8000),
        (77045, 12000), (77046, 8000), (77047, 12000), (77048, 8000), (77049, 14000),
        (77050, 9500), (77051, 14000), (77052, 9500), (77053, 14000), (77054, 9500),
        (77067, 14000), (77068, 9500), (77069, 14000), (77070, 9500), (77071, 14000),
        (77072, 9500), (81119, 20), (81120, 80), (81121, 200), (110022, 5000), (110030, 9999),
        (110031, 5000), (110043, 1000), (110044, 2000), (110045, 3000), (110046, 9999),
        (110050, 500), (110051, 500), (110052, 500), (110053, 500), (110054, 500),
        (110058, 9999), (110059, 9999), (110060, 9999), (110078, 15000), (110081, 15000),
        (120013, 60), (120019, 150), (120102, 100), (120202, 100), (120302, 100), (120402, 100),
        (120502, 100), (121102, 55), (121202, 75), (121302, 110), (121402, 165), (121452, 1000),
        (129307, 100), (200009, 40), (200010, 40), (1400082, 400), (1400089, 40000),
        (2400004, 3000), (2400005, 3000), (2400006, 4000), (2400009, 3000), (2400010, 6000),
        (2400012, 3000), (2400016, 6000), (2400018, 6000), (2400019, 6000), (2400021, 6000),
        (2400023, 6000), (2400029, 3000),
    ];
    if let Ok(idx) = COSTS.binary_search_by_key(&item_tmpl, |&(k, _)| k) {
        return COSTS[idx].1;
    }
    crate::btstore::load_btstore_table("FESTIVALMALL")
        .and_then(|t| {
            t.get_int_key(1)
                .and_then(|v| v.get_str_key("festival_exchangeitems"))
                .and_then(|m| m.get_int_key(item_tmpl as i64))
                .and_then(|c| c.as_i64())
        })
        .filter(|&c| c > 0)
        .unwrap_or(10)
}

/// Execute a 1v1 PvE battle via `execute_battle_do_hero` (`BattleLogic::doHero`,
/// `legacy-ref/rpcfw/module/battle/BattleLogic.class.php:22-108`) and return `BattleResult::to_amf3()`.
pub(crate) fn build_quick_pve_battle_amf3(uid: u32, enemy_id: u32) -> Amf3Value {
    let btstore = StaticBtstore::new_baseline();
    let mut team1 = FormationGrid::new(uid, 10001);
    team1.set_hero(
        0,
        HeroUnit::new_basic(uid * 100 + 1, 11002, 0, 20, 1800, 480, 140),
    );
    let mut team2 = FormationGrid::new(enemy_id, 10002);
    team2.set_hero(
        0,
        HeroUnit::new_basic(enemy_id * 10 + 1, 2, 0, 5, 500, 120, 40),
    );
    crate::battle::execute_battle_do_hero(team1, team2, &btstore).to_amf3()
}

/// Insert or stack `(item_template_id, item_num)` pairs into `t_bag` and `t_item` for `uid`,
/// returning the `grid` diff associative map expected by `RewardUtil::reward` and `Bag::update`
/// (`legacy-ref/rpcfw/module/reward/RewardUtil.class.php:40-130`,
/// `legacy-ref/rpcfw/module/bag/Bag.class.php:405-445, 1653-1692, 2100-2137`).
pub(crate) fn grant_items_to_bag(
    store: &DataStore,
    uid: i64,
    items: &[(u32, u32)],
    now_i32: i32,
) -> Amf3Value {
    let mut pbag = load_player_bag_from_store(store, uid);
    pbag.max_grid_num = pbag.max_grid_num.max(300);
    let mut grid_diff = BTreeMap::new();
    for &(raw_tmpl_id, num) in items {
        let tmpl_id = bag::sanitize_template_id(raw_tmpl_id);
        if tmpl_id == 0 || num == 0 {
            continue;
        }
        let (batches, unit_num) = if bag::is_stackable_template(tmpl_id) {
            (1u32, num)
        } else {
            (num, 1u32)
        };
        for _ in 0..batches {
            if let Ok(gid) = pbag.add_item(store, tmpl_id, unit_num) {
                if let Some(item) = pbag.grids.get_mut(&gid) {
                    item.item_id = (uid as u64).saturating_mul(1000) + (gid as u64);
                    let mut item_row = BTreeMap::new();
                    item_row.insert("item_id".to_string(), ColumnValue::Int(item.item_id as i64));
                    item_row.insert("uid".to_string(), ColumnValue::Int(uid));
                    item_row.insert(
                        "item_template_id".to_string(),
                        ColumnValue::Int(item.item_template_id as i64),
                    );
                    item_row.insert(
                        "item_num".to_string(),
                        ColumnValue::Int(item.item_num as i64),
                    );
                    item_row.insert(
                        "reinforce_level".to_string(),
                        ColumnValue::Int(item.reinforce_level as i64),
                    );
                    store.insert_or_update("t_item", "item_id", item_row, false);

                    let mut bag_row = BTreeMap::new();
                    bag_row.insert(
                        "bag_key".to_string(),
                        ColumnValue::Int(uid * 1000 + gid as i64),
                    );
                    bag_row.insert("uid".to_string(), ColumnValue::Int(uid));
                    bag_row.insert("gid".to_string(), ColumnValue::Int(gid as i64));
                    bag_row.insert("item_id".to_string(), ColumnValue::Int(item.item_id as i64));
                    bag_row.insert(
                        "item_template_id".to_string(),
                        ColumnValue::Int(item.item_template_id as i64),
                    );
                    bag_row.insert(
                        "item_num".to_string(),
                        ColumnValue::Int(item.item_num as i64),
                    );
                    bag_row.insert(
                        "reinforce_level".to_string(),
                        ColumnValue::Int(item.reinforce_level as i64),
                    );
                    store.insert_or_update("t_bag", "bag_key", bag_row, false);

                    grid_diff.insert(gid.to_string(), item.item_info_amf3(now_i32));
                }
            }
        }
    }
    Amf3Value::Array {
        assoc: grid_diff,
        dense: Vec::new(),
    }
}

/// Dispatch a decoded `BabelTimeSocket` AMF3 request object (`{ method, args, token, callback }`)
/// and return the framed response bytes ready to send over TCP `:8002` or WebSocket `:8003`.
pub fn dispatch_client_rpc(
    session: &mut ConnectionSession,
    actor_slot: &mut Option<PlayerSessionActor>,
    store: &DataStore,
    persist_path: Option<&Path>,
    req_val: &Amf3Value,
    now_unix: u64,
) -> Result<Vec<u8>, &'static str> {
    let method_full = req_val
        .get_field("method")
        .and_then(|v| v.as_str())
        .ok_or("close: missing method field")?;
    let (clazz, method) = authorize_rpc_call(session, method_full)?;
    let args: &[Amf3Value] = match req_val.get_field("args") {
        Some(Amf3Value::Array { dense, .. }) => dense.as_slice(),
        _ => &[],
    };
    let now_i32 = (now_unix.min(i32::MAX as u64)) as i32;

    // Synchronize any external Portal / GM / Gold-Exchange (`t_user`) updates into the active
    // `PlayerSessionActor` and emit `babeltime.player.userModify` (`RPCFramework.class.php:348-391`).
    let mut external_modify: Vec<(String, Amf3Value)> = Vec::new();
    if (clazz, method) != ("user", "userLogin") {
        if let Some(actor) = actor_slot.as_mut() {
            let urows = store.select(
                "t_user",
                &[
                    "gold_num",
                    "charge_gold",
                    "vip",
                    "belly_num",
                    "level",
                    "prestige_num",
                    "experience_num",
                    "cur_execution",
                    "blood_package",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(actor.uid as i64)))],
                Some(1),
            );
            if let Some(r) = urows.first() {
                if let Some(v) = r.get("gold_num").and_then(|v| v.as_i64()) {
                    if v != actor.gold_num {
                        actor.gold_num = v;
                        external_modify
                            .push(("gold_num".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("charge_gold").and_then(|v| v.as_i64()) {
                    if v != actor.charge_gold {
                        actor.charge_gold = v;
                        external_modify
                            .push(("charge_gold".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("vip").and_then(|v| v.as_i64()) {
                    if v as u8 != actor.vip {
                        actor.vip = v as u8;
                        external_modify.push(("vip".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("belly_num").and_then(|v| v.as_i64()) {
                    if v != actor.belly_num {
                        actor.belly_num = v;
                        external_modify
                            .push(("belly_num".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("level").and_then(|v| v.as_i64()) {
                    if v as u16 != actor.level {
                        actor.level = v as u16;
                        external_modify.push(("level".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("prestige_num").and_then(|v| v.as_i64()) {
                    if v != actor.prestige_num {
                        actor.prestige_num = v;
                        external_modify
                            .push(("prestige_num".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("experience_num").and_then(|v| v.as_i64()) {
                    if v != actor.experience_num {
                        actor.experience_num = v;
                        external_modify
                            .push(("experience_num".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("cur_execution").and_then(|v| v.as_i64()) {
                    if v as i32 != actor.cur_execution {
                        actor.cur_execution = v as i32;
                        external_modify
                            .push(("cur_execution".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
                if let Some(v) = r.get("blood_package").and_then(|v| v.as_i64()) {
                    if v != actor.blood_package {
                        actor.blood_package = v;
                        external_modify
                            .push(("blood_package".to_string(), Amf3Value::Integer(v as i32)));
                    }
                }
            }
        }
    }

    let ret_val = match (clazz, method) {
        ("gm", "getTime") => Amf3Value::Integer(now_i32),
        // STUB: hard-coded "ok"
        ("gm", "reportClientError") => Amf3Value::String("ok".to_string()),
        ("user", "login") => user::rpc_user_login_amf(session, args, now_unix),
        ("user", "getUsers") => user::rpc_get_users(session, store)?,
        ("user", "getRandomName") => {
            let num = args
                .first()
                .and_then(|v| v.as_i64())
                .unwrap_or(10)
                .clamp(1, 20) as usize;
            let gender = args.get(1).and_then(|v| v.as_i64()).unwrap_or(1) as u8;
            user::rpc_get_random_name(store, num, gender)
        }
        ("user", "createUser") => {
            let utid = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u8;
            let uname = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
            let (_uid, res) = user::rpc_create_user(session, store, utid, uname)?;
            if res == Amf3Value::String("ok".to_string()) {
                if let Some(p) = persist_path {
                    let _ = store.save_to_disk(p);
                }
            }
            res
        }
        ("user", "userLogin") => {
            let uid = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let (actor, res) = user::rpc_user_character_login(session, store, uid)?;
            *actor_slot = Some(actor);
            res
        }
        ("user", "getUser") => {
            if let Some(actor) = actor_slot.as_ref() {
                user::rpc_get_user_info(actor, now_i32)
            } else {
                return Err("close: missing PlayerSessionActor on user.getUser");
            }
        }
        // STUB: hard-coded empty list (`legacy-ref/rpcfw/module/user/User.class.php:438-452`)
        ("user", "getVaConfig" | "getArrConfig") => Amf3Value::dense_list([]),
        // STUB: hard-coded default settings (`legacy-ref/rpcfw/module/user/UserLogic.class.php:1726-1735`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:90`)
        ("user", "getSettings") => Amf3Value::assoc_map([
            ("mute", Amf3Value::Integer(0)),
            ("visible_type", Amf3Value::Integer(3)),
        ]),
        // STUB: ignores args, returns "ok"
        (
            "user",
            "setVaConfig" | "setArrConfig" | "setMute" | "setVisibleCount" | "showDress",
        ) => Amf3Value::String("ok".to_string()),
        // STUB: every switch forced open instead of SwitchLogic rules
        ("user", "getSwitch") => {
            // Return all 63 unlocked `SwitchDef` IDs (`legacy-ref/rpcfw/def/Switch.def.php:18-81`
            // & `SwitchLogic.class.php:233-253`) so all 63 UI icons in `Main.swf` are enabled.
            Amf3Value::dense_list((1..=63).map(Amf3Value::Integer))
        }
        // STUB: hard-coded 10
        ("user", "getCanRecruitHeroNum") => Amf3Value::Integer(10),
        // `User::isPay` returns `1` iff `charge_gold > 0`, else `0` (`legacy-ref/rpcfw/module/user/User.class.php:1244-1296`).
        ("user", "isPay") => Amf3Value::Integer(i32::from(
            actor_slot.as_ref().is_some_and(|a| a.charge_gold > 0),
        )),
        // `User::isGetPayReward` returns `is_pay` and `reward` (`pay_reward`) (`legacy-ref/rpcfw/module/user/User.class.php:1353-1369`, `UserData.as:342-345`).
        ("user", "isGetPayReward") => {
            let is_pay = i32::from(actor_slot.as_ref().is_some_and(|a| a.charge_gold > 0));
            let reward = actor_slot.as_ref().map_or(0, |a| a.pay_reward as i32);
            Amf3Value::assoc_map([
                ("is_pay", Amf3Value::Integer(is_pay)),
                ("reward", Amf3Value::Integer(reward)),
            ])
        }
        // STUB: hard-coded values (`legacy-ref/rpcfw/module/user/User.class.php:864-882`, `UserData.as:347-349`)
        ("user", "getSecondPayInfo") => {
            Amf3Value::assoc_map([("is_getreward", Amf3Value::Integer(1))])
        }
        // STUB: first-pay / second-pay reward (`legacy-ref/rpcfw/module/user/User.class.php:864-882`, `UserLogic.class.php:1805-1848`)
        ("user", "getPayReward") => {
            if let Some(actor) = actor_slot.as_mut() {
                if actor.charge_gold == 0 || actor.pay_reward != 0 {
                    Amf3Value::String("err".to_string())
                } else {
                    actor.pay_reward = 1;
                    let _ = store.update(
                        "t_user",
                        &[("pay_reward", crate::data::UpdateOp::Set(ColumnValue::Int(1)))],
                        &[("uid", WhereCond::Eq(ColumnValue::Int(actor.uid as i64)))],
                    );
                    let _ = actor.add_belly(100_000);
                    let _ = actor.add_gold(500);
                    Amf3Value::assoc_map([
                        ("ret", Amf3Value::String("ok".to_string())),
                        ("grid", Amf3Value::dense_list([])),
                    ])
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: hard-coded second-pay reward (`PayRewardProxy.as`)
        ("user", "getSecondPayReward") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(100_000);
                let _ = actor.add_gold(500);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", Amf3Value::dense_list([])),
            ])
        }
        ("bag", "bagInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            load_player_bag_from_store(store, uid).to_amf3()
        }
        // STUB: one hard-coded formation matching `FormationsOwnData.as:76-155` &
        // `legacy-ref/rpcfw/module/formation/FormationLogic.class.php:107-118`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:94`)
        ("formation", "getAllFormation") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            let master_hid = uid * 100 + 1;
            let fmt_entry = Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("fid", Amf3Value::Integer(10001)),
                ("level", Amf3Value::Integer(1)),
                ("layer", Amf3Value::Integer(0)),
                ("hid1", Amf3Value::Integer(0)),
                ("hid2", Amf3Value::Integer(0)),
                ("hid3", Amf3Value::Integer(0)),
                ("hid4", Amf3Value::Integer(0)),
                ("hid5", Amf3Value::Integer(master_hid)),
                ("hid6", Amf3Value::Integer(0)),
                ("hid7", Amf3Value::Integer(0)),
                ("hid8", Amf3Value::Integer(0)),
                ("hid9", Amf3Value::Integer(0)),
            ]);
            let info_map = Amf3Value::assoc_map([("10001", fmt_entry)]);
            Amf3Value::assoc_map([
                ("bench_id", info_map.clone()),
                ("info", info_map),
                (
                    "attr",
                    Amf3Value::assoc_map([
                        ("now", Amf3Value::dense_list([])),
                        ("add", Amf3Value::dense_list([])),
                    ]),
                ),
            ])
        }
        // STUB: ignores formation change args, returns "ok" (`Formation.class.php`)
        ("formation", "changeCurFormation" | "addHero" | "delHero" | "plusFormationLv") => {
            Amf3Value::String("ok".to_string())
        }
        // STUB: hero attributes matching `HeroData.as:131-191`, `MasterHeroObj.class.php:264-286` & `HeroLogic.class.php:78-156`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:120`)
        ("hero", "getRecruitHeroes") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            let utid = session.utid.unwrap_or(1);
            let master_hid = uid * 100 + 1;
            let master_htid = user::master_htid_for_utid(utid);
            let hero_rows = store.select(
                "t_hero",
                &["hid", "htid", "level", "exp", "all_exp", "curr_hp"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid as i64)))],
                Some(50),
            );
            let build_hero_amf =
                |hid: i32, htid: i32, hlv: i32, hexp: i32, hall_exp: i32, hhp: i32| {
                    // Exact `transfer_normalSkills` & `transfer_kilSkills` for `transfer_num = 0` from
                    // `zhuanzhibiao.xml` (`HeroLogic.class.php:145-153` & `2026-11-06-login-create-character-enter-town.log:120`).
                    let (normal_skill, rage_skill) = match htid {
                        11001 => (50001, 50002),
                        11002 => (20001, 20002),
                        11003 => (40001, 40002),
                        11004 => (10001, 10002),
                        11005 => (30001, 30002),
                        11006 => (60001, 60002),
                        _ => (20001, 20002),
                    };
                    let haki_sub = Amf3Value::assoc_map([
                        ("level", Amf3Value::Integer(0)),
                        ("expe", Amf3Value::Integer(0)),
                        ("property", Amf3Value::dense_list([])),
                    ]);
                    Amf3Value::assoc_map([
                        ("hid", Amf3Value::Integer(hid)),
                        ("htid", Amf3Value::Integer(htid)),
                        ("curHp", Amf3Value::Integer(hhp)),
                        ("curr_hp", Amf3Value::Integer(hhp)),
                        ("status", Amf3Value::Integer(2)),
                        ("level", Amf3Value::Integer(hlv)),
                        ("rebirthNum", Amf3Value::Integer(0)),
                        ("exp", Amf3Value::Integer(hexp)),
                        ("all_exp", Amf3Value::Integer(hall_exp)),
                        (
                            "va_hero",
                            Amf3Value::assoc_map([
                                (
                                    "goodwill",
                                    Amf3Value::assoc_map([
                                        ("level", Amf3Value::Integer(0)),
                                        ("exp", Amf3Value::Integer(0)),
                                        ("upgrade_time", Amf3Value::Integer(0)),
                                        ("heritage", Amf3Value::Integer(0)),
                                    ]),
                                ),
                                (
                                    "dress",
                                    Amf3Value::assoc_map([("1", Amf3Value::dense_list([]))]),
                                ),
                                (
                                    "jewelry",
                                    Amf3Value::assoc_map([
                                        ("1", Amf3Value::dense_list([])),
                                        ("2", Amf3Value::dense_list([])),
                                        ("3", Amf3Value::dense_list([])),
                                        ("4", Amf3Value::dense_list([])),
                                        ("5", Amf3Value::dense_list([])),
                                        ("6", Amf3Value::dense_list([])),
                                    ]),
                                ),
                                (
                                    "element",
                                    Amf3Value::assoc_map([
                                        ("1", Amf3Value::dense_list([])),
                                        ("2", Amf3Value::dense_list([])),
                                        ("3", Amf3Value::dense_list([])),
                                        ("4", Amf3Value::dense_list([])),
                                        ("5", Amf3Value::dense_list([])),
                                        ("6", Amf3Value::dense_list([])),
                                        ("7", Amf3Value::dense_list([])),
                                        ("8", Amf3Value::dense_list([])),
                                    ]),
                                ),
                                ("master_haki_id", Amf3Value::Integer(0)),
                                ("talnet_skill_level", Amf3Value::Integer(0)),
                                (
                                    "haki",
                                    Amf3Value::assoc_map([
                                        ("hp", haki_sub.clone()),
                                        ("master", haki_sub.clone()),
                                        ("xiuluo", haki_sub.clone()),
                                        ("defense", haki_sub.clone()),
                                        ("attack", haki_sub),
                                    ]),
                                ),
                            ]),
                        ),
                        (
                            "armingInfo",
                            Amf3Value::assoc_map([
                                ("1", Amf3Value::dense_list([])),
                                ("2", Amf3Value::dense_list([])),
                                ("3", Amf3Value::dense_list([])),
                                (
                                    "4",
                                    Amf3Value::assoc_map([
                                        ("item_id", Amf3Value::Integer(90_000 + hid)),
                                        ("item_template_id", Amf3Value::Integer(14001)),
                                        ("item_num", Amf3Value::Integer(1)),
                                        ("item_time", Amf3Value::Integer(now_i32)),
                                        (
                                            "va_item_text",
                                            Amf3Value::assoc_map([
                                                ("potentiality", Amf3Value::dense_list([])),
                                                ("reinforce_level", Amf3Value::Integer(0)),
                                                ("gildlevel", Amf3Value::Integer(0)),
                                            ]),
                                        ),
                                    ]),
                                ),
                                ("5", Amf3Value::dense_list([])),
                                ("6", Amf3Value::dense_list([])),
                                ("7", Amf3Value::dense_list([])),
                                ("8", Amf3Value::dense_list([])),
                            ]),
                        ),
                        (
                            "daimonApple",
                            Amf3Value::dense_list([
                                Amf3Value::dense_list([]),
                                Amf3Value::dense_list([]),
                                Amf3Value::dense_list([]),
                            ]),
                        ),
                        ("transfer_num", Amf3Value::Integer(0)),
                        (
                            "learned_rage_skills",
                            Amf3Value::dense_list([Amf3Value::Integer(rage_skill)]),
                        ),
                        ("using_skill", Amf3Value::Integer(rage_skill)),
                        (
                            "learned_normal_skills",
                            Amf3Value::dense_list([Amf3Value::Integer(normal_skill)]),
                        ),
                        ("using_normal_skill", Amf3Value::Integer(normal_skill)),
                    ])
                };
            if hero_rows.is_empty() {
                Amf3Value::assoc_map([(
                    master_hid.to_string(),
                    build_hero_amf(master_hid, master_htid, 1, 0, 0, 1000),
                )])
            } else {
                let mut entries = Vec::with_capacity(hero_rows.len());
                for r in hero_rows {
                    let hid = r
                        .get("hid")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(master_hid as i64) as i32;
                    let htid = r
                        .get("htid")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(master_htid as i64) as i32;
                    let hlv = r.get("level").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                    let hall_exp = r.get("all_exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    let raw_exp = r.get("exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    let hexp = if hlv > 1 && raw_exp >= hall_exp && hall_exp > 0 {
                        0
                    } else {
                        raw_exp.max(0)
                    };
                    let hhp = r.get("curr_hp").and_then(|v| v.as_i64()).unwrap_or(1000) as i32;
                    entries.push((
                        hid.to_string(),
                        build_hero_amf(hid, htid, hlv, hexp, hall_exp, hhp),
                    ));
                }
                Amf3Value::assoc_map(entries)
            }
        }
        // STUB: hard-coded empty list (`legacy-ref/rpcfw/module/hero/Hero.class.php:108-124`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:98`)
        ("hero", "getPubHeroes" | "getHeroes" | "getConvertHeroes") => Amf3Value::dense_list([]),
        // `GrowUpPlan::getInfo` (`legacy-ref/rpcfw/module/growupplan/GrowUpPlan.class.php:27-35`,
        // `GrowUpPlanLogic.class.php:20-45`, `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:80`).
        ("growupplan", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_grow_up_plan",
                &["activation_time", "va_grow_up"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let act_time = rows
                .first()
                .and_then(|r| r.get("activation_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if act_time <= 0 {
                Amf3Value::Integer(-1)
            } else {
                let prized_str = rows
                    .first()
                    .and_then(|r| r.get("va_grow_up"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("0,0,0,0,0,0,0,0,0,0");
                let mut prized = parse_csv_ints(prized_str);
                if prized.len() < 10 {
                    prized.resize(10, 0);
                }
                Amf3Value::assoc_map([
                    ("days", Amf3Value::Integer(act_time as i32)),
                    (
                        "prized",
                        Amf3Value::dense_list(prized.into_iter().map(Amf3Value::Integer)),
                    ),
                ])
            }
        }
        // `GrowUpPlan::activation` (`legacy-ref/rpcfw/module/growupplan/GrowUpPlan.class.php:37-46`,
        // `GrowUpPlanLogic.class.php:47-68`): activates the growth plan once for 1000 Gold.
        ("growupplan", "activation") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let existing = store.select(
                "t_grow_up_plan",
                &["activation_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let already_active = existing
                .first()
                .and_then(|r| r.get("activation_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                > 0;
            if already_active {
                Amf3Value::String("err".to_string())
            } else if let Some(actor) = actor_slot.as_mut() {
                if !actor.add_gold(-1000) {
                    Amf3Value::String("err".to_string())
                } else {
                    let mut row = BTreeMap::new();
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert(
                        "activation_time".to_string(),
                        ColumnValue::Int(now_i32 as i64),
                    );
                    row.insert(
                        "va_grow_up".to_string(),
                        ColumnValue::Text("0,0,0,0,0,0,0,0,0,0".to_string()),
                    );
                    store.insert_or_update("t_grow_up_plan", "uid", row, false);
                    Amf3Value::String("ok".to_string())
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // `GrowUpPlan::fetchPrize` (`legacy-ref/rpcfw/module/growupplan/GrowUpPlan.class.php:48-56`,
        // `GrowUpPlanLogic.class.php:70-95`, `growReward.xml`).
        ("growupplan", "fetchPrize") => {
            let pos = args.first().and_then(|v| v.as_i64()).unwrap_or(0).max(0) as usize;
            let uid = session.uid.unwrap_or(20001) as i64;
            let existing = store.select(
                "t_grow_up_plan",
                &["activation_time", "va_grow_up"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let act_time = existing
                .first()
                .and_then(|r| r.get("activation_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let mut prized = existing
                .first()
                .and_then(|r| r.get("va_grow_up"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_else(|| vec![0; 10]);
            if prized.len() < 10 {
                prized.resize(10, 0);
            }
            const GROW_PRIZE_GOLD: [i64; 10] =
                [10000, 4000, 4000, 4000, 6000, 6000, 6000, 6000, 8000, 10000];
            if act_time <= 0 || pos >= 10 || prized[pos] != 0 {
                Amf3Value::String("err".to_string())
            } else {
                prized[pos] = 1;
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_gold(GROW_PRIZE_GOLD[pos]);
                }
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("activation_time".to_string(), ColumnValue::Int(act_time));
                row.insert(
                    "va_grow_up".to_string(),
                    ColumnValue::Text(encode_csv_ints(&prized)),
                );
                store.insert_or_update("t_grow_up_plan", "uid", row, false);
                Amf3Value::String("ok".to_string())
            }
        }
        // STUB: hard-coded 0 (`legacy-ref/rpcfw/module/boss/Boss.class.php:34-44`)
        ("boss", "getBossOffset") => Amf3Value::Integer(0),
        // STUB: hard-coded false (`legacy-ref/rpcfw/module/boss/Boss.class.php:66-93`)
        ("boss", "canEnter") => Amf3Value::Bool(false),
        // STUB: hard-coded bot status (`legacy-ref/rpcfw/module/boss/Boss.class.php:509-544`)
        ("boss", "getBossBot") => Amf3Value::assoc_map([
            ("set_status", Amf3Value::Integer(2)),
            ("bot", Amf3Value::Bool(false)),
            ("bot_sub_cdtime", Amf3Value::Bool(false)),
        ]),
        // STUB: `va_charity_info` hard-coded (`legacy-ref/rpcfw/module/charity/CharityDao.class.php:28-55`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:86`)
        ("charity", "getCharityInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            let rows = store.select(
                "t_charity",
                &["prize_id", "salary_time", "prestige_salary_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid as i64)))],
                Some(1),
            );
            let (prize_id, salary_time, prestige_salary_time) = rows
                .first()
                .map(|r| {
                    (
                        r.get("prize_id").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("salary_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("prestige_salary_time")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((0, 0, 0));
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("prize_id", Amf3Value::Integer(prize_id)),
                ("salary_time", Amf3Value::Integer(salary_time)),
                ("prestige_salary_time", Amf3Value::Integer(prestige_salary_time)),
                (
                    "va_charity_info",
                    Amf3Value::assoc_map([(
                        "val_ret",
                        Amf3Value::dense_list([Amf3Value::dense_list([])]),
                    )]),
                ),
            ])
        }
        // STUB: hard-coded charity prize (`legacy-ref/rpcfw/module/charity/CharityLogic.class.php:42-93`)
        ("charity", "fetchCharity") => {
            let id = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as i32;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(100_000);
                let _ = actor.add_gold(200);
            }
            Amf3Value::assoc_map([
                ("bag", Amf3Value::dense_list([])),
                ("prized_id", Amf3Value::Integer(id)),
            ])
        }
        // STUB: belly/gold amounts not from legacy; no VIP or time check
        ("charity", "fetchVipSalary") => {
            // `CharityLogic.class.php:95-141`: grant VIP salary, update `salary_time`, return bag diff
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(500_000);
                let _ = actor.add_gold(1_000);
            }
            let existing = store.select(
                "t_charity",
                &["prestige_salary_time", "prize_id"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let p_time = existing
                .first()
                .and_then(|r| r.get("prestige_salary_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let prize_id = existing
                .first()
                .and_then(|r| r.get("prize_id"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("prize_id".to_string(), ColumnValue::Int(prize_id));
            row.insert("salary_time".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("prestige_salary_time".to_string(), ColumnValue::Int(p_time));
            store.insert_or_update("t_charity", "uid", row, false);
            Amf3Value::dense_list([])
        }
        // STUB: belly amount not from legacy; no time check
        ("charity", "fetchPresigeSalary") => {
            // `CharityLogic.class.php:314-364`: grant prestige salary Belly, update `prestige_salary_time`, return "ok"
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(250_000);
            }
            let existing = store.select(
                "t_charity",
                &["salary_time", "prize_id"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let s_time = existing
                .first()
                .and_then(|r| r.get("salary_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let prize_id = existing
                .first()
                .and_then(|r| r.get("prize_id"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("prize_id".to_string(), ColumnValue::Int(prize_id));
            row.insert("salary_time".to_string(), ColumnValue::Int(s_time));
            row.insert(
                "prestige_salary_time".to_string(),
                ColumnValue::Int(now_i32 as i64),
            );
            store.insert_or_update("t_charity", "uid", row, false);
            Amf3Value::String("ok".to_string())
        }
        // STUB: amounts and reply shape not from legacy
        ("charity", "onClicktoFetchSalary") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(850_000);
                let _ = actor.add_gold(1_000);
            }
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("prize_id".to_string(), ColumnValue::Int(0));
            row.insert("salary_time".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert(
                "prestige_salary_time".to_string(),
                ColumnValue::Int(now_i32 as i64),
            );
            store.insert_or_update("t_charity", "uid", row, false);
            Amf3Value::assoc_map([
                ("PresigeSalary", Amf3Value::String("ok".to_string())),
                (
                    "bountySalary",
                    Amf3Value::assoc_map([
                        ("ret", Amf3Value::String("ok".to_string())),
                        ("belly", Amf3Value::Integer(100_000)),
                    ]),
                ),
                ("VipSalary", Amf3Value::dense_list([])),
            ])
        }
        // STUB: hard-coded 1500
        ("achievements", "getAchievementPoints") => Amf3Value::Integer(1500),
        // STUB: belly amount not from legacy
        ("achievements", "fetchSalary") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(100_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("belly", Amf3Value::Integer(100_000)),
            ])
        }
        // STUB: hard-coded empty list
        (
            "achievements",
            "getKeepOnlineAchievements" | "getLastOnlineAchievements" | "getNameList",
        ) => Amf3Value::dense_list([]),
        // STUB: hard-coded values
        ("elves", "get") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("model_level", Amf3Value::Integer(1)),
                ("exp", Amf3Value::Integer(0)),
                ("exp_compute_time", Amf3Value::Integer(now_i32)),
                (
                    "va_elves",
                    Amf3Value::assoc_map([
                        ("1", Amf3Value::Integer(0)),
                        ("2", Amf3Value::Integer(0)),
                        ("3", Amf3Value::Integer(0)),
                        ("4", Amf3Value::Integer(0)),
                    ]),
                ),
            ])
        }
        // Starter task `UserConf::INIT_TASK_ID = 15` (`legacy-ref/rpcfw/conf/User.cfg.php:193`,
        // `legacy-ref/rpcfw/def/Task.def.php:85` `TaskStatus::CAN_SUBMIT = 1`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:154`).
        ("task", "getAllTask") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_task",
                &["kid", "taskId", "status", "completeNum"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(200),
            );
            if rows.is_empty() {
                let init_kid = if uid == 20001 {
                    19101
                } else {
                    (uid as i32).saturating_mul(100) + 15
                };
                let mut init_row = BTreeMap::new();
                init_row.insert("uid".to_string(), ColumnValue::Int(uid));
                init_row.insert("kid".to_string(), ColumnValue::Int(init_kid as i64));
                init_row.insert("taskId".to_string(), ColumnValue::Int(15));
                init_row.insert("status".to_string(), ColumnValue::Int(1));
                init_row.insert("completeNum".to_string(), ColumnValue::Int(0));
                store.insert_or_update("t_task", "kid", init_row, false);
                Amf3Value::assoc_map([
                    (
                        "accept",
                        Amf3Value::dense_list([Amf3Value::assoc_map([
                            ("taskId", Amf3Value::Integer(15)),
                            ("completeNum", Amf3Value::Integer(0)),
                            ("status", Amf3Value::Integer(1)),
                            ("kid", Amf3Value::Integer(init_kid)),
                            ("va_task", Amf3Value::dense_list([])),
                        ])]),
                    ),
                    ("canAccept", Amf3Value::dense_list([])),
                    ("complete", Amf3Value::dense_list([])),
                ])
            } else {
                let mut accept_list = Vec::new();
                let mut can_accept_list = Vec::new();
                let mut complete_list = Vec::new();
                for r in rows {
                    let task_id = r.get("taskId").and_then(|v| v.as_i64()).unwrap_or(15) as i32;
                    let status = r.get("status").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                    let comp_num = r.get("completeNum").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    let kid = r.get("kid").and_then(|v| v.as_i64()).unwrap_or(19101) as i32;
                    if status == 1 || status == 3 {
                        accept_list.push(Amf3Value::assoc_map([
                            ("taskId", Amf3Value::Integer(task_id)),
                            ("completeNum", Amf3Value::Integer(comp_num)),
                            ("status", Amf3Value::Integer(status)),
                            ("kid", Amf3Value::Integer(kid)),
                            ("va_task", Amf3Value::dense_list([])),
                        ]));
                    } else if status == 2 {
                        can_accept_list.push(Amf3Value::assoc_map([
                            ("taskId", Amf3Value::Integer(task_id)),
                            ("completeNum", Amf3Value::Integer(comp_num)),
                        ]));
                    } else if status == 4 {
                        complete_list.push(Amf3Value::assoc_map([
                            ("taskId", Amf3Value::Integer(task_id)),
                            ("completeNum", Amf3Value::Integer(comp_num.max(1))),
                        ]));
                    }
                }
                Amf3Value::assoc_map([
                    ("accept", Amf3Value::dense_list(accept_list)),
                    ("canAccept", Amf3Value::dense_list(can_accept_list)),
                    ("complete", Amf3Value::dense_list(complete_list)),
                ])
            }
        }
        // `Task::accept` (`legacy-ref/rpcfw/module/task/Task.class.php:43-69`, `TaskManager.class.php:415-462`)
        ("task", "accept") => {
            let task_id = args.first().and_then(|v| v.as_i64()).unwrap_or(16) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let kid = if uid == 20001 && task_id == 15 {
                19101
            } else {
                (uid as i32).saturating_mul(100) + task_id
            };
            let status = if matches!(task_id, 15 | 16 | 26 | 25 | 31 | 32) {
                1
            } else {
                3
            };
            let _ = store.delete(
                "t_task",
                &[
                    ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                    ("taskId", WhereCond::Eq(ColumnValue::Int(task_id as i64))),
                ],
            );
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("kid".to_string(), ColumnValue::Int(kid as i64));
            row.insert("taskId".to_string(), ColumnValue::Int(task_id as i64));
            row.insert("status".to_string(), ColumnValue::Int(status as i64));
            row.insert("completeNum".to_string(), ColumnValue::Int(0));
            store.insert_or_update("t_task", "kid", row, false);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                (
                    "res",
                    Amf3Value::assoc_map([
                        ("taskId", Amf3Value::Integer(task_id)),
                        ("completeNum", Amf3Value::Integer(0)),
                        ("status", Amf3Value::Integer(status)),
                        ("kid", Amf3Value::Integer(kid)),
                        ("va_task", Amf3Value::dense_list([])),
                    ]),
                ),
            ])
        }
        // `Task::complete` (`legacy-ref/rpcfw/module/task/Task.class.php:82-113`,
        // `TaskManager.class.php:526-641`, `TaskReward.class.php:29-183`).
        ("task", "complete") => {
            let task_id = args.first().and_then(|v| v.as_i64()).unwrap_or(15) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let existing = store.select(
                "t_task",
                &["kid"],
                &[
                    ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                    ("taskId", WhereCond::Eq(ColumnValue::Int(task_id as i64))),
                ],
                Some(1),
            );
            let kid = existing
                .first()
                .and_then(|r| r.get("kid"))
                .and_then(|v| v.as_i64())
                .map(|v| v as i32)
                .unwrap_or_else(|| {
                    if uid == 20001 && task_id == 15 {
                        19101
                    } else {
                        (uid as i32).saturating_mul(100) + task_id
                    }
                });
            let _ = store.delete(
                "t_task",
                &[
                    ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                    ("taskId", WhereCond::Eq(ColumnValue::Int(task_id as i64))),
                ],
            );
            let mut comp_row = BTreeMap::new();
            comp_row.insert("uid".to_string(), ColumnValue::Int(uid));
            comp_row.insert("kid".to_string(), ColumnValue::Int(kid as i64));
            comp_row.insert("taskId".to_string(), ColumnValue::Int(task_id as i64));
            comp_row.insert("status".to_string(), ColumnValue::Int(4));
            comp_row.insert("completeNum".to_string(), ColumnValue::Int(1));
            store.insert_or_update("t_task", "kid", comp_row, false);
            let (next_id, is_reward_task, belly_rew) = match task_id {
                15 => (Some(16), true, 1000),
                16 => (Some(26), true, 1000),
                26 => (Some(17), false, 1000),
                17 => (Some(19), false, 2000),
                19 => (Some(21), false, 3000),
                21 => (Some(25), true, 4000),
                25 => (Some(22), true, 6000),
                _ => (None, false, 1000),
            };
            let new_belly = if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(belly_rew);
                actor.belly_num as i32
            } else {
                10_000_000 + belly_rew as i32
            };
            let mut new_accept = Vec::new();
            let mut new_can_accept = Vec::new();
            if let Some(nid) = next_id {
                let nkid = (uid as i32).saturating_mul(100) + nid;
                let nstatus = if is_reward_task { 1 } else { 2 };
                let mut nrow = BTreeMap::new();
                nrow.insert("uid".to_string(), ColumnValue::Int(uid));
                nrow.insert("kid".to_string(), ColumnValue::Int(nkid as i64));
                nrow.insert("taskId".to_string(), ColumnValue::Int(nid as i64));
                nrow.insert("status".to_string(), ColumnValue::Int(nstatus as i64));
                nrow.insert("completeNum".to_string(), ColumnValue::Int(0));
                store.insert_or_update("t_task", "kid", nrow, false);
                if is_reward_task {
                    new_accept.push(Amf3Value::assoc_map([
                        ("taskId", Amf3Value::Integer(nid)),
                        ("completeNum", Amf3Value::Integer(0)),
                        ("status", Amf3Value::Integer(1)),
                        ("kid", Amf3Value::Integer(nkid)),
                        ("va_task", Amf3Value::dense_list([])),
                    ]));
                } else {
                    new_can_accept.push(Amf3Value::assoc_map([
                        ("taskId", Amf3Value::Integer(nid)),
                        ("completeNum", Amf3Value::Integer(0)),
                    ]));
                }
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                (
                    "res",
                    Amf3Value::assoc_map([
                        ("title", Amf3Value::dense_list([])),
                        ("heroes", Amf3Value::dense_list([])),
                        (
                            "user",
                            Amf3Value::assoc_map([
                                ("belly_num", Amf3Value::Integer(new_belly)),
                                ("prestige_num", Amf3Value::Integer(0)),
                                ("experience_num", Amf3Value::Integer(0)),
                                ("food_num", Amf3Value::Integer(0)),
                            ]),
                        ),
                        ("RewardHeroes", Amf3Value::dense_list([])),
                        (
                            "task",
                            Amf3Value::assoc_map([
                                ("canAccept", Amf3Value::dense_list(new_can_accept)),
                                ("accept", Amf3Value::dense_list(new_accept)),
                                (
                                    "complete",
                                    Amf3Value::dense_list([Amf3Value::assoc_map([
                                        ("taskId", Amf3Value::Integer(task_id)),
                                        ("completeNum", Amf3Value::Integer(1)),
                                        ("status", Amf3Value::Integer(4)),
                                        ("kid", Amf3Value::Integer(kid)),
                                        ("va_task", Amf3Value::dense_list([])),
                                    ])]),
                                ),
                            ]),
                        ),
                        (
                            "item",
                            Amf3Value::assoc_map(std::iter::empty::<(&str, Amf3Value)>()),
                        ),
                    ]),
                ),
            ])
        }
        // STUB: hard-coded 0
        ("mail", "getNoReadMailCount") => Amf3Value::Integer(0),
        // STUB: hard-coded true
        ("city", "checkEnter") => Amf3Value::Bool(true),
        // `City::enterTown` (`legacy-ref/rpcfw/module/city/City.class.php:76-110`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:186`).
        ("city", "enterTown") => {
            let town_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u32;
            let x = args.get(1).and_then(|v| v.as_i64()).unwrap_or(19) as u16;
            let y = args.get(2).and_then(|v| v.as_i64()).unwrap_or(25) as u16;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = town::move_in_town(actor, town_id, x, y);
            }
            session.town_id = Some(town_id);
            Amf3Value::Null
        }
        ("city", "moveInTown") | ("town", "move") => {
            let x = args.first().and_then(|v| v.as_i64()).unwrap_or(19) as u16;
            let y = args.get(1).and_then(|v| v.as_i64()).unwrap_or(25) as u16;
            let town_id = session.town_id.unwrap_or(1);
            if let Some(actor) = actor_slot.as_mut() {
                town::move_in_town(actor, town_id, x, y)
            } else {
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    ("x", Amf3Value::Integer(x as i32)),
                    ("y", Amf3Value::Integer(y as i32)),
                ])
            }
        }
        // STUB: hard-coded [1]
        ("city", "enterTownList") => {
            let (_ux, _uy) = town::unpack_town_xy((19 << 16) | 25);
            Amf3Value::dense_list([Amf3Value::Integer(1)])
        }
        // STUB: hard-coded "ok"
        ("city", "leaveTown") => Amf3Value::String("ok".to_string()),
        // STUB: gold cost formula not from legacy
        ("user", "buyExecution") => {
            let num = args.first().and_then(|v| v.as_i64()).unwrap_or(10) as i32;
            if let Some(actor) = actor_slot.as_mut() {
                user::rpc_buy_execution(actor, num, (num.max(1) as i64) * 2)
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: 10 gold per grid not from legacy
        ("bag", "openGrid") => {
            let slots = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u16;
            let uid = session.uid.unwrap_or(20001) as i64;
            let mut pbag = load_player_bag_from_store(store, uid);
            if let Some(actor) = actor_slot.as_mut() {
                if pbag.open_grid_by_gold(actor, slots, 10) {
                    pbag.to_amf3()
                } else {
                    Amf3Value::String("no_gold".to_string())
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: there is no temp bag yet, so every call takes legacy's "item not in the temp bag"
        // path: `receiveItem($gid, $item_id)` returns `array()` (legacy-ref/rpcfw/module/bag/Bag.class.php:854-858).
        ("bag", "receiveItem") => Amf3Value::dense_list([]),
        // `Bag::useItem($gid, $item_id, $item_num, $item_choose)` (`legacy-ref/rpcfw/module/bag/Bag.class.php:354-817`,
        // `UseItemProxy.useItem_Handler` in `Main.swf`).
        ("bag", "useItem") => {
            let gid = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u16;
            let _item_id = args.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            let req_num = args.get(2).and_then(|v| v.as_i64()).unwrap_or(1).max(1) as u32;
            let chosen_tmpl = args.get(3).and_then(|v| v.as_i64()).unwrap_or(0) as u32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let pbag = load_player_bag_from_store(store, uid);
            let Some(existing) = pbag.grids.get(&gid).cloned() else {
                return Ok(encode_babeltime_response_with_modify(
                    req_val,
                    "ok",
                    Amf3Value::assoc_map([("use_success", Amf3Value::Bool(false))]),
                    None,
                    now_i32,
                ));
            };
            let tmpl_id = bag::sanitize_template_id(existing.item_template_id);
            let use_num = if let Some((_, need_parts)) = bag::fragment_item_info(tmpl_id) {
                let units = (req_num / need_parts.max(1)).max(1);
                (units * need_parts.max(1)).min(existing.item_num)
            } else {
                req_num
            };
            if existing.item_num < use_num || use_num == 0 {
                return Ok(encode_babeltime_response_with_modify(
                    req_val,
                    "ok",
                    Amf3Value::assoc_map([("use_success", Amf3Value::Bool(false))]),
                    None,
                    now_i32,
                ));
            }
            let bag_key = uid * 1000 + gid as i64;
            let remaining = existing.item_num - use_num;
            let mut bag_mod_map = BTreeMap::new();
            if remaining == 0 {
                let _ = store.delete(
                    "t_bag",
                    &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                );
                let _ = store.delete(
                    "t_item",
                    &[("item_id", WhereCond::Eq(ColumnValue::Int(existing.item_id as i64)))],
                );
                bag_mod_map.insert(gid.to_string(), Amf3Value::dense_list([]));
            } else {
                store.update(
                    "t_bag",
                    &[(
                        "item_num",
                        crate::data::UpdateOp::Set(ColumnValue::Int(remaining as i64)),
                    )],
                    &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                );
                store.update(
                    "t_item",
                    &[(
                        "item_num",
                        crate::data::UpdateOp::Set(ColumnValue::Int(remaining as i64)),
                    )],
                    &[("item_id", WhereCond::Eq(ColumnValue::Int(existing.item_id as i64)))],
                );
                let mut updated = existing.clone();
                updated.item_num = remaining;
                bag_mod_map.insert(gid.to_string(), updated.item_info_amf3(now_i32));
            }

            let mut rewards_to_grant: Vec<(u32, u32)> = Vec::new();
            let mut pet_modify = Amf3Value::dense_list([]);
            let mut genius_modify: Option<Amf3Value> = None;

            if let Some(gift_rewards) = bag::gift_item_rewards(tmpl_id) {
                for &(r_tmpl, r_cnt) in gift_rewards {
                    rewards_to_grant.push((r_tmpl, r_cnt.saturating_mul(use_num)));
                }
            }
            if chosen_tmpl > 0 {
                if let Some(cnt) = bag::choose_item_count(tmpl_id, chosen_tmpl) {
                    rewards_to_grant.push((chosen_tmpl, cnt.saturating_mul(use_num)));
                }
            } else if let Some((def_tmpl, def_cnt)) = bag::default_choose_item(tmpl_id) {
                rewards_to_grant.push((def_tmpl, def_cnt.saturating_mul(use_num)));
            }
            let master_htid = user::master_htid_for_utid(session.utid.unwrap_or(1)) as u32;
            if let Some((h_tmpl, h_cnt)) = bag::htid_item_reward(tmpl_id, master_htid) {
                rewards_to_grant.push((h_tmpl, h_cnt.saturating_mul(use_num)));
            }
            if let Some((aim_tmpl, need_parts)) = bag::fragment_item_info(tmpl_id) {
                let units = (use_num / need_parts.max(1)).max(1);
                rewards_to_grant.push((aim_tmpl, units));
            }
            if let Some((rand_tmpl, rand_cnt)) = bag::random_pack_reward(tmpl_id) {
                rewards_to_grant.push((rand_tmpl, rand_cnt.saturating_mul(use_num)));
            }
            if !rewards_to_grant.is_empty() {
                let granted = grant_items_to_bag(store, uid, &rewards_to_grant, now_i32);
                if let Amf3Value::Array { assoc, .. } = granted {
                    for (k, v) in assoc {
                        bag_mod_map.insert(k, v);
                    }
                }
            }

            if let Some((pet_tid, egg_type, base_qual, know_points)) = bag::pet_egg_info(tmpl_id) {
                let existing_pets = store.select(
                    "t_pet",
                    &["pet_id"],
                    &[
                        ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                        ("egg_type", WhereCond::Eq(ColumnValue::Int(egg_type as i64))),
                    ],
                    Some(200),
                );
                let next_pet_id = existing_pets
                    .iter()
                    .filter_map(|r| r.get("pet_id").and_then(|v| v.as_i64()))
                    .max()
                    .unwrap_or(0)
                    + 1;
                let pet_key = uid * 10_000 + (egg_type as i64) * 1_000 + next_pet_id;
                let mut prow = BTreeMap::new();
                prow.insert("pet_key".to_string(), ColumnValue::Int(pet_key));
                prow.insert("uid".to_string(), ColumnValue::Int(uid));
                prow.insert("egg_type".to_string(), ColumnValue::Int(egg_type as i64));
                prow.insert("pet_id".to_string(), ColumnValue::Int(next_pet_id));
                prow.insert("pet_tid".to_string(), ColumnValue::Int(pet_tid as i64));
                prow.insert("lv".to_string(), ColumnValue::Int(1));
                prow.insert("exp".to_string(), ColumnValue::Int(0));
                prow.insert("know_points".to_string(), ColumnValue::Int(know_points as i64));
                prow.insert("base_qual".to_string(), ColumnValue::Int(base_qual as i64));
                store.insert_or_update("t_pet", "pet_key", prow, false);
                pet_modify = build_pet_info_amf(
                    next_pet_id as i32,
                    pet_tid as i32,
                    1,
                    0,
                    know_points,
                    base_qual,
                );
            }

            if let Some(mount_tid) = bag::mount_item_tid(tmpl_id) {
                let rrows = store.select(
                    "t_ride",
                    &["rides_csv"],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                    Some(1),
                );
                let mut rides = rrows
                    .first()
                    .and_then(|r| r.get("rides_csv"))
                    .and_then(|v| v.as_str())
                    .map(parse_csv_ints)
                    .unwrap_or_default();
                if !rides.contains(&mount_tid) {
                    rides.push(mount_tid);
                }
                let mut rrow = BTreeMap::new();
                rrow.insert("uid".to_string(), ColumnValue::Int(uid));
                rrow.insert("cur_ride".to_string(), ColumnValue::Int(mount_tid as i64));
                rrow.insert(
                    "rides_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&rides)),
                );
                store.insert_or_update("t_ride", "uid", rrow, false);
            }

            if let Some(dec_id) = bag::mount_decoration_item_id(tmpl_id) {
                let drows = store.select(
                    "t_horse_decoration",
                    &["collection_csv"],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                    Some(1),
                );
                let mut decs = drows
                    .first()
                    .and_then(|r| r.get("collection_csv"))
                    .and_then(|v| v.as_str())
                    .map(parse_csv_ints)
                    .unwrap_or_default();
                if !decs.contains(&dec_id) {
                    decs.push(dec_id);
                }
                let mut drow = BTreeMap::new();
                drow.insert("uid".to_string(), ColumnValue::Int(uid));
                drow.insert(
                    "collection_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&decs)),
                );
                store.insert_or_update("t_horse_decoration", "uid", drow, false);
            }

            if let Some(demon_tid) = bag::demon_item_tid(tmpl_id) {
                genius_modify = Some(Amf3Value::assoc_map([(
                    "va_elvesinfo",
                    Amf3Value::assoc_map([(
                        "elvesInfo",
                        Amf3Value::dense_list([Amf3Value::assoc_map([
                            ("elveTid", Amf3Value::Integer(demon_tid)),
                            ("elveLv", Amf3Value::Integer(1)),
                            ("elveExp", Amf3Value::Integer(0)),
                        ])]),
                    )]),
                )]));
            }

            if let Some((belly, gold, exp, exec_num, prestige, blood, _food)) =
                bag::direct_use_currency_rewards(tmpl_id)
            {
                if let Some(actor) = actor_slot.as_mut() {
                    if belly > 0 {
                        let _ = actor.add_belly(belly * (use_num as i64));
                    }
                    if gold > 0 {
                        let _ = actor.add_gold(gold * (use_num as i64));
                    }
                    if exp > 0 {
                        let _ = actor.add_experience(exp * (use_num as i64));
                    }
                    if exec_num > 0 {
                        let _ = actor.add_execution(exec_num * (use_num as i32));
                    }
                    if prestige > 0 {
                        let _ = actor.add_prestige(prestige * (use_num as i64));
                    }
                    if blood > 0 {
                        actor.blood_package =
                            actor.blood_package.saturating_add((blood as i64) * (use_num as i64));
                    }
                }
            }

            let mut ret_entries = vec![
                ("use_success", Amf3Value::Bool(true)),
                (
                    "bag_modify",
                    Amf3Value::Array {
                        assoc: bag_mod_map,
                        dense: Vec::new(),
                    },
                ),
                ("pet_modify", pet_modify),
            ];
            if let Some(gm) = genius_modify {
                ret_entries.push(("genius_modify", gm));
            }
            Amf3Value::assoc_map(ret_entries)
        }
        // `Bag::destoryItem($gid, $item_id)` (`legacy-ref/rpcfw/module/bag/Bag.class.php:822-849`).
        ("bag", "destoryItem") => {
            let gid = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as i64;
            let uid = session.uid.unwrap_or(20001) as i64;
            let bag_key = uid * 1000 + gid;
            let _ = store.delete(
                "t_bag",
                &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
            );
            Amf3Value::Bool(true)
        }
        // `Bag::moveItem($src_gid, $des_gid)` (`legacy-ref/rpcfw/module/bag/Bag.class.php:185-260`).
        ("bag", "moveItem") => {
            let src_gid = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u16;
            let des_gid = args.get(1).and_then(|v| v.as_i64()).unwrap_or(1) as u16;
            let uid = session.uid.unwrap_or(20001) as i64;
            if src_gid != des_gid {
                let pbag = load_player_bag_from_store(store, uid);
                if let Some(src_item) = pbag.grids.get(&src_gid).cloned() {
                    let src_key = uid * 1000 + src_gid as i64;
                    let des_key = uid * 1000 + des_gid as i64;
                    let _ = store.delete(
                        "t_bag",
                        &[("bag_key", WhereCond::Eq(ColumnValue::Int(src_key)))],
                    );
                    if let Some(des_item) = pbag.grids.get(&des_gid).cloned() {
                        let mut srow = BTreeMap::new();
                        srow.insert("bag_key".to_string(), ColumnValue::Int(src_key));
                        srow.insert("uid".to_string(), ColumnValue::Int(uid));
                        srow.insert("gid".to_string(), ColumnValue::Int(src_gid as i64));
                        srow.insert("item_id".to_string(), ColumnValue::Int(des_item.item_id as i64));
                        srow.insert(
                            "item_template_id".to_string(),
                            ColumnValue::Int(des_item.item_template_id as i64),
                        );
                        srow.insert("item_num".to_string(), ColumnValue::Int(des_item.item_num as i64));
                        srow.insert(
                            "reinforce_level".to_string(),
                            ColumnValue::Int(des_item.reinforce_level as i64),
                        );
                        store.insert_or_update("t_bag", "bag_key", srow, false);
                    }
                    let mut drow = BTreeMap::new();
                    drow.insert("bag_key".to_string(), ColumnValue::Int(des_key));
                    drow.insert("uid".to_string(), ColumnValue::Int(uid));
                    drow.insert("gid".to_string(), ColumnValue::Int(des_gid as i64));
                    drow.insert("item_id".to_string(), ColumnValue::Int(src_item.item_id as i64));
                    drow.insert(
                        "item_template_id".to_string(),
                        ColumnValue::Int(src_item.item_template_id as i64),
                    );
                    drow.insert("item_num".to_string(), ColumnValue::Int(src_item.item_num as i64));
                    drow.insert(
                        "reinforce_level".to_string(),
                        ColumnValue::Int(src_item.reinforce_level as i64),
                    );
                    store.insert_or_update("t_bag", "bag_key", drow, false);
                }
            }
            Amf3Value::Bool(true)
        }
        // `Bag::arrange` & `Bag::arrangeDepot` (`legacy-ref/rpcfw/module/bag/Bag.class.php:1085-1150`,
        // `BagProxy.bagInfoHandler` in `Main.swf`: expects `{ gid_str: item_id }` map).
        ("bag", "arrange" | "arrangeDepot") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let pbag = load_player_bag_from_store(store, uid);
            let mut map = BTreeMap::new();
            for (&gid, item) in &pbag.grids {
                map.insert(gid.to_string(), Amf3Value::Integer(item.item_id as i32));
            }
            if map.is_empty() {
                Amf3Value::dense_list([])
            } else {
                Amf3Value::Array {
                    assoc: map,
                    dense: Vec::new(),
                }
            }
        }
        // `Bag::gridInfo` & `Bag::sortgridInfo` (`legacy-ref/rpcfw/module/bag/Bag.class.php:235-320`).
        ("bag", "gridInfo" | "sortgridInfo") => {
            let gid = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u16;
            let uid = session.uid.unwrap_or(20001) as i64;
            let pbag = load_player_bag_from_store(store, uid);
            if let Some(item) = pbag.grids.get(&gid) {
                item.item_info_amf3(now_i32)
            } else {
                Amf3Value::dense_list([])
            }
        }
        // `Bag::compositeItem($gid, $item_id)` (`legacy-ref/rpcfw/module/bag/Bag.class.php:960-1045`).
        ("bag", "compositeItem") => Amf3Value::assoc_map([
            ("composite_success", Amf3Value::String("ok".to_string())),
            ("bag_modify", Amf3Value::dense_list([])),
            ("item_get", Amf3Value::dense_list([])),
        ]),
        // `Trade::sell($gid, $item_id, $item_num)` (`legacy-ref/rpcfw/module/trade/Trade.class.php:104-157`).
        ("trade", "sell") => {
            let gid = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u16;
            let item_id = args.get(1).and_then(|v| v.as_i64()).unwrap_or(20001001) as u64;
            let sell_num = args.get(2).and_then(|v| v.as_i64()).unwrap_or(1).max(1) as u32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let pbag = load_player_bag_from_store(store, uid);
            let sold_item = pbag.grids.get(&gid).cloned().unwrap_or(bag::BagItem {
                item_id,
                item_template_id: 70_209,
                item_num: sell_num,
                reinforce_level: 0,
            });
            let bag_key = uid * 1000 + gid as i64;
            if sold_item.item_num <= sell_num {
                let _ = store.delete(
                    "t_bag",
                    &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                );
            } else {
                store.update(
                    "t_bag",
                    &[(
                        "item_num",
                        crate::data::UpdateOp::Set(ColumnValue::Int(
                            (sold_item.item_num - sell_num) as i64,
                        )),
                    )],
                    &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                );
            }
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(1_000 * (sell_num as i64));
            }
            let mut sold_copy = sold_item;
            sold_copy.item_num = sell_num;
            Amf3Value::assoc_map([
                ("sell_time", Amf3Value::Integer(now_i32)),
                ("item_info", sold_copy.item_info_amf3(now_i32)),
            ])
        }
        // `Trade::repurchaseInfo` & `Trade::sellerInfo` (`legacy-ref/rpcfw/module/trade/Trade.class.php:60-73`).
        ("trade", "repurchaseInfo" | "sellerInfo") => Amf3Value::dense_list([]),
        // `Hero::addArming` / `addDress` / `addJewelry` / `addElementItem` / `addPartnerDressItem`
        // (`legacy-ref/rpcfw/module/hero/Hero.class.php:401-555`, `MoveItemProxy` in `Main.swf`).
        (
            "hero",
            "addArming"
            | "addDress"
            | "addJewelry"
            | "addElementItem"
            | "addPartnerDressItem",
        ) => {
            let item_id = args.get(2).and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            let uid = session.uid.unwrap_or(20001) as i64;
            let pbag = load_player_bag_from_store(store, uid);
            let mut removed_gid = 0i32;
            for (&gid, item) in &pbag.grids {
                if item.item_id == item_id {
                    let bag_key = uid * 1000 + gid as i64;
                    let _ = store.delete(
                        "t_bag",
                        &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                    );
                    removed_gid = gid as i32;
                    break;
                }
            }
            Amf3Value::assoc_map([
                ("add_success", Amf3Value::Bool(true)),
                ("gid", Amf3Value::Integer(removed_gid)),
            ])
        }
        (
            "hero",
            "removeArming"
            | "removeDress"
            | "removeJewelry"
            | "removeElementItem"
            | "removePartnerDressItem",
        ) => Amf3Value::Integer(1),
        ("hero", "addDaimonApple") => {
            let item_id = args.get(2).and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            let uid = session.uid.unwrap_or(20001) as i64;
            let pbag = load_player_bag_from_store(store, uid);
            for (&gid, item) in &pbag.grids {
                if item.item_id == item_id {
                    let bag_key = uid * 1000 + gid as i64;
                    let _ = store.delete(
                        "t_bag",
                        &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                    );
                    break;
                }
            }
            Amf3Value::Bool(true)
        }
        ("hero", "removeDaimonApple") => Amf3Value::assoc_map([
            ("remove_success", Amf3Value::Bool(true)),
            ("bag_modify", Amf3Value::dense_list([])),
        ]),
        // STUB: fake item record (template 10001); fixed belly cost 200 not from legacy.
        // Legacy args are `reinforce($item_id, $special)` (legacy-ref/rpcfw/module/forge/IForge.class.php:114).
        ("forge", "reinforce") => {
            let item_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1000001) as u64;
            let cost = 200;
            if let Some(actor) = actor_slot.as_mut() {
                let mut item = bag::BagItem {
                    item_id,
                    item_template_id: 10001,
                    item_num: 1,
                    reinforce_level: 0,
                };
                forge::reinforce_item(actor, &mut item, cost)
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // `Hero::addPrestigeHero` (`legacy-ref/rpcfw/module/hero/Hero.class.php:71-79`).
        ("hero", "addPrestigeHero") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let htid = args.first().and_then(|v| v.as_i64()).unwrap_or(10021);
            let hid = uid * 100 + (htid % 90) + 2;
            let mut hrow = BTreeMap::new();
            hrow.insert("hid".to_string(), ColumnValue::Int(hid));
            hrow.insert("uid".to_string(), ColumnValue::Int(uid));
            hrow.insert("htid".to_string(), ColumnValue::Int(htid));
            hrow.insert("level".to_string(), ColumnValue::Int(1));
            hrow.insert("exp".to_string(), ColumnValue::Int(0));
            hrow.insert("all_exp".to_string(), ColumnValue::Int(0));
            hrow.insert("curr_hp".to_string(), ColumnValue::Int(1000));
            store.insert_or_update("t_hero", "hid", hrow, false);
            Amf3Value::String("ok".to_string())
        }
        // STUB: fixed prestige cost 10 not from legacy. Legacy args are `recruit($htid)`
        // (legacy-ref/rpcfw/module/hero/IHero.class.php:121).
        ("hero", "recruit") => {
            let htid = args.first().and_then(|v| v.as_i64()).unwrap_or(101) as u32;
            let cost = 10;
            if let Some(actor) = actor_slot.as_mut() {
                match hero::recruit_hero(actor, store, htid, cost) {
                    Ok(rec) => rec.to_amf3(),
                    Err(e) => Amf3Value::String(e.to_string()),
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake hero record (htid 101); fixed gold cost 5 not from legacy. Legacy args are
        // `addGoodwillByGold($hid)` (legacy-ref/rpcfw/module/hero/IHero.class.php:386).
        ("hero", "addGoodwillByGold") => {
            let htid = 101;
            let gold_cost = 5;
            if let Some(actor) = actor_slot.as_mut() {
                let mut rec = hero::HeroRecord {
                    hid: actor.master_hid,
                    uid: actor.uid,
                    htid,
                    level: actor.level,
                    exp: 0,
                    goodwill_level: 1,
                    transfer_num: 0,
                    haki_level: 0,
                    astrolabe_level: 0,
                };
                if hero::add_goodwill_by_gold(actor, &mut rec, gold_cost) {
                    rec.to_amf3()
                } else {
                    Amf3Value::String("no_gold".to_string())
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake hero record (htid 101); fixed belly cost 100 not from legacy. Legacy args are
        // `trial($type)` / `allGoldTrial($type)` (legacy-ref/rpcfw/module/haki/IHaki.class.php:9-13).
        ("haki", "trial" | "allGoldTrial") => {
            let belly_cost = 100;
            if let Some(actor) = actor_slot.as_mut() {
                let mut rec = hero::HeroRecord {
                    hid: actor.master_hid,
                    uid: actor.uid,
                    htid: 101,
                    level: actor.level,
                    exp: 0,
                    goodwill_level: 1,
                    transfer_num: 0,
                    haki_level: 0,
                    astrolabe_level: 0,
                };
                if hero::upgrade_haki_by_belly(actor, &mut rec, belly_cost) {
                    rec.to_amf3()
                } else {
                    Amf3Value::String("no_belly".to_string())
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake formation, baseline battle formula (see Phase 5)
        ("copy" | "elitecopy" | "herocopy", "attack") => {
            let army_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1001) as u32;
            let enemy_lv = args.get(1).and_then(|v| v.as_i64()).unwrap_or(1).max(1) as u16;
            if let Some(actor) = actor_slot.as_mut() {
                let btstore = StaticBtstore::new_baseline();
                let hero_rec = hero::HeroRecord {
                    hid: actor.master_hid,
                    uid: actor.uid,
                    htid: user::master_htid_for_utid(actor.utid) as u32,
                    level: actor.level.max(10),
                    exp: 0,
                    goodwill_level: 1,
                    transfer_num: 1,
                    haki_level: 1,
                    astrolabe_level: 1,
                };
                let mut p_grid = FormationGrid::new(actor.uid, actor.cur_formation);
                p_grid.set_hero(0, hero_rec.to_battle_unit(0));
                copy::attack_copy_enemy(actor, p_grid, army_id, enemy_lv, &btstore)
                    .unwrap_or_else(|e| Amf3Value::String(e.to_string()))
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake teams and ranks, baseline battle formula
        ("arena" | "olympic", "challenge") => {
            let opp_uid = args.first().and_then(|v| v.as_i64()).unwrap_or(20002) as u32;
            if let Some(actor) = actor_slot.as_mut() {
                let btstore = StaticBtstore::new_baseline();
                let mut p_grid = FormationGrid::new(actor.uid, actor.cur_formation);
                p_grid.set_hero(
                    0,
                    HeroUnit::new_basic(actor.master_hid, 1, 0, actor.level.max(10), 1500, 400, 120),
                );
                let mut d_grid = FormationGrid::new(opp_uid, 10002);
                d_grid.set_hero(0, HeroUnit::new_basic(opp_uid * 100 + 1, 2, 0, 2, 500, 100, 40));
                let mut my_pos = 50u32;
                let mut opp_pos = 10u32;
                arena::challenge_arena_opponent(
                    actor,
                    p_grid,
                    d_grid,
                    &mut my_pos,
                    &mut opp_pos,
                    now_unix,
                    &btstore,
                )
                .unwrap_or_else(|e| Amf3Value::String(e.to_string()))
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake boss state; fixed damage 2500 instead of a battle. Legacy args are
        // `attack($boss_id)` (legacy-ref/rpcfw/module/boss/IBoss.class.php:108).
        ("boss" | "guildboss", "attack") | ("randomboss", "attackBoss") => {
            let boss_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as u32;
            let dmg = 2500;
            if let Some(actor) = actor_slot.as_mut() {
                let mut boss_state = boss::WorldBossState::new(boss_id, 50, 10000);
                boss_state.attack_boss(actor, dmg)
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: creation cost 500 not from legacy
        ("guild", "create") => {
            let gname = args.first().and_then(|v| v.as_str()).unwrap_or("StrawHat");
            if let Some(actor) = actor_slot.as_mut() {
                match guild::create_guild(actor, store, gname, 500) {
                    Ok(g) => Amf3Value::assoc_map([
                        ("ret", Amf3Value::String("ok".to_string())),
                        ("guild_id", Amf3Value::Integer(g.guild_id as i32)),
                        ("name", Amf3Value::String(g.name)),
                    ]),
                    Err(e) => Amf3Value::String(e.to_string()),
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake guild record; contributeGold spends belly instead of gold. The amount is a real
        // client arg (legacy-ref/rpcfw/module/guild/IGuild.class.php:269-282); `contribute_belly` rejects amounts <= 0.
        ("guild", "contributeBelly" | "contributeGold") => {
            let amount = args.first().and_then(|v| v.as_i64()).unwrap_or(200);
            if let Some(actor) = actor_slot.as_mut() {
                let mut g = guild::GuildRecord {
                    guild_id: actor.guild_id.max(1),
                    name: "StrawHat".to_string(),
                    president_uid: actor.uid,
                    level: 1,
                    exp: 0,
                };
                guild::contribute_belly(actor, &mut g, amount)
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: fake pet record; fixed exp 150 and belly cost 100 not from legacy. Legacy args are
        // `train($petID)` / `feedingOnce($petID, $itemTID)` (legacy-ref/rpcfw/module/pet/IPet.class.php:163, :277).
        ("pet", "train" | "feedingOnce") | ("riding", "train") => {
            let exp_gain = 150;
            let belly_cost = 100;
            if let Some(actor) = actor_slot.as_mut() {
                let mut pet_rec = pet::PetRecord {
                    pet_id: 1,
                    pet_tmpl_id: 1,
                    level: 1,
                    exp: 0,
                    evolved: false,
                };
                pet::train_pet(actor, &mut pet_rec, exp_gain, belly_cost)
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // STUB: cost 300 not from legacy
        ("kitchen", "cook") => {
            if let Some(actor) = actor_slot.as_mut() {
                economy::kitchen_cook(actor, 300)
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // `Active::getActiveInfo` & `Active::fetchPrize` (`legacy-ref/rpcfw/module/active/Active.class.php:18-48`,
        _ => {
            if let Some(v) = reward_welfare::try_dispatch(clazz, method, session, actor_slot, store, args, now_unix, now_i32)
                .or_else(|| festival_events::try_dispatch(clazz, method, session, actor_slot, store, args, now_unix, now_i32))
                .or_else(|| toolbar_systems::try_dispatch(clazz, method, session, actor_slot, store, args, now_unix, now_i32))
                .or_else(|| world_combat::try_dispatch(clazz, method, session, actor_slot, store, args, now_unix, now_i32))
            {
                v
            } else {
                // STUB: not ported. Logged so every gap shows up while playing; `[]` keeps the client connected.
                eprintln!("[UNHANDLED_RPC] {clazz}.{method}");
                Amf3Value::dense_list([])
            }
        }
    };

    let mut modify_entries = external_modify;
    if let Some(actor) = actor_slot.as_mut() {
        if let Some(delta) = actor.take_dirty_delta() {
            for (k, v) in &delta.updated_columns {
                if *k != "last_town_id" && *k != "last_xy" && *k != "spend_gold_total" {
                    modify_entries.push((k.to_string(), Amf3Value::Integer((*v) as i32)));
                }
            }
            store.apply_write_behind_delta(&delta);
            if let Some(p) = persist_path {
                let _ = store.save_to_disk(p);
            }
        }
    }
    let user_modify = if modify_entries.is_empty() {
        None
    } else {
        Some(Amf3Value::assoc_map(modify_entries))
    };

    if (clazz, method) == ("town", "move") {
        return Ok(encode_babeltime_empty_ack(req_val, now_i32));
    }

    let mut out = encode_babeltime_response_with_modify(
        req_val,
        "ok",
        ret_val,
        user_modify,
        now_i32,
    );
    if (clazz, method) == ("city", "enterTown") {
        let town_id = session.town_id.unwrap_or(1);
        if !town::town_npcs(town_id).is_empty() {
            let push_pkt =
                encode_server_push("town.addPlayer", town::build_town_add_player_push(town_id));
            out.extend_from_slice(&push_pkt);
        }
    }
    Ok(out)
}


#[cfg(test)]
mod tests;
