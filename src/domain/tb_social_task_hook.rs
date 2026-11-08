//! Bottom Toolbar Submodule: Social (`friendBtn`, `guildBtn`, `taskBtn`, `rankBtn`), Team (`teamBtn`) & Hook (`onHookBtn`).
//!
//! Covers: `friend.*`, `mail.*`, `guildskill.*`, `guildtask.*`, `guild.*`, `rank.*`, `charity.*`, `hook.*`, `copy.*`.
//! Ground-truth citations:
//! - `legacy-ref/rpcfw/module/friend/Friend.class.php:20-210`
//! - `legacy-ref/rpcfw/module/mail/Mail.class.php:20-260`
//! - `legacy-ref/rpcfw/module/guildskill/GuildSkill.class.php`
//! - `legacy-ref/rpcfw/module/guildtask/GuildTask.class.php`
//! - `legacy-ref/rpcfw/module/guild/Guild.class.php`
//! - `legacy-ref/rpcfw/module/charity/Charity.class.php`

use crate::actor::PlayerSessionActor;
use crate::amf3::Amf3Value;
use crate::data::{ColumnValue, DataStore, WhereCond};
use crate::gateway::ConnectionSession;
use std::collections::BTreeMap;

/// Dispatch social, mail, guild tech/task, rank, and auto-hook RPCs
/// (`legacy-ref/rpcfw/module/friend/Friend.class.php:20-210`,
/// `legacy-ref/rpcfw/module/mail/Mail.class.php:20-260`,
/// `legacy-ref/rpcfw/module/guildskill/GuildSkill.class.php`,
/// `legacy-ref/rpcfw/module/guildtask/GuildTask.class.php`,
/// `legacy-ref/rpcfw/module/guild/Guild.class.php`,
/// `legacy-ref/rpcfw/module/charity/Charity.class.php`,
/// `legacy-ref/rpcfw/module/practice/Practice.class.php:28-88`).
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
    let val = match (clazz, method) {
        // 0. `Practice` (`legacy-ref/rpcfw/module/practice/Practice.class.php:28-88`,
        // `PracticeLogic.class.php:28-182`, `MyPractice.class.php:126-316`, `PracticeDao.class.php:132-162`).
        ("practice", "getUserPracticeInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let user_lv = actor_slot.as_ref().map_or(1, |a| a.level as i64).max(1);
            let rows = store.select(
                "t_practice",
                &[
                    "exp",
                    "lv",
                    "lv_change_time",
                    "start_time",
                    "open_full_day",
                    "acc_times",
                    "total_acc_times",
                    "last_acc_time",
                ],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (exp, lv, lv_change_time, start_time, open_full_day, acc_times, total_acc_times, last_acc_time) =
                if let Some(r) = rows.first() {
                    (
                        r.get("exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("lv").and_then(|v| v.as_i64()).unwrap_or(user_lv) as i32,
                        r.get("lv_change_time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64) as i32,
                        r.get("start_time").and_then(|v| v.as_i64()).unwrap_or((now_i32 - 3600).max(1) as i64) as i32,
                        r.get("open_full_day").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("acc_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("total_acc_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("last_acc_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                } else {
                    let init_exp = (user_lv as i32) * 4 * 480;
                    let init_start = (now_i32 - 28800).max(1);
                    let mut row = BTreeMap::new();
                    row.insert("uid".to_string(), ColumnValue::Int(uid));
                    row.insert("exp".to_string(), ColumnValue::Int(init_exp as i64));
                    row.insert("lv".to_string(), ColumnValue::Int(user_lv));
                    row.insert("lv_change_time".to_string(), ColumnValue::Int(now_i32 as i64));
                    row.insert("start_time".to_string(), ColumnValue::Int(init_start as i64));
                    row.insert("open_full_day".to_string(), ColumnValue::Int(0));
                    row.insert("acc_times".to_string(), ColumnValue::Int(0));
                    row.insert("total_acc_times".to_string(), ColumnValue::Int(0));
                    row.insert("last_acc_time".to_string(), ColumnValue::Int(0));
                    store.insert_or_update("t_practice", "uid", row, false);
                    (init_exp, user_lv as i32, now_i32, init_start, 0, 0, 0, 0)
                };
            let sc = match open_full_day {
                1 => 43_200,
                2 => 86_400,
                _ => 28_800,
            };
            let total_acc_sec = total_acc_times * 1_800;
            let end_time = if (now_i32 - start_time) >= (sc - total_acc_sec) {
                start_time + (sc - total_acc_sec).max(0)
            } else {
                now_i32
            };
            let elapsed = (end_time - lv_change_time).abs();
            let calc_exp = (elapsed / 60) * 4 * lv.max(1);
            let total_exp = exp.saturating_add(calc_exp);
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("exp", Amf3Value::Integer(exp)),
                ("lv", Amf3Value::Integer(lv)),
                ("lv_change_time", Amf3Value::Integer(lv_change_time)),
                ("start_time", Amf3Value::Integer(start_time)),
                ("open_full_day", Amf3Value::Integer(open_full_day)),
                ("acc_times", Amf3Value::Integer(acc_times)),
                ("acc_times_after_lv", Amf3Value::Integer(0)),
                ("total_acc_times", Amf3Value::Integer(total_acc_times)),
                ("last_acc_time", Amf3Value::Integer(last_acc_time)),
                ("totalExp", Amf3Value::Integer(total_exp)),
            ])
        }
        ("practice", "fetchExp") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let user_lv = actor_slot.as_ref().map_or(1, |a| a.level as i32).max(1);
            let rows = store.select(
                "t_practice",
                &["exp", "lv", "lv_change_time", "start_time", "open_full_day", "acc_times", "total_acc_times", "last_acc_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (stored_exp, lv, lv_change_time, start_time, open_full_day, acc_times, total_acc_times, last_acc_time) =
                if let Some(r) = rows.first() {
                    (
                        r.get("exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("lv").and_then(|v| v.as_i64()).unwrap_or(user_lv as i64) as i32,
                        r.get("lv_change_time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64) as i32,
                        r.get("start_time").and_then(|v| v.as_i64()).unwrap_or((now_i32 - 3600).max(1) as i64) as i32,
                        r.get("open_full_day").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("acc_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("total_acc_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("last_acc_time").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                } else {
                    (user_lv * 4 * 480, user_lv, now_i32, (now_i32 - 28800).max(1), 0, 0, 0, 0)
                };
            let sc = match open_full_day {
                1 => 43_200,
                2 => 86_400,
                _ => 28_800,
            };
            let total_acc_sec = total_acc_times * 1_800;
            let end_time = if (now_i32 - start_time) >= (sc - total_acc_sec) {
                start_time + (sc - total_acc_sec).max(0)
            } else {
                now_i32
            };
            let elapsed = (end_time - lv_change_time).abs();
            let gained_exp = stored_exp.saturating_add((elapsed / 60) * 4 * lv.max(1));
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("exp".to_string(), ColumnValue::Int(0));
            row.insert("lv".to_string(), ColumnValue::Int(user_lv as i64));
            row.insert("lv_change_time".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("start_time".to_string(), ColumnValue::Int(now_i32 as i64));
            row.insert("open_full_day".to_string(), ColumnValue::Int(open_full_day as i64));
            row.insert("acc_times".to_string(), ColumnValue::Int(acc_times as i64));
            row.insert("total_acc_times".to_string(), ColumnValue::Int(0));
            row.insert("last_acc_time".to_string(), ColumnValue::Int(last_acc_time as i64));
            store.insert_or_update("t_practice", "uid", row, false);
            if let Some(actor) = actor_slot.as_mut() {
                if gained_exp > 0 {
                    let _ = actor.add_experience(gained_exp as i64);
                }
            }
            let cur_exp = actor_slot.as_ref().map_or(0, |a| a.experience_num as i32);
            Amf3Value::assoc_map([
                ("exp", Amf3Value::Integer(cur_exp)),
                ("lv", Amf3Value::Integer(user_lv)),
            ])
        }
        ("practice", "accelerate" | "accelerateByTimes") => {
            let req_times = if method == "accelerateByTimes" {
                args.first().and_then(|v| v.as_i64()).unwrap_or(1).max(1) as i32
            } else {
                1
            };
            let uid = session.uid.unwrap_or(20001) as i64;
            let user_lv = actor_slot.as_ref().map_or(1, |a| a.level as i32).max(1);
            let rows = store.select(
                "t_practice",
                &["exp", "lv", "lv_change_time", "start_time", "open_full_day", "acc_times", "total_acc_times"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let (mut exp, lv, lv_change_time, start_time, open_full_day, mut acc_times, mut total_acc_times) =
                if let Some(r) = rows.first() {
                    (
                        r.get("exp").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("lv").and_then(|v| v.as_i64()).unwrap_or(user_lv as i64) as i32,
                        r.get("lv_change_time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64) as i32,
                        r.get("start_time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64) as i32,
                        r.get("open_full_day").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("acc_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                        r.get("total_acc_times").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    )
                } else {
                    (0, user_lv, now_i32, now_i32, 0, 0, 0)
                };
            let mut count = 0;
            for _ in 0..req_times {
                let gold_cost = acc_times.max(0) as i64;
                if let Some(actor) = actor_slot.as_mut() {
                    if gold_cost > 0 && !actor.add_gold(-gold_cost) {
                        break;
                    }
                }
                exp = exp.saturating_add(4 * lv.max(1) * 30);
                acc_times += 1;
                total_acc_times += 1;
                count += 1;
            }
            let mut row = BTreeMap::new();
            row.insert("uid".to_string(), ColumnValue::Int(uid));
            row.insert("exp".to_string(), ColumnValue::Int(exp as i64));
            row.insert("lv".to_string(), ColumnValue::Int(lv as i64));
            row.insert("lv_change_time".to_string(), ColumnValue::Int(lv_change_time as i64));
            row.insert("start_time".to_string(), ColumnValue::Int(start_time as i64));
            row.insert("open_full_day".to_string(), ColumnValue::Int(open_full_day as i64));
            row.insert("acc_times".to_string(), ColumnValue::Int(acc_times as i64));
            row.insert("total_acc_times".to_string(), ColumnValue::Int(total_acc_times as i64));
            row.insert("last_acc_time".to_string(), ColumnValue::Int(now_i32 as i64));
            store.insert_or_update("t_practice", "uid", row, false);
            if method == "accelerateByTimes" {
                Amf3Value::Integer(count)
            } else if count > 0 {
                Amf3Value::String("ok".to_string())
            } else {
                Amf3Value::String("err".to_string())
            }
        }
        ("practice", "openVipFullDayMode") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let user_lv = actor_slot.as_ref().map_or(1, |a| a.level as i32).max(1);
            let rows = store.select(
                "t_practice",
                &["open_full_day", "acc_times", "last_acc_time"],
                &[("uid", WhereCond::Eq(ColumnValue::Int(uid)))],
                Some(1),
            );
            let open_full_day = rows
                .first()
                .and_then(|r| r.get("open_full_day"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            let acc_times = rows
                .first()
                .and_then(|r| r.get("acc_times"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            let last_acc_time = rows
                .first()
                .and_then(|r| r.get("last_acc_time"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            if open_full_day >= 2 {
                Amf3Value::String("err".to_string())
            } else {
                if let Some(actor) = actor_slot.as_mut() {
                    let _ = actor.add_gold(-50);
                }
                let mut row = BTreeMap::new();
                row.insert("uid".to_string(), ColumnValue::Int(uid));
                row.insert("exp".to_string(), ColumnValue::Int(0));
                row.insert("lv".to_string(), ColumnValue::Int(user_lv as i64));
                row.insert("lv_change_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("start_time".to_string(), ColumnValue::Int(now_i32 as i64));
                row.insert("open_full_day".to_string(), ColumnValue::Int((open_full_day + 1) as i64));
                row.insert("acc_times".to_string(), ColumnValue::Int(acc_times as i64));
                row.insert("total_acc_times".to_string(), ColumnValue::Int(0));
                row.insert("last_acc_time".to_string(), ColumnValue::Int(last_acc_time as i64));
                store.insert_or_update("t_practice", "uid", row, false);
                let cur_exp = actor_slot.as_ref().map_or(0, |a| a.experience_num as i32);
                Amf3Value::assoc_map([
                    ("exp", Amf3Value::Integer(cur_exp)),
                    ("lv", Amf3Value::Integer(user_lv)),
                ])
            }
        }
        // 1. friend RPCs (`legacy-ref/rpcfw/module/friend/Friend.class.php:20-210`, `FriendModule.swf`)
        // STUB: returns empty list / ok status until social friend graph is persisted
        ("friend", "getRecomdFriends" | "getRecentContacts" | "getFoeList") => {
            Amf3Value::dense_list([])
        }
        (
            "friend",
            "addFriend" | "delFriend" | "addBlackList" | "delBlackList" | "setFriendComment",
        ) => Amf3Value::String("ok".to_string()),

        // 2. mail RPCs (`legacy-ref/rpcfw/module/mail/Mail.class.php:20-260`, `MailModule.swf`)
        // STUB: returns default mailbox list / detail / action result
        (
            "mail",
            "getMailBoxList"
            | "getSysMailList"
            | "getSysItemMailList"
            | "getPlayMailList"
            | "getBattleMailList",
        ) => Amf3Value::assoc_map([
            ("mail_number", Amf3Value::Integer(0)),
            ("list", Amf3Value::dense_list([])),
        ]),
        (
            "mail",
            "getMailDetail" | "getSysMailDetail" | "getPlayMailDetail" | "getSysItemMailDetail",
        ) => Amf3Value::assoc_map([
            ("subject", Amf3Value::String("System".to_string())),
            (
                "content",
                Amf3Value::String("Welcome to King Pirate".to_string()),
            ),
            ("va_extra", Amf3Value::dense_list([])),
        ]),
        (
            "mail",
            "sendMail"
            | "deleteMail"
            | "deleteAllSystemMail"
            | "deleteAllBattleMail"
            | "deleteAllPlayerMail"
            | "deleteAllMailBoxMail"
            | " deleteAllMailBoxMail"
            | "fetchItem"
            | "fetchAllItems",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("grid", Amf3Value::dense_list([])),
        ]),

        // 3. guildskill, guildtask & extra guild RPCs
        // (`legacy-ref/rpcfw/module/guildskill/GuildSkill.class.php`,
        // `legacy-ref/rpcfw/module/guildtask/GuildTask.class.php`,
        // `legacy-ref/rpcfw/module/guild/Guild.class.php`)
        // STUB: returns ok and baseline guild tech/task/banquet state
        ("guildskill", "plusGuildTechLv" | "openGuildTech") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("lv", Amf3Value::Integer(2)),
        ]),
        ("guildtask", "getTaskInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("point", Amf3Value::Integer(100)),
            ("tasks", Amf3Value::dense_list([])),
        ]),
        (
            "guildtask",
            "acceptTask"
            | "abandonTask"
            | "doneTask"
            | "finishByGold"
            | "refeshTask"
            | "upgradeTask",
        ) => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("grid", Amf3Value::dense_list([])),
        ]),
        (
            "guild",
            "getGuildList"
            | "getApplyList"
            | "getDynamicList"
            | "getRecordList"
            | "getEnemyList",
        ) => Amf3Value::assoc_map([
            ("count", Amf3Value::Integer(0)),
            ("data", Amf3Value::dense_list([])),
        ]),
        ("guild", "getBanquetInfo" | "getClubInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("status", Amf3Value::Integer(0)),
        ]),
        (
            "guild",
            "applyGuild" | "cancelApply" | "modifySlogan" | "modifyPost" | "banquet" | "reward",
        ) => Amf3Value::String("ok".to_string()),

        // 4. rank & charity.getRankList (`legacy-ref/rpcfw/module/charity/Charity.class.php`)
        // STUB: returns empty rank list
        ("rank", _) | ("charity", "getRankList") | ("user", "getTopUserInfo" | "getTopEnemys") => {
            Amf3Value::dense_list([])
        }

        // 5. hook (`UserHookonModule.swf`)
        // STUB: returns ok and empty auto-attack result list
        ("hook" | "copy", "startAutoAtk" | "stopAutoAtk" | "getAutoAtkInfo" | "onceAutoAtk") => {
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("list", Amf3Value::dense_list([])),
            ])
        }

        _ => return None,
    };
    Some(val)
}
