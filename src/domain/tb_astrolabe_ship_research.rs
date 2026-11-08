//! Bottom Toolbar Submodule: Astrolabe (`astrolabeBtn`), Ship (`sailboat.*`) & Research (`studyBtn`).
//!
//! Covers: `astrolabe.*`, `sailboat.*`, `train.*`, `kitchen.*`, `captain.*`, `sciTech.*`, `port.*`.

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
        // `Astrolabe::askBuyStone($type)` (`legacy-ref/rpcfw/module/astrolabe/Astrolabe.class.php:467-489`,
        // `AstrolabeLogic.class.php:913-1028`).
        ("astrolabe", "askBuyStone" | "getStoneFromHarvest") => {
            let buy_type = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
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
            let (ast_lv, mut stone_num, mut belly_count, mut vip_count, exp_time, talent_ast_id) =
                if let Some(r) = rows.first() {
                    (
                        r.get("astrolabe_level").and_then(|v| v.as_i64()).unwrap_or(0),
                        r.get("stone_num").and_then(|v| v.as_i64()).unwrap_or(1000) as i32,
                        r.get("belly_count").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                        r.get("vip_count").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                        r.get("exp_time").and_then(|v| v.as_i64()).unwrap_or(0),
                        r.get("talent_ast_id").and_then(|v| v.as_i64()).unwrap_or(0),
                    )
                } else {
                    (0, 1000, 5, 5, 0, 0)
                };
            match buy_type {
                0 => {
                    if belly_count > 0 {
                        if let Some(actor) = actor_slot.as_mut() {
                            let _ = actor.add_belly(-10_000);
                        }
                        belly_count -= 1;
                        stone_num += 50;
                    }
                }
                1 => {
                    if let Some(actor) = actor_slot.as_mut() {
                        if actor.add_gold(-10) {
                            stone_num += 100;
                        }
                    } else {
                        stone_num += 100;
                    }
                }
                2 => {
                    if vip_count > 0 {
                        vip_count -= 1;
                        stone_num += 100;
                    }
                }
                3 => {
                    if let Some(actor) = actor_slot.as_mut() {
                        if actor.add_gold(-25) {
                            stone_num += 300;
                        }
                    } else {
                        stone_num += 300;
                    }
                }
                _ => {
                    if let Some(actor) = actor_slot.as_mut() {
                        if actor.add_gold(-80) {
                            stone_num += 1000;
                        }
                    } else {
                        stone_num += 1000;
                    }
                }
            }
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("astrolabe_level".to_string(), ColumnValue::Int(ast_lv));
            row.insert("stone_num".to_string(), ColumnValue::Int(stone_num as i64));
            row.insert("belly_count".to_string(), ColumnValue::Int(belly_count as i64));
            row.insert("vip_count".to_string(), ColumnValue::Int(vip_count as i64));
            row.insert("exp_time".to_string(), ColumnValue::Int(exp_time));
            row.insert("talent_ast_id".to_string(), ColumnValue::Int(talent_ast_id));
            store.insert_or_update("t_astrolabe", "uid", row, false);
            Amf3Value::assoc_map([
                ("stone_num", Amf3Value::Integer(stone_num)),
                ("belly_count", Amf3Value::Integer(belly_count)),
                ("vip_count", Amf3Value::Integer(vip_count)),
            ])
        }
        // `Astrolabe::askLevelUpMain` (`legacy-ref/rpcfw/module/astrolabe/Astrolabe.class.php:118-206`).
        ("astrolabe", "askLevelUpMain" | "levelUpMainAstrolabe") => {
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
            let (cur_lv, stone_num, belly_count, vip_count, exp_time, talent_ast_id) =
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
                    (0, 1000, 5, 5, 0, 0)
                };
            let next_lv = cur_lv + 1;
            let new_stone = (stone_num - 20).max(0);
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("astrolabe_level".to_string(), ColumnValue::Int(next_lv as i64));
            row.insert("stone_num".to_string(), ColumnValue::Int(new_stone as i64));
            row.insert("belly_count".to_string(), ColumnValue::Int(belly_count as i64));
            row.insert("vip_count".to_string(), ColumnValue::Int(vip_count as i64));
            row.insert("exp_time".to_string(), ColumnValue::Int(exp_time as i64));
            row.insert("talent_ast_id".to_string(), ColumnValue::Int(talent_ast_id as i64));
            store.insert_or_update("t_astrolabe", "uid", row, false);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("astrolabe_level", Amf3Value::Integer(next_lv.max(2))),
                ("basic_ast_lev", Amf3Value::Integer(next_lv)),
                ("stone_num", Amf3Value::Integer(new_stone)),
                ("activeTray", Amf3Value::dense_list([])),
                ("activeStart", Amf3Value::dense_list([])),
                ("can_get_exp", Amf3Value::Integer(if exp_time == 0 { 1 } else { 0 })),
            ])
        }
        // `Astrolabe::askObtainTodayExp` (`legacy-ref/rpcfw/module/astrolabe/Astrolabe.class.php:494-553`).
        ("astrolabe", "askObtainTodayExp") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_astrolabe",
                &[
                    "astrolabe_level",
                    "stone_num",
                    "belly_count",
                    "vip_count",
                    "talent_ast_id",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (cur_lv, stone_num, belly_count, vip_count, talent_ast_id) =
                if let Some(r) = rows.first() {
                    (
                        r.get("astrolabe_level").and_then(|v| v.as_i64()).unwrap_or(1),
                        r.get("stone_num").and_then(|v| v.as_i64()).unwrap_or(1000),
                        r.get("belly_count").and_then(|v| v.as_i64()).unwrap_or(5),
                        r.get("vip_count").and_then(|v| v.as_i64()).unwrap_or(5),
                        r.get("talent_ast_id").and_then(|v| v.as_i64()).unwrap_or(0),
                    )
                } else {
                    (1, 1000, 5, 5, 0)
                };
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("astrolabe_level".to_string(), ColumnValue::Int(cur_lv));
            row.insert("stone_num".to_string(), ColumnValue::Int(stone_num));
            row.insert("belly_count".to_string(), ColumnValue::Int(belly_count));
            row.insert("vip_count".to_string(), ColumnValue::Int(vip_count));
            row.insert("exp_time".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("talent_ast_id".to_string(), ColumnValue::Int(talent_ast_id));
            store.insert_or_update("t_astrolabe", "uid", row, false);
            let add_exp = 10_000i32;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_experience(add_exp as i64);
            }
            let user_lv = actor_slot.as_ref().map_or(1, |a| a.level as i32);
            let cur_exp = actor_slot.as_ref().map_or(add_exp, |a| a.experience_num as i32);
            Amf3Value::assoc_map([
                ("curuserlevel", Amf3Value::Integer(user_lv)),
                ("add_exp", Amf3Value::Integer(add_exp)),
                ("cur_exp", Amf3Value::Integer(cur_exp)),
            ])
        }
        // Remaining `Astrolabe` action RPCs (`legacy-ref/rpcfw/module/astrolabe/Astrolabe.class.php:212-701`).
        (
            "astrolabe",
            "levelUpCons"
            | "activeTalentAstrolabe"
            | "switchSkill"
            | "resetAstrolabe"
            | "askLevelUpCons"
            | "askEquipTalentAst"
            | "askSwitchTalentAst"
            | "askUnEquipTalentAst"
            | "resetTalentAst",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_astrolabe",
                &["stone_num"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let stone_num = rows
                .first()
                .and_then(|r| r.get("stone_num"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1000) as i32;
            let ast_id = args.first().and_then(|v| v.as_i64()).unwrap_or(2) as i32;
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("astrolabe_level", Amf3Value::Integer(2)),
                ("stone_num", Amf3Value::Integer(stone_num)),
                ("newLevel", Amf3Value::Integer(1)),
                ("activeTray", Amf3Value::dense_list([])),
                ("activeStart", Amf3Value::dense_list([])),
                ("skill_stat", Amf3Value::Integer(1)),
                ("talent_ast_id", Amf3Value::Integer(ast_id)),
                ("cons_status", Amf3Value::dense_list([])),
                ("cons_lev", Amf3Value::dense_list([])),
                ("baginfo", Amf3Value::dense_list([])),
            ])
        }
        // `Sailboat` action RPCs (`legacy-ref/rpcfw/module/sailboat/Sailboat.class.php:30-280`,
        // `SailboatLogic.class.php:40-310`, `SailboatModule.swf`).
        (
            "sailboat",
            "upgradeCabin"
            | "openNewCabin"
            | "clearBuildListCdByGold"
            | "openNewBuildList"
            | "equipItem"
            | "ActiveItem"
            | "activeItem"
            | "EquipSkill"
            | "equipSkill"
            | "upgradeFigurehead",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("level", Amf3Value::Integer(2)),
        ]),
        // `SciTech` action RPCs (`legacy-ref/rpcfw/module/scitech/SciTech.class.php:20-120`,
        // `SciTechLogic.class.php:27-160`, `ResearchModule.swf`).
        ("sciTech", "plusSciTechLv" | "clearCdTime" | "openCdSlot") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(-1_000);
            }
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("lv".to_string(), ColumnValue::Int(2));
            row.insert("cd_time".to_string(), ColumnValue::Int(0));
            store.insert_or_update("t_scitech", "uid", row, false);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("lv", Amf3Value::Integer(2)),
                ("cd_time", Amf3Value::Integer(0)),
                ("cd_status", Amf3Value::String("F".to_string())),
            ])
        }
        // `Train` action RPCs (`legacy-ref/rpcfw/module/train/Train.class.php:20-180`,
        // `TrainLogic.class.php:29-210`).
        (
            "train",
            "startTrain"
            | "stopTrain"
            | "rapidByGold"
            | "changeTrainMode"
            | "openTrainSlot"
            | "brushTurret"
            | "rapidHero",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("train_slots", Amf3Value::Integer(3)),
            ("exp", Amf3Value::Integer(10_000)),
        ]),
        // `Captain` action RPCs (`legacy-ref/rpcfw/module/captain/Captain.class.php:20-95`,
        // `CaptainLogic.class.php:28-120`).
        ("captain", "answer" | "skipQuestion") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(10_000);
                let _ = actor.add_experience(5_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("belly", Amf3Value::Integer(10_000)),
                ("exp", Amf3Value::Integer(5_000)),
                ("fatigue", Amf3Value::Integer(1)),
            ])
        }
        // `Kitchen` action RPCs (`legacy-ref/rpcfw/module/kitchen/Kitchen.class.php:20-140`,
        // `KitchenLogic.class.php:34-180`).
        ("kitchen", "beCooked" | "order" | "goldCook" | "clearCookCd" | "placeOrder") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(15_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("belly", Amf3Value::Integer(15_000)),
                ("cook_times", Amf3Value::Integer(1)),
            ])
        }
        // `Port` action RPCs (`legacy-ref/rpcfw/module/port/Port.class.php:20-210`,
        // `PortLogic.class.php:30-260`).
        (
            "port",
            "enterPort"
            | "leavePort"
            | "moveInPort"
            | "enterPortResource"
            | "leavePortResource"
            | "excavateResource"
            | "plunderResource"
            | "givenUpResource",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("err", Amf3Value::String("ok".to_string())),
        ]),
        _ => return None,
    })
}
