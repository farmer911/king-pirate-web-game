//! Bottom Toolbar Submodule: Pet (`petBtn`), Mounts & Spirit/Elves (`spiritBtn`).
//!
//! Covers: `pet.*`, `copet.*`, `ride.*`, `riding.*`, `horsedecoration.*`, `elves.*`, `elvessystem.*`.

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
    let _ = (args, now_unix, now_i32);
    let uid = session
        .uid
        .or_else(|| actor_slot.as_ref().map(|a| a.uid))
        .unwrap_or(20001) as i64;

    Some(match (clazz, method) {
        // STUB: `Pet::openSlot` / `openWarehouseSlot` (`legacy-ref/rpcfw/module/pet/Pet.class.php:35-380`).
        ("pet", "openSlot" | "openWarehouseSlot") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_gold(-20);
            }
            Amf3Value::String("ok".to_string())
        }
        // STUB: `Pet` slot/warehouse/refresh actions (`legacy-ref/rpcfw/module/pet/Pet.class.php:35-380`).
        (
            "pet",
            "equip"
            | "unequip"
            | "setCurPet"
            | "lock"
            | "unlock"
            | "putInWarehouse"
            | "getOutWarehouse"
            | "commitRefresh"
            | "rollbackRefresh",
        ) => Amf3Value::String("ok".to_string()),
        // STUB: `Pet::feed` / `feedAll` / `feedingAuto` (`legacy-ref/rpcfw/module/pet/Pet.class.php:35-380`).
        ("pet", "feed" | "feedAll" | "feedingAuto") => {
            let affected = store.update(
                "t_pet",
                &[
                    ("lv", UpdateOp::Set(ColumnValue::Int(2))),
                    ("exp", UpdateOp::Set(ColumnValue::Int(50))),
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
            );
            if affected == 0 {
                let pet_key = uid * 10_000 + 1_001;
                let mut prow = BTreeMap::new();
                prow.insert("pet_key".to_string(), ColumnValue::Int(pet_key));
                prow.insert("uid".to_string(), ColumnValue::Int(uid));
                prow.insert("egg_type".to_string(), ColumnValue::Int(1));
                prow.insert("pet_id".to_string(), ColumnValue::Int(1));
                prow.insert("pet_tid".to_string(), ColumnValue::Int(1));
                prow.insert("lv".to_string(), ColumnValue::Int(2));
                prow.insert("exp".to_string(), ColumnValue::Int(50));
                prow.insert("know_points".to_string(), ColumnValue::Int(5));
                prow.insert("base_qual".to_string(), ColumnValue::Int(10));
                store.insert_or_update("t_pet", "pet_key", prow, false);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("lv", Amf3Value::Integer(2)),
                ("exp", Amf3Value::Integer(50)),
                ("bag_modify", Amf3Value::dense_list([])),
            ])
        }
        // STUB: `Pet` skill/evolution/qualification actions (`legacy-ref/rpcfw/module/pet/Pet.class.php:35-380`).
        (
            "pet",
            "learnSkill"
            | "forgetSkill"
            | "lockSkill"
            | "unlockSkill"
            | "upvolve"
            | "evolve"
            | "swallow"
            | "wash"
            | "advance"
            | "refreshQualifications",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("know_points", Amf3Value::Integer(5)),
            ("skill_info", Amf3Value::dense_list([])),
        ]),
        // STUB: `Pet::sell` / `reborn` (`legacy-ref/rpcfw/module/pet/Pet.class.php:35-380`).
        ("pet", "sell" | "reborn") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(10_000);
            }
            Amf3Value::String("ok".to_string())
        }
        // STUB: `CoPet` management actions (`legacy-ref/rpcfw/module/copet/CoPet.class.php:25-320`).
        (
            "copet",
            "openSlot"
            | "openWarehouseSlot"
            | "equip"
            | "unequip"
            | "lock"
            | "unlock"
            | "putInWarehouse"
            | "getOutWarehouse"
            | "sell"
            | "commitRefresh"
            | "rollbackRefresh",
        ) => Amf3Value::String("ok".to_string()),
        // STUB: `CoPet` feed/skill/evolve actions (`legacy-ref/rpcfw/module/copet/CoPet.class.php:25-320`).
        (
            "copet",
            "feed"
            | "feedAll"
            | "learnSkill"
            | "refreshQualifications"
            | "swallow"
            | "evolve",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("lv", Amf3Value::Integer(2)),
            ("exp", Amf3Value::Integer(50)),
            ("know_points", Amf3Value::Integer(5)),
            ("skill_info", Amf3Value::dense_list([])),
        ]),
        // STUB: `Ride::feed` / `autoFeed` (`legacy-ref/rpcfw/module/ride/Ride.class.php`).
        ("ride", "feed" | "autoFeed") => {
            let affected = store.update(
                "t_ride",
                &[
                    ("level", UpdateOp::Set(ColumnValue::Int(2))),
                    ("exp", UpdateOp::Set(ColumnValue::Int(50))),
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
            );
            if affected == 0 {
                let mut rrow = BTreeMap::new();
                rrow.insert("uid".to_string(), ColumnValue::Int(uid));
                rrow.insert("cur_ride".to_string(), ColumnValue::Int(1));
                rrow.insert("rides_csv".to_string(), ColumnValue::Text("1".to_string()));
                rrow.insert("level".to_string(), ColumnValue::Int(2));
                rrow.insert("exp".to_string(), ColumnValue::Int(50));
                store.insert_or_update("t_ride", "uid", rrow, false);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("level", Amf3Value::Integer(2)),
                ("exp", Amf3Value::Integer(50)),
                ("bag_modify", Amf3Value::dense_list([])),
            ])
        }
        // STUB: `Ride` state/selection actions (`legacy-ref/rpcfw/module/ride/Ride.class.php`).
        ("ride", "rideState" | "setCurRide" | "showRide" | "activateRide") => {
            Amf3Value::String("ok".to_string())
        }
        // STUB: `HorseDecoration` equip/lock/resolve actions (`legacy-ref/rpcfw/module/horsedecoration/HorseDecoration.class.php:17-41`).
        (
            "horsedecoration",
            "equip" | "unequip" | "setSuit" | "reinforce" | "lock" | "unlock" | "Resolve" | "resolve",
        ) => Amf3Value::String("ok".to_string()),
        // STUB: `HorseDecoration::refresh` / `replace` / `transfer` (`legacy-ref/rpcfw/module/horsedecoration/HorseDecorationLogic.class.php:54-154`).
        ("horsedecoration", "refresh" | "replace" | "transfer") => {
            let cur_gold = actor_slot.as_ref().map(|a| a.gold_num).unwrap_or(0) as i32;
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("success", Amf3Value::String("ok".to_string())),
                ("curgold", Amf3Value::Integer(cur_gold)),
                ("baginfo", Amf3Value::dense_list([])),
                ("refreshinfo", Amf3Value::dense_list([])),
                ("props", Amf3Value::dense_list([])),
            ])
        }
        // STUB: `ElvesSystem` equip/upgrade/skill actions (`legacy-ref/rpcfw/module/elvessystem/ElvesSystem.class.php:20-160`).
        (
            "elvessystem" | "elves",
            "equipElves"
            | "unequipElves"
            | "upgradeElves"
            | "activateElves"
            | "lockSkill"
            | "unlockSkill"
            | "resetElves",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("level", Amf3Value::Integer(2)),
            ("exp", Amf3Value::Integer(50)),
            ("bag", Amf3Value::dense_list([])),
        ]),
        _ => return None,
    })
}
