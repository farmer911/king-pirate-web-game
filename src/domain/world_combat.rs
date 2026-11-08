//! Submodule extracted from `src/domain/mod.rs`.

use super::*;
use crate::actor::PlayerSessionActor;
use crate::amf3::Amf3Value;
use crate::data::DataStore;
use crate::gateway::ConnectionSession;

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
        // `Arena` (`legacy-ref/rpcfw/module/arena/Arena.class.php:52-260`,
        // `ArenaLogic.class.php:84-140`, `GameArenaModel.swf`).
        ("arena", "enterArena" | "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            let opp1 = Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(20002)),
                ("utid", Amf3Value::Integer(1)),
                ("uname", Amf3Value::String("Mihawk".to_string())),
                ("position", Amf3Value::Integer(99)),
                ("level", Amf3Value::Integer(20)),
            ]);
            let res_obj = Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("position", Amf3Value::Integer(100)),
                ("attack_num", Amf3Value::Integer(10)),
                ("buy_atk_num", Amf3Value::Integer(0)),
                ("cdtime", Amf3Value::Integer(0)),
                ("cd_status", Amf3Value::String("F".to_string())),
                ("va_opponents", Amf3Value::dense_list([opp1])),
                ("reward_time", Amf3Value::Integer(now_i32)),
                ("min_position", Amf3Value::Integer(100)),
                ("cur_suc", Amf3Value::Integer(0)),
                ("max_suc", Amf3Value::Integer(0)),
                ("upgrade_continue", Amf3Value::Integer(0)),
                ("hist", Amf3Value::dense_list([])),
            ]);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("res", res_obj),
            ])
        }
        ("arena", "leaveArena" | "clearCdtime" | "buyAddedChallenge" | "refreshBroadcast") => {
            Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))])
        }
        ("arena", "getPositionReward") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(100_000);
                let _ = actor.add_prestige(500);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("belly", Amf3Value::Integer(100_000)),
                ("prestige", Amf3Value::Integer(500)),
            ])
        }
        (
            "arena",
            "getPositionList" | "getRewardLuckyList" | "refreshPlayerList" | "getDefeatedNotice" | "defeatedNotice",
        ) => Amf3Value::dense_list([]),
        ("arena", "hasReward") => Amf3Value::Bool(false),
        // Remaining HUD Activity Icons (`ImpelDown`, `WorldResource`, `NpcResource`, `Pachinko`,
        // `GemMatrix`, `Cruise`, `RollPrestige`, `Roulette`, `Answer`, `CardGuess`, `BurningCrusade`,
        // `AbyssCopy`, `GatherWeal`, `ScratchCard`, `LuckyPointer`, `Bounty`, `PartnerTrial`,
        // `Lottery`, `Seasoul`, `RondomBox`, `TehuiShop`, `TwentyOneScores`, `Poker`, `Blood`, `Outlet`, `BlackMarket`).
        // `ImpelDown::getImpelDownInfo` (`legacy-ref/rpcfw/module/impeldown/ImpelDownDao.class.php:133-163`,
        // `MyImpelDown.class.php:99-113`, `prison_big.xml` / `prison_small.xml`).
        ("impeldown", "getImpelDownInfo") => {
            let uid = session.uid.unwrap_or(20001) as i32;
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid)),
                ("challenge_time", Amf3Value::Integer(now_i32)),
                ("coins", Amf3Value::Integer(5)),
                ("buy_coin_times", Amf3Value::Integer(0)),
                ("floor", Amf3Value::Integer(1)),
                ("floor_time", Amf3Value::Integer(now_i32)),
                ("prize_times", Amf3Value::Integer(2)),
                ("prize_time", Amf3Value::Integer(now_i32)),
                ("gold_prize_times", Amf3Value::Integer(3)),
                ("gold_prize_time", Amf3Value::Integer(now_i32)),
                ("hidden_floor_id", Amf3Value::Integer(0)),
                ("hidden_floor_time", Amf3Value::Integer(now_i32)),
                (
                    "va_impel_info",
                    Amf3Value::assoc_map([
                        ("npc_info", Amf3Value::dense_list([])),
                        ("end", Amf3Value::dense_list([])),
                        (
                            "progress",
                            Amf3Value::assoc_map([("1", Amf3Value::Integer(1))]),
                        ),
                    ]),
                ),
            ])
        }
        // `ImpelDown::getTop` (`legacy-ref/rpcfw/module/impeldown/ImpelDown.class.php:106-120`).
        ("impeldown", "getTop") => Amf3Value::assoc_map([
            ("top", Amf3Value::dense_list([])),
            ("self", Amf3Value::Integer(1)),
        ]),
        (
            "impeldown",
            "savingAce" | "getPrize" | "buyChallengeTime" | "refreshNpcList" | "refreshNpcListByGold",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            let fight_ret = build_quick_pve_battle_amf3(uid as u32, 1001);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("appraisal", Amf3Value::Integer(1)),
                ("fightRet", fight_ret),
                ("grid", grid),
            ])
        }
        (
            "worldResource",
            "worldResourceAttackList" | "worldResourceSignupList" | "guildworldResourceInfos",
        ) => Amf3Value::dense_list([]),
        ("worldResource", "enter" | "leave" | "signup" | "giveup" | "battleFieldUpdate") => {
            Amf3Value::String("ok".to_string())
        }
        ("npcresource", "resourceInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("res", Amf3Value::dense_list([])),
        ]),
        (
            "npcresource",
            "enterNpcResource"
            | "leaveNpcResource"
            | "attackResourceByUser"
            | "plunderResource"
            | "givenUpNpcResource"
            | "doNpcAttackNow",
        ) => Amf3Value::String("ok".to_string()),
        ("pachinko", "getUserPachinkoInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("times", Amf3Value::Integer(3)),
            ("gold", Amf3Value::Integer(100)),
            ("shots", Amf3Value::Integer(5)),
        ]),
        ("pachinko", "play" | "showHand") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_gold(100);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("gold", Amf3Value::Integer(100)),
            ])
        }
        ("gemmatrix", "getInfo" | "getScore") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("score", Amf3Value::Integer(100)),
            ("times", Amf3Value::Integer(5)),
            ("level", Amf3Value::Integer(1)),
        ]),
        ("gemmatrix", "explode" | "levelUp") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
                ("score", Amf3Value::Integer(120)),
            ])
        }
        ("cruise", "cruiseInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("cur_node", Amf3Value::Integer(1)),
            ("free_times", Amf3Value::Integer(3)),
            ("gold_times", Amf3Value::Integer(0)),
            ("dice_times", Amf3Value::Integer(3)),
            ("map_id", Amf3Value::Integer(1)),
        ]),
        ("cruise", "throwDice" | "chooseNode" | "arriveNode" | "answer" | "reCruise") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(20_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("step", Amf3Value::Integer(1)),
                ("cur_node", Amf3Value::Integer(2)),
            ])
        }
        ("rollprestige" | "roulette", "getInitInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("free_times", Amf3Value::Integer(3)),
            ("gold_times", Amf3Value::Integer(0)),
            ("prestige", Amf3Value::Integer(500)),
            ("exp", Amf3Value::Integer(5000)),
        ]),
        ("rollprestige" | "roulette", "start" | "batch" | "recievePrestige" | "recieveExp") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_prestige(500);
                let _ = actor.add_belly(20_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("prestige", Amf3Value::Integer(500)),
                ("exp", Amf3Value::Integer(5000)),
            ])
        }
        ("answer", "getInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("point", Amf3Value::Integer(100)),
            ("times", Amf3Value::Integer(10)),
            ("question_id", Amf3Value::Integer(1)),
        ]),
        ("answer", "answerQuestion") => {
            if let Some(actor) = actor_slot.as_mut() {
                let _ = actor.add_belly(20_000);
            }
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("point", Amf3Value::Integer(110)),
            ])
        }
        ("cardguess", "getInitInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("times", Amf3Value::Integer(5)),
            ("point", Amf3Value::Integer(100)),
        ]),
        ("cardguess", "getWinCards" | "getWinUsers") => Amf3Value::dense_list([]),
        ("cardguess", "bet" | "sendPrizeOver") => {
            Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))])
        }
        ("burningCrusade", "getInfo" | "getBattleInfo" | "getBufferShop" | "getFromation" | "getAutoFormationInfo") => {
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("cur_mission", Amf3Value::Integer(1)),
                ("max_mission", Amf3Value::Integer(1)),
                ("reset_times", Amf3Value::Integer(1)),
                ("stars", Amf3Value::Integer(10)),
            ])
        }
        ("burningCrusade", "getSelfRank" | "refreshRank") => Amf3Value::dense_list([]),
        ("burningCrusade", _) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            let fight_ret = build_quick_pve_battle_amf3(uid as u32, 1002);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("appraisal", Amf3Value::String("S".to_string())),
                ("fightRet", fight_ret),
                ("grid", grid),
            ])
        }
        ("abysscopy", "getUserInfo" | "getDirectlyPassInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("challenge_num", Amf3Value::Integer(3)),
            ("buy_num", Amf3Value::Integer(0)),
            ("passed", Amf3Value::dense_list([])),
        ]),
        ("abysscopy", _) => Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))]),
        ("gatherweal", "exchange") | ("rondombox", "open" | "exchange") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1), (70303, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        ("scratchcard" | "luckypointer", "getInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("free_times", Amf3Value::Integer(3)),
            ("point", Amf3Value::Integer(100)),
        ]),
        ("luckypointer", "getRollLog") => Amf3Value::dense_list([]),
        ("scratchcard" | "luckypointer", "roll") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("index", Amf3Value::Integer(1)),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        ("bounty", "getbounty" | "getintegrals") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("integral", Amf3Value::Integer(100)),
            ("bounty", Amf3Value::dense_list([])),
        ]),
        ("bounty", "exchange") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        ("partnertrial", "getInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("checkpoint", Amf3Value::Integer(1)),
            ("reset_times", Amf3Value::Integer(1)),
        ]),
        ("partnertrial", "rankInfo") => Amf3Value::dense_list([]),
        ("partnertrial", "doBattle" | "fetchDailyPrize" | "fetchPassPrize" | "resetCheckPoint") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            let fight_ret = build_quick_pve_battle_amf3(uid as u32, 1003);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("appraisal", Amf3Value::String("S".to_string())),
                ("fightRet", fight_ret),
                ("grid", grid),
            ])
        }
        ("lottery", "getInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("free_times", Amf3Value::Integer(3)),
            ("point", Amf3Value::Integer(100)),
            ("items", Amf3Value::dense_list([])),
        ]),
        ("lottery", "doLotteryOnce" | "doLotteryTimes" | "doLotteryAll" | "reset") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        ("seasoul", "composeSeasoul" | "openMultiPalace" | "openMultiStarfish" | "openPalaceBig") => {
            Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))])
        }
        ("tehuishop", "getInitInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("items", Amf3Value::dense_list([])),
        ]),
        ("tehuishop", "buy") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        ("twentyOneScores", "getUserInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("free_times", Amf3Value::Integer(3)),
            ("score", Amf3Value::Integer(0)),
            ("cards", Amf3Value::dense_list([])),
        ]),
        ("twentyOneScores", _) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("score", Amf3Value::Integer(21)),
                ("grid", grid),
            ])
        }
        ("poker", "getProcessInfo" | "processInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("point", Amf3Value::Integer(1000)),
            ("status", Amf3Value::Integer(0)),
        ]),
        ("poker", _) => Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))]),
        ("blood", "getInfo" | "getEnterInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("score", Amf3Value::Integer(0)),
            ("fail_count", Amf3Value::Integer(0)),
            ("receive_count", Amf3Value::Integer(3)),
        ]),
        ("blood", "serverRank") => Amf3Value::dense_list([]),
        ("blood", _) => Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))]),
        ("outlet", "getStock") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("items", Amf3Value::dense_list([])),
        ]),
        ("outlet", "buy") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        ("blackmarket", "buyBlackMarket" | "buyGoods" | "closeBlackMarket" | "refreshBlackMarket" | "setting" | "triggerBlackMarket") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // STUB: hard-coded elves actions (`legacy-ref/rpcfw/module/elves/Elves.class.php:43-75`)
        ("elves", "icsAll" | "icsTime" | "setModelLevel") => Amf3Value::String("ok".to_string()),
        // STUB: hard-coded boat battle info (`legacy-ref/rpcfw/module/boatbattle/BoatBattle.class.php:5-16`)
        ("boatbattle", "boatBattleUserInfo") => Amf3Value::assoc_map([
            ("bestPassed", Amf3Value::Integer(1)),
            ("bestScore", Amf3Value::Integer(1)),
            ("totalPoint", Amf3Value::Integer(1)),
            ("leftScore", Amf3Value::Integer(1)),
            ("leftTimes", Amf3Value::Integer(1)),
            ("buyTimes", Amf3Value::Integer(1)),
        ]),
        ("boatbattle", "weekRank") => Amf3Value::dense_list([]),
        ("boatbattle", _) => Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))]),
        // STUB: hard-coded outlet enter/leave (`legacy-ref/rpcfw/module/outlet/Outlet.class.php`)
        ("outlet", "enter" | "leave") => Amf3Value::String("ok".to_string()),
        // STUB: hard-coded bonusGrap info
        ("bonusGrap", "getInfo") => Amf3Value::assoc_map([
            ("send_times", Amf3Value::Integer(0)),
            ("grap_times", Amf3Value::Integer(0)),
            ("bonus_list", Amf3Value::dense_list([])),
        ]),
        ("bonusGrap", "fetchRewards" | "sendBonus") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // STUB: hard-coded exactivity exchangeInfo (`legacy-ref/rpcfw/module/exactivity/Exactivity.class.php`)
        ("exactivity", "exchangeInfo" | "exHistory") => Amf3Value::dense_list([]),
        ("exactivity", "exchange") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("grid", grid),
            ])
        }
        // STUB: C++ `lcserver` built-in `team` commands (`legacy-ref/lcserver/conf/game20002.xml:88, 174-182`)
        ("team", _) => Amf3Value::String("ok".to_string()),
        // STUB: hard-coded empty lists for social/copy/market queries
        (
            "herocopy" | "allblue" | "friend" | "guild" | "salesroom",
            "getHeroCopyInfo"
            | "getFriendList"
            | "getBlackList"
            | "getGuildAndMemberInfo"
            | "getMemberInfo"
            | "getSalesroomInfo",
        ) => Amf3Value::dense_list([]),
        // STUB: hard-coded "ok" (`ExchangeShop.class.php`)
        ("exchangeshop", "getIsReward" | "addReward" | "buyPoint" | "exItem") => {
            Amf3Value::String("ok".to_string())
        }
        ("exchangeshop", "exchangShopInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("point", Amf3Value::Integer(100)),
        ]),
        // STUB: Explore map (`legacy-ref/rpcfw/module/explore/Explore.class.php:20-160`)
        ("explore", "getExploreInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("pos", Amf3Value::Integer(1)),
            ("box", Amf3Value::dense_list([])),
        ]),
        (
            "explore",
            "explorePos" | "quickExplore" | "moveToBag" | "sellItems" | "openSlot",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70_209, 1)], now_i32);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("pos", Amf3Value::Integer(2)),
                ("item_id", Amf3Value::Integer(70_209)),
                ("grid", grid.clone()),
                ("bag", grid),
            ])
        }
        // STUB: Tower of Trial (`legacy-ref/rpcfw/module/tower/Tower.class.php`)
        ("tower", "getTowerInfo") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("cur_level", Amf3Value::Integer(1)),
            ("max_level", Amf3Value::Integer(1)),
            ("can_fail", Amf3Value::Integer(3)),
            ("reset_num", Amf3Value::Integer(2)),
        ]),
        (
            "tower",
            "defeatMonster"
            | "resetTower"
            | "sweep"
            | "endSweep"
            | "buyDefeatNum"
            | "enterSpecailLevel",
        ) => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let grid = grant_items_to_bag(store, uid, &[(70_209, 1)], now_i32);
            let fight_ret = build_quick_pve_battle_amf3(uid as u32, 1004);
            Amf3Value::assoc_map([
                ("ret", Amf3Value::String("ok".to_string())),
                ("appraisal", Amf3Value::String("S".to_string())),
                ("fightRet", fight_ret),
                ("grid", grid),
            ])
        }
        // STUB: Tournament and war action RPCs (`olympic`, `groupwar`, `worldwar`, `guildwar`, `worldteam`, `worldpeak`)
        (
            "olympic" | "groupwar" | "worldwar" | "guildwar" | "worldteam" | "worldpeak",
            "enter"
            | "leave"
            | "signUp"
            | "signup"
            | "register"
            | "cheer"
            | "worship"
            | "getPrize"
            | "getReward"
            | "clearUpdTime",
        ) => Amf3Value::assoc_map([("ret", Amf3Value::String("ok".to_string()))]),
        // STUB: Salesroom auction house (`legacy-ref/rpcfw/module/salesroom/Salesroom.class.php`)
        (
            "salesroom",
            "getItemList" | "getMyBidItemList" | "getMySaleItemList",
        ) => Amf3Value::dense_list([]),
        (
            "salesroom",
            "buyItem" | "bidItem" | "consignItem" | "cancelConsign",
        ) => Amf3Value::String("ok".to_string()),
        // `Port` (`legacy-ref/rpcfw/module/port/Port.class.php:200-415`, `PortBerth.class.php:81-222`)
        ("port", "getPort") => Amf3Value::Integer(1),
        ("port", "getMoveCD") => Amf3Value::Integer(0),
        ("port", "enterPort" | "leavePort" | "leavePortResource") => {
            Amf3Value::String("ok".to_string())
        }
        ("port", "portBerthInfo") => Amf3Value::assoc_map([
            ("data", Amf3Value::dense_list([])),
            ("page_count", Amf3Value::Integer(1)),
        ]),
        ("port", "selfBerthInfo") => Amf3Value::assoc_map([
            ("data", Amf3Value::dense_list([])),
            ("page_count", Amf3Value::Integer(1)),
            ("page_id", Amf3Value::Integer(1)),
        ]),
        ("port", "enterPortResource" | "selfResourceInfo" | "resourceInfo") => {
            Amf3Value::dense_list([])
        }
        ("port", "moveInPort") => Amf3Value::assoc_map([
            ("move_success", Amf3Value::Bool(true)),
            ("belly", Amf3Value::Integer(12_450_000)),
        ]),
        ("port", "resetPlunderCdByGold") => Amf3Value::assoc_map([
            ("reset_success", Amf3Value::Bool(true)),
            ("gold", Amf3Value::Integer(0)),
        ]),
        // `Jewelry` (`legacy-ref/rpcfw/module/jewelry/Jewelry.class.php:43-653`, `JewelryLogic.class.php:24-63`)
        ("jewelry", "getStrengthInfo") => Amf3Value::Integer(1_000),
        ("jewelry", "refreshInfo") => Amf3Value::assoc_map([
            ("element", Amf3Value::Integer(1_000)),
            ("energy", Amf3Value::Integer(1_000)),
            ("vip_free_num", Amf3Value::Integer(3)),
            ("emoyinzi", Amf3Value::Integer(1_000)),
        ]),
        ("jewelry", "reinforce") => Amf3Value::assoc_map([
            ("ret", Amf3Value::String("ok".to_string())),
            ("elecost", Amf3Value::Integer(0)),
            ("reinforce_success", Amf3Value::Integer(1)),
        ]),
        ("jewelry", "refresh") => Amf3Value::assoc_map([
            ("fresh", Amf3Value::dense_list([])),
            ("baginfo", Amf3Value::dense_list([])),
            ("costgold", Amf3Value::Integer(0)),
            ("costbelly", Amf3Value::Integer(0)),
            ("costenergy", Amf3Value::Integer(0)),
        ]),
        ("jewelry", "replace") => Amf3Value::assoc_map([
            ("success", Amf3Value::Bool(true)),
            ("sealinfo", Amf3Value::dense_list([])),
            ("freshinfo", Amf3Value::dense_list([])),
        ]),
        ("jewelry", "sealTransfer") => Amf3Value::assoc_map([
            ("success", Amf3Value::Bool(true)),
            ("seal_info_a", Amf3Value::dense_list([])),
            ("seal_info_b", Amf3Value::dense_list([])),
            ("baginfo", Amf3Value::dense_list([])),
            ("gold", Amf3Value::Integer(0)),
            ("belly", Amf3Value::Integer(0)),
            ("energy", Amf3Value::Integer(0)),
        ]),
        ("jewelry", "reBrith") => Amf3Value::assoc_map([
            ("success", Amf3Value::Bool(true)),
            ("elementsStone", Amf3Value::Integer(0)),
            ("item_text", Amf3Value::dense_list([])),
        ]),
        // `DaimonApple` (`legacy-ref/rpcfw/module/daimonapple/DaimonApple.class.php:3-86`)
        ("daimonApple" | "daimonapple", "getInfo") => Amf3Value::dense_list([]),
        ("daimonApple" | "daimonapple", "transfer") => Amf3Value::assoc_map([
            ("transfer_success", Amf3Value::String("ok".to_string())),
            ("olditeminfo", Amf3Value::dense_list([])),
            ("newiteminfo", Amf3Value::dense_list([])),
        ]),
        ("daimonApple" | "daimonapple", "composite" | "split") => {
            Amf3Value::assoc_map([("bag", Amf3Value::dense_list([]))])
        }
        // `WorldBoat` (`legacy-ref/rpcfw/module/worldboat/WorldBoat.class.php:3-6`) &
        // `WorldBullFightArena` (`legacy-ref/rpcfw/module/worldbullfightarena/WorldBullFightArena.class.php:3-6`)
        ("worldboat" | "worldbullfightarena", "getUserActiveInfo") => Amf3Value::dense_list([]),
        // `Crystal` (`legacy-ref/rpcfw/module/crystal/Crystal.class.php:17-52`,
        // `legacy-ref/rpcfw/module/crystal/CrystalLogic.class.php:5-165`)
        ("crystal", "getInfo") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_crystal",
                &[
                    "crystal_id",
                    "crystal_lv",
                    "crystal_satus",
                    "last_crystal_times",
                    "summon_time",
                ],
                &[("uid", crate::data::WhereCond::Eq(crate::data::ColumnValue::Int(uid)))],
                Some(1),
            );
            let (cid, clv, cstatus, times, stime) = if let Some(r) = rows.first() {
                (
                    r.get("crystal_id").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    r.get("crystal_lv").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    r.get("crystal_satus").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    r.get("last_crystal_times").and_then(|v| v.as_i64()).unwrap_or(5) as i32,
                    r.get("summon_time").and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64) as i32,
                )
            } else {
                let mut row = std::collections::BTreeMap::new();
                row.insert("uid".to_string(), crate::data::ColumnValue::Int(uid));
                row.insert("crystal_id".to_string(), crate::data::ColumnValue::Int(0));
                row.insert("crystal_lv".to_string(), crate::data::ColumnValue::Int(0));
                row.insert("crystal_satus".to_string(), crate::data::ColumnValue::Int(0));
                row.insert("last_crystal_times".to_string(), crate::data::ColumnValue::Int(5));
                row.insert("summon_time".to_string(), crate::data::ColumnValue::Int(now_i32 as i64));
                store.insert_or_update("t_crystal", "uid", row, false);
                (0, 0, 0, 5, now_i32)
            };
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(uid as i32)),
                ("crystal_id", Amf3Value::Integer(cid)),
                ("crystal_lv", Amf3Value::Integer(clv)),
                ("crystal_satus", Amf3Value::Integer(cstatus)),
                ("last_crystal_times", Amf3Value::Integer(times)),
                ("summon_time", Amf3Value::Integer(stime)),
            ])
        }
        ("crystal", "summon") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_crystal",
                &["last_crystal_times"],
                &[("uid", crate::data::WhereCond::Eq(crate::data::ColumnValue::Int(uid)))],
                Some(1),
            );
            let cur_times = rows
                .first()
                .and_then(|r| r.get("last_crystal_times"))
                .and_then(|v| v.as_i64())
                .unwrap_or(5);
            let mut row = std::collections::BTreeMap::new();
            row.insert("uid".to_string(), crate::data::ColumnValue::Int(uid));
            row.insert("crystal_id".to_string(), crate::data::ColumnValue::Int(101));
            row.insert("crystal_lv".to_string(), crate::data::ColumnValue::Int(1));
            row.insert("crystal_satus".to_string(), crate::data::ColumnValue::Int(0));
            row.insert(
                "last_crystal_times".to_string(),
                crate::data::ColumnValue::Int((cur_times - 1).max(0)),
            );
            row.insert("summon_time".to_string(), crate::data::ColumnValue::Int(now_i32 as i64));
            store.insert_or_update("t_crystal", "uid", row, false);
            Amf3Value::Integer(101)
        }
        ("crystal", "lvUp") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_crystal",
                &["crystal_id", "crystal_lv", "last_crystal_times", "summon_time"],
                &[("uid", crate::data::WhereCond::Eq(crate::data::ColumnValue::Int(uid)))],
                Some(1),
            );
            let cid = rows.first().and_then(|r| r.get("crystal_id")).and_then(|v| v.as_i64()).unwrap_or(101);
            let clv = (rows.first().and_then(|r| r.get("crystal_lv")).and_then(|v| v.as_i64()).unwrap_or(1) + 1).min(5);
            let times = rows.first().and_then(|r| r.get("last_crystal_times")).and_then(|v| v.as_i64()).unwrap_or(4);
            let stime = rows.first().and_then(|r| r.get("summon_time")).and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64);
            let cstatus = if clv >= 5 { 1 } else { 0 };
            let mut row = std::collections::BTreeMap::new();
            row.insert("uid".to_string(), crate::data::ColumnValue::Int(uid));
            row.insert("crystal_id".to_string(), crate::data::ColumnValue::Int(cid));
            row.insert("crystal_lv".to_string(), crate::data::ColumnValue::Int(clv));
            row.insert("crystal_satus".to_string(), crate::data::ColumnValue::Int(cstatus));
            row.insert("last_crystal_times".to_string(), crate::data::ColumnValue::Int(times));
            row.insert("summon_time".to_string(), crate::data::ColumnValue::Int(stime));
            store.insert_or_update("t_crystal", "uid", row, false);
            Amf3Value::assoc_map([("result", Amf3Value::String("ok".to_string()))])
        }
        ("crystal", "lvUpByGold") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_crystal",
                &["crystal_id", "last_crystal_times", "summon_time"],
                &[("uid", crate::data::WhereCond::Eq(crate::data::ColumnValue::Int(uid)))],
                Some(1),
            );
            let cid = rows.first().and_then(|r| r.get("crystal_id")).and_then(|v| v.as_i64()).unwrap_or(101);
            let times = rows.first().and_then(|r| r.get("last_crystal_times")).and_then(|v| v.as_i64()).unwrap_or(4);
            let stime = rows.first().and_then(|r| r.get("summon_time")).and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64);
            let mut row = std::collections::BTreeMap::new();
            row.insert("uid".to_string(), crate::data::ColumnValue::Int(uid));
            row.insert("crystal_id".to_string(), crate::data::ColumnValue::Int(cid));
            row.insert("crystal_lv".to_string(), crate::data::ColumnValue::Int(5));
            row.insert("crystal_satus".to_string(), crate::data::ColumnValue::Int(1));
            row.insert("last_crystal_times".to_string(), crate::data::ColumnValue::Int(times));
            row.insert("summon_time".to_string(), crate::data::ColumnValue::Int(stime));
            store.insert_or_update("t_crystal", "uid", row, false);
            Amf3Value::String("ok".to_string())
        }
        ("crystal", "onClickLvUp") => Amf3Value::String("err".to_string()),
        ("crystal", "getResource") => {
            let uid = session.uid.unwrap_or(20001) as i64;
            let rows = store.select(
                "t_crystal",
                &["last_crystal_times", "summon_time"],
                &[("uid", crate::data::WhereCond::Eq(crate::data::ColumnValue::Int(uid)))],
                Some(1),
            );
            let times = rows.first().and_then(|r| r.get("last_crystal_times")).and_then(|v| v.as_i64()).unwrap_or(4);
            let stime = rows.first().and_then(|r| r.get("summon_time")).and_then(|v| v.as_i64()).unwrap_or(now_i32 as i64);
            let mut row = std::collections::BTreeMap::new();
            row.insert("uid".to_string(), crate::data::ColumnValue::Int(uid));
            row.insert("crystal_id".to_string(), crate::data::ColumnValue::Int(0));
            row.insert("crystal_lv".to_string(), crate::data::ColumnValue::Int(0));
            row.insert("crystal_satus".to_string(), crate::data::ColumnValue::Int(0));
            row.insert("last_crystal_times".to_string(), crate::data::ColumnValue::Int(times));
            row.insert("summon_time".to_string(), crate::data::ColumnValue::Int(stime));
            store.insert_or_update("t_crystal", "uid", row, false);
            Amf3Value::assoc_map([
                ("hero", Amf3Value::dense_list([])),
                ("bag", Amf3Value::dense_list([])),
            ])
        }
        _ => return None,
    })
}
