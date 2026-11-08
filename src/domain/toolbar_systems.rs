//! Submodule extracted from `src/domain/mod.rs`.

use super::*;
use crate::actor::PlayerSessionActor;
use crate::amf3::Amf3Value;
use crate::data::{ColumnValue, DataStore, WhereCond};
use crate::gateway::ConnectionSession;
use std::collections::BTreeMap;

pub fn try_dispatch(
    clazz: &str,
    method: &str,
    session: &mut ConnectionSession,
    actor_slot: &mut Option<PlayerSessionActor>,
    store: &DataStore,
    args: &[Amf3Value],
    now_unix: u64,
    now_i32: i32,
) -> Option<Amf3Value> {
    let _ = (&session, &actor_slot, store, args, now_unix, now_i32);
    Some(match (clazz, method) {
        // STUB: hard-coded values matching `ShowDressRoomData.as:39-55` & `DressLogic.class.php:28-56`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:150`)
        ("dress", "getDressRommInfo") => Amf3Value::assoc_map([
            ("cur_collect_id", Amf3Value::Integer(0)),
            ("collect_ids", Amf3Value::dense_list([])),
            ("info", Amf3Value::dense_list([])),
        ]),
        // `CoPetLogic::getUserPetInfo` (`legacy-ref/rpcfw/module/copet/CoPetLogic.class.php:9-13`,
        // `MyCoPet.class.php:223-278`, `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:156`).
        ("copet", "getUserPetInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let prows = store.select(
                "t_pet",
                &["pet_id", "pet_tid", "lv", "exp", "know_points", "base_qual"],
                &[
                    ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                    ("egg_type", WhereCond::Eq(ColumnValue::Int(0))),
                ],
                Some(200),
            );
            let mut pet_map = BTreeMap::new();
            for r in prows {
                let pid = r.get("pet_id").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let ptid = r.get("pet_tid").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let lv = r.get("lv").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let exp = r.get("exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let kp = r.get("know_points").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let bq = r.get("base_qual").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                pet_map.insert(pid.to_string(), build_pet_info_amf(pid, ptid, lv, exp, kp, bq));
            }
            let va_pet_info = if pet_map.is_empty() {
                Amf3Value::dense_list([])
            } else {
                Amf3Value::Array {
                    assoc: pet_map,
                    dense: Vec::new(),
                }
            };
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("cd_time", Amf3Value::Integer(now_i32)),
                ("cd_status", Amf3Value::String("F".to_string())),
                ("pet_slots", Amf3Value::Integer(12)),
                ("cur_pet", Amf3Value::Integer(0)),
                ("va_pet_info", va_pet_info),
                ("warehouse_slots", Amf3Value::Integer(3)),
            ])
        }
        // `PetLogic::getUserPetInfo` (`legacy-ref/rpcfw/module/pet/PetLogic.class.php:29-35`,
        // `MyPet.class.php:204-264`).
        ("pet", "getUserPetInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let prows = store.select(
                "t_pet",
                &["pet_id", "pet_tid", "lv", "exp", "know_points", "base_qual"],
                &[
                    ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                    ("egg_type", WhereCond::Eq(ColumnValue::Int(1))),
                ],
                Some(200),
            );
            let mut pet_map = BTreeMap::new();
            for r in prows {
                let pid = r.get("pet_id").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let ptid = r.get("pet_tid").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let lv = r.get("lv").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let exp = r.get("exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let kp = r.get("know_points").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let bq = r.get("base_qual").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                pet_map.insert(pid.to_string(), build_pet_info_amf(pid, ptid, lv, exp, kp, bq));
            }
            let va_pet_info = if pet_map.is_empty() {
                Amf3Value::dense_list([])
            } else {
                Amf3Value::Array {
                    assoc: pet_map,
                    dense: Vec::new(),
                }
            };
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("cd_time", Amf3Value::Integer(now_i32)),
                ("cd_status", Amf3Value::String("F".to_string())),
                ("pet_slots", Amf3Value::Integer(12)),
                ("train_slots", Amf3Value::Integer(1)),
                ("cur_pet", Amf3Value::Integer(0)),
                ("va_pet_info", va_pet_info),
                ("warehouse_slots", Amf3Value::Integer(3)),
            ])
        }
        // STUB: null when empty (`PetRoomData.as:27-35`, `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:158`)
        ("pet" | "copet", "getUserPetCollectionInfo") => Amf3Value::Null,
        // STUB: hard-coded empty list
        ("port", "selfResourceInfo" | "selfBerthInfo") => Amf3Value::dense_list([]),
        // STUB: hard-coded values matching `ResearchData.as:69-77` & `SciTechLogic.class.php:27-58`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:162`)
        ("sciTech", "getCdEndTime") => Amf3Value::assoc_map([
            ("cd_time", Amf3Value::Integer(0)),
            ("cd_status", Amf3Value::String("F".to_string())),
        ]),
        // STUB: hard-coded empty list (`SciTechLogic.class.php:60-85`)
        ("sciTech", "getAllSciTechLv") => Amf3Value::dense_list([]),
        // STUB: hard-coded values matching `GuildSkillData.as:29-39` & `GuildSkillLogic.class.php:28-55`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:164`)
        ("guildskill", "getAllGuildTechLv") => Amf3Value::assoc_map([
            ("TechPoint", Amf3Value::Integer(0)),
            ("times", Amf3Value::Integer(5)),
            ("time", Amf3Value::Integer(now_i32)),
            ("level", Amf3Value::dense_list([])),
        ]),
        // STUB: hard-coded values matching `PackPassWordLockData.as:30-36` & `PropertyLockLogic.class.php:28-58`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:166`)
        ("propertylock", "getStatus") => Amf3Value::assoc_map([
            ("failures_password", Amf3Value::Integer(0)),
            ("failures_question", Amf3Value::Integer(0)),
            ("failures_time", Amf3Value::Integer(0)),
            ("status", Amf3Value::Integer(0)),
            ("question_num", Amf3Value::Integer(0)),
            (
                "va_property_lock",
                Amf3Value::dense_list([
                    Amf3Value::String("password".to_string()),
                    Amf3Value::String("question_num".to_string()),
                    Amf3Value::String("answer".to_string()),
                ]),
            ),
        ]),
        // STUB: hard-coded values matching `SeasoulData.as:35-48` & `SeasoulLogic.class.php:28-62`
        ("seasoul", "getInfo") => Amf3Value::assoc_map([
            ("curSeasoul", Amf3Value::Integer(0)),
            ("curPalaceBigs", Amf3Value::dense_list([])),
            ("finishedPalaces", Amf3Value::dense_list([])),
            ("finishedStarfishes", Amf3Value::dense_list([])),
        ]),
        // `HorseDecoration::getInfo` (`legacy-ref/rpcfw/module/horsedecoration/HorseDecorationLogic.class.php:7-32, 168-182`).
        ("horsedecoration", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let drows = store.select(
                "t_horse_decoration",
                &["collection_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let decs = drows
                .first()
                .and_then(|r| r.get("collection_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let mut suits_map: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            for did in decs {
                let (suit_id, _) = bag::horse_decoration_suit_and_pos(did).unwrap_or((1, 1));
                let entry = suits_map.entry(suit_id).or_default();
                if !entry.contains(&did) {
                    entry.push(did);
                }
            }
            let collection_amf = if suits_map.is_empty() {
                Amf3Value::dense_list([])
            } else {
                Amf3Value::Array {
                    assoc: suits_map
                        .iter()
                        .map(|(&suit_id, dids)| {
                            (
                                suit_id.to_string(),
                                Amf3Value::dense_list(dids.iter().copied().map(Amf3Value::Integer)),
                            )
                        })
                        .collect(),
                    dense: Vec::new(),
                }
            };
            let attr_amf = if suits_map.is_empty() {
                Amf3Value::dense_list([])
            } else {
                Amf3Value::Array {
                    assoc: suits_map
                        .iter()
                        .map(|(&suit_id, dids)| {
                            (
                                suit_id.to_string(),
                                Amf3Value::Array {
                                    assoc: dids
                                        .iter()
                                        .map(|&did| (did.to_string(), Amf3Value::dense_list([])))
                                        .collect(),
                                    dense: Vec::new(),
                                },
                            )
                        })
                        .collect(),
                    dense: Vec::new(),
                }
            };
            let mut suitpos_assoc = BTreeMap::new();
            for pos in 1..=6 {
                suitpos_assoc.insert(
                    pos.to_string(),
                    Amf3Value::assoc_map([
                        ("itemid", Amf3Value::Integer(0)),
                        ("level", Amf3Value::Integer(0)),
                    ]),
                );
            }
            Amf3Value::assoc_map([
                ("resource", Amf3Value::Integer(0)),
                (
                    "va_info",
                    Amf3Value::assoc_map([
                        ("collection", collection_amf),
                        (
                            "refreshinfo",
                            Amf3Value::assoc_map([
                                ("old_attr", attr_amf.clone()),
                                ("new_attr", attr_amf),
                            ]),
                        ),
                        (
                            "suitposition",
                            Amf3Value::Array {
                                assoc: suitpos_assoc,
                                dense: Vec::new(),
                            },
                        ),
                    ]),
                ),
            ])
        }
        // `Ride::getInfo` (`legacy-ref/rpcfw/module/ride/RideLogic.class.php:28-59`).
        ("ride", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rrows = store.select(
                "t_ride",
                &["cur_ride", "rides_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let cur_ride = rrows
                .first()
                .and_then(|r| r.get("cur_ride"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            let rides = rrows
                .first()
                .and_then(|r| r.get("rides_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            Amf3Value::assoc_map([
                ("cur_ride", Amf3Value::Integer(cur_ride)),
                ("is_show", Amf3Value::Integer(1)),
                (
                    "ridids",
                    Amf3Value::dense_list(rides.into_iter().map(Amf3Value::Integer)),
                ),
            ])
        }
        // STUB: hard-coded values matching `DomineeringInfoData.as:32-44` & `HakiLogic.class.php:30-65`
        ("haki", "gethakiInfo") => {
            Amf3Value::assoc_map([("scene_level", Amf3Value::Integer(0))])
        }
        // `Astrolabe::askInitInfo` (`legacy-ref/rpcfw/module/astrolabe/Astrolabe.class.php:43-113`,
        // `AstrolabeLogic.class.php:22-101, 802-911`).
        ("astrolabe", "askInitInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_astrolabe",
                &[
                    "astrolabe_level",
                    "stone_num",
                    "belly_count",
                    "vip_count",
                    "exp_time",
                    "talent_ast_id",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (basic_ast_lev, stone_num, belly_count, vip_count, exp_time, talent_ast_id) =
                if let Some(r) = rows.first() {
                    (
                        r.get("astrolabe_level").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("stone_num").and_then(|v| v.as_i64()).unwrap_or(1000) as i32,
                        r.get("belly_count").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                        r.get("vip_count").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                        r.get("exp_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("talent_ast_id").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                } else {
                    let mut row = BTreeMap::new();
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("astrolabe_level".to_string(), ColumnValue::Int(0));
                    row.insert("stone_num".to_string(), ColumnValue::Int(1000));
                    row.insert("belly_count".to_string(), ColumnValue::Int(5));
                    row.insert("vip_count".to_string(), ColumnValue::Int(5));
                    row.insert("exp_time".to_string(), ColumnValue::Int(0));
                    row.insert("talent_ast_id".to_string(), ColumnValue::Int(0));
                    store.insert_or_update("t_astrolabe", "uid", row, false);
                    (0, 1000, 5, 5, 0, 0)
                };
            let can_get_exp = if exp_time == 0 { 1 } else { 0 };
            Amf3Value::assoc_map([
                ("cons_lev", Amf3Value::dense_list([])),
                ("cons_status", Amf3Value::dense_list([])),
                ("ast_status", Amf3Value::dense_list([])),
                ("can_get_exp", Amf3Value::Integer(can_get_exp)),
                ("belly_count", Amf3Value::Integer(belly_count)),
                ("vip_count", Amf3Value::Integer(vip_count)),
                ("stone_num", Amf3Value::Integer(stone_num)),
                ("skill_stat", Amf3Value::Integer(0)),
                ("basic_ast_lev", Amf3Value::Integer(basic_ast_lev)),
                ("talent_ast_id", Amf3Value::Integer(talent_ast_id)),
            ])
        }
        // STUB: hard-coded values matching `SpriteUserData.as:41-59` & `ElvesSystemLogic.class.php:32-74`
        ("elvessystem", "getUserElvesInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("equip_elveid", Amf3Value::Integer(0)),
                ("cave_slots", Amf3Value::Integer(2)),
                ("forest_slots", Amf3Value::Integer(2)),
                ("warehouse_slots", Amf3Value::Integer(5)),
                ("gold_feed_times", Amf3Value::Integer(0)),
                ("normal_feed_times", Amf3Value::Integer(0)),
                ("va_elvesinfo", Amf3Value::dense_list([])),
            ])
        }
        // STUB: hard-coded values matching `SpriteBookData.as:28-36` & `ElvesSystemLogic.class.php:76-95`
        ("elvessystem", "getCollectionInfo") => {
            Amf3Value::assoc_map([("ids", Amf3Value::dense_list([]))])
        }
        // `Sailboat::getBoatInfo` (`legacy-ref/rpcfw/module/sailboat/Sailboat.class.php:29-38`,
        // `SailboatLogic.class.php:29-36`, `VesselMainBoatData.as:72-125`).
        ("sailboat", "getBoatInfo" | "getBoatInfoByID") => {
            let uid = args
                .first()
                .and_then(|v| v.as_i64())
                .unwrap_or_else(|| session.uid.unwrap_or(20001) as i64);
            let rows = store.select(
                "t_sailboat",
                &["cabins_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let mut cabins = rows
                .first()
                .and_then(|r| r.get("cabins_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_else(|| vec![1; 9]);
            if cabins.len() < 9 {
                cabins.resize(9, 1);
            }
            let mut cabin_map = Vec::with_capacity(9);
            for (idx, &lv) in cabins.iter().take(9).enumerate() {
                cabin_map.push((
                    (idx + 1).to_string(),
                    Amf3Value::assoc_map([("level", Amf3Value::Integer(lv.max(1)))]),
                ));
            }
            Amf3Value::assoc_map([
                (
                    "boat",
                    Amf3Value::assoc_map([
                        ("uid", Amf3Value::Integer(uid as i32)),
                        ("boat_type", Amf3Value::Integer(1)),
                        ("cannon_item_id", Amf3Value::Integer(0)),
                        ("wallpiece_item_id", Amf3Value::Integer(0)),
                        ("figurehead_item_id", Amf3Value::Integer(0)),
                        ("sails_item_id", Amf3Value::Integer(0)),
                        ("armour_item_id", Amf3Value::Integer(0)),
                        ("status", Amf3Value::Integer(1)),
                        (
                            "va_boat_info",
                            Amf3Value::assoc_map([
                                ("cabin_id_lv", Amf3Value::assoc_map(cabin_map)),
                                (
                                    "list_info",
                                    Amf3Value::dense_list([Amf3Value::assoc_map([
                                        ("state", Amf3Value::String("F".to_string())),
                                        ("endtime", Amf3Value::Integer(now_i32)),
                                    ])]),
                                ),
                                ("all_design", Amf3Value::dense_list([])),
                                ("now_design", Amf3Value::dense_list([])),
                                ("now_skill", Amf3Value::dense_list([])),
                            ]),
                        ),
                    ]),
                ),
                (
                    "item",
                    Amf3Value::assoc_map(std::iter::empty::<(&str, Amf3Value)>()),
                ),
            ])
        }
        // STUB: hard-coded values matching `BuildListGroupData.as:42-60` & `SailboatLogic.class.php:114-142`
        ("sailboat", "getBuildListStatus") => Amf3Value::dense_list([Amf3Value::assoc_map([
            ("state", Amf3Value::String("F".to_string())),
            ("endtime", Amf3Value::Integer(0)),
        ])]),
        // `Sailboat::upgradeCabinLv($roomID)` (`legacy-ref/rpcfw/module/sailboat/Sailboat.class.php:59-70`,
        // `SailboatLogic.class.php:43-120`).
        ("sailboat", "upgradeCabinLv" | "upgradeCabin") => {
            let room_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1).max(1) as usize;
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_sailboat",
                &["cabins_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let mut cabins = rows
                .first()
                .and_then(|r| r.get("cabins_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_else(|| vec![1; 9]);
            if cabins.len() < 9 {
                cabins.resize(9, 1);
            }
            let idx = (room_id - 1).min(8);
            let user_lv = actor_slot.as_ref().map_or(100, |a| a.level as i32);
            if cabins[idx] < user_lv {
                cabins[idx] += 1;
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(-1_000);
                }
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert(
                    "cabins_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&cabins)),
                );
                store.insert_or_update("t_sailboat", "uid", row, false);
            }
            Amf3Value::dense_list([Amf3Value::assoc_map([
                ("state", Amf3Value::String("F".to_string())),
                ("endtime", Amf3Value::Integer(now_i32)),
            ])])
        }
        // STUB: hard-coded "ok" (`legacy-ref/rpcfw/module/sailboat/Sailboat.class.php:56-168`)
        (
            "sailboat",
            "openNewCabin"
            | "refittingSailboat"
            | "addNewBuildList"
            | "clearCDByGold",
        ) => Amf3Value::String("ok".to_string()),
        // STUB: hard-coded values matching `PracticeData.as:44-66` & `TrainLogic.class.php:29-72`
        ("train", "getUserTrainInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("cd_time", Amf3Value::Integer(0)),
                ("cd_status", Amf3Value::String("F".to_string())),
                ("train_slots", Amf3Value::Integer(2)),
                ("rapid_times", Amf3Value::Integer(0)),
                ("rapid_date", Amf3Value::Integer(0)),
                ("va_train_info", Amf3Value::dense_list([])),
                ("status", Amf3Value::Integer(1)),
                ("cd_upgrade", Amf3Value::Integer(0)),
            ])
        }
        // STUB: hard-coded values matching `EquipStrengthenCDData.as:34-43` & `ForgeLogic.class.php:48-75`
        ("forge", "getReinforceCD") => Amf3Value::assoc_map([
            ("reinforce_time", Amf3Value::Integer(0)),
            ("reinforce_freeze", Amf3Value::Integer(0)),
        ]),
        // STUB: hard-coded values matching `EquipStrRatioData.as:31-42` & `ForgeLogic.class.php:77-105`
        ("forge", "getReinforceProbability") => Amf3Value::assoc_map([
            ("reinforce_probability", Amf3Value::Integer(100)),
            ("reinforce_direction", Amf3Value::Integer(1)),
            ("is_max_probability", Amf3Value::Integer(1)),
        ]),
        // STUB: hard-coded empty list (`ForgeLogic.class.php:107-128`)
        ("forge", "getTransferInfo") => Amf3Value::dense_list([]),
        // STUB: hard-coded values matching `CabinKitchenRoomData.as:46-75` & `KitchenLogic.class.php:34-82`
        ("kitchen", "getUserKitchenInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("cook_cd_time", Amf3Value::Integer(0)),
                ("order_cd_time", Amf3Value::Integer(0)),
                ("lv", Amf3Value::Integer(1)),
                ("exp", Amf3Value::Integer(0)),
                ("gold_cook_times", Amf3Value::Integer(0)),
                ("gold_cook_date", Amf3Value::Integer(0)),
                ("cook_times", Amf3Value::Integer(0)),
                ("cook_date", Amf3Value::Integer(0)),
                ("be_order_times", Amf3Value::Integer(0)),
                ("order_times", Amf3Value::Integer(0)),
                ("order_date", Amf3Value::Integer(0)),
                ("belly", Amf3Value::Integer(0)),
                ("cook_accumulate", Amf3Value::Integer(0)),
                ("order_accumulate", Amf3Value::Integer(0)),
                ("va_kitchen_info", Amf3Value::dense_list([])),
            ])
        }
        // STUB: hard-coded values matching `CabinCaptainRoomData.as:38-55` & `CaptainLogic.class.php:28-64`
        ("captain", "getUserCaptainInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("sail_times", Amf3Value::Integer(0)),
                ("cd_time", Amf3Value::Integer(0)),
                ("fatigue", Amf3Value::Integer(0)),
                ("gold_sail_times", Amf3Value::Integer(0)),
                (
                    "va_sail_info",
                    Amf3Value::assoc_map([("question_ids", Amf3Value::dense_list([]))]),
                ),
            ])
        }
        // STUB: hard-coded values matching `ChampionshipData.as:52-88` & `WorldwarLogic.class.php:45-102`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:172`)
        ("worldwar", "getUserWorldWarInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("win_team_lose_times", Amf3Value::Integer(0)),
                ("lose_team_lose_times", Amf3Value::Integer(0)),
                ("lose_times", Amf3Value::Integer(0)),
                ("team", Amf3Value::Integer(0)),
                ("cheer_uid", Amf3Value::Integer(0)),
                (
                    "cheer_uid_server_id",
                    Amf3Value::String("0".to_string()),
                ),
                ("cheer_time", Amf3Value::Integer(0)),
                ("worship_times", Amf3Value::Integer(0)),
                ("worship_time", Amf3Value::Integer(0)),
                ("update_fmt_time", Amf3Value::Integer(0)),
                ("sign_time", Amf3Value::Integer(0)),
                ("sign_session", Amf3Value::Integer(0)),
                ("group_prize_id", Amf3Value::Integer(0)),
                ("group_prize_time", Amf3Value::Integer(0)),
                ("world_prize_id", Amf3Value::Integer(0)),
                ("world_prize_time", Amf3Value::Integer(0)),
                ("session", Amf3Value::Integer(3)),
            ])
        }
        // STUB: hard-coded values matching `GuildCrossWarInfoData.as:44-76` & `GuildWarLogic.class.php:38-88`
        ("guildwar", "getUserGuildWarInfo") => Amf3Value::assoc_map([
            ("session", Amf3Value::Integer(1)),
            ("cheer_time", Amf3Value::Integer(0)),
            ("worship_times", Amf3Value::Integer(0)),
            ("worship_time", Amf3Value::Integer(0)),
            ("sign_time", Amf3Value::Integer(0)),
            ("world_prize_id", Amf3Value::Integer(0)),
            ("update_fmt_time", Amf3Value::Integer(0)),
            ("world_prize_time", Amf3Value::Integer(0)),
            ("is_player", Amf3Value::Integer(0)),
            ("cheer_guild_id", Amf3Value::Integer(0)),
            ("cheer_guild_server_id", Amf3Value::Integer(0)),
            ("fight_force", Amf3Value::Integer(0)),
            ("max_win_times", Amf3Value::Integer(0)),
            ("max_win_time", Amf3Value::Integer(0)),
            ("send_prize_time", Amf3Value::Integer(0)),
        ]),
        // STUB: hard-coded values matching `TeamArenaWarInfoData.as:34-52` & `WorldTeamLogic.class.php:30-72`
        ("worldteam", "getTeamWarInfo") => Amf3Value::assoc_map([
            ("id", Amf3Value::Integer(1)),
            ("isJoin", Amf3Value::Bool(false)),
            ("prizeId", Amf3Value::Integer(0)),
            ("curserverid", Amf3Value::Integer(20002)),
            ("get_prize_time", Amf3Value::Integer(0)),
            ("preRank", Amf3Value::Integer(0)),
            ("worship_time", Amf3Value::Integer(0)),
        ]),
        // STUB: null when inactive (`WorldPeakInfoData.as:30-42`, `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:174`)
        ("worldpeak", "getUserPeakInfo") => Amf3Value::Null,
        // STUB: hard-coded values matching `BlackMarketData.as:33-52` & `BlackMarketLogic.class.php:28-64`
        ("blackmarket", "getBlackMarketInfo") => Amf3Value::assoc_map([
            ("BM_buy_type", Amf3Value::Integer(0)),
            ("setting", Amf3Value::Integer(0)),
            (
                "1",
                Amf3Value::assoc_map([("BMisappeared", Amf3Value::Integer(0))]),
            ),
            (
                "2",
                Amf3Value::assoc_map([("BMisappeared", Amf3Value::Integer(0))]),
            ),
        ]),
        // STUB: hard-coded values matching `ExitTipData.as:38-64` & `Gm.class.php:66-92`
        // (`tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:182`)
        ("gm", "getInfoBeforeExit") => Amf3Value::assoc_map([
            ("allblue", Amf3Value::Integer(0)),
            ("arena", Amf3Value::Integer(0)),
            ("boat", Amf3Value::Integer(0)),
            ("cook", Amf3Value::Integer(0)),
            ("elite", Amf3Value::Integer(0)),
            ("gemmaxtix", Amf3Value::Integer(0)),
            ("impel", Amf3Value::Integer(0)),
            ("oder", Amf3Value::Integer(0)),
            ("smelt", Amf3Value::Integer(0)),
            ("soul", Amf3Value::Integer(0)),
            ("talk", Amf3Value::Integer(0)),
            ("treasure", Amf3Value::Integer(0)),
            ("vassal", Amf3Value::Integer(0)),
        ]),
        // `Treasure` (`legacy-ref/rpcfw/module/treasure/Treasure.class.php:69-302`,
        // `TreasureLogic.class.php:59-128`, `TreasureModule.swf`).
        ("treasure", "getTreasureAutoConf") => Amf3Value::dense_list([]),
        ("treasure", "getInfo" | "getTreasureInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_treasure",
                &[
                    "cur_treasure_level",
                    "hunt_aviable_num",
                    "rob_num",
                    "red_score",
                    "purple_score",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (cur_lv, hunt_num, rob_num, red_sc, purple_sc) = rows
                .first()
                .map(|r| {
                    (
                        r.get("cur_treasure_level")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(1) as i32,
                        r.get("hunt_aviable_num")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(15) as i32,
                        r.get("rob_num").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                        r.get("red_score").and_then(|v| v.as_i64()).unwrap_or(100) as i32,
                        r.get("purple_score")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(100) as i32,
                    )
                })
                .unwrap_or((1, 15, 5, 100, 100));
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("cur_treasure_level", Amf3Value::Integer(cur_lv)),
                ("gold_refresh_num", Amf3Value::Integer(0)),
                ("experience_refresh_num", Amf3Value::Integer(0)),
                ("hunt_aviable_num", Amf3Value::Integer(hunt_num)),
                ("hunt_times", Amf3Value::Integer(hunt_num)),
                ("return_begin_time", Amf3Value::Integer(0)),
                ("return_end_time", Amf3Value::Integer(0)),
                ("return_tid", Amf3Value::Integer(0)),
                ("using_map_id", Amf3Value::Integer(1)),
                ("be_robbed_num", Amf3Value::Integer(0)),
                ("sub_profit", Amf3Value::Integer(0)),
                ("rob_cdtime", Amf3Value::Integer(0)),
                ("cd_time", Amf3Value::Integer(0)),
                ("rob_num", Amf3Value::Integer(rob_num)),
                ("rob_Times", Amf3Value::Integer(rob_num)),
                ("npc_rob_cnt", Amf3Value::Integer(3)),
                ("line", Amf3Value::Integer(1)),
                ("is_return", Amf3Value::Integer(0)),
                ("red_score", Amf3Value::Integer(red_sc)),
                ("purple_score", Amf3Value::Integer(purple_sc)),
                ("maps", Amf3Value::dense_list([Amf3Value::Integer(1)])),
            ])
        }
        ("treasure", "enterReturnScene") => Amf3Value::assoc_map([
            ("uid_list", Amf3Value::dense_list([])),
            ("npc_boat", Amf3Value::dense_list([])),
        ]),
        (
            "treasure",
            "hunt"
            | "refresh"
            | "openMapByGold"
            | "huntReturnByGold"
            | "rob"
            | "clearRobCdtime"
            | "autoHunt"
            | "stopAutoHunt"
            | "leaveReturnScene"
            | "huntReturn",
        ) => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(50_000);
            }
            Amf3Value::String("ok".to_string())
        }
        ("treasure", "exchangeItemWithScore") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("bag", grid.clone()),
                ("grid", grid),
            ])
        }
        // STUB: hard-coded treasure NPC info (`NpcTreasureProxy.as:104-115`, `TreasureNpcLogic.class.php:28-64`)
        ("treasurenpc", "getHasTreasureNpc") => Amf3Value::assoc_map([
            ("op", Amf3Value::String("no".to_string())),
            ("boatids", Amf3Value::dense_list([])),
        ]),
        // STUB: hard-coded empty treasure NPC boats (`TreasureNpcLogic.class.php:66-92`)
        ("treasurenpc", "getTreasureNpc") => {
            Amf3Value::assoc_map([("npc_boat", Amf3Value::dense_list([]))])
        }
        // STUB: hard-coded copy login check (`CopyOnHookReCommand.as:102`, `Copy.class.php:40-55`)
        ("copy", "checkWhenLogin") => Amf3Value::String("ok".to_string()),
        // STUB: hard-coded copy IDs (`Copy.class.php:57-74`)
        ("copy", "getAllCopiesID") => Amf3Value::dense_list([Amf3Value::Integer(1)]),
        // STUB: hard-coded empty defeat nums (`legacy-ref/rpcfw/module/copy/Copy.class.php:108-120`)
        ("copy", "getEnemiesDefeatNum") => Amf3Value::dense_list([]),
        // STUB: hard-coded world map info (`legacy-ref/rpcfw/module/map/Map.class.php:48-54`)
        ("map", "mapInfo") => Amf3Value::assoc_map([
            ("port_id", Amf3Value::Integer(1)),
            ("move_cd", Amf3Value::Integer(0)),
            (
                "enter_town_list",
                Amf3Value::dense_list(
                    [1, 2, 3, 5, 8, 10, 11, 14, 15]
                        .into_iter()
                        .map(Amf3Value::Integer),
                ),
            ),
            ("world_resource_infos", Amf3Value::dense_list([])),
            ("port_infos", Amf3Value::dense_list([])),
        ]),
        // `Soul` (`legacy-ref/rpcfw/module/soul/Soul.class.php:18-135`,
        // `SoulObj.class.php:20-140, 357-399`, `SoulModule.swf`).
        ("soul", "get") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_soul",
                &[
                    "purple",
                    "blue",
                    "green",
                    "accumulate",
                    "belly_times",
                    "gold_times",
                    "place_id",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (purple, blue, green, accum, belly_t, gold_t, place_id) = rows
                .first()
                .map(|r| {
                    (
                        r.get("purple").and_then(|v| v.as_i64()).unwrap_or(1000) as i32,
                        r.get("blue").and_then(|v| v.as_i64()).unwrap_or(1000) as i32,
                        r.get("green").and_then(|v| v.as_i64()).unwrap_or(100) as i32,
                        r.get("accumulate").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("belly_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("gold_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("place_id").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                    )
                })
                .unwrap_or((1000, 1000, 100, 0, 0, 0, 1));
            let res_obj = Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("purple", Amf3Value::Integer(purple)),
                ("blue", Amf3Value::Integer(blue)),
                ("green", Amf3Value::Integer(green)),
                ("crack", Amf3Value::Integer(0)),
                ("accumulate", Amf3Value::Integer(accum)),
                ("belly_times", Amf3Value::Integer(belly_t)),
                ("belly_num", Amf3Value::Integer(belly_t)),
                ("belly_time", Amf3Value::Integer(now_i32)),
                ("belly_accum", Amf3Value::Integer(5)),
                ("vip_gold_num", Amf3Value::Integer(0)),
                ("gold_times", Amf3Value::Integer(gold_t)),
                ("gold_num", Amf3Value::Integer(gold_t)),
                ("gold_time", Amf3Value::Integer(now_i32)),
                ("place_id", Amf3Value::Integer(place_id)),
                ("level", Amf3Value::Integer(1)),
                ("va_soul", Amf3Value::dense_list([])),
            ]);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("res", res_obj),
                ("convert_rate", Amf3Value::Integer(10)),
                (
                    "belly_cfg",
                    Amf3Value::dense_list([
                        Amf3Value::Integer(10000),
                        Amf3Value::Integer(20000),
                        Amf3Value::Integer(30000),
                        Amf3Value::Integer(40000),
                        Amf3Value::Integer(50000),
                    ]),
                ),
                ("purple", Amf3Value::Integer(purple)),
                ("blue", Amf3Value::Integer(blue)),
                ("green", Amf3Value::Integer(green)),
                ("level", Amf3Value::Integer(1)),
                ("belly_num", Amf3Value::Integer(belly_t)),
                ("belly_time", Amf3Value::Integer(now_i32)),
                ("belly_accum", Amf3Value::Integer(5)),
                ("vip_gold_num", Amf3Value::Integer(0)),
                ("gold_num", Amf3Value::Integer(gold_t)),
                ("gold_time", Amf3Value::Integer(now_i32)),
                ("va_soul", Amf3Value::dense_list([])),
            ])
        }
        (
            "soul",
            "create"
            | "grow"
            | "harvest"
            | "convert"
            | "levelUpSoul"
            | "exchangeItemByGreen"
            | "automatic",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_soul",
                &[
                    "purple",
                    "blue",
                    "green",
                    "accumulate",
                    "belly_times",
                    "gold_times",
                    "place_id",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let mut purple = rows
                .first()
                .and_then(|r| r.get("purple"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1000);
            let mut blue = rows
                .first()
                .and_then(|r| r.get("blue"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1000);
            let mut green = rows
                .first()
                .and_then(|r| r.get("green"))
                .and_then(|v| v.as_i64())
                .unwrap_or(100);
            purple += 100;
            blue += 100;
            green += 20;
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("purple".to_string(), ColumnValue::Int(purple));
            row.insert("blue".to_string(), ColumnValue::Int(blue));
            row.insert("green".to_string(), ColumnValue::Int(green));
            row.insert("accumulate".to_string(), ColumnValue::Int(10));
            row.insert("belly_times".to_string(), ColumnValue::Int(1));
            row.insert("gold_times".to_string(), ColumnValue::Int(0));
            row.insert("place_id".to_string(), ColumnValue::Int(1));
            store.insert_or_update("t_soul", "uid", row, false);
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("purple", Amf3Value::Integer(purple as i32)),
                ("blue", Amf3Value::Integer(blue as i32)),
                ("green", Amf3Value::Integer(green as i32)),
                ("bag", grid.clone()),
                ("grid", grid),
            ])
        }
        // `Smelting` (`legacy-ref/rpcfw/module/smelting/Smelting.class.php:28-178`,
        // `MySmelting.class.php:102-145`, `ModuleEquipment.swf`).
        ("smelting", "getSmeltingInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("smelt_accumulate", Amf3Value::Integer(0)),
                ("last_smelt_time", Amf3Value::Integer(now_i32)),
                ("last_smelt_times", Amf3Value::Integer(5)),
                ("cd_time", Amf3Value::Integer(0)),
                ("gold_artificer_times", Amf3Value::Integer(0)),
                ("gold_artificer_time", Amf3Value::Integer(0)),
                ("artificer_time", Amf3Value::Integer(0)),
                ("artificer_leave_time", Amf3Value::Integer(0)),
                ("smelt_times_1", Amf3Value::Integer(0)),
                ("quality_1", Amf3Value::Integer(1)),
                ("smelt_times_2", Amf3Value::Integer(0)),
                ("quality_2", Amf3Value::Integer(1)),
                (
                    "va_smelt_info",
                    Amf3Value::assoc_map([
                        (
                            "artificers",
                            Amf3Value::assoc_map([
                                ("1", Amf3Value::Integer(1)),
                                ("2", Amf3Value::Integer(1)),
                                ("3", Amf3Value::Integer(1)),
                                ("4", Amf3Value::Integer(1)),
                                ("5", Amf3Value::Integer(1)),
                            ]),
                        ),
                        ("smelt", Amf3Value::dense_list([])),
                        (
                            "integral",
                            Amf3Value::assoc_map([
                                ("red", Amf3Value::Integer(100)),
                                ("purple", Amf3Value::Integer(100)),
                            ]),
                        ),
                    ]),
                ),
                ("status", Amf3Value::Integer(1)),
            ])
        }
        (
            "smelting",
            "smeltingOnce"
            | "smeltingAll"
            | "getSmeltingItem"
            | "integralExchange"
            | "inviteArtificer"
            | "refreshArtificer"
            | "clearCDByGold",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(11609, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("bag", grid.clone()),
                ("grid", grid),
                ("quality", Amf3Value::Integer(5)),
                ("smelt_times", Amf3Value::Integer(1)),
            ])
        }
        // `AllBlue` (`legacy-ref/rpcfw/module/allblue/AllBlue.class.php:32-243`,
        // `AllBlueLogic.php:48-140`, `AllBlueModule.swf`).
        ("allblue", "getAllBlueInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("uid", Amf3Value::Integer(uid)),
                ("bellyTimes", Amf3Value::Integer(5)),
                ("aliveTimes", Amf3Value::Integer(0)),
                ("monster_ary", Amf3Value::dense_list([])),
                ("level", Amf3Value::Integer(1)),
                ("point", Amf3Value::Integer(100)),
                ("monster_id", Amf3Value::Integer(0)),
                ("atkmonster_fail_times", Amf3Value::Integer(0)),
                ("gold_times", Amf3Value::Integer(0)),
                ("collect_times", Amf3Value::Integer(0)),
                ("collect_time", Amf3Value::Integer(0)),
                (
                    "va_belly_times",
                    Amf3Value::assoc_map([
                        ("times", Amf3Value::dense_list([])),
                        ("maxtimes", Amf3Value::dense_list([])),
                    ]),
                ),
            ])
        }
        ("allblue", "getAllBlueLevelInfo") => Amf3Value::assoc_map([
            ("err", Amf3Value::String("ok".to_string())),
            ("ret", Amf3Value::String("ok".to_string())),
            ("level", Amf3Value::Integer(1)),
            ("points", Amf3Value::Integer(100)),
            ("status", Amf3Value::Integer(0)),
            ("queue", Amf3Value::dense_list([])),
            ("fish", Amf3Value::dense_list([])),
        ]),
        ("allblue", "getFarmFishInfo" | "farmFishInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("queue", Amf3Value::dense_list([])),
            ("fish", Amf3Value::dense_list([])),
            (
                "cage",
                Amf3Value::dense_list([
                    Amf3Value::Integer(1),
                    Amf3Value::Integer(1),
                    Amf3Value::Integer(0),
                    Amf3Value::Integer(0),
                ]),
            ),
        ]),
        (
            "allblue",
            "collectAllBule"
            | "atkSeaMonster"
            | "buyDonateItemTimes"
            | "catchFish"
            | "catchKrill"
            | "catchKrills"
            | "donateByGold"
            | "donateByItem"
            | "farmFish"
            | "fishing"
            | "goFriendFishpond"
            | "krillInfo"
            | "openBoot"
            | "openFishQueue"
            | "refreshKrill"
            | "thiefFish"
            | "wishFish",
        ) => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(50_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("err", Amf3Value::String("ok".to_string())),
                ("belly", Amf3Value::Integer(50_000)),
                ("bellyTimes", Amf3Value::Integer(4)),
            ])
        }
        _ => {
            return tb_character_partner::try_dispatch(
                clazz, method, session, actor_slot, store, args, now_unix, now_i32,
            )
            .or_else(|| {
                tb_pet_mount_elves::try_dispatch(
                    clazz, method, session, actor_slot, store, args, now_unix, now_i32,
                )
            })
            .or_else(|| {
                tb_forge_gem_treasure::try_dispatch(
                    clazz, method, session, actor_slot, store, args, now_unix, now_i32,
                )
            })
            .or_else(|| {
                tb_astrolabe_ship_research::try_dispatch(
                    clazz, method, session, actor_slot, store, args, now_unix, now_i32,
                )
            })
            .or_else(|| {
                tb_social_task_hook::try_dispatch(
                    clazz, method, session, actor_slot, store, args, now_unix, now_i32,
                )
            });
        }
    })
}
