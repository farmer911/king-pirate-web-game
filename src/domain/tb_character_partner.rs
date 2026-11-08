//! Bottom Toolbar Submodule: Character (`personBtn`), Partner (`partnerBtn`) & Formation (`formationBtn`).
//!
//! Covers: `dress.*`, `propertylock.*`, `achievements.*`, `title.*`, `goodwill.*`,
//! `haki.*`, `soul.*`, `seasoul.*`, `formation.*`, and `hero.*` equipment/upgrade actions.

use crate::actor::PlayerSessionActor;
use crate::amf3::Amf3Value;
use crate::data::{ColumnValue, DataStore, UpdateOp, WhereCond};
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
    let _ = (now_unix, now_i32);
    Some(match (clazz, method) {
        // 1. Hero equipment & progression RPCs (`legacy-ref/rpcfw/module/hero/Hero.class.php:120-760`).
        (
            "hero",
            "addArming" | "addTreasure" | "addDress" | "addJewelry" | "addElement",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let hid = args
                .first()
                .and_then(|v| v.as_i64())
                .filter(|&v| v > 0)
                .unwrap_or(uid * 100 + 1);
            let item_id = args
                .get(2)
                .or_else(|| args.get(1))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let _ = (hid, item_id);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("bag_modify", Amf3Value::dense_list([])),
                ("grid", Amf3Value::dense_list([])),
            ])
        }
        (
            "hero",
            "removeArming"
            | "removeTreasure"
            | "removeDress"
            | "removeJewelry"
            | "removeElement"
            | "removeBestArming",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("bag_modify", Amf3Value::dense_list([])),
            ("grid", Amf3Value::dense_list([])),
        ]),
        (
            "hero",
            "equipBestArming" | "equipBestJewelry" | "equipBestElement",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("bag_modify", Amf3Value::dense_list([])),
        ]),
        (
            "hero",
            "rebirth"
            | "transfer"
            | "openTalent"
            | "activeMasterTalent"
            | "equipMasterTalent"
            | "breakHtid",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let hid = args
                .first()
                .and_then(|v| v.as_i64())
                .filter(|&v| v > 0)
                .unwrap_or(uid * 100 + 1);
            let col = match method {
                "rebirth" => "rebirth_num",
                "transfer" => "transfer_num",
                _ => "level",
            };
            let updated = store.update(
                "t_hero",
                &[(col, UpdateOp::Inc(1)), ("level", UpdateOp::Inc(1))],
                &[("hid", WhereCond::Eq(ColumnValue::Int(hid)))],
            );
            if updated == 0 {
                let updated_uid = store.update(
                    "t_hero",
                    &[(col, UpdateOp::Inc(1)), ("level", UpdateOp::Inc(1))],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                );
                if updated_uid == 0 {
                    let mut row = BTreeMap::new();
                    row.insert("hid".to_string(), ColumnValue::Int(hid));
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("htid".to_string(), ColumnValue::Int(11002));
                    row.insert("level".to_string(), ColumnValue::Int(2));
                    row.insert("rebirth_num".to_string(), ColumnValue::Int(1));
                    row.insert("transfer_num".to_string(), ColumnValue::Int(1));
                    store.insert_or_update("t_hero", "hid", row, false);
                }
            }
            Amf3Value::String("ok".to_string())
        }

        // 2. Goodwill RPCs (`legacy-ref/rpcfw/module/goodwill/Goodwill.class.php:20-120`, `Hero.class.php`).
        (
            "hero" | "goodwill",
            "addGoodwillByItem" | "addGoodwillByGold" | "heritageGoodwill" | "sendAllGift",
        ) => {
            if method == "addGoodwillByGold" {
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_gold(-10);
                }
            }
            let uid = session.uid.unwrap_or(20001) as i64;
            let hid = args
                .first()
                .and_then(|v| v.as_i64())
                .filter(|&v| v > 0)
                .unwrap_or(uid * 100 + 1);
            let updated = store.update(
                "t_hero",
                &[("goodwill_exp", UpdateOp::Inc(100))],
                &[("hid", WhereCond::Eq(ColumnValue::Int(hid)))],
            );
            if updated == 0 {
                let updated_uid = store.update(
                    "t_hero",
                    &[("goodwill_exp", UpdateOp::Inc(100))],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                );
                if updated_uid == 0 {
                    let mut row = BTreeMap::new();
                    row.insert("hid".to_string(), ColumnValue::Int(hid));
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("htid".to_string(), ColumnValue::Int(11002));
                    row.insert("level".to_string(), ColumnValue::Int(1));
                    row.insert("goodwill_exp".to_string(), ColumnValue::Int(100));
                    store.insert_or_update("t_hero", "hid", row, false);
                }
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("exp", Amf3Value::Integer(100)),
                ("level", Amf3Value::Integer(2)),
            ])
        }

        // 3. Dress, PropertyLock, Achievements & Title RPCs
        // (`legacy-ref/rpcfw/module/dress/Dress.class.php`, `Achievements.class.php`).
        (
            "dress",
            "activeRule" | "ActiveRule" | "changeCurCollect" | "reinforce" | "compose",
        ) => Amf3Value::String("ok".to_string()),
        (
            "propertylock",
            "lock" | "unlock" | "setPass" | "modifyPass" | "resetPass",
        ) => Amf3Value::String("ok".to_string()),
        (
            "achievements",
            "getShowName"
            | "getTesting"
            | "getAchieveList"
            | "getShowAchievements"
            | "getAchievementsByIDs"
            | "getLatestAchievements"
            | "getAchievementsPointsByType"
            | "getLastOnlineAchievements"
            | "getKeepOnlineAchievements"
            | "getNameList",
        ) => Amf3Value::dense_list([]),
        ("achievements", "getAchievementPoints" | "getCurrentShowTitleID") => {
            Amf3Value::Integer(0)
        }
        ("achievements", "isCurrentTitleCanHide") => Amf3Value::Bool(true),
        ("achievements", "setShowName" | "fetchPrize" | "setShowAchievement") => {
            Amf3Value::String("ok".to_string())
        }

        // 4. Soul RPCs (`legacy-ref/rpcfw/module/soul/Soul.class.php:24-180`).
        (
            "soul",
            "create"
            | "createWithBelly"
            | "createWithGold"
            | "grow"
            | "eat"
            | "move"
            | "sell"
            | "merge"
            | "lock"
            | "unlock"
            | "equip"
            | "unequip",
        ) => {
            if method == "createWithBelly" {
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(-10_000);
                }
            } else if method == "createWithGold" {
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_gold(-20);
                }
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("va_soul", Amf3Value::dense_list([])),
                ("gold_soul", Amf3Value::Integer(1)),
                ("purple_soul", Amf3Value::Integer(10)),
            ])
        }

        // 5. Seasoul & Haki RPCs (`legacy-ref/rpcfw/module/seasoul/Seasoul.class.php`, `Haki.class.php`).
        (
            "seasoul",
            "openStarfish" | "openPalace" | "switchCombination",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("id", Amf3Value::Integer(1)),
        ]),
        (
            "haki",
            "convert" | "openHakiScene" | "levelupHaki",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("haki", Amf3Value::Integer(100)),
        ]),

        _ => return None,
    })
}
