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
        // `ActiveLogic.class.php:25-110`, `MyActive.class.php:181-212`, `active_prize.xml` IDs 1001..1005).
        ("active", "getActiveInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_active",
                &["point", "prized_num"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let point = rows
                .first()
                .and_then(|r| r.get("point"))
                .and_then(|v| v.as_i64())
                .unwrap_or(130) as i32;
            let prized_num = rows
                .first()
                .and_then(|r| r.get("prized_num"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("sail_times", Amf3Value::Integer(5)),
                ("cook_times", Amf3Value::Integer(6)),
                ("copy_times", Amf3Value::Integer(10)),
                ("conquer_times", Amf3Value::Integer(4)),
                ("arena_times", Amf3Value::Integer(10)),
                ("port_berth_times", Amf3Value::Integer(1)),
                ("play_slave_times", Amf3Value::Integer(4)),
                ("order_times", Amf3Value::Integer(1)),
                ("hero_rapid_times", Amf3Value::Integer(10)),
                ("day_task_times", Amf3Value::Integer(8)),
                ("fetch_salary", Amf3Value::Integer(1)),
                ("reinforce_times", Amf3Value::Integer(5)),
                ("elite_copy_times", Amf3Value::Integer(3)),
                ("explore_times", Amf3Value::Integer(5)),
                ("point", Amf3Value::Integer(point)),
                ("prized_num", Amf3Value::Integer(prized_num)),
                ("update_time", Amf3Value::Integer(now_i32)),
                (
                    "va_active_info",
                    Amf3Value::assoc_map([
                        ("astro_times", Amf3Value::Integer(1)),
                        ("charitable_times", Amf3Value::Integer(1)),
                        ("gold_soul_times", Amf3Value::Integer(1)),
                        ("goodwill_gift_times", Amf3Value::Integer(2)),
                        ("smelting_times", Amf3Value::Integer(3)),
                        ("talks_times", Amf3Value::Integer(6)),
                        ("treasure_times", Amf3Value::Integer(6)),
                        ("treasure_rob_times", Amf3Value::Integer(5)),
                        ("world_resource_times", Amf3Value::Integer(2)),
                        ("element_times", Amf3Value::Integer(1)),
                        ("allblue_collect_times", Amf3Value::Integer(8)),
                        ("donate_times", Amf3Value::Integer(1)),
                        ("cruise_times", Amf3Value::Integer(3)),
                        ("haki_times", Amf3Value::Integer(10)),
                    ]),
                ),
            ])
        }
        ("active", "fetchPrize") => {
            let case_id = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_active",
                &["point", "prized_num"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let point = rows
                .first()
                .and_then(|r| r.get("point"))
                .and_then(|v| v.as_i64())
                .unwrap_or(130);
            let prized_num = rows
                .first()
                .and_then(|r| r.get("prized_num"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            if !(0..=4).contains(&case_id) || (prized_num & (1 << case_id)) != 0 {
                Amf3Value::String("err".to_string())
            } else {
                let next_prized_num = prized_num | (1 << case_id);
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("point".to_string(), ColumnValue::Int(point));
                row.insert(
                    "prized_num".to_string(),
                    ColumnValue::Int(next_prized_num as i64),
                );
                store.insert_or_update("t_active", "uid", row, false);
                let player_lv = actor_slot.as_ref().map_or(1, |a| a.level as i64);
                let (belly_gain, exp_gain, prestige_gain, gold_gain, exe_gain, items): (
                    i64,
                    i64,
                    i64,
                    i64,
                    i32,
                    &[(u32, u32)],
                ) = match case_id {
                    0 => (100 * player_lv, 20 * player_lv, 0, 0, 0, &[]),
                    1 => (150 * player_lv, 0, 50, 0, 0, &[]),
                    2 => (0, 50 * player_lv, 150, 10, 0, &[]),
                    3 => (200 * player_lv, 0, 0, 15, 5, &[(70012, 1)]),
                    _ => (0, 75 * player_lv, 250, 25, 0, &[(120004, 1)]),
                };
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(belly_gain);
                    actor.experience_num = actor.experience_num.saturating_add(exp_gain);
                    let _ = actor.add_prestige(prestige_gain);
                    let _ = actor.add_gold(gold_gain);
                    let _ = actor.add_execution(exe_gain);
                }
                if items.is_empty() {
                    Amf3Value::dense_list([])
                } else {
                    grant_items_to_bag(store, uid, items, now_i32)
                }
            }
        }
        // `Reward::getSignInfo` (`legacy-ref/rpcfw/module/reward/rewardSign/RewardSignLogic.class.php:36-76`,
        // `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:168`).
        ("reward", "getSignInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let default_sign_time = (now_i32 as i64).saturating_sub(86_400);
            let rows = store.select(
                "t_reward_sign",
                &["sign_time", "step", "id", "upgrade_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (mut sign_time, mut step, id, upgrade_time) = if let Some(r) = rows.first() {
                (
                    r.get("sign_time")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(default_sign_time),
                    r.get("step").and_then(|v| v.as_i64()).unwrap_or(7) as i32,
                    r.get("id").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                    r.get("upgrade_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                )
            } else {
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("sign_time".to_string(), ColumnValue::Int(default_sign_time));
                row.insert("step".to_string(), ColumnValue::Int(7));
                row.insert("id".to_string(), ColumnValue::Int(1));
                row.insert("upgrade_time".to_string(), ColumnValue::Int(0));
                store.insert_or_update("t_reward_sign", "uid", row, false);
                (default_sign_time, 7, 1, 0)
            };
            let bad_bag = store.select(
                "t_bag",
                &["gid"],
                &[
                    ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                    ("item_template_id", WhereCond::Eq(ColumnValue::Int(20006))),
                ],
                Some(1),
            );
            let healed_20006 = !bad_bag.is_empty();
            if healed_20006 {
                store.update(
                    "t_bag",
                    &[
                        (
                            "item_template_id",
                            crate::data::UpdateOp::Set(ColumnValue::Int(70209)),
                        ),
                        ("item_num", crate::data::UpdateOp::Set(ColumnValue::Int(1))),
                    ],
                    &[
                        ("uid", WhereCond::Eq(ColumnValue::Int(uid))),
                        ("item_template_id", WhereCond::Eq(ColumnValue::Int(20006))),
                    ],
                );
            }
            if healed_20006
                || (!is_same_day(sign_time, now_i32 as i64)
                    && !is_same_day(sign_time + 86_400, now_i32 as i64))
            {
                step = 7;
                sign_time = default_sign_time;
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("sign_time".to_string(), ColumnValue::Int(sign_time));
                row.insert("step".to_string(), ColumnValue::Int(step as i64));
                row.insert("id".to_string(), ColumnValue::Int(id as i64));
                row.insert(
                    "upgrade_time".to_string(),
                    ColumnValue::Int(upgrade_time as i64),
                );
                store.insert_or_update("t_reward_sign", "uid", row, false);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                (
                    "res",
                    Amf3Value::assoc_map([
                        ("sign_time", Amf3Value::Integer(sign_time as i32)),
                        ("step", Amf3Value::Integer(step)),
                        ("id", Amf3Value::Integer(id)),
                        ("upgrade_time", Amf3Value::Integer(upgrade_time)),
                    ]),
                ),
            ])
        }
        // `Reward::sign` (`legacy-ref/rpcfw/module/reward/rewardSign/RewardSignLogic.class.php:80-141`,
        // `sign.xml`, `online_reward_lib.xml`).
        ("reward", "sign") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let default_sign_time = (now_i32 as i64).saturating_sub(86_400);
            let rows = store.select(
                "t_reward_sign",
                &["sign_time", "step", "id", "upgrade_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (sign_time, cur_step, id, upgrade_time) = rows
                .first()
                .map(|r| {
                    (
                        r.get("sign_time")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(default_sign_time),
                        r.get("step").and_then(|v| v.as_i64()).unwrap_or(7) as i32,
                        r.get("id").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                        r.get("upgrade_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((default_sign_time, 7, 1, 0));
            if is_same_day(sign_time, now_i32 as i64) {
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("signed".to_string())),
                    ("reward", Amf3Value::dense_list([])),
                ])
            } else {
                let next_step = if is_same_day(sign_time + 86_400, now_i32 as i64) {
                    if cur_step >= 7 { 1 } else { cur_step + 1 }
                } else {
                    1
                };
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("sign_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("step".to_string(), ColumnValue::Int(next_step as i64));
                row.insert("id".to_string(), ColumnValue::Int(id as i64));
                row.insert(
                    "upgrade_time".to_string(),
                    ColumnValue::Int(upgrade_time as i64),
                );
                store.insert_or_update("t_reward_sign", "uid", row, false);
                let belly = 20_000 * (id.max(1) as i64);
                let gold = 50 * (id.max(1) as i64);
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(belly);
                    let _ = actor.add_gold(gold);
                }
                let sign_items: &[(u32, u32)] = match next_step {
                    6 => &[(60003, 1)],
                    7 => &[(50003, 1)],
                    _ => &[(70209, 1)],
                };
                let grid = grant_items_to_bag(store, uid, sign_items, now_i32);
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    (
                        "reward",
                        Amf3Value::assoc_map([
                            ("belly", Amf3Value::Integer(belly as i32)),
                            ("experience", Amf3Value::Integer(5_000)),
                            ("gold", Amf3Value::Integer(gold as i32)),
                            ("execution", Amf3Value::Integer(10)),
                            ("prestige", Amf3Value::Integer(100)),
                            ("grid", grid),
                        ]),
                    ),
                ])
            }
        }
        // `Reward::signUpgrade` (`legacy-ref/rpcfw/module/reward/rewardSign/RewardSignLogic.class.php:143-177`,
        // `sign.xml`: tier 2=lv80, tier 3=lv100, tier 4=lv120, tier 5=lv140).
        ("reward", "signUpgrade") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let default_sign_time = (now_i32 as i64).saturating_sub(86_400);
            let rows = store.select(
                "t_reward_sign",
                &["sign_time", "step", "id", "upgrade_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (sign_time, _step, id, _upgrade_time) = rows
                .first()
                .map(|r| {
                    (
                        r.get("sign_time")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(default_sign_time),
                        r.get("step").and_then(|v| v.as_i64()).unwrap_or(7) as i32,
                        r.get("id").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                        r.get("upgrade_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((default_sign_time, 7, 1, 0));
            let next_id = id + 1;
            let req_lv: u16 = match next_id {
                2 => 80,
                3 => 100,
                4 => 120,
                5 => 140,
                _ => u16::MAX,
            };
            let player_lv = actor_slot.as_ref().map_or(1, |a| a.level);
            if next_id > 5 || player_lv < req_lv || !is_same_day(sign_time, now_i32 as i64) {
                Amf3Value::assoc_map([("ret", Amf3Value::String("err".to_string()))])
            } else {
                let reset_sign_time = (now_i32 as i64).saturating_sub(86_400);
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("sign_time".to_string(), ColumnValue::Int(reset_sign_time));
                row.insert("step".to_string(), ColumnValue::Int(7));
                row.insert("id".to_string(), ColumnValue::Int(next_id as i64));
                row.insert("upgrade_time".to_string(), ColumnValue::Int(now_i32 as i64));
                store.insert_or_update("t_reward_sign", "uid", row, false);
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    (
                        "res",
                        Amf3Value::assoc_map([
                            ("id", Amf3Value::Integer(next_id)),
                            ("upgrade_time", Amf3Value::Integer(now_i32)),
                            ("sign_time", Amf3Value::Integer(reset_sign_time as i32)),
                            ("step", Amf3Value::Integer(7)),
                        ]),
                    ),
                ])
            }
        }
        // `Reward::getDailySignInfo` (`legacy-ref/rpcfw/module/reward/rewardDailySign/RewardDailySignLogic.class.php:22-84`).
        ("reward", "getDailySignInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let today = today_ymd(now_unix) as i32;
            let month_start = (today / 100) * 100 + 1;
            let rows = store.select(
                "t_reward_daily_sign",
                &[
                    "used_fill_sign_times",
                    "sign_csv",
                    "reward_csv",
                    "oldsign_csv",
                    "oldreward_csv",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (mut used_fill, mut sign_list, rew_list, oldsign_list, oldrew_list) =
                if let Some(r) = rows.first() {
                    (
                        r.get("used_fill_sign_times")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0) as i32,
                        r.get("sign_csv")
                            .and_then(|v| v.as_str())
                            .map(parse_csv_ints)
                            .unwrap_or_default(),
                        r.get("reward_csv")
                            .and_then(|v| v.as_str())
                            .map(parse_csv_ints)
                            .unwrap_or_default(),
                        r.get("oldsign_csv")
                            .and_then(|v| v.as_str())
                            .map(parse_csv_ints)
                            .unwrap_or_default(),
                        r.get("oldreward_csv")
                            .and_then(|v| v.as_str())
                            .map(parse_csv_ints)
                            .unwrap_or_default(),
                    )
                } else {
                    (0, Vec::new(), Vec::new(), Vec::new(), Vec::new())
                };
            let prev_len = sign_list.len();
            sign_list.retain(|&d| d >= month_start);
            if sign_list.len() != prev_len {
                let fill_count = sign_list.iter().filter(|&&d| d != today).count() as i32;
                used_fill = fill_count;
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert(
                    "used_fill_sign_times".to_string(),
                    ColumnValue::Int(used_fill as i64),
                );
                row.insert(
                    "sign_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&sign_list)),
                );
                row.insert(
                    "reward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&rew_list)),
                );
                row.insert(
                    "oldsign_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&oldsign_list)),
                );
                row.insert(
                    "oldreward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&oldrew_list)),
                );
                store.insert_or_update("t_reward_daily_sign", "uid", row, false);
            }
            Amf3Value::assoc_map([
                ("used_fill_sign_times", Amf3Value::Integer(used_fill)),
                (
                    "va_signInfo",
                    Amf3Value::assoc_map([
                        (
                            "sign",
                            Amf3Value::dense_list(
                                sign_list
                                    .into_iter()
                                    .map(|d| Amf3Value::String(d.to_string())),
                            ),
                        ),
                        (
                            "reward",
                            Amf3Value::dense_list(rew_list.into_iter().map(Amf3Value::Integer)),
                        ),
                        (
                            "oldsign",
                            Amf3Value::dense_list(
                                oldsign_list
                                    .into_iter()
                                    .map(|d| Amf3Value::String(d.to_string())),
                            ),
                        ),
                        (
                            "oldreward",
                            Amf3Value::dense_list(oldrew_list.into_iter().map(Amf3Value::Integer)),
                        ),
                    ]),
                ),
            ])
        }
        // `Reward::dailySign` (`legacy-ref/rpcfw/module/reward/Reward.class.php:219-223`,
        // `RewardDailySignLogic.class.php:86-94`).
        ("reward", "dailySign") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let today = today_ymd(now_unix) as i32;
            let month_start = (today / 100) * 100 + 1;
            let rows = store.select(
                "t_reward_daily_sign",
                &[
                    "used_fill_sign_times",
                    "sign_csv",
                    "reward_csv",
                    "oldsign_csv",
                    "oldreward_csv",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let mut sign_list = rows
                .first()
                .and_then(|r| r.get("sign_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let prev_len = sign_list.len();
            sign_list.retain(|&d| d >= month_start);
            let purged = sign_list.len() != prev_len;
            if !sign_list.contains(&today) || purged {
                if !sign_list.contains(&today) {
                    sign_list.push(today);
                }
                let used_fill = if purged {
                    sign_list.iter().filter(|&&d| d != today).count() as i64
                } else {
                    rows.first()
                        .and_then(|r| r.get("used_fill_sign_times"))
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                };
                let rew_csv = rows
                    .first()
                    .and_then(|r| r.get("reward_csv"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let oldsign_csv = rows
                    .first()
                    .and_then(|r| r.get("oldsign_csv"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let oldrew_csv = rows
                    .first()
                    .and_then(|r| r.get("oldreward_csv"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("used_fill_sign_times".to_string(), ColumnValue::Int(used_fill));
                row.insert(
                    "sign_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&sign_list)),
                );
                row.insert("reward_csv".to_string(), ColumnValue::Text(rew_csv));
                row.insert("oldsign_csv".to_string(), ColumnValue::Text(oldsign_csv));
                row.insert("oldreward_csv".to_string(), ColumnValue::Text(oldrew_csv));
                store.insert_or_update("t_reward_daily_sign", "uid", row, false);
            }
            Amf3Value::String("ok".to_string())
        }
        // `Reward::dailyFillSign` (`legacy-ref/rpcfw/module/reward/Reward.class.php:225-229`,
        // `RewardDailySignLogic.class.php:96-108`, `signDay.xml`: `Signgold=50, SupplyTimes=45`).
        ("reward", "dailyFillSign") => {
            let today = today_ymd(now_unix) as i32;
            let month_start = (today / 100) * 100 + 1;
            let date = args
                .first()
                .and_then(|v| {
                    v.as_i64()
                        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
                })
                .unwrap_or(month_start as i64) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_daily_sign",
                &[
                    "used_fill_sign_times",
                    "sign_csv",
                    "reward_csv",
                    "oldsign_csv",
                    "oldreward_csv",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let mut sign_list = rows
                .first()
                .and_then(|r| r.get("sign_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let prev_len = sign_list.len();
            sign_list.retain(|&d| d >= month_start);
            let mut used_fill = if sign_list.len() != prev_len {
                sign_list.iter().filter(|&&d| d != today).count() as i64
            } else {
                rows.first()
                    .and_then(|r| r.get("used_fill_sign_times"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
            };
            if !sign_list.contains(&date) && used_fill < 45 {
                let can_pay = actor_slot
                    .as_mut()
                    .is_none_or(|actor| actor.add_gold(-50));
                if can_pay {
                    sign_list.push(date);
                    used_fill += 1;
                    let rew_csv = rows
                        .first()
                        .and_then(|r| r.get("reward_csv"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let oldsign_csv = rows
                        .first()
                        .and_then(|r| r.get("oldsign_csv"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let oldrew_csv = rows
                        .first()
                        .and_then(|r| r.get("oldreward_csv"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let mut row = BTreeMap::new();
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("used_fill_sign_times".to_string(), ColumnValue::Int(used_fill));
                    row.insert(
                        "sign_csv".to_string(),
                        ColumnValue::Text(encode_csv_ints(&sign_list)),
                    );
                    row.insert("reward_csv".to_string(), ColumnValue::Text(rew_csv));
                    row.insert("oldsign_csv".to_string(), ColumnValue::Text(oldsign_csv));
                    row.insert("oldreward_csv".to_string(), ColumnValue::Text(oldrew_csv));
                    store.insert_or_update("t_reward_daily_sign", "uid", row, false);
                }
            }
            Amf3Value::String("ok".to_string())
        }
        // `Reward::dailySignReward` (`legacy-ref/rpcfw/module/reward/Reward.class.php:231-235`,
        // `RewardDailySignLogic.class.php:110-151`, `online_reward_lib.xml` IDs 701..740).
        ("reward", "dailySignReward") => {
            let event = args.first().and_then(|v| v.as_i64()).unwrap_or(2) as i32;
            let step = args.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_daily_sign",
                &[
                    "used_fill_sign_times",
                    "sign_csv",
                    "reward_csv",
                    "oldsign_csv",
                    "oldreward_csv",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let used_fill = rows
                .first()
                .and_then(|r| r.get("used_fill_sign_times"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let sign_csv = rows
                .first()
                .and_then(|r| r.get("sign_csv"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let oldsign_csv = rows
                .first()
                .and_then(|r| r.get("oldsign_csv"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut rew_list = rows
                .first()
                .and_then(|r| r.get("reward_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let mut oldrew_list = rows
                .first()
                .and_then(|r| r.get("oldreward_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let target_list = if event == 1 {
                &mut oldrew_list
            } else {
                &mut rew_list
            };
            if target_list.contains(&step) {
                Amf3Value::assoc_map([("ret", Amf3Value::String("err".to_string()))])
            } else {
                target_list.push(step);
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("used_fill_sign_times".to_string(), ColumnValue::Int(used_fill));
                row.insert("sign_csv".to_string(), ColumnValue::Text(sign_csv));
                row.insert(
                    "reward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&rew_list)),
                );
                row.insert("oldsign_csv".to_string(), ColumnValue::Text(oldsign_csv));
                row.insert(
                    "oldreward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&oldrew_list)),
                );
                store.insert_or_update("t_reward_daily_sign", "uid", row, false);
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(50_000);
                    let _ = actor.add_gold(100);
                }
                let grid =
                    grant_items_to_bag(store, uid, &[(70209, 2), (50071, 1)], now_i32);
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    ("grid", grid),
                    ("belly", Amf3Value::Integer(50_000)),
                    ("gold", Amf3Value::Integer(100)),
                    ("experience", Amf3Value::Integer(10_000)),
                    ("prestige", Amf3Value::Integer(500)),
                    ("execution", Amf3Value::Integer(10)),
                ])
            }
        }
        // `Reward::getGiftInfo` (`legacy-ref/rpcfw/module/reward/rewardGift/RewardGiftLogic.class.php:34-89`,
        // `online_gift.xml`: 9 steps, durations 60..7200s).
        ("reward", "getGiftInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_gift",
                &["step", "begin_time", "accumulate_time", "status"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (step, begin_time, accum_time, status) = if let Some(r) = rows.first() {
                (
                    r.get("step").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                    r.get("begin_time")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(now_i32 as i64) as i32,
                    r.get("accumulate_time")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0) as i32,
                    r.get("status").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                )
            } else {
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("step".to_string(), ColumnValue::Int(1));
                row.insert("begin_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("accumulate_time".to_string(), ColumnValue::Int(0));
                row.insert("status".to_string(), ColumnValue::Int(1));
                store.insert_or_update("t_reward_gift", "uid", row, false);
                (1, now_i32, 0, 1)
            };
            if status == 2 || step > 9 {
                Amf3Value::dense_list([])
            } else {
                Amf3Value::dense_list([Amf3Value::assoc_map([
                    ("id", Amf3Value::Integer(1)),
                    ("step", Amf3Value::Integer(step)),
                    ("begin_time", Amf3Value::Integer(begin_time)),
                    ("accumulate_time", Amf3Value::Integer(accum_time)),
                ])])
            }
        }
        // `Reward::getGift` (`legacy-ref/rpcfw/module/reward/rewardGift/RewardGiftLogic.class.php:91-190`,
        // `online_gift.xml`, `online_reward_lib.xml` IDs 1..8, 16).
        ("reward", "getGift") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_gift",
                &["step", "status"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let cur_step = rows
                .first()
                .and_then(|r| r.get("step"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1) as i32;
            let status = rows
                .first()
                .and_then(|r| r.get("status"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1) as i32;
            if status == 2 || cur_step > 9 {
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("err".to_string())),
                    ("errno", Amf3Value::Integer(1)),
                ])
            } else {
                let next_step = cur_step + 1;
                let next_status = if next_step > 9 { 2 } else { 1 };
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("step".to_string(), ColumnValue::Int(next_step as i64));
                row.insert("begin_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("accumulate_time".to_string(), ColumnValue::Int(0));
                row.insert("status".to_string(), ColumnValue::Int(next_status as i64));
                store.insert_or_update("t_reward_gift", "uid", row, false);
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(10_000);
                    let _ = actor.add_gold(100);
                }
                let grid =
                    grant_items_to_bag(store, uid, &[(40021, 1), (14201, 1)], now_i32);
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    ("errno", Amf3Value::Integer(0)),
                    (
                        "reward",
                        Amf3Value::assoc_map([
                            ("belly", Amf3Value::Integer(10_000)),
                            ("experience", Amf3Value::Integer(5_000)),
                            ("gold", Amf3Value::Integer(100)),
                            ("execution", Amf3Value::Integer(10)),
                            ("prestige", Amf3Value::Integer(100)),
                            ("grid", grid),
                        ]),
                    ),
                ])
            }
        }
        // `Reward::getRewardGoldInfo` & `Reward::getRewardGold`
        // (`legacy-ref/rpcfw/module/reward/rewardGold/RewardGoldLogic.class.php:27-124`).
        ("reward", "getRewardGoldInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_gold",
                &["reward_time", "step"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (reward_time, step) = rows
                .first()
                .map(|r| {
                    (
                        r.get("reward_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("step").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((0, 0));
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                (
                    "res",
                    Amf3Value::assoc_map([
                        ("reward_time", Amf3Value::Integer(reward_time)),
                        ("step", Amf3Value::Integer(step)),
                    ]),
                ),
            ])
        }
        ("reward", "getRewardGold") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_gold",
                &["reward_time", "step"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (reward_time, cur_step) = rows
                .first()
                .map(|r| {
                    (
                        r.get("reward_time").and_then(|v| v.as_i64()).unwrap_or(0),
                        r.get("step").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((0, 0));
            if is_same_day(reward_time, now_i32 as i64) {
                Amf3Value::assoc_map([("ret", Amf3Value::String("err".to_string()))])
            } else {
                let next_step = cur_step + 1;
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("reward_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("step".to_string(), ColumnValue::Int(next_step as i64));
                store.insert_or_update("t_reward_gold", "uid", row, false);
                let (gold_num, vip, charge_gold) = if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_gold(500);
                    (
                        actor.gold_num as i32,
                        actor.vip as i32,
                        actor.charge_gold as i32,
                    )
                } else {
                    (500, 1, 500)
                };
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    ("gold", Amf3Value::Integer(500)),
                    (
                        "res",
                        Amf3Value::assoc_map([
                            ("gold_num", Amf3Value::Integer(gold_num)),
                            ("vip", Amf3Value::Integer(vip)),
                            ("charge_gold", Amf3Value::Integer(charge_gold)),
                        ]),
                    ),
                ])
            }
        }
        // `Reward::getHolidaysInfo`, `Reward::holidaysReward`, `Reward::allHolidaysReward`
        // (`legacy-ref/rpcfw/module/reward/rewardHolidays/RewardHolidaysLogic.class.php:31-162`,
        // `summer_online_prize.xml`, `online_reward_lib.xml` IDs 806..810).
        ("reward", "getHolidaysInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_holidays",
                &["begin_time", "accumulate_time", "reward_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (begin_time, accum_time, rew_list) = if let Some(r) = rows.first() {
                (
                    r.get("begin_time")
                        .and_then(|v| v.as_i64())
                        .unwrap_or((now_i32 - 3600) as i64) as i32,
                    r.get("accumulate_time")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(3600) as i32,
                    r.get("reward_csv")
                        .and_then(|v| v.as_str())
                        .map(parse_csv_ints)
                        .unwrap_or_default(),
                )
            } else {
                let init_begin = (now_i32 - 3600).max(1);
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("begin_time".to_string(), ColumnValue::Int(init_begin as i64));
                row.insert("accumulate_time".to_string(), ColumnValue::Int(3600));
                row.insert("reward_csv".to_string(), ColumnValue::Text(String::new()));
                store.insert_or_update("t_reward_holidays", "uid", row, false);
                (init_begin, 3600, Vec::new())
            };
            Amf3Value::assoc_map([
                ("begin_time", Amf3Value::Integer(begin_time)),
                ("accumulate_time", Amf3Value::Integer(accum_time)),
                (
                    "va_rewardInfo",
                    Amf3Value::dense_list(rew_list.into_iter().map(Amf3Value::Integer)),
                ),
            ])
        }
        ("reward", "holidaysReward") => {
            let step = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_holidays",
                &["begin_time", "accumulate_time", "reward_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let begin_time = rows
                .first()
                .and_then(|r| r.get("begin_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or((now_i32 - 3600) as i64);
            let accum_time = rows
                .first()
                .and_then(|r| r.get("accumulate_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(3600);
            let mut rew_list = rows
                .first()
                .and_then(|r| r.get("reward_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            if !(0..=4).contains(&step) || rew_list.contains(&step) {
                Amf3Value::assoc_map([("ret", Amf3Value::String("err".to_string()))])
            } else {
                rew_list.push(step);
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("begin_time".to_string(), ColumnValue::Int(begin_time));
                row.insert("accumulate_time".to_string(), ColumnValue::Int(accum_time));
                row.insert(
                    "reward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&rew_list)),
                );
                store.insert_or_update("t_reward_holidays", "uid", row, false);
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_belly(50_000);
                    let _ = actor.add_gold(100);
                }
                let grid = grant_items_to_bag(
                    store,
                    uid,
                    &[(70303, 2), (70401, 20), (70209, 2)],
                    now_i32,
                );
                Amf3Value::assoc_map([
                    ("ret", Amf3Value::String("ok".to_string())),
                    ("grid", grid),
                    ("belly", Amf3Value::Integer(50_000)),
                    ("gold", Amf3Value::Integer(100)),
                    ("experience", Amf3Value::Integer(10_000)),
                    ("prestige", Amf3Value::Integer(500)),
                    ("execution", Amf3Value::Integer(10)),
                ])
            }
        }
        ("reward", "allHolidaysReward") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_reward_holidays",
                &["begin_time", "accumulate_time", "reward_csv"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let mut rew_list = rows
                .first()
                .and_then(|r| r.get("reward_csv"))
                .and_then(|v| v.as_str())
                .map(parse_csv_ints)
                .unwrap_or_default();
            let claimed_count = rew_list.len().min(5);
            const ALL_GOLD_COSTS: [i64; 5] = [10000, 8000, 6000, 4000, 2000];
            let gold_cost = if claimed_count < 5 {
                ALL_GOLD_COSTS[claimed_count]
            } else {
                0
            };
            let can_pay = gold_cost > 0
                && actor_slot
                    .as_mut()
                    .is_none_or(|actor| actor.add_gold(-gold_cost));
            if !can_pay {
                Amf3Value::dense_list([])
            } else {
                let mut results = Vec::new();
                for s in 0..=4 {
                    if !rew_list.contains(&s) {
                        rew_list.push(s);
                        let grid = grant_items_to_bag(
                            store,
                            uid,
                            &[(70303, 2), (70401, 20), (70209, 2)],
                            now_i32,
                        );
                        results.push(Amf3Value::assoc_map([
                            ("ret", Amf3Value::String("ok".to_string())),
                            ("grid", grid),
                        ]));
                    }
                }
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("begin_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("accumulate_time".to_string(), ColumnValue::Int(3600));
                row.insert(
                    "reward_csv".to_string(),
                    ColumnValue::Text(encode_csv_ints(&rew_list)),
                );
                store.insert_or_update("t_reward_holidays", "uid", row, false);
                Amf3Value::dense_list(results)
            }
        }
        // `Reward::getSprFestWelfareInfo` & `Reward::recieveSprFestWelfare`
        // (`legacy-ref/rpcfw/module/reward/springFestivalWelfare/SpringFestivalWelfareLogic.class.php:20-120`).
        ("reward", "getSprFestWelfareInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_spr_welfare",
                &["day", "recieve"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (day, recieve) = rows
                .first()
                .map(|r| {
                    (
                        r.get("day").and_then(|v| v.as_i64()).unwrap_or(7) as i32,
                        r.get("recieve").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                })
                .unwrap_or((7, 0));
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("day", Amf3Value::Integer(day)),
                ("recieve", Amf3Value::Integer(recieve)),
            ])
        }
        (
            "reward",
            "recieveSprFestWelfare" | "receiveSprFestWelfare" | "useGiftCode" | "getGiftByCode",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("day".to_string(), ColumnValue::Int(7));
            row.insert("recieve".to_string(), ColumnValue::Int(1));
            store.insert_or_update("t_spr_welfare", "uid", row, false);
            let grid = grant_items_to_bag(store, uid, &[(70209, 2), (70303, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        _ => return None,
    })
}
