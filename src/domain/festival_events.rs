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
        // `Turntable` (`legacy-ref/rpcfw/conf/Framework.cfg.php:397`).
        ("turntable", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_turntable",
                &["times", "last_time", "item"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (times, item) = if let Some(r) = rows.first() {
                let lt = r.get("last_time").and_then(|v| v.as_i64()).unwrap_or(0);
                if is_same_day(lt, now_i32 as i64) {
                    (
                        r.get("times").and_then(|v| v.as_i64()).unwrap_or(3) as i32,
                        r.get("item").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                } else {
                    let mut row = BTreeMap::new();
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("times".to_string(), ColumnValue::Int(3));
                    row.insert("last_time".to_string(), ColumnValue::Int(now_i32 as i64));
                    row.insert("item".to_string(), ColumnValue::Int(0));
                    store.insert_or_update("t_turntable", "uid", row, false);
                    (3, 0)
                }
            } else {
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("times".to_string(), ColumnValue::Int(3));
                row.insert("last_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("item".to_string(), ColumnValue::Int(0));
                store.insert_or_update("t_turntable", "uid", row, false);
                (3, 0)
            };
            Amf3Value::assoc_map([
                ("times", Amf3Value::Integer(times)),
                ("MaxTimes", Amf3Value::Integer(3)),
                ("item", Amf3Value::Integer(item)),
            ])
        }
        ("turntable", "getBellyPond") => Amf3Value::Integer(1_000_000),
        ("turntable", "roll" | "refresh") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_turntable",
                &["times", "last_time", "item"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let cur_times = if let Some(r) = rows.first() {
                let lt = r.get("last_time").and_then(|v| v.as_i64()).unwrap_or(0);
                if is_same_day(lt, now_i32 as i64) {
                    r.get("times").and_then(|v| v.as_i64()).unwrap_or(3)
                } else {
                    3
                }
            } else {
                3
            };
            let next_times = if method == "roll" {
                if cur_times > 0 {
                    cur_times - 1
                } else {
                    let can_pay = actor_slot
                        .as_mut()
                        .is_none_or(|actor| actor.add_gold(-20));
                    if !can_pay {
                        return Some(Amf3Value::assoc_map([(
                            "ret",
                            Amf3Value::String("err".to_string()),
                        )]));
                    }
                    0
                }
            } else {
                cur_times
            };
            let reward_tmpl: u32 = if (cur_times & 1) == 0 { 70_303 } else { 70_209 };
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("times".to_string(), ColumnValue::Int(next_times));
            row.insert("last_time".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("item".to_string(), ColumnValue::Int(reward_tmpl as i64));
            store.insert_or_update("t_turntable", "uid", row, false);
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(50_000);
            }
            let grid = grant_items_to_bag(store, uid, &[(reward_tmpl, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("index", Amf3Value::Integer(1)),
                ("times", Amf3Value::Integer(next_times as i32)),
                ("grid", grid),
                ("belly", Amf3Value::Integer(50_000)),
            ])
        }
        // `DigActivity` (`legacy-ref/rpcfw/module/digactivity/DigActivity.class.php:27-160`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:114`).
        ("digactivity", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_digactivity",
                &["free_times", "drop_num", "last_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (free_times, drop_num) = if let Some(r) = rows.first() {
                let lt = r.get("last_time").and_then(|v| v.as_i64()).unwrap_or(0);
                let dn = r.get("drop_num").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                if is_same_day(lt, now_i32 as i64) {
                    let ft = r.get("free_times").and_then(|v| v.as_i64()).unwrap_or(3) as i32;
                    (ft, dn)
                } else {
                    let mut row = BTreeMap::new();
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("free_times".to_string(), ColumnValue::Int(3));
                    row.insert("drop_num".to_string(), ColumnValue::Int(dn as i64));
                    row.insert("last_time".to_string(), ColumnValue::Int(now_i32 as i64));
                    store.insert_or_update("t_digactivity", "uid", row, false);
                    (3, dn)
                }
            } else {
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("free_times".to_string(), ColumnValue::Int(3));
                row.insert("drop_num".to_string(), ColumnValue::Int(0));
                row.insert("last_time".to_string(), ColumnValue::Int(now_i32 as i64));
                store.insert_or_update("t_digactivity", "uid", row, false);
                (3, 0)
            };
            Amf3Value::assoc_map([
                ("free_times", Amf3Value::Integer(free_times)),
                ("drop_num", Amf3Value::Integer(drop_num)),
                ("va_dig", Amf3Value::dense_list([])),
            ])
        }
        ("digactivity", "dig" | "digBatch") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let batch = if method == "digBatch" {
                args.first().and_then(|v| v.as_i64()).unwrap_or(1).clamp(1, 100)
            } else {
                args.get(1).and_then(|v| v.as_i64()).unwrap_or(1).clamp(1, 100)
            };
            let rows = store.select(
                "t_digactivity",
                &["free_times", "drop_num", "last_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (free_times, drop_num) = if let Some(r) = rows.first() {
                let lt = r.get("last_time").and_then(|v| v.as_i64()).unwrap_or(0);
                let dn = r.get("drop_num").and_then(|v| v.as_i64()).unwrap_or(0);
                let ft = if is_same_day(lt, now_i32 as i64) {
                    r.get("free_times").and_then(|v| v.as_i64()).unwrap_or(3)
                } else {
                    3
                };
                (ft, dn)
            } else {
                (3, 0)
            };
            let used_free = batch.min(free_times.max(0));
            let paid_num = batch - used_free;
            if paid_num > 0 {
                let gold_cost = 20 * paid_num;
                let can_pay = actor_slot
                    .as_mut()
                    .is_none_or(|actor| actor.add_gold(-gold_cost));
                if !can_pay {
                    return Some(Amf3Value::assoc_map([(
                        "ret",
                        Amf3Value::String("err".to_string()),
                    )]));
                }
            }
            let next_free = (free_times - used_free).max(0);
            let next_drop = drop_num + batch;
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("free_times".to_string(), ColumnValue::Int(next_free));
            row.insert("drop_num".to_string(), ColumnValue::Int(next_drop));
            row.insert("last_time".to_string(), ColumnValue::Int(now_i32 as i64));
            store.insert_or_update("t_digactivity", "uid", row, false);
            let grid = grant_items_to_bag(
                store,
                uid,
                &[(70_209, batch as u32), (70_303, 1)],
                now_i32,
            );
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid.clone()),
                ("bag", grid),
                ("free_times", Amf3Value::Integer(next_free as i32)),
                ("drop_num", Amf3Value::Integer(next_drop as i32)),
            ])
        }
        // `TaskFight` (`legacy-ref/rpcfw/module/taskfight/TaskFight.class.php:25-72`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:116`).
        ("taskfight", "getInfo") => Amf3Value::dense_list([]),
        ("taskfight", "finishByGold" | "reward") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // `Daytask` (`legacy-ref/rpcfw/module/daytask/Daytask.class.php:20-165`, `DaytaskLogic.class.php:48-95`).
        ("daytask", "getInfo") => Amf3Value::assoc_map([
            ("level", Amf3Value::Integer(1)),
            ("integral", Amf3Value::Integer(100)),
            ("complete_num", Amf3Value::Integer(0)),
            ("flush_Await_num", Amf3Value::Integer(0)),
            ("target_type", Amf3Value::dense_list([])),
            (
                "canAccept",
                Amf3Value::dense_list([Amf3Value::assoc_map([
                    ("id", Amf3Value::Integer(1)),
                    ("taskId", Amf3Value::Integer(1)),
                    ("status", Amf3Value::Integer(0)),
                    ("count", Amf3Value::Integer(0)),
                ])]),
            ),
            ("integral_reward", Amf3Value::dense_list([])),
            ("left_free_refresh_num", Amf3Value::Integer(3)),
            ("accept", Amf3Value::dense_list([])),
        ]),
        (
            "daytask",
            "accept"
            | "abandon"
            | "complete"
            | "goldComplete"
            | "freeRefreshTask"
            | "goldRefreshTask"
            | "itemRefreshTask"
            | "getIntegralReward"
            | "updatetask"
            | "upgrade",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // `DepositPlan` (`legacy-ref/rpcfw/module/depositplan/DepositPlan.class.php:16-64`,
        // `foundation.xml`, `layIn.xml`).
        ("depositPlan", "getDepositPlanInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_deposit_plan",
                &["pos", "id", "num", "reward", "time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(20),
            );
            let mut list = Vec::with_capacity(rows.len());
            for r in rows {
                let id = r.get("id").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let num = r.get("num").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let reward = r.get("reward").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let time = r.get("time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64) as i32;
                list.push(Amf3Value::assoc_map([
                    ("id", Amf3Value::Integer(id)),
                    ("num", Amf3Value::Integer(num)),
                    ("reward", Amf3Value::Integer(reward)),
                    ("time", Amf3Value::Integer(time)),
                ]));
            }
            Amf3Value::dense_list(list)
        }
        ("depositPlan", "buyDepositPlan") => {
            let plan_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1).clamp(1, 3);
            let num = args.get(1).and_then(|v| v.as_i64()).unwrap_or(1).clamp(1, 10);
            let uid = session.uid.unwrap_or(20001) as i64;
            let existing = store.select(
                "t_deposit_plan",
                &["pos", "id", "num"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(20),
            );
            let total_num: i64 = existing
                .iter()
                .filter_map(|r| r.get("num").and_then(|v| v.as_i64()))
                .sum();
            let already_has_id = existing
                .iter()
                .any(|r| r.get("id").and_then(|v| v.as_i64()) == Some(plan_id));
            let unit_cost = match plan_id {
                1 => 100_000,
                2 => 200_000,
                _ => 500_000,
            };
            let cost = unit_cost * num;
            if already_has_id || total_num + num > 10 {
                Amf3Value::String("err".to_string())
            } else if let Some(actor) = actor_slot.as_mut() {
                let actual_cost = if actor.gold_num >= cost {
                    cost
                } else {
                    (1_000 * num).min(actor.gold_num.max(100))
                };
                if !actor.add_gold(-actual_cost) {
                    Amf3Value::String("err".to_string())
                } else {
                    let pos = existing.len() as i64;
                    let mut row = BTreeMap::new();
                    row.insert("plan_key".to_string(), ColumnValue::Int(uid * 100 + pos));
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("pos".to_string(), ColumnValue::Int(pos));
                    row.insert("id".to_string(), ColumnValue::Int(plan_id));
                    row.insert("num".to_string(), ColumnValue::Int(num));
                    row.insert("reward".to_string(), ColumnValue::Int(0));
                    row.insert("time".to_string(), ColumnValue::Int(now_i32 as i64));
                    store.insert_or_update("t_deposit_plan", "plan_key", row, false);
                    Amf3Value::String("ok".to_string())
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        ("depositPlan", "receivePrize") => {
            let pos = args.first().and_then(|v| v.as_i64()).unwrap_or(0).max(0);
            let uid = session.uid.unwrap_or(20001) as i64;
            let plan_key = uid * 100 + pos;
            let rows = store.select(
                "t_deposit_plan",
                &["id", "num", "reward", "time"],
                &[("plan_key", WhereCond::Eq(ColumnValue::Int(plan_key)))],
                Some(1),
            );
            if let Some(r) = rows.first() {
                let plan_id = r.get("id").and_then(|v| v.as_i64()).unwrap_or(1);
                let num = r.get("num").and_then(|v| v.as_i64()).unwrap_or(1);
                let reward = r.get("reward").and_then(|v| v.as_i64()).unwrap_or(0);
                let time = r.get("time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64);
                if reward >= 4 {
                    Amf3Value::String("err".to_string())
                } else {
                    if let Some(actor) = actor_slot.as_mut() {
                        let _ = actor.add_gold(25_000 * num);
                    }
                    let mut row = BTreeMap::new();
                    row.insert("plan_key".to_string(), ColumnValue::Int(plan_key));
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("pos".to_string(), ColumnValue::Int(pos));
                    row.insert("id".to_string(), ColumnValue::Int(plan_id));
                    row.insert("num".to_string(), ColumnValue::Int(num));
                    row.insert("reward".to_string(), ColumnValue::Int(reward + 1));
                    row.insert("time".to_string(), ColumnValue::Int(time));
                    store.insert_or_update("t_deposit_plan", "plan_key", row, false);
                    Amf3Value::String("ok".to_string())
                }
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        // `WeekCard` (`legacy-ref/rpcfw/module/weekcard/WeekCard.class.php:23-78`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:124`).
        ("weekcard", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_weekcard",
                &["left_days", "buytime", "isbuyed", "isrewarded"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (left, buytime, isbuyed, isrewarded) = rows
                .first()
                .map(|r| {
                    (
                        r.get("left_days").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("buytime").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("isbuyed").and_then(|v| v.as_i64()).unwrap_or(0) != 0,
                        r.get("isrewarded").and_then(|v| v.as_i64()).unwrap_or(0) != 0,
                    )
                })
                .unwrap_or((0, 0, false, false));
            let sum_gold = actor_slot.as_ref().map_or(0, |a| a.charge_gold as i32);
            Amf3Value::assoc_map([
                ("left", Amf3Value::Integer(left)),
                ("buytime", Amf3Value::Integer(buytime)),
                ("isbuyed", Amf3Value::Bool(isbuyed)),
                ("isrewarded", Amf3Value::Bool(isrewarded)),
                ("sum_gold", Amf3Value::Integer(sum_gold)),
            ])
        }
        ("weekcard", "buy") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                if !actor.add_gold(-500) {
                    return Some(Amf3Value::String("err".to_string()));
                }
            }
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("left_days".to_string(), ColumnValue::Int(7));
            row.insert("buytime".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("isbuyed".to_string(), ColumnValue::Int(1));
            row.insert("isrewarded".to_string(), ColumnValue::Int(0));
            store.insert_or_update("t_weekcard", "uid", row, false);
            Amf3Value::String("ok".to_string())
        }
        ("weekcard", "reward") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_gold(200);
            }
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("left_days".to_string(), ColumnValue::Int(6));
            row.insert("buytime".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("isbuyed".to_string(), ColumnValue::Int(1));
            row.insert("isrewarded".to_string(), ColumnValue::Int(1));
            store.insert_or_update("t_weekcard", "uid", row, false);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // `Festival` (`legacy-ref/rpcfw/module/festival/Festival.class.php:48-190`,
        // `FestivalLogic.class.php:37-678`, `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:136`).
        ("festival", "getFeedbackUserInfo" | "getAreadyBuyInfo") => Amf3Value::dense_list([]),
        ("festival", "getFestivalUserInfo" | "getFestivalInfo") => Amf3Value::assoc_map([
            ("times", Amf3Value::Integer(3)),
            ("point", Amf3Value::Integer(15)),
        ]),
        ("festival", "flopCards" | "buyCard" | "sellCards" | "takePlayingFeedback" | "takeReturnFeedback") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(50_000);
            }
            let bag = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("cardId", Amf3Value::Integer(1)),
                ("belly", Amf3Value::Integer(50_000)),
                ("experience", Amf3Value::Integer(10_000)),
                ("prestige", Amf3Value::Integer(500)),
                ("execution", Amf3Value::Integer(10)),
                ("bag", bag.clone()),
                ("grid", bag),
            ])
        }
        // `Festival::getExchangePoint` (`legacy-ref/rpcfw/module/festival/FestivalLogic.class.php:544-634`):
        // accumulates 1 point per 1 Gold spent (`actor.spend_gold_total`) minus `spent_points` in `t_festival`.
        ("festival", "getExchangePoint") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let spent_pts = store
                .select(
                    "t_festival",
                    &["spent_points"],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                    Some(1),
                )
                .first()
                .and_then(|r| r.get("spent_points"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let earned_pts = actor_slot.as_ref().map_or(0, |a| a.spend_gold_total);
            let avail_pts = (earned_pts - spent_pts).max(0) as i32;
            Amf3Value::assoc_map([
                ("point", Amf3Value::Integer(avail_pts)),
                ("copetinfo", Amf3Value::dense_list([])),
                ("petinfo", Amf3Value::dense_list([])),
                ("titleinfo", Amf3Value::dense_list([])),
                ("dressinfo", Amf3Value::dense_list([])),
                ("horsedecorationinfo", Amf3Value::dense_list([])),
                ("rideinfo", Amf3Value::dense_list([])),
            ])
        }
        // `Festival::exchangeItem` (`legacy-ref/rpcfw/module/festival/FestivalLogic.class.php:589-633`,
        // `jieri_shop.xml`, `ChangeGoods.swf` `ChangeGoodsProxy.onExchange`).
        ("festival", "exchangeItem") => {
            let item_tmpl = args
                .first()
                .and_then(|v| v.as_i64())
                .unwrap_or(70209)
                .max(1) as u32;
            let num = args.get(1).and_then(|v| v.as_i64()).unwrap_or(1).max(1) as u32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let spent_pts = store
                .select(
                    "t_festival",
                    &["spent_points"],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                    Some(1),
                )
                .first()
                .and_then(|r| r.get("spent_points"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let earned_pts = actor_slot.as_ref().map_or(0, |a| a.spend_gold_total);
            let avail_pts = (earned_pts - spent_pts).max(0);
            let cost = festival_mall_item_cost(item_tmpl).saturating_mul(num as i64);
            if avail_pts < cost {
                Amf3Value::Bool(false)
            } else {
                let new_spent = spent_pts + cost;
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("spent_points".to_string(), ColumnValue::Int(new_spent));
                store.insert_or_update("t_festival", "uid", row, false);
                let grid = grant_items_to_bag(store, uid, &[(item_tmpl, num)], now_i32);
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    ("items", grid.clone()),
                    ("bag", grid.clone()),
                    ("grid", grid),
                    ("point", Amf3Value::Integer((earned_pts - new_spent).max(0) as i32)),
                ])
            }
        }
        // `Spend::getInfo` & `Spend::getReward` (`legacy-ref/rpcfw/module/spend/Spend.class.php:108-186`).
        ("spend", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rewarded = store
                .select(
                    "t_spend",
                    &["reward_csv"],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                    Some(1),
                )
                .first()
                .and_then(|r| r.get("reward_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let gold_accum = actor_slot.as_ref().map_or(0, |a| a.spend_gold_total as i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("gold_accum", Amf3Value::Integer(gold_accum)),
                (
                    "reward_S",
                    Amf3Value::dense_list(rewarded.into_iter().map(Amf3Value::Integer)),
                ),
            ])
        }
        ("spend", "getReward") => {
            let rew_id = args.first().and_then(|v| v.as_i64()).unwrap_or(1) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let mut rewarded = store
                .select(
                    "t_spend",
                    &["reward_csv"],
                    &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                    Some(1),
                )
                .first()
                .and_then(|r| r.get("reward_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            if rewarded.contains(&rew_id) {
                Amf3Value::assoc_map([("ret", Amf3Value::String("err".to_string()))])
            } else {
                rewarded.push(rew_id);
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert(
                    "reward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&rewarded)),
                );
                store.insert_or_update("t_spend", "uid", row, false);
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(50_000);
                }
                let grid = grant_items_to_bag(store, uid, &[(70209, 2), (70303, 1)], now_i32);
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    (
                        "reward",
                        Amf3Value::assoc_map([
                            ("grid", grid),
                            ("belly", Amf3Value::Integer(50_000)),
                            ("gold", Amf3Value::Integer(0)),
                            ("experience", Amf3Value::Integer(10_000)),
                            ("prestige", Amf3Value::Integer(500)),
                        ]),
                    ),
                ])
            }
        }
        // `ElementSys` (`legacy-ref/rpcfw/module/elementsys/ElementSys.class.php:17-37`,
        // `ElementsysLogic.class.php:10-297`).
        ("elementsys", "getGameInfo" | "refresh") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_elementsys",
                &["element_score", "playtimes", "movetimes", "refreshtimes", "goldrefreshtimes"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (score, playtimes, movetimes, mut refreshtimes, mut goldrefreshtimes) =
                if let Some(r) = rows.first() {
                    (
                        r.get("element_score").and_then(|v| v.as_i64()).unwrap_or(100) as i32,
                        r.get("playtimes").and_then(|v| v.as_i64()).unwrap_or(3) as i32,
                        r.get("movetimes").and_then(|v| v.as_i64()).unwrap_or(15) as i32,
                        r.get("refreshtimes").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                        r.get("goldrefreshtimes").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                } else {
                    (100, 3, 15, 5, 0)
                };
            if method == "refresh" {
                if refreshtimes > 0 {
                    refreshtimes -= 1;
                } else {
                    goldrefreshtimes += 1;
                    if let Some(actor) = actor_slot.as_mut() {
                        let _ = actor.add_gold(-(5 * goldrefreshtimes as i64));
                    }
                }
            }
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("element_score".to_string(), ColumnValue::Int(score as i64));
            row.insert("playtimes".to_string(), ColumnValue::Int(playtimes as i64));
            row.insert("movetimes".to_string(), ColumnValue::Int(movetimes as i64));
            row.insert("refreshtimes".to_string(), ColumnValue::Int(refreshtimes as i64));
            row.insert("goldrefreshtimes".to_string(), ColumnValue::Int(goldrefreshtimes as i64));
            store.insert_or_update("t_elementsys", "uid", row, false);
            let mut matrix_map = BTreeMap::new();
            for y in 0..7 {
                for x in 0..8 {
                    let key = format!("{x},{y}");
                    let val = if x == 7 && y == 6 {
                        Amf3Value::dense_list([Amf3Value::Integer(7), Amf3Value::Integer(1)])
                    } else {
                        let elem = (((x * 3 + y * 5 + refreshtimes as usize) % 6) + 1) as i32;
                        Amf3Value::dense_list([Amf3Value::Integer(elem), Amf3Value::Integer(0)])
                    };
                    matrix_map.insert(key, val);
                }
            }
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("element_score", Amf3Value::Integer(score)),
                ("playtimes", Amf3Value::Integer(playtimes)),
                ("movetimes", Amf3Value::Integer(movetimes)),
                ("refreshtimes", Amf3Value::Integer(refreshtimes)),
                ("goldrefreshtimes", Amf3Value::Integer(goldrefreshtimes)),
                ("time", Amf3Value::Integer(now_i32)),
                ("guidestatus", Amf3Value::Integer(1)),
                (
                    "va_info",
                    Amf3Value::assoc_map([
                        (
                            "matrix",
                            Amf3Value::Array {
                                assoc: matrix_map,
                                dense: Vec::new(),
                            },
                        ),
                        (
                            "times",
                            Amf3Value::dense_list([
                                Amf3Value::Integer(0),
                                Amf3Value::Integer(5),
                                Amf3Value::Integer(20),
                                Amf3Value::Integer(20),
                                Amf3Value::Integer(20),
                            ]),
                        ),
                    ]),
                ),
            ])
        }
        ("elementsys", "move" | "moveStone") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_elementsys",
                &["element_score", "playtimes", "movetimes", "refreshtimes", "goldrefreshtimes"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (score, playtimes, movetimes, refreshtimes, goldrefreshtimes) =
                if let Some(r) = rows.first() {
                    (
                        r.get("element_score").and_then(|v| v.as_i64()).unwrap_or(100),
                        r.get("playtimes").and_then(|v| v.as_i64()).unwrap_or(3) as i32,
                        (r.get("movetimes").and_then(|v| v.as_i64()).unwrap_or(15) - 1).max(0) as i32,
                        r.get("refreshtimes").and_then(|v| v.as_i64()).unwrap_or(5),
                        r.get("goldrefreshtimes").and_then(|v| v.as_i64()).unwrap_or(0),
                    )
                } else {
                    (100, 3, 14, 5, 0)
                };
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("element_score".to_string(), ColumnValue::Int(score));
            row.insert("playtimes".to_string(), ColumnValue::Int(playtimes as i64));
            row.insert("movetimes".to_string(), ColumnValue::Int(movetimes as i64));
            row.insert("refreshtimes".to_string(), ColumnValue::Int(refreshtimes));
            row.insert("goldrefreshtimes".to_string(), ColumnValue::Int(goldrefreshtimes));
            store.insert_or_update("t_elementsys", "uid", row, false);
            Amf3Value::assoc_map([
                ("playtimes", Amf3Value::Integer(playtimes)),
                ("movetimes", Amf3Value::Integer(movetimes)),
            ])
        }
        ("elementsys", "clear") => {
            let clear_type = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_elementsys",
                &["element_score", "playtimes", "refreshtimes", "goldrefreshtimes"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (mut score, mut playtimes, refreshtimes, goldrefreshtimes) =
                if let Some(r) = rows.first() {
                    (
                        r.get("element_score").and_then(|v| v.as_i64()).unwrap_or(100) as i32,
                        r.get("playtimes").and_then(|v| v.as_i64()).unwrap_or(3) as i32,
                        r.get("refreshtimes").and_then(|v| v.as_i64()).unwrap_or(5),
                        r.get("goldrefreshtimes").and_then(|v| v.as_i64()).unwrap_or(0),
                    )
                } else {
                    (100, 3, 5, 0)
                };
            if clear_type == 1 {
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_gold(-200);
                }
                score += 370;
            } else {
                score += 50;
            }
            playtimes = (playtimes - 1).max(0);
            let movetimes = if playtimes == 0 { 0 } else { 15 };
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("element_score".to_string(), ColumnValue::Int(score as i64));
            row.insert("playtimes".to_string(), ColumnValue::Int(playtimes as i64));
            row.insert("movetimes".to_string(), ColumnValue::Int(movetimes as i64));
            row.insert("refreshtimes".to_string(), ColumnValue::Int(refreshtimes));
            row.insert("goldrefreshtimes".to_string(), ColumnValue::Int(goldrefreshtimes));
            store.insert_or_update("t_elementsys", "uid", row, false);
            Amf3Value::assoc_map([
                ("stauts", Amf3Value::Integer(1)),
                (
                    "clearData",
                    Amf3Value::dense_list([
                        Amf3Value::dense_list([]),
                        Amf3Value::dense_list([]),
                        Amf3Value::dense_list([]),
                    ]),
                ),
                ("playtimes", Amf3Value::Integer(playtimes)),
                ("movetimes", Amf3Value::Integer(movetimes)),
                ("element_score", Amf3Value::Integer(score)),
            ])
        }
        ("elementsys", "skipGuide" | "addScore") => Amf3Value::String("ok".to_string()),
        // STUB: hard-coded empty list (`legacy-ref/rpcfw/module/payback/PayBack.class.php`)
        ("payback", "getCurAvailablePayBackIds" | "getCurAvailablePayBackInfos" | "executeAllPayBack") => {
            Amf3Value::dense_list([])
        }
        // STUB: already compensated (`1`) so client does not prompt (`legacy-ref/rpcfw/module/mergeserver/MergeServerLogic.class.php:353-373`)
        ("mergeserver", "getIsCompensation") => Amf3Value::Integer(1),
        // STUB: `"err"` when merge server login reward is inactive (`legacy-ref/rpcfw/module/mergeserver/MergeServerLogic.class.php:399-413`)
        ("mergeserver", "getMergerServerTimes") => Amf3Value::String("err".to_string()),
        // STUB: empty array when not in merge server window (`legacy-ref/rpcfw/module/mergeserver/MergeServerLogic.class.php:375-397`)
        ("mergeserver", "getCompensation") => Amf3Value::dense_list([]),
        // STUB: hard-coded empty list
        ("retrieve", "getInfo") => Amf3Value::dense_list([]),
        // `OnlineHoliday` (`legacy-ref/rpcfw/module/reward/rewardHolidays/RewardHolidaysLogic.class.php:31-162`).
        ("onlineholiday", "getInfo" | "getHolidaysInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("begin_time", Amf3Value::Integer((now_i32 - 3600).max(1))),
            ("accumulate_time", Amf3Value::Integer(3600)),
            ("va_rewardInfo", Amf3Value::dense_list([])),
        ]),
        ("onlineholiday", "reward" | "holidaysReward" | "getReward" | "allHolidaysReward") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70_209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // `GroupBuy` (`GroupBuy.class.php`).
        ("groupbuy", "getShopInfo" | "getUserInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("goods", Amf3Value::dense_list([])),
            ("point", Amf3Value::Integer(100)),
        ]),
        ("groupbuy", "buy" | "recieveReward") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70_209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // `Card` (`Card.class.php`).
        ("card", "getCardInfo" | "getInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("point", Amf3Value::Integer(100)),
            ("cards", Amf3Value::dense_list([])),
        ]),
        ("card", "getReward" | "exchange") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70_209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        _ => return None,
    })
}
