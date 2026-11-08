//! Bottom Toolbar Submodule: Gem (`stoneBtn`), Strengthen (`strengthenBtn`), Smelting, Treasure & Element.
//!
//! Covers: `forge.*`, `gemmatrix.*`, `treasure.*`, `smelting.*`, `elementsys.*`, `apple.*`.
//!
//! Ground-Truth References:
//! - `legacy-ref/rpcfw/module/forge/Forge.class.php:40-520`
//! - `legacy-ref/rpcfw/module/treasure/Treasure.class.php:35-304`
//! - `legacy-ref/rpcfw/module/smelting/Smelting.class.php:30-179`
//! - `legacy-ref/rpcfw/module/elementsys/ElementSys.class.php:1-38`
//! - `legacy-ref/rpcfw/module/daimonapple/DaimonApple.class.php`

use super::*;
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
    let _ = now_unix;
    let uid = session.uid.unwrap_or(20001) as i64;
    Some(match (clazz, method) {
        // 1. `forge` action RPCs (`legacy-ref/rpcfw/module/forge/Forge.class.php:40-520`)
        (
            "forge",
            "autoReinforce"
            | "reinforce"
            | "reinforceDress"
            | "upgradeDress"
            | "gild"
            | "ungild"
            | "unGild",
        ) => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(-1_000);
            }
            let req_item_id = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            let pbag = load_player_bag_from_store(store, uid);
            let target = pbag
                .grids
                .iter()
                .find(|(_, it)| it.item_id == req_item_id)
                .or_else(|| pbag.grids.iter().next());
            if let Some((&gid, item)) = target {
                let next_lv = (item.reinforce_level as i64) + 1;
                let bag_key = uid * 1000 + gid as i64;
                store.update(
                    "t_bag",
                    &[("reinforce_level", UpdateOp::Set(ColumnValue::Int(next_lv)))],
                    &[("bag_key", WhereCond::Eq(ColumnValue::Int(bag_key)))],
                );
                store.update(
                    "t_item",
                    &[("reinforce_level", UpdateOp::Set(ColumnValue::Int(next_lv)))],
                    &[(
                        "item_id",
                        WhereCond::Eq(ColumnValue::Int(item.item_id as i64)),
                    )],
                );
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("reinforce_num", Amf3Value::Integer(1)),
                ("reinforce_level", Amf3Value::Integer(2)),
                ("cost_belly", Amf3Value::Integer(1000)),
                ("cd_time", Amf3Value::Integer(0)),
                ("bag_modify", Amf3Value::dense_list([])),
            ])
        }
        (
            "forge",
            "enchase"
            | "unEnchase"
            | "autoEnchase"
            | "fuse"
            | "fuseAll"
            | "imprint"
            | "compose"
            | "decompose"
            | "transfer"
            | "potentialTransfer"
            | "potentialityTransfer"
            | "fixedRefresh"
            | "fixedRefreshAffirm"
            | "randRefresh"
            | "randRefreshAffirm"
            | "resetReinforce"
            | "resetReinforceTime",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("res", Amf3Value::String("ok".to_string())),
            ("bag", Amf3Value::dense_list([])),
            ("grid", Amf3Value::dense_list([])),
        ]),
        // 2. `treasure` (`legacy-ref/rpcfw/module/treasure/Treasure.class.php:35-304`, `ExploreModule.swf`, `TreasureUpgrade.swf`)
        (
            "treasure",
            "hunt" | "huntReturn" | "huntTen" | "autoHunt" | "openBox" | "getPrivilege",
        ) => {
            let existing = store.select(
                "t_treasure",
                &[
                    "cur_treasure_level",
                    "hunt_aviable_num",
                    "rob_num",
                    "red_score",
                    "purple_score",
                    "score",
                    "return_score",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let cur_lv = existing
                .first()
                .and_then(|r| r.get("cur_treasure_level"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            let hunt_num = existing
                .first()
                .and_then(|r| r.get("hunt_aviable_num"))
                .and_then(|v| v.as_i64())
                .unwrap_or(15);
            let rob_num = existing
                .first()
                .and_then(|r| r.get("rob_num"))
                .and_then(|v| v.as_i64())
                .unwrap_or(5);
            let red_sc = existing
                .first()
                .and_then(|r| r.get("red_score"))
                .and_then(|v| v.as_i64())
                .unwrap_or(100)
                + 20;
            let purple_sc = existing
                .first()
                .and_then(|r| r.get("purple_score"))
                .and_then(|v| v.as_i64())
                .unwrap_or(100)
                + 20;
            let score = existing
                .first()
                .and_then(|r| r.get("score"))
                .and_then(|v| v.as_i64())
                .unwrap_or(100)
                + 20;
            let return_score = existing
                .first()
                .and_then(|r| r.get("return_score"))
                .and_then(|v| v.as_i64())
                .unwrap_or(100)
                + 20;
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("cur_treasure_level".to_string(), ColumnValue::Int(cur_lv));
            row.insert("hunt_aviable_num".to_string(), ColumnValue::Int(hunt_num));
            row.insert("rob_num".to_string(), ColumnValue::Int(rob_num));
            row.insert("red_score".to_string(), ColumnValue::Int(red_sc));
            row.insert("purple_score".to_string(), ColumnValue::Int(purple_sc));
            row.insert("score".to_string(), ColumnValue::Int(score));
            row.insert("return_score".to_string(), ColumnValue::Int(return_score));
            store.insert_or_update("t_treasure", "uid", row, false);

            let grid = grant_items_to_bag(store, uid, &[(2_214_001, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("map", Amf3Value::Integer(2)),
                ("line", Amf3Value::Integer(1)),
                ("score", Amf3Value::Integer(120)),
                ("return_score", Amf3Value::Integer(120)),
                ("return_tid", Amf3Value::Integer(2_214_001)),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        (
            "treasure",
            "reinforce" | "develop" | "evolve" | "inlay" | "outlay" | "fusion",
        ) => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(-5_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("reinforce_level", Amf3Value::Integer(2)),
                ("bag", Amf3Value::dense_list([])),
                ("grid", Amf3Value::dense_list([])),
            ])
        }
        // 3. `smelting` (`legacy-ref/rpcfw/module/smelting/Smelting.class.php:30-179`, `CraftModule.swf`)
        (
            "smelting",
            "smeltOnce"
            | "smeltTen"
            | "inviteArtificer"
            | "AutoInviteAndSmelt"
            | "receiveItem"
            | "exchangeItem"
            | "activeRing",
        ) => {
            let existing = store.select(
                "t_smelting",
                &["smelt_times", "qual", "artificer"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let smelt_times = existing
                .first()
                .and_then(|r| r.get("smelt_times"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                + 1;
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("smelt_times".to_string(), ColumnValue::Int(smelt_times));
            row.insert("qual".to_string(), ColumnValue::Int(10));
            row.insert("artificer".to_string(), ColumnValue::Int(2));
            store.insert_or_update("t_smelting", "uid", row, false);

            let grid = grant_items_to_bag(store, uid, &[(11_609, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("res", Amf3Value::String("ok".to_string())),
                ("qual", Amf3Value::Integer(10)),
                ("artificer", Amf3Value::Integer(2)),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        // 4. `elementsys` & `apple` (`legacy-ref/rpcfw/module/elementsys/ElementSys.class.php:1-38`, `DaimonApple.class.php`)
        (
            "elementsys",
            "play"
            | "merge"
            | "autoMerge"
            | "equip"
            | "unequip"
            | "upgrade"
            | "exchange"
            | "buyTimes"
            | "buyRefreshTimes",
        ) => {
            let grid = grant_items_to_bag(store, uid, &[(91_001, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("score", Amf3Value::Integer(150)),
                ("point", Amf3Value::Integer(150)),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        (
            "apple" | "daimonapple" | "daimonApple",
            "refine" | "evolve" | "transfer" | "compose" | "upgrade" | "composite" | "split",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("exp", Amf3Value::Integer(100)),
            ("evo_level", Amf3Value::Integer(1)),
            ("bag", Amf3Value::dense_list([])),
        ]),
        _ => return None,
    })
}
