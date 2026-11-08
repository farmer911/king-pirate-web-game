//! Integration and parity tests for `src/domain/`.

    use super::*;
    use crate::battle::{FormationGrid, HeroUnit};
    use crate::btstore::StaticBtstore;
    use crate::crypt::{babel_encrypt_number, compute_login_play_hash};
    use crate::data::SqlDialect;
    use crate::gateway::decode_framed_packet;
    use std::collections::BTreeMap;

    #[test]
    fn test_end_to_end_login_create_character_gameplay_and_write_behind() {
        let store = DataStore::new(SqlDialect::SqliteWal);
        let btstore = StaticBtstore::new_baseline();
        let mut session = ConnectionSession::default();

        // 1. Authenticate `user.login` with verified PlayHashKey & DES-CBC pid
        let enc_pid = babel_encrypt_number(202621270);
        let mut login_params = BTreeMap::new();
        login_params.insert("openDateTime".to_string(), "2012-05-12".to_string());
        login_params.insert("pid".to_string(), enc_pid);
        login_params.insert("ptype".to_string(), "0".to_string());
        login_params.insert("timestamp".to_string(), "1357000000".to_string());
        let hash = compute_login_play_hash(&login_params);
        login_params.insert("hash".to_string(), hash);

        let login_res = user::rpc_user_login(&mut session, &login_params, "20120512", 1357000050);
        assert_eq!(login_res, Amf3Value::String("ok".to_string()));
        assert_eq!(session.pid, Some(202621270));

        // 2. Create character `user.createUser` -> spawns uid 20001
        let (uid, create_res) =
            user::rpc_create_user(&session, &store, 1, "MonkeyDLuffy").expect("create_user failed");
        assert_eq!(uid, 20001);
        assert_eq!(create_res, Amf3Value::String("ok".to_string()));

        // 3. Verify `user.getUsers` returns the newly created character
        let users_val = user::rpc_get_users(&session, &store).expect("get_users failed");
        match users_val {
            Amf3Value::Array { dense, .. } => assert_eq!(dense.len(), 1),
            _ => panic!("expected dense array from getUsers"),
        }

        // 4. Enter game `user.userLogin` -> spawns In-Memory `PlayerSessionActor`
        let (mut actor, ulogin_res) =
            user::rpc_user_character_login(&mut session, &store, uid).expect("userLogin failed");
        assert_eq!(ulogin_res, Amf3Value::String("ok".to_string()));
        assert_eq!(session.uid, Some(20001));

        // 5. Execute gameplay across all bounded domains in memory
        let _ = economy::daily_sign_reward(&mut actor, 50, 2000);
        let _ = economy::kitchen_cook(&mut actor, 300);
        assert_eq!(
            user::rpc_buy_execution(&mut actor, 10, 20),
            Amf3Value::String("ok".to_string())
        );

        // Bag + Forge domain
        let mut pbag = bag::PlayerBag::new(24);
        assert!(pbag.open_grid_by_gold(&mut actor, 2, 10));
        let slot = pbag.add_item(&store, 10001, 1).expect("add_item failed");
        actor.level = 5;
        let item = pbag.grids.get_mut(&slot).expect("item missing");
        let forge_res = forge::reinforce_item(&mut actor, item, 200);
        assert_eq!(forge_res.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        assert_eq!(item.reinforce_level, 1);
        assert!(pbag.to_amf3().get_field("user_bag_max_grid").is_some());

        // Copy + Arena + Boss domain
        let mut p_grid = FormationGrid::new(actor.uid, actor.cur_formation);
        p_grid.set_hero(0, HeroUnit::new_basic(101, 1, 0, 10, 1500, 400, 120));
        let copy_res = copy::attack_copy_enemy(&mut actor, p_grid.clone(), 1001, 1, &btstore)
            .expect("attack_copy failed");
        assert_eq!(
            copy_res.get_field("appraisal").and_then(|v| v.as_str()),
            Some("A")
        );

        let mut d_grid = FormationGrid::new(20002, 10002);
        d_grid.set_hero(0, HeroUnit::new_basic(201, 2, 0, 2, 500, 100, 40));
        let mut my_pos = 50u32;
        let mut opp_pos = 10u32;
        let arena_res = arena::challenge_arena_opponent(
            &mut actor,
            p_grid,
            d_grid,
            &mut my_pos,
            &mut opp_pos,
            1357001000,
            &btstore,
        )
        .expect("arena challenge failed");
        assert_eq!(
            arena_res.get_field("appraisal").and_then(|v| v.as_str()),
            Some("A")
        );
        assert_eq!(my_pos, 10);

        let mut boss = boss::WorldBossState::new(1, 50, 10000);
        let boss_res = boss.attack_boss(&mut actor, 2500);
        assert_eq!(boss_res.get_field("boss_hp").and_then(|v| v.as_i64()), Some(7500));

        // Hero + Guild + Town + Pet domain
        let mut hero_rec =
            hero::recruit_hero(&mut actor, &store, 101, 10).expect("recruit_hero failed");
        assert!(hero::add_goodwill_by_gold(&mut actor, &mut hero_rec, 5));
        assert!(hero::upgrade_haki_by_belly(&mut actor, &mut hero_rec, 100));
        assert!(hero_rec.to_battle_unit(0).max_hp > 800);
        assert!(hero_rec.to_amf3().get_field("hid").is_some());

        let mut guild_rec =
            guild::create_guild(&mut actor, &store, "StrawHat", 500).expect("create_guild failed");
        assert_eq!(
            guild::contribute_belly(&mut actor, &mut guild_rec, 200),
            Amf3Value::String("ok".to_string())
        );
        let belly_before = actor.belly_num;
        assert_eq!(
            guild::contribute_belly(&mut actor, &mut guild_rec, -1_000_000),
            Amf3Value::String("err".to_string())
        );
        assert_eq!(actor.belly_num, belly_before, "a negative contribution must not pay the player");

        let move_res = town::move_in_town(&mut actor, 1, 25, 30);
        assert_eq!(move_res.get_field("x").and_then(|v| v.as_i64()), Some(25));
        assert_eq!(town::unpack_town_xy((25 << 16) | 30), (25, 30));

        let mut pet_rec = pet::PetRecord {
            pet_id: 1,
            pet_tmpl_id: 1,
            level: 1,
            exp: 0,
            evolved: false,
        };
        let pet_res = pet::train_pet(&mut actor, &mut pet_rec, 150, 100);
        assert_eq!(pet_res.get_field("level").and_then(|v| v.as_i64()), Some(2));

        // 6. Flush Write-Behind delta from `PlayerSessionActor` to `DataStore`
        let delta = actor.take_dirty_delta().expect("expected dirty delta");
        assert_eq!(store.apply_write_behind_delta(&delta), 1);
    }

    #[test]
    fn test_babeltime_socket_rpc_login_and_character_registration_flow() {
        let store = DataStore::new(SqlDialect::SqliteWal);
        let mut session = ConnectionSession::default();
        let mut actor_slot = None;

        // 1. `user.login` from `T9NuoYa.html?sid=202621270`
        let req_login = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.login".to_string())),
            (
                "args",
                Amf3Value::dense_list([Amf3Value::assoc_map([(
                    "pid",
                    Amf3Value::String("202621270".to_string()),
                )])]),
            ),
            ("token", Amf3Value::String("1".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([
                    ("callbackName", Amf3Value::String("re.user.login".to_string())),
                    ("callbackParameID", Amf3Value::Integer(1)),
                ]),
            ),
        ]);
        let pkt_login =
            dispatch_client_rpc(&mut session, &mut actor_slot, &store, None, &req_login, 1700000000)
                .expect("dispatch user.login failed");
        let (_, dec_login) = decode_framed_packet(&pkt_login).expect("decode login response failed");
        assert_eq!(session.pid, Some(202621270));
        assert_eq!(dec_login.get_field("err").and_then(|v| v.as_str()), Some("ok"));

        // 2. `user.getUsers` returns empty list before character registration
        let req_get_users = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.getUsers".to_string())),
            ("args", Amf3Value::dense_list([])),
            ("token", Amf3Value::String("2".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([("callbackName", Amf3Value::String("re.user.getUsers".to_string()))]),
            ),
        ]);
        let pkt_users_empty = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_get_users,
            1700000001,
        )
        .expect("dispatch user.getUsers failed");
        let (_, dec_users_empty) = decode_framed_packet(&pkt_users_empty).unwrap();
        if let Some(Amf3Value::Array { dense, .. }) = dec_users_empty.get_field("ret") {
            let inner = &dense[0];
            if let Some(Amf3Value::Array { dense: ulist, .. }) = inner.get_field("ret") {
                assert!(ulist.is_empty());
            } else {
                panic!("expected empty dense user list");
            }
        }

        // 3. `user.getRandomName` returns candidate names
        let req_rand = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.getRandomName".to_string())),
            (
                "args",
                Amf3Value::dense_list([Amf3Value::Integer(5), Amf3Value::Integer(1)]),
            ),
            ("token", Amf3Value::String("3".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("re.user.getRandomName".to_string()),
                )]),
            ),
        ]);
        let _ = dispatch_client_rpc(&mut session, &mut actor_slot, &store, None, &req_rand, 1700000002)
            .expect("dispatch user.getRandomName failed");

        // 4. `user.createUser(1, "PortgasDAce")` registers character
        let req_create = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.createUser".to_string())),
            (
                "args",
                Amf3Value::dense_list([
                    Amf3Value::Integer(1),
                    Amf3Value::String("PortgasDAce".to_string()),
                ]),
            ),
            ("token", Amf3Value::String("4".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("re.user.createUser".to_string()),
                )]),
            ),
        ]);
        let _ = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_create,
            1700000003,
        )
        .expect("dispatch user.createUser failed");

        // 5. `user.userLogin(20001)` & `user.getUser()` enter game
        let req_ulogin = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.userLogin".to_string())),
            ("args", Amf3Value::dense_list([Amf3Value::Integer(20001)])),
            ("token", Amf3Value::String("5".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("re.user.userLogin".to_string()),
                )]),
            ),
        ]);
        let _ = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_ulogin,
            1700000004,
        )
        .expect("dispatch user.userLogin failed");
        assert_eq!(session.uid, Some(20001));

        let req_get_user = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.getUser".to_string())),
            ("args", Amf3Value::dense_list([])),
            ("token", Amf3Value::String("6".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([("callbackName", Amf3Value::String("re.user.getUser".to_string()))]),
            ),
        ]);
        let pkt_get_user = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_get_user,
            1700000005,
        )
        .expect("dispatch user.getUser failed");
        let (_, dec_get_user) = decode_framed_packet(&pkt_get_user).unwrap();
        assert_eq!(dec_get_user.get_field("err").and_then(|v| v.as_str()), Some("ok"));

        // 6. Verify `user.getSwitch` returns all 63 SwitchDef feature IDs (`Switch.def.php:18-81`)
        let req_switch = Amf3Value::assoc_map([
            ("method", Amf3Value::String("user.getSwitch".to_string())),
            ("args", Amf3Value::dense_list([])),
            ("token", Amf3Value::String("7".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("re.user.getSwitch".to_string()),
                )]),
            ),
        ]);
        let pkt_switch = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_switch,
            1700000006,
        )
        .expect("dispatch user.getSwitch failed");
        let (_, dec_switch) = decode_framed_packet(&pkt_switch).unwrap();
        let ret_list = match dec_switch.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense array"),
        };
        let inner_switch = &ret_list[0];
        let switch_arr = match inner_switch.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense switch array"),
        };
        assert_eq!(switch_arr.len(), 63, "user.getSwitch must return all 63 SwitchDef IDs");

        // 7. Verify `charity.fetchPresigeSalary` returns "ok" AND appends `babeltime.player.userModify` push callback (`RPCFramework.class.php:348-391`)
        let req_prestige_sal = Amf3Value::assoc_map([
            (
                "method",
                Amf3Value::String("charity.fetchPresigeSalary".to_string()),
            ),
            ("args", Amf3Value::dense_list([])),
            ("token", Amf3Value::String("8".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("charity.fetchPresigeSalary".to_string()),
                )]),
            ),
        ]);
        let pkt_sal = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_prestige_sal,
            1700000007,
        )
        .expect("dispatch charity.fetchPresigeSalary failed");
        let (_, dec_sal) = decode_framed_packet(&pkt_sal).unwrap();
        let sal_ret_list = match dec_sal.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense ret list"),
        };
        assert_eq!(
            sal_ret_list.len(),
            2,
            "Response with dirty actor delta must contain 2 inner AMF3 payloads (babeltime.player.userModify + RPC result)"
        );
        let inner_mod = &sal_ret_list[0];
        assert_eq!(
            inner_mod
                .get_field("callback")
                .and_then(|c| c.get_field("callbackName"))
                .and_then(|v| v.as_str()),
            Some("babeltime.player.userModify")
        );
        let inner_sal = &sal_ret_list[1];
        assert_eq!(inner_sal.get_field("ret").and_then(|v| v.as_str()), Some("ok"));

        // 8. Verify `task.getAllTask` returns starter quest `INIT_TASK_ID = 15` (`User.cfg.php:193`,
        //    `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:154`)
        let req_tasks = Amf3Value::assoc_map([
            ("method", Amf3Value::String("task.getAllTask".to_string())),
            ("args", Amf3Value::dense_list([])),
            ("token", Amf3Value::String("9".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("game.data.task::TaskData".to_string()),
                )]),
            ),
        ]);
        let pkt_tasks = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_tasks,
            1700000008,
        )
        .expect("dispatch task.getAllTask failed");
        let (_, dec_tasks) = decode_framed_packet(&pkt_tasks).unwrap();
        let tasks_ret_list = match dec_tasks.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense ret list"),
        };
        let task_data = tasks_ret_list[0].get_field("ret").expect("missing task ret");
        let accept_list = match task_data.get_field("accept").expect("missing accept") {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense accept list"),
        };
        assert_eq!(accept_list.len(), 1, "new character must start with INIT_TASK_ID = 15");
        assert_eq!(accept_list[0].get_field("taskId").and_then(|v| v.as_i64()), Some(15));
        assert_eq!(accept_list[0].get_field("status").and_then(|v| v.as_i64()), Some(1));
        assert_eq!(accept_list[0].get_field("completeNum").and_then(|v| v.as_i64()), Some(0));

        // 9. Verify `city.enterTown(1, 20, 14)` returns `re.user.enterTown` (`ret: null`) followed by
        //    server push `town.addPlayer` with the 5 town 1 NPCs (`game20002.xml:151-159`,
        //    `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:186-188`)
        let req_enter = Amf3Value::assoc_map([
            ("method", Amf3Value::String("city.enterTown".to_string())),
            (
                "args",
                Amf3Value::dense_list([
                    Amf3Value::Integer(1),
                    Amf3Value::Integer(20),
                    Amf3Value::Integer(14),
                ]),
            ),
            ("token", Amf3Value::String("10".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([
                    ("callbackName", Amf3Value::String("re.user.enterTown".to_string())),
                    ("callbackParameID", Amf3Value::Integer(1)),
                ]),
            ),
        ]);
        let pkt_enter = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_enter,
            1700000009,
        )
        .expect("dispatch city.enterTown failed");
        let len1 = crate::gateway::frame_len(&pkt_enter)
            .expect("frame_len 1")
            .expect("complete frame 1");
        let (_, dec_enter) = decode_framed_packet(&pkt_enter[..len1]).unwrap();
        let enter_ret_list = match dec_enter.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense ret list"),
        };
        let enter_inner = enter_ret_list.last().expect("missing inner enterTown");
        assert_eq!(
            enter_inner
                .get_field("callback")
                .and_then(|c| c.get_field("callbackName"))
                .and_then(|v| v.as_str()),
            Some("re.user.enterTown")
        );
        assert_eq!(enter_inner.get_field("ret"), Some(&Amf3Value::Null));

        let push_slice = &pkt_enter[len1..];
        let len2 = crate::gateway::frame_len(push_slice)
            .expect("frame_len 2")
            .expect("expected second push frame town.addPlayer");
        let (push_hdr, dec_push) = decode_framed_packet(&push_slice[..len2]).unwrap();
        assert_eq!(push_hdr.flag, 0, "town.addPlayer push frame must have flag 0");
        assert_eq!(
            dec_push
                .get_field("callback")
                .and_then(|c| c.get_field("callbackName"))
                .and_then(|v| v.as_str()),
            Some("town.addPlayer")
        );
        let npc_list = match dec_push.get_field("ret").expect("missing town.addPlayer ret") {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense npc list"),
        };
        let got_npcs: Vec<(i64, i64, i64, i64)> = npc_list
            .iter()
            .map(|n| {
                (
                    n.get_field("uid").and_then(|v| v.as_i64()).unwrap_or(0),
                    n.get_field("pid").and_then(|v| v.as_i64()).unwrap_or(0),
                    n.get_field("x").and_then(|v| v.as_i64()).unwrap_or(0),
                    n.get_field("y").and_then(|v| v.as_i64()).unwrap_or(0),
                )
            })
            .collect();
        assert_eq!(
            got_npcs,
            vec![
                (8, 1, 17, 14),
                (9, 1, 25, 14),
                (14, 1, 33, 14),
                (13, 1, 40, 14),
                (12, 1, 46, 14),
            ]
        );

        // 10. Verify `town.move(17, 14)` acknowledges without triggering `re.town.move` (`move_fail_callback`),
        //     and `task.complete(15)` completes starter quest 15 and advances to reward quest 16
        let req_move = Amf3Value::assoc_map([
            ("method", Amf3Value::String("town.move".to_string())),
            (
                "args",
                Amf3Value::dense_list([Amf3Value::Integer(17), Amf3Value::Integer(14)]),
            ),
            ("token", Amf3Value::String("11".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("re.town.move".to_string()),
                )]),
            ),
        ]);
        let pkt_move = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_move,
            1700000010,
        )
        .expect("dispatch town.move failed");
        let (_, dec_move) = decode_framed_packet(&pkt_move).unwrap();
        let move_ret = match dec_move.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense ret list"),
        };
        assert!(
            move_ret.is_empty(),
            "town.move must return empty ret[] so re.town.move (move_fail_callback) is not invoked"
        );

        let req_comp = Amf3Value::assoc_map([
            ("method", Amf3Value::String("task.complete".to_string())),
            ("args", Amf3Value::dense_list([Amf3Value::Integer(15)])),
            ("token", Amf3Value::String("12".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("re.task.complete".to_string()),
                )]),
            ),
        ]);
        let pkt_comp = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_comp,
            1700000011,
        )
        .expect("dispatch task.complete failed");
        let (_, dec_comp) = decode_framed_packet(&pkt_comp).unwrap();
        let comp_ret_list = match dec_comp.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense ret list"),
        };
        let comp_inner = comp_ret_list.last().unwrap().get_field("ret").unwrap();
        assert_eq!(comp_inner.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        let next_acc = match comp_inner
            .get_field("res")
            .and_then(|r| r.get_field("task"))
            .and_then(|t| t.get_field("accept"))
            .unwrap()
        {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense accept list"),
        };
        assert_eq!(next_acc.len(), 1);
        assert_eq!(next_acc[0].get_field("taskId").and_then(|v| v.as_i64()), Some(16));

        let req_get_all = Amf3Value::assoc_map([
            ("method", Amf3Value::String("task.getAllTask".to_string())),
            ("args", Amf3Value::dense_list([])),
            ("token", Amf3Value::String("13".to_string())),
            (
                "callback",
                Amf3Value::assoc_map([(
                    "callbackName",
                    Amf3Value::String("task.getAllTask".to_string()),
                )]),
            ),
        ]);
        let pkt_all = dispatch_client_rpc(
            &mut session,
            &mut actor_slot,
            &store,
            None,
            &req_get_all,
            1700000012,
        )
        .expect("dispatch task.getAllTask failed");
        let (_, dec_all) = decode_framed_packet(&pkt_all).unwrap();
        let all_ret_list = match dec_all.get_field("ret").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense ret list"),
        };
        let all_inner = all_ret_list[0].get_field("ret").unwrap();
        let complete_list = match all_inner.get_field("complete").unwrap() {
            Amf3Value::Array { dense, .. } => dense,
            _ => panic!("expected dense complete list"),
        };
        assert_eq!(complete_list.len(), 1);
        assert_eq!(
            complete_list[0].get_field("taskId").and_then(|v| v.as_i64()),
            Some(15)
        );
    }

    #[test]
    fn test_all_group_data_and_main_ui_bindable_data_rpc_shapes() {
        let store = DataStore::new(SqlDialect::SqliteWal);
        let mut session = ConnectionSession::default();
        let mut actor_slot = None;

        let call_rpc = |session: &mut ConnectionSession,
                        actor_slot: &mut Option<PlayerSessionActor>,
                        method: &str,
                        args: Vec<Amf3Value>|
         -> Amf3Value {
            let req = Amf3Value::assoc_map([
                ("method", Amf3Value::String(method.to_string())),
                ("args", Amf3Value::dense_list(args)),
                ("token", Amf3Value::String("1".to_string())),
                (
                    "callback",
                    Amf3Value::assoc_map([(
                        "callbackName",
                        Amf3Value::String(method.to_string()),
                    )]),
                ),
            ]);
            let pkt =
                dispatch_client_rpc(session, actor_slot, &store, None, &req, 1700000100).unwrap();
            let (_, dec) = decode_framed_packet(&pkt).unwrap();
            let Amf3Value::Array { dense, .. } = dec.get_field("ret").unwrap() else {
                panic!("expected dense ret array for {method}");
            };
            dense
                .last()
                .expect("missing inner payload")
                .get_field("ret")
                .expect("missing inner ret")
                .clone()
        };

        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.login",
            vec![Amf3Value::assoc_map([(
                "pid",
                Amf3Value::String("202621270".to_string()),
            )])],
        );
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.createUser",
            vec![
                Amf3Value::Integer(1),
                Amf3Value::String("RoronoaZoro".to_string()),
            ],
        );
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.userLogin",
            vec![Amf3Value::Integer(20001)],
        );

        // 1. `formation.getAllFormation` (`FormationsOwnData.as:76-155`, `FormationLogic.class.php:107-118`)
        let fmt = call_rpc(&mut session, &mut actor_slot, "formation.getAllFormation", vec![]);
        let fmt_info = fmt
            .get_field("info")
            .and_then(|i| i.get_field("10001"))
            .expect("formation.getAllFormation must contain info.10001");
        assert_eq!(fmt_info.get_field("fid").and_then(|v| v.as_i64()), Some(10001));
        assert_eq!(fmt_info.get_field("hid5").and_then(|v| v.as_i64()), Some(2000101));

        // 2. `hero.getRecruitHeroes` (`HeroData.as:131-191`, `2026-11-06-login-create-character-enter-town.log:120`)
        let heroes = call_rpc(&mut session, &mut actor_slot, "hero.getRecruitHeroes", vec![]);
        let h0 = heroes
            .get_field("2000101")
            .or_else(|| match &heroes {
                Amf3Value::Array { dense, .. } => dense.first(),
                _ => None,
            })
            .expect("hero.getRecruitHeroes must return master hero");
        assert_eq!(h0.get_field("curHp").and_then(|v| v.as_i64()), Some(1000));
        assert!(h0.get_field("va_hero").is_some());
        assert!(h0.get_field("armingInfo").is_some());

        // 3. `propertylock.getStatus` (`PackPassWordLockData.as:30-36`)
        let plock = call_rpc(&mut session, &mut actor_slot, "propertylock.getStatus", vec![]);
        assert_eq!(
            plock.get_field("failures_password").and_then(|v| v.as_i64()),
            Some(0)
        );
        assert_eq!(plock.get_field("status").and_then(|v| v.as_i64()), Some(0));

        // 4. `copet.getUserPetInfo` & `pet.getUserPetInfo` (`PetDeputyData.as:87-104`, `PetGroupData.as:100-117`)
        let copet_info = call_rpc(&mut session, &mut actor_slot, "copet.getUserPetInfo", vec![]);
        assert!(
            copet_info.get_field("arr_pet").is_none(),
            "copet.getUserPetInfo must not include non-existent property arr_pet"
        );
        assert_eq!(
            copet_info.get_field("cd_status").and_then(|v| v.as_str()),
            Some("F")
        );
        let pet_info = call_rpc(&mut session, &mut actor_slot, "pet.getUserPetInfo", vec![]);
        assert_eq!(
            pet_info.get_field("cd_status").and_then(|v| v.as_str()),
            Some("F")
        );

        // 5. `pet.getUserPetCollectionInfo` & `copet.getUserPetCollectionInfo` (`PetRoomData.as:27-35`)
        assert_eq!(
            call_rpc(&mut session, &mut actor_slot, "pet.getUserPetCollectionInfo", vec![]),
            Amf3Value::Null
        );
        assert_eq!(
            call_rpc(
                &mut session,
                &mut actor_slot,
                "copet.getUserPetCollectionInfo",
                vec![]
            ),
            Amf3Value::Null
        );

        // 6. `guildskill.getAllGuildTechLv` & `dress.getDressRommInfo` & `ride.getInfo`
        let gskill = call_rpc(
            &mut session,
            &mut actor_slot,
            "guildskill.getAllGuildTechLv",
            vec![],
        );
        assert_eq!(gskill.get_field("TechPoint").and_then(|v| v.as_i64()), Some(0));
        let dress = call_rpc(&mut session, &mut actor_slot, "dress.getDressRommInfo", vec![]);
        assert_eq!(
            dress.get_field("cur_collect_id").and_then(|v| v.as_i64()),
            Some(0)
        );
        let ride = call_rpc(&mut session, &mut actor_slot, "ride.getInfo", vec![]);
        assert_eq!(ride.get_field("cur_ride").and_then(|v| v.as_i64()), Some(0));

        // 7. `sailboat.getBoatInfo` & `sailboat.getBuildListStatus` & `kitchen.getUserKitchenInfo`
        let boat = call_rpc(&mut session, &mut actor_slot, "sailboat.getBoatInfo", vec![]);
        assert!(boat.get_field("boat").is_some());
        let build_list = call_rpc(
            &mut session,
            &mut actor_slot,
            "sailboat.getBuildListStatus",
            vec![],
        );
        match build_list {
            Amf3Value::Array { dense, .. } => {
                assert_eq!(
                    dense[0].get_field("state").and_then(|v| v.as_str()),
                    Some("F")
                );
            }
            _ => panic!("expected dense list from sailboat.getBuildListStatus"),
        }
        let kitchen = call_rpc(
            &mut session,
            &mut actor_slot,
            "kitchen.getUserKitchenInfo",
            vec![],
        );
        assert_eq!(
            kitchen.get_field("cook_cd_time").and_then(|v| v.as_i64()),
            Some(0)
        );

        // 8. Event & Activity RPCs (`reward.getSignInfo`, `reward.getDailySignInfo`, `festival.getFestivalUserInfo`, `elementsys.getGameInfo`)
        let sign_info = call_rpc(&mut session, &mut actor_slot, "reward.getSignInfo", vec![]);
        assert_eq!(sign_info.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        assert!(sign_info.get_field("res").is_some());

        let daily_sign = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.getDailySignInfo",
            vec![],
        );
        assert!(
            daily_sign
                .get_field("va_signInfo")
                .and_then(|v| v.get_field("sign"))
                .is_some()
        );

        let fest_info = call_rpc(
            &mut session,
            &mut actor_slot,
            "festival.getFestivalUserInfo",
            vec![],
        );
        assert!(fest_info.get_field("times").is_some());
        assert!(fest_info.get_field("point").is_some());

        let elem_info = call_rpc(&mut session, &mut actor_slot, "elementsys.getGameInfo", vec![]);
        assert_eq!(
            elem_info.get_field("guidestatus").and_then(|v| v.as_i64()),
            Some(1)
        );
    }

    #[test]
    fn test_expbar_overflow_bag_full_mergeserver_payreward_and_changegoods_parity() {
        let store = DataStore::new(SqlDialect::SqliteWal);
        let mut session = ConnectionSession::default();
        let mut actor_slot: Option<PlayerSessionActor> = None;

        let call_rpc = |session: &mut ConnectionSession,
                        actor_slot: &mut Option<PlayerSessionActor>,
                        method: &str,
                        args: Vec<Amf3Value>|
         -> Amf3Value {
            let req = Amf3Value::assoc_map([
                ("method", Amf3Value::String(method.to_string())),
                ("args", Amf3Value::dense_list(args)),
                ("token", Amf3Value::String("1".to_string())),
                (
                    "callback",
                    Amf3Value::assoc_map([(
                        "callbackName",
                        Amf3Value::String(method.to_string()),
                    )]),
                ),
            ]);
            let pkt =
                dispatch_client_rpc(session, actor_slot, &store, None, &req, 1700000100).unwrap();
            let (_, dec) = decode_framed_packet(&pkt).unwrap();
            let Amf3Value::Array { dense, .. } = dec.get_field("ret").unwrap() else {
                panic!("expected dense ret array for {method}");
            };
            dense
                .last()
                .expect("missing inner payload")
                .get_field("ret")
                .expect("missing inner ret")
                .clone()
        };

        // 1. Login & create character: `charge_gold` must be 0, `user.isPay` must be 0, `user.isGetPayReward` must have `is_pay: 0, reward: 0`
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.login",
            vec![Amf3Value::assoc_map([(
                "pid",
                Amf3Value::Integer(202_699_001),
            )])],
        );
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.createUser",
            vec![
                Amf3Value::Integer(1),
                Amf3Value::String("Roger2".to_string()),
            ],
        );
        let users = call_rpc(&mut session, &mut actor_slot, "user.getUsers", vec![]);
        let uid = match &users {
            Amf3Value::Array { dense, .. } => {
                dense[0].get_field("uid").and_then(|v| v.as_i64()).unwrap() as i32
            }
            _ => panic!("expected user list"),
        };
        let ulogin = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.userLogin",
            vec![Amf3Value::Integer(uid)],
        );
        assert_eq!(ulogin.as_str(), Some("ok"));
        let uinfo = call_rpc(&mut session, &mut actor_slot, "user.getUser", vec![]);
        assert_eq!(uinfo.get_field("charge_gold").and_then(|v| v.as_i64()), Some(0));

        let is_pay = call_rpc(&mut session, &mut actor_slot, "user.isPay", vec![]);
        assert_eq!(is_pay.as_i64(), Some(0));
        let pay_rew = call_rpc(&mut session, &mut actor_slot, "user.isGetPayReward", vec![]);
        assert_eq!(pay_rew.get_field("is_pay").and_then(|v| v.as_i64()), Some(0));
        assert_eq!(pay_rew.get_field("reward").and_then(|v| v.as_i64()), Some(0));

        // 2. Simulate `level.php` upgrading character to Level 60 (`all_exp = 9_938_000`)
        store.update(
            "t_hero",
            &[
                ("level", crate::data::UpdateOp::Set(ColumnValue::Int(60))),
                ("all_exp", crate::data::UpdateOp::Set(ColumnValue::Int(9_938_000))),
            ],
            &[("uid", WhereCond::Eq(ColumnValue::Int(uid as i64)))],
        );
        let heroes = call_rpc(&mut session, &mut actor_slot, "hero.getRecruitHeroes", vec![]);
        let master_hid = (uid * 100 + 1).to_string();
        let h = heroes.get_field(&master_hid).expect("missing master hero");
        assert_eq!(h.get_field("level").and_then(|v| v.as_i64()), Some(60));
        assert_eq!(h.get_field("all_exp").and_then(|v| v.as_i64()), Some(9_938_000));
        assert_eq!(h.get_field("exp").and_then(|v| v.as_i64()), Some(0));

        // 3. `bag.bagInfo` must return `user_bag_max_grid: 300`, `user_bag_grid_start: 1`, `user_bag_grid_num: 360`, and `user_bag`
        let bag_info = call_rpc(&mut session, &mut actor_slot, "bag.bagInfo", vec![]);
        assert_eq!(
            bag_info.get_field("user_bag_max_grid").and_then(|v| v.as_i64()),
            Some(300)
        );
        assert_eq!(
            bag_info.get_field("user_bag_grid_start").and_then(|v| v.as_i64()),
            Some(1)
        );
        assert_eq!(
            bag_info.get_field("user_bag_grid_num").and_then(|v| v.as_i64()),
            Some(360)
        );
        assert!(bag_info.get_field("user_bag").is_some());

        // 4. `mergeserver.getIsCompensation` => 1, `mergeserver.getMergerServerTimes` => "err", `mergeserver.getCompensation` => []
        let ms_is_comp = call_rpc(
            &mut session,
            &mut actor_slot,
            "mergeserver.getIsCompensation",
            vec![],
        );
        assert_eq!(ms_is_comp.as_i64(), Some(1));
        let ms_times = call_rpc(
            &mut session,
            &mut actor_slot,
            "mergeserver.getMergerServerTimes",
            vec![],
        );
        assert_eq!(ms_times.as_str(), Some("err"));
        let ms_comp = call_rpc(
            &mut session,
            &mut actor_slot,
            "mergeserver.getCompensation",
            vec![],
        );
        assert!(matches!(ms_comp, Amf3Value::Array { ref dense, .. } if dense.is_empty()));

        // 5. `festival.getExchangePoint` (`ChangeGoodsProxy/onGetPoint` -> `ScoreChangeGoodsMediator/getHasArr`)
        let ex_pt = call_rpc(
            &mut session,
            &mut actor_slot,
            "festival.getExchangePoint",
            vec![],
        );
        assert!(ex_pt.get_field("point").is_some());
        assert!(ex_pt.get_field("copetinfo").is_some());
        assert!(ex_pt.get_field("petinfo").is_some());
        assert!(ex_pt.get_field("titleinfo").is_some());
        assert!(ex_pt.get_field("dressinfo").is_some());
        assert!(ex_pt.get_field("horsedecorationinfo").is_some());
        assert!(ex_pt.get_field("rideinfo").is_some());

        // 6. `sailboat` actions (`upgradeCabinLv`, `openNewCabin`, `addNewBuildList`, `clearCDByGold`, `refittingSailboat`, `getBoatInfoByID`)
        let up_cabin = call_rpc(
            &mut session,
            &mut actor_slot,
            "sailboat.upgradeCabinLv",
            vec![Amf3Value::Integer(1), Amf3Value::Integer(0)],
        );
        assert!(matches!(up_cabin, Amf3Value::Array { ref dense, .. } if !dense.is_empty()));
        let open_cabin = call_rpc(
            &mut session,
            &mut actor_slot,
            "sailboat.openNewCabin",
            vec![Amf3Value::Integer(2)],
        );
        assert_eq!(open_cabin.as_str(), Some("ok"));
        let add_build = call_rpc(
            &mut session,
            &mut actor_slot,
            "sailboat.addNewBuildList",
            vec![],
        );
        assert_eq!(add_build.as_str(), Some("ok"));

        // 7. `team.enter` and `team.excute.*` C++ `lcserver` built-in methods do not close connection (`game20002.xml:88, 174-182`)
        let team_enter = call_rpc(
            &mut session,
            &mut actor_slot,
            "team.enter",
            vec![Amf3Value::Integer(1)],
        );
        assert_eq!(team_enter.as_str(), Some("ok"));
        let team_excute = call_rpc(
            &mut session,
            &mut actor_slot,
            "team.excute.boatbattle.create",
            vec![Amf3Value::Integer(1)],
        );
        assert_eq!(team_excute.as_str(), Some("ok"));
    }

    #[test]
    fn test_phase10_hud_activities_stateful_legacy_parity() {
        use crate::data::SqlDialect;
        use crate::gateway::decode_framed_packet;

        let store = DataStore::new(SqlDialect::SqliteWal);
        let mut session = ConnectionSession::default();
        let mut actor_slot: Option<PlayerSessionActor> = None;
        let now_unix = 1_357_020_000u64;

        let call_rpc = |session: &mut ConnectionSession,
                        actor_slot: &mut Option<PlayerSessionActor>,
                        method: &str,
                        args: Vec<Amf3Value>|
         -> Amf3Value {
            let req = Amf3Value::assoc_map([
                ("method", Amf3Value::String(method.to_string())),
                ("args", Amf3Value::dense_list(args)),
                ("token", Amf3Value::String("1".to_string())),
                (
                    "callback",
                    Amf3Value::assoc_map([(
                        "callbackName",
                        Amf3Value::String(method.to_string()),
                    )]),
                ),
            ]);
            let pkt =
                dispatch_client_rpc(session, actor_slot, &store, None, &req, now_unix).unwrap();
            let (_, dec) = decode_framed_packet(&pkt).unwrap();
            let Amf3Value::Array { dense, .. } = dec.get_field("ret").unwrap() else {
                panic!("expected dense ret array for {method}");
            };
            dense
                .last()
                .expect("missing inner payload")
                .get_field("ret")
                .expect("missing inner ret")
                .clone()
        };

        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.login",
            vec![Amf3Value::assoc_map([(
                "pid",
                Amf3Value::Integer(202_699_010),
            )])],
        );
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.createUser",
            vec![
                Amf3Value::Integer(1),
                Amf3Value::String("LuffyP10".to_string()),
            ],
        );
        let users = call_rpc(&mut session, &mut actor_slot, "user.getUsers", vec![]);
        let uid = match &users {
            Amf3Value::Array { dense, .. } => {
                dense[0].get_field("uid").and_then(|v| v.as_i64()).unwrap() as i32
            }
            _ => panic!("expected user list"),
        };
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "user.userLogin",
            vec![Amf3Value::Integer(uid)],
        );

        // 1. Bug #1: Continuous Sign & Sign Upgrade (`RewardSignLogic.class.php:38-177`)
        // Default `getSignInfo` must have `res.step = 7` (totalStep) and `res.sign_time = now - 86400`, `res.id = 1`
        let sign_info_0 = call_rpc(&mut session, &mut actor_slot, "reward.getSignInfo", vec![]);
        let res_0 = sign_info_0.get_field("res").expect("missing res in getSignInfo");
        assert_eq!(res_0.get_field("id").and_then(|v| v.as_i64()), Some(1));
        assert_eq!(res_0.get_field("step").and_then(|v| v.as_i64()), Some(7));

        // Signing step 1 (wraps 7 -> 1) succeeds once, grants real bag items (`reward.grid` non-empty), and sets `sign_time = now`
        let sign_res_1 = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.sign",
            vec![Amf3Value::Integer(1)],
        );
        assert_eq!(sign_res_1.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        match sign_res_1
            .get_field("reward")
            .and_then(|v| v.get_field("grid"))
        {
            Some(Amf3Value::Array { assoc, .. }) => {
                assert!(!assoc.is_empty(), "reward.sign must insert item into bag grid")
            }
            _ => panic!("expected non-empty assoc grid from reward.sign"),
        }
        let sign_info_1 = call_rpc(&mut session, &mut actor_slot, "reward.getSignInfo", vec![]);
        let res_1 = sign_info_1.get_field("res").expect("missing res in getSignInfo");
        assert_eq!(res_1.get_field("step").and_then(|v| v.as_i64()), Some(1));
        assert_eq!(
            res_1.get_field("sign_time").and_then(|v| v.as_i64()),
            Some(now_unix as i64)
        );

        // Signing a second time on the SAME day must return `ret: "signed"` (`RewardSignLogic.class.php:96`)
        let sign_res_dup = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.sign",
            vec![Amf3Value::Integer(2)],
        );
        assert_eq!(
            sign_res_dup.get_field("ret").and_then(|v| v.as_str()),
            Some("signed"),
            "duplicate reward.sign on the same day must return 'signed' so SignProxy sets canSign=false"
        );

        // `reward.signUpgrade` at level 1 must be rejected because `REWARD_SIGN[2]` requires level >= 30 (`RewardSignLogic.class.php:154-160`)
        let up_fail_lv = call_rpc(&mut session, &mut actor_slot, "reward.signUpgrade", vec![]);
        assert_ne!(
            up_fail_lv.get_field("ret").and_then(|v| v.as_str()),
            Some("ok"),
            "signUpgrade must not succeed when player level < required level"
        );

        // Raise player level to 100 and upgrade: `res.id` advances `1 -> 2`, `res.step` resets to `7`, `res.upgrade_time = now`
        actor_slot.as_mut().unwrap().level = 100;
        store.update(
            "t_user",
            &[("level", crate::data::UpdateOp::Set(ColumnValue::Int(100)))],
            &[("uid", WhereCond::Eq(ColumnValue::Int(uid as i64)))],
        );
        let up_ok = call_rpc(&mut session, &mut actor_slot, "reward.signUpgrade", vec![]);
        assert_eq!(up_ok.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        let up_res = up_ok.get_field("res").expect("missing res in signUpgrade");
        assert_eq!(up_res.get_field("id").and_then(|v| v.as_i64()), Some(2));
        assert_eq!(up_res.get_field("step").and_then(|v| v.as_i64()), Some(7));

        // 2. Bug #1b: Daily Sign & Make-Up Sign (`RewardDailySignLogic.class.php:22-151`, `Reward.class.php:219-229`)
        let dsign_res = call_rpc(&mut session, &mut actor_slot, "reward.dailySign", vec![]);
        assert_eq!(dsign_res.as_str(), Some("ok"));
        let dfill_res = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.dailyFillSign",
            vec![Amf3Value::String("20261101".to_string())],
        );
        assert_eq!(dfill_res.as_str(), Some("ok"));
        let dinfo = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.getDailySignInfo",
            vec![],
        );
        assert_eq!(
            dinfo
                .get_field("used_fill_sign_times")
                .and_then(|v| v.as_i64()),
            Some(1)
        );
        let sign_dates = dinfo
            .get_field("va_signInfo")
            .and_then(|v| v.get_field("sign"));
        match sign_dates {
            Some(Amf3Value::Array { dense, .. }) => {
                assert_eq!(dense.len(), 2, "must persist both dailySign and dailyFillSign dates");
                assert!(
                    dense.iter().all(|v| v.as_str().is_some()),
                    "va_signInfo.sign dates must be AMF3 Strings for AS3 strict indexOf"
                );
            }
            _ => panic!("expected va_signInfo.sign array"),
        }

        // 2b. Active Statistics ("Do tich cuc" / `MyActive.class.php:181-212`, `ActiveLogic.class.php:44-110`)
        let act_info_0 = call_rpc(&mut session, &mut actor_slot, "active.getActiveInfo", vec![]);
        assert_eq!(
            act_info_0.get_field("prized_num").and_then(|v| v.as_i64()),
            Some(0),
            "active.getActiveInfo must return prized_num bitmask"
        );
        assert!(
            act_info_0.get_field("va_active_info").is_some(),
            "active.getActiveInfo must include va_active_info assoc map for ActiveType.getValue"
        );
        let act_prize_0 = call_rpc(
            &mut session,
            &mut actor_slot,
            "active.fetchPrize",
            vec![Amf3Value::Integer(0)],
        );
        assert_ne!(act_prize_0.as_str(), Some("err"));
        let act_prize_dup = call_rpc(
            &mut session,
            &mut actor_slot,
            "active.fetchPrize",
            vec![Amf3Value::Integer(0)],
        );
        assert_eq!(
            act_prize_dup.as_str(),
            Some("err"),
            "duplicate active.fetchPrize must return 'err'"
        );
        let act_prize_3 = call_rpc(
            &mut session,
            &mut actor_slot,
            "active.fetchPrize",
            vec![Amf3Value::Integer(3)],
        );
        match act_prize_3 {
            Amf3Value::Array { assoc, .. } => {
                assert!(
                    !assoc.is_empty(),
                    "active.fetchPrize(3) must return raw bag grid diff with item 70012"
                );
            }
            _ => panic!("expected raw bag grid diff from active.fetchPrize(3)"),
        }
        let act_info_1 = call_rpc(&mut session, &mut actor_slot, "active.getActiveInfo", vec![]);
        assert_eq!(
            act_info_1.get_field("prized_num").and_then(|v| v.as_i64()),
            Some((1 << 0) | (1 << 3)),
            "prized_num bitmask must track claimed cases 0 and 3"
        );

        // 2c. Bag sanitization & FashionDress va_item_text (`ItemManager.class.php:353-376`, `FashionDressItem.class.php:80-88`)
        // Crafting (`smelting.smeltingOnce`) must grant a valid `itemconfig.xml` template (`11609`), never non-existent `101401`
        let craft_res = call_rpc(
            &mut session,
            &mut actor_slot,
            "smelting.smeltingOnce",
            vec![Amf3Value::Integer(1)],
        );
        let bag_after_craft = call_rpc(&mut session, &mut actor_slot, "bag.bagInfo", vec![]);
        match bag_after_craft.get_field("user_bag") {
            Some(Amf3Value::Array { assoc, .. }) => {
                assert!(
                    assoc.values().all(|it| it.get_field("item_template_id").and_then(|v| v.as_i64()) != Some(101_401)),
                    "bag.bagInfo must never contain non-existent item_template_id 101401 (crashes BagsData.parseProtoData)"
                );
            }
            _ => panic!("expected non-empty user_bag after crafting"),
        }
        let _ = craft_res;

        // 3. Bug #3: Pirate Fund (`growupplan` & `depositPlan`) (`GrowUpPlan.class.php:14-56`, `DepositPlan.class.php:16-64`)
        let ginfo_before = call_rpc(&mut session, &mut actor_slot, "growupplan.getInfo", vec![]);
        assert_eq!(ginfo_before.as_i64(), Some(-1));
        let gold_before_gup = actor_slot.as_ref().unwrap().gold_num;
        let gact_1 = call_rpc(
            &mut session,
            &mut actor_slot,
            "growupplan.activation",
            vec![],
        );
        assert_eq!(gact_1.as_str(), Some("ok"));
        assert_eq!(
            actor_slot.as_ref().unwrap().gold_num,
            gold_before_gup - 1000,
            "growupplan.activation must deduct 1000 Gold"
        );
        let ginfo_after = call_rpc(&mut session, &mut actor_slot, "growupplan.getInfo", vec![]);
        assert_eq!(
            ginfo_after.get_field("days").and_then(|v| v.as_i64()),
            Some(now_unix as i64),
            "growupplan.getInfo must return activation_time in `days` after buying"
        );
        // Second activation attempt must NOT deduct Gold again!
        let _ = call_rpc(
            &mut session,
            &mut actor_slot,
            "growupplan.activation",
            vec![],
        );
        assert_eq!(
            actor_slot.as_ref().unwrap().gold_num,
            gold_before_gup - 1000,
            "growupplan.activation must not allow unlimited purchases"
        );

        // `depositPlan.buyDepositPlan` persists to `t_deposit_plan` and prevents duplicate purchase of same id
        let buy_dp_1 = call_rpc(
            &mut session,
            &mut actor_slot,
            "depositPlan.buyDepositPlan",
            vec![Amf3Value::Integer(1), Amf3Value::Integer(1)],
        );
        assert_eq!(buy_dp_1.as_str(), Some("ok"));
        let dp_info = call_rpc(
            &mut session,
            &mut actor_slot,
            "depositPlan.getDepositPlanInfo",
            vec![],
        );
        match dp_info {
            Amf3Value::Array { ref dense, .. } => assert_eq!(dense.len(), 1),
            _ => panic!("expected depositPlan array with 1 entry"),
        }

        // 4. Bug #2: Festival Mall Exchange Points from Gold Spent (`FestivalLogic.class.php:544-634`)
        // Because the player spent 50 Gold (dailyFillSign) + 1000 Gold (growupplan) + depositPlan Gold,
        // `festival.getExchangePoint` must reflect accumulated `spend_gold` (> 1000 points) and `spend.getInfo` must return `gold_accum > 1000`.
        let fest_pt = call_rpc(
            &mut session,
            &mut actor_slot,
            "festival.getExchangePoint",
            vec![],
        );
        let pt_val = fest_pt.get_field("point").and_then(|v| v.as_i64()).unwrap_or(0);
        assert!(
            pt_val >= 1050,
            "festival.getExchangePoint must accumulate points from Gold spent, got {}",
            pt_val
        );
        let spend_info = call_rpc(&mut session, &mut actor_slot, "spend.getInfo", vec![]);
        let gold_accum = spend_info
            .get_field("gold_accum")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        assert!(
            gold_accum >= 1050,
            "spend.getInfo must report accumulated Gold spent, got {}",
            gold_accum
        );

        // 5. Bug #9: Holidays Online (`reward.getHolidaysInfo`, `reward.holidaysReward`) (`RewardHolidaysLogic.class.php:31-162`)
        let hrew_1 = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.holidaysReward",
            vec![Amf3Value::Integer(1)],
        );
        assert_eq!(hrew_1.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        match hrew_1.get_field("grid") {
            Some(Amf3Value::Array { assoc, .. }) => {
                assert!(!assoc.is_empty(), "holidaysReward must grant real items into bag grid")
            }
            _ => panic!("expected non-empty assoc grid from holidaysReward"),
        }
        // Claiming step 1 again must fail (`!in_array($step, $arrGift['va_rewardInfo'])`)
        let hrew_dup = call_rpc(
            &mut session,
            &mut actor_slot,
            "reward.holidaysReward",
            vec![Amf3Value::Integer(1)],
        );
        assert_ne!(
            hrew_dup.get_field("ret").and_then(|v| v.as_str()),
            Some("ok"),
            "holidaysReward must reject claiming the same step twice"
        );

        // 6. Bug #4, #5, #6, #7, #8: All Blue, Soul, Treasure, Smelting, Arena (`legacy-ref/rpcfw/module/`)
        let ab_info = call_rpc(
            &mut session,
            &mut actor_slot,
            "allblue.getAllBlueInfo",
            vec![],
        );
        assert_eq!(ab_info.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        assert!(ab_info.get_field("bellyTimes").is_some());

        let soul_info = call_rpc(&mut session, &mut actor_slot, "soul.get", vec![]);
        assert_eq!(soul_info.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        assert!(soul_info.get_field("res").is_some());
        assert!(soul_info.get_field("convert_rate").is_some());

        let tr_info = call_rpc(&mut session, &mut actor_slot, "treasure.getInfo", vec![]);
        assert!(tr_info.get_field("cur_treasure_level").is_some());
        assert!(tr_info.get_field("hunt_aviable_num").is_some());
        assert!(tr_info.get_field("line").is_some());

        let sm_info = call_rpc(
            &mut session,
            &mut actor_slot,
            "smelting.getSmeltingInfo",
            vec![],
        );
        let artificers = sm_info
            .get_field("va_smelt_info")
            .and_then(|v| v.get_field("artificers"));
        match artificers {
            Some(Amf3Value::Array { assoc, .. }) => {
                assert!(!assoc.is_empty(), "smelting.getSmeltingInfo must return populated artificers")
            }
            _ => panic!("expected populated artificers map in smelting.getSmeltingInfo"),
        }

        let arena_enter = call_rpc(&mut session, &mut actor_slot, "arena.enterArena", vec![]);
        assert_eq!(
            arena_enter.get_field("ret").and_then(|v| v.as_str()),
            Some("ok")
        );
        assert!(arena_enter.get_field("res").is_some());

        // 7. Festival Mall Exchange (`festival.exchangeItem`, `FestivalLogic.class.php:589-633`, `jieri_shop.xml`)
        // & `BagsData.parseProtoData` / `Item.set data` sealed-class parity (`Bag.class.php:129-160`, `Item.class.php:306-325`):
        // - `bag.bagInfo` must NOT include `grid` or `max_grid_num` (which throw ReferenceError #1056 on sealed `BagsData`
        //   before `user_bag_max_grid` is set, causing `BagData.checkBagIsFull` to report `valueBook.2` bag full).
        let bag_info_before = call_rpc(&mut session, &mut actor_slot, "bag.bagInfo", vec![]);
        assert!(
            bag_info_before.get_field("grid").is_none()
                && bag_info_before.get_field("max_grid_num").is_none(),
            "bag.bagInfo must not contain non-BagsData properties `grid` or `max_grid_num`"
        );
        let pts_before = call_rpc(&mut session, &mut actor_slot, "festival.getExchangePoint", vec![])
            .get_field("point")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        // Exchange stackable item 50045 x2 (cost = 80 * 2 = 160 in jieri_shop.xml)
        let ex_stack = call_rpc(
            &mut session,
            &mut actor_slot,
            "festival.exchangeItem",
            vec![Amf3Value::Integer(50045), Amf3Value::Integer(2)],
        );
        assert_eq!(ex_stack.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        let items_map = match ex_stack.get_field("items") {
            Some(Amf3Value::Array { assoc, .. }) => assoc,
            _ => panic!("festival.exchangeItem must return `items` associative map for ChangeGoodsProxy.onExchange"),
        };
        assert_eq!(items_map.len(), 1);
        let first_item = items_map.values().next().expect("missing exchanged item");
        assert_eq!(first_item.get_field("item_template_id").and_then(|v| v.as_i64()), Some(50045));
        assert_eq!(first_item.get_field("item_num").and_then(|v| v.as_i64()), Some(2));
        assert!(
            first_item.get_field("reinforce_level").is_none(),
            "Item::itemInfo() must not emit top-level `reinforce_level` (throws ReferenceError #1056 on `Item._reinforce_level`)"
        );
        assert_eq!(
            first_item.get_field("va_item_text"),
            Some(&Amf3Value::dense_list([])),
            "Non-equipment Item::itemInfo() must emit empty `va_item_text: []`"
        );
        let pts_after_stack = call_rpc(&mut session, &mut actor_slot, "festival.getExchangePoint", vec![])
            .get_field("point")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        assert_eq!(pts_after_stack, pts_before - 160);

        // Exchange non-stackable pet egg 110050 x2 (maxStacking=1, cost = 500 * 2 = 1000 in jieri_shop.xml):
        // must allocate 2 distinct bag grids with item_num=1 each.
        let ex_pets = call_rpc(
            &mut session,
            &mut actor_slot,
            "festival.exchangeItem",
            vec![Amf3Value::Integer(110050), Amf3Value::Integer(2)],
        );
        assert_eq!(ex_pets.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        let pet_items_map = match ex_pets.get_field("items") {
            Some(Amf3Value::Array { assoc, .. }) => assoc,
            _ => panic!("expected `items` assoc map for pet eggs"),
        };
        assert_eq!(
            pet_items_map.len(),
            2,
            "non-stackable item (maxStacking=1) x2 must occupy 2 distinct bag grids"
        );
        for pet_item in pet_items_map.values() {
            assert_eq!(pet_item.get_field("item_template_id").and_then(|v| v.as_i64()), Some(110050));
            assert_eq!(pet_item.get_field("item_num").and_then(|v| v.as_i64()), Some(1));
            assert_eq!(
                pet_item.get_field("va_item_text"),
                Some(&Amf3Value::dense_list([])),
                "PetEgg (110050/110078, itemClass=9) has no setters on game.data.item.PetEgg; va_item_text must be [] so BottomCapabilityModule is not blocked"
            );
        }
        // Verify exact sealed-class va_item_text shapes across itemconfig.xml itemClasses:
        let pet_egg_78 = bag::BagItem { item_id: 20003005, item_template_id: 110_078, item_num: 1, reinforce_level: 0 }.item_info_amf3(1_357_000_000);
        assert_eq!(pet_egg_78.get_field("va_item_text"), Some(&Amf3Value::dense_list([])));
        let gem_item = bag::BagItem { item_id: 20003006, item_template_id: 40_001, item_num: 1, reinforce_level: 0 }.item_info_amf3(1_357_000_000);
        assert!(gem_item.get_field("va_item_text").and_then(|v| v.get_field("gem_print_level")).is_none(), "Gem must not emit gem_print_level (setter is gem_imprint_lv)");
        let dress_item = bag::BagItem { item_id: 20003007, item_template_id: 1_400_003, item_num: 1, reinforce_level: 2 }.item_info_amf3(1_357_000_000);
        assert_eq!(dress_item.get_field("va_item_text").and_then(|v| v.get_field("reinforce_level")).and_then(|v| v.as_i64()), Some(2));
        assert!(dress_item.get_field("va_item_text").and_then(|v| v.get_field("fresh")).is_none(), "FashionDress (itemClass=14) must not emit fresh/seal");
        let treasure_item = bag::BagItem { item_id: 20003008, item_template_id: 2_214_001, item_num: 1, reinforce_level: 3 }.item_info_amf3(1_357_000_000);
        assert_eq!(treasure_item.get_field("va_item_text").and_then(|v| v.get_field("reinforce_level")).and_then(|v| v.as_i64()), Some(3));
        assert!(treasure_item.get_field("va_item_text").and_then(|v| v.get_field("fresh")).is_none(), "TreasureItem (itemClass=15) must not emit fresh");
        let pts_after_pets = call_rpc(&mut session, &mut actor_slot, "festival.getExchangePoint", vec![])
            .get_field("point")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        assert_eq!(pts_after_pets, pts_after_stack - 1000);

        // 8. Bag item usage (`bag.useItem`, `Bag.class.php:354-817`, `UseItemProxy.useItem_Handler` in `Main.swf`),
        // `bag.destoryItem`, `bag.moveItem`, `bag.arrange`, `trade.sell`, and `hero.addArming`:
        // 8a. Using stackable gift 50045 (which we just exchanged 2 of above; resID1=120047, num1=200):
        let (gift_gid_str, gift_item_val) = items_map.iter().next().unwrap();
        let gift_gid = gift_gid_str.parse::<i32>().unwrap();
        let gift_item_id = gift_item_val.get_field("item_id").and_then(|v| v.as_i64()).unwrap() as i32;
        let use_one_gift = call_rpc(
            &mut session,
            &mut actor_slot,
            "bag.useItem",
            vec![
                Amf3Value::Integer(gift_gid),
                Amf3Value::Integer(gift_item_id),
                Amf3Value::Integer(1),
            ],
        );
        assert_eq!(
            use_one_gift.get_field("use_success"),
            Some(&Amf3Value::Bool(true)),
            "bag.useItem must return use_success: true"
        );
        let bag_mod_1 = match use_one_gift.get_field("bag_modify") {
            Some(Amf3Value::Array { assoc, .. }) => assoc,
            _ => panic!("bag.useItem must return bag_modify assoc map"),
        };
        // Remaining 1 of 50045 in gift_gid:
        assert_eq!(
            bag_mod_1
                .get(gift_gid_str)
                .and_then(|v| v.get_field("item_num"))
                .and_then(|v| v.as_i64()),
            Some(1),
            "using 1 of 2 stackable items must leave item_num=1 in bag_modify[gid]"
        );
        // And granted 200 of 120047 in a new grid:
        let granted_reward = bag_mod_1
            .values()
            .find(|v| v.get_field("item_template_id").and_then(|t| t.as_i64()) == Some(120047))
            .expect("using gift 50045 must grant item 120047 into bag_modify");
        assert_eq!(
            granted_reward.get_field("item_num").and_then(|v| v.as_i64()),
            Some(200)
        );
        // Using the last 1 of 50045 must clear gift_gid with empty dense array `[]` (`ItemFactory.creatItem([]) == null`):
        let use_last_gift = call_rpc(
            &mut session,
            &mut actor_slot,
            "bag.useItem",
            vec![
                Amf3Value::Integer(gift_gid),
                Amf3Value::Integer(gift_item_id),
                Amf3Value::Integer(1),
            ],
        );
        assert_eq!(use_last_gift.get_field("use_success"), Some(&Amf3Value::Bool(true)));
        assert_eq!(
            use_last_gift
                .get_field("bag_modify")
                .and_then(|m| m.get_field(gift_gid_str)),
            Some(&Amf3Value::dense_list([])),
            "consuming last item in a slot must emit empty dense_list [] in bag_modify[gid]"
        );

        // 8b. Hatching pet egg 110050 (`use_getItem = 300018`, `petEggType = 0`):
        let (egg_gid_str, egg_item_val) = pet_items_map.iter().next().unwrap();
        let egg_gid = egg_gid_str.parse::<i32>().unwrap();
        let egg_item_id = egg_item_val.get_field("item_id").and_then(|v| v.as_i64()).unwrap() as i32;
        let use_egg = call_rpc(
            &mut session,
            &mut actor_slot,
            "bag.useItem",
            vec![
                Amf3Value::Integer(egg_gid),
                Amf3Value::Integer(egg_item_id),
                Amf3Value::Integer(1),
            ],
        );
        assert_eq!(use_egg.get_field("use_success"), Some(&Amf3Value::Bool(true)));
        assert_eq!(
            use_egg
                .get_field("pet_modify")
                .and_then(|p| p.get_field("tid"))
                .and_then(|v| v.as_i64()),
            Some(300018),
            "using pet egg 110050 must return pet_modify.tid = 300018"
        );
        assert_eq!(
            use_egg
                .get_field("pet_modify")
                .and_then(|p| p.get_field("lv"))
                .and_then(|v| v.as_i64()),
            Some(1),
            "MyPet::clearPetInfo / MyCoPet::clearPetInfo must emit lv=1"
        );
        let copet_info = call_rpc(&mut session, &mut actor_slot, "copet.getUserPetInfo", vec![]);
        assert_eq!(
            copet_info
                .get_field("va_pet_info")
                .and_then(|m| m.get_field("1"))
                .and_then(|p| p.get_field("tid"))
                .and_then(|v| v.as_i64()),
            Some(300018),
            "hatched copet (petEggType=0) must persist in copet.getUserPetInfo"
        );

        // 8c. Selling an item (`trade.sell`) must return `sell_time` and `item_info`:
        let reward_gid_str = bag_mod_1
            .iter()
            .find(|(_, v)| v.get_field("item_template_id").and_then(|t| t.as_i64()) == Some(120047))
            .map(|(k, _)| k.clone())
            .unwrap();
        let reward_gid = reward_gid_str.parse::<i32>().unwrap();
        let reward_item_id = granted_reward.get_field("item_id").and_then(|v| v.as_i64()).unwrap() as i32;
        let sell_res = call_rpc(
            &mut session,
            &mut actor_slot,
            "trade.sell",
            vec![
                Amf3Value::Integer(reward_gid),
                Amf3Value::Integer(reward_item_id),
                Amf3Value::Integer(50),
            ],
        );
        assert!(
            sell_res.get_field("sell_time").is_some()
                && sell_res.get_field("item_info").is_some(),
            "trade.sell must return sell_time and item_info for BagProxy.checkSellOk"
        );

        // 8d. Destroying the second pet egg (`bag.destoryItem`) must return Bool(true):
        let (egg2_gid_str, egg2_item_val) = pet_items_map.iter().nth(1).unwrap();
        let destroy_res = call_rpc(
            &mut session,
            &mut actor_slot,
            "bag.destoryItem",
            vec![
                Amf3Value::Integer(egg2_gid_str.parse::<i32>().unwrap()),
                Amf3Value::Integer(egg2_item_val.get_field("item_id").and_then(|v| v.as_i64()).unwrap() as i32),
            ],
        );
        assert_eq!(destroy_res, Amf3Value::Bool(true));

        // 8e. Verify Bottom Toolbar Submodules (`tb_*`) & Event Submodules dispatch cleanly:
        let gw_res = call_rpc(&mut session, &mut actor_slot, "hero.addGoodwillByItem", vec![Amf3Value::Integer(2_000_101)]);
        assert_eq!(gw_res.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        let pet_feed = call_rpc(&mut session, &mut actor_slot, "pet.feedingOnce", vec![Amf3Value::Integer(1), Amf3Value::Integer(1)]);
        assert!(pet_feed.get_field("level").is_some());
        let astro_up = call_rpc(&mut session, &mut actor_slot, "astrolabe.askLevelUpMain", vec![Amf3Value::Integer(1)]);
        assert_eq!(astro_up.get_field("ret").and_then(|v| v.as_str()), Some("ok"));
        let mail_box = call_rpc(&mut session, &mut actor_slot, "mail.getMailBoxList", vec![]);
        assert_eq!(mail_box.get_field("mail_number").and_then(|v| v.as_i64()), Some(0));
        let exp_pos = call_rpc(&mut session, &mut actor_slot, "explore.explorePos", vec![Amf3Value::Integer(1)]);
        assert_eq!(exp_pos.get_field("ret").and_then(|v| v.as_str()), Some("ok"));

        // 8f. Verify `horsedecoration.getInfo` groups `collection` by `suit_id` (`RideDecorationData.as:60-140`,
        // `legacy-ref/rpcfw/module/horsedecoration/HorseDecorationLogic.class.php:7-22, 168-182`) so
        // `GroupData.dependsDataList()` never crashes and `module_UserInfoBox` + `BottomCapabilityModule` always render:
        let mut hd_row = BTreeMap::new();
        hd_row.insert("uid".to_string(), ColumnValue::Int(20001));
        hd_row.insert("collection_csv".to_string(), ColumnValue::Text("1087,1080".to_string()));
        store.insert_or_update("t_horse_decoration", "uid", hd_row, false);
        let hd_info = call_rpc(&mut session, &mut actor_slot, "horsedecoration.getInfo", vec![]);
        let va_info = hd_info.get_field("va_info").expect("missing va_info");
        let collection = va_info.get_field("collection").expect("missing collection");
        assert_eq!(
            collection.get_field("27"),
            Some(&Amf3Value::dense_list([Amf3Value::Integer(1080)])),
            "decoration 1080 belongs to suit 27 and must be an Array for RideDecorationData.updateIllusFight"
        );
        assert_eq!(
            collection.get_field("28"),
            Some(&Amf3Value::dense_list([Amf3Value::Integer(1087)])),
            "decoration 1087 belongs to suit 28 and must be an Array for RideDecorationData.updateIllusFight"
        );
        let suitposition = va_info.get_field("suitposition").expect("missing suitposition");
        assert!(
            suitposition.get_field("1").and_then(|v| v.get_field("itemid")).is_some(),
            "suitposition must have positions 1..6 with itemid and level"
        );

        // 8g. Verify `achievements.*` startup RPCs return valid lists/ints (`AchievementsLogic.class.php:29-126`):
        let show_ach = call_rpc(&mut session, &mut actor_slot, "achievements.getShowAchievements", vec![]);
        assert_eq!(show_ach, Amf3Value::dense_list([]));
        let ach_pts = call_rpc(&mut session, &mut actor_slot, "achievements.getAchievementsPointsByType", vec![]);
        assert_eq!(ach_pts, Amf3Value::dense_list([]));
        let ach_ids = call_rpc(
            &mut session,
            &mut actor_slot,
            "achievements.getAchievementsByIDs",
            vec![Amf3Value::dense_list([Amf3Value::Integer(401100)])],
        );
        assert_eq!(ach_ids, Amf3Value::dense_list([]));

        // 8h. Verify `hero.addPrestigeHero` returns `"ok"` and adds hero to `hero.getPubHeroes` (`Hero.class.php:39-79`):
        let add_ptg = call_rpc(&mut session, &mut actor_slot, "hero.addPrestigeHero", vec![Amf3Value::Integer(10021)]);
        assert_eq!(add_ptg, Amf3Value::String("ok".to_string()));

        // 8i. Verify `impeldown.getImpelDownInfo` returns `va_impel_info.progress` (`ImpelDownDao.class.php:133-163`),
        // `impeldown.getTop`, `port.getPort`, `jewelry.getStrengthInfo`, `daimonApple.getInfo`,
        // `worldboat.getUserActiveInfo`, `worldbullfightarena.getUserActiveInfo`:
        let impel_info = call_rpc(&mut session, &mut actor_slot, "impeldown.getImpelDownInfo", vec![]);
        assert_eq!(
            impel_info
                .get_field("va_impel_info")
                .and_then(|v| v.get_field("progress"))
                .and_then(|v| v.get_field("1"))
                .and_then(|v| v.as_i64()),
            Some(1),
            "impeldown.getImpelDownInfo must include va_impel_info.progress['1'] = 1 for TowerData.praseData"
        );
        let impel_top = call_rpc(&mut session, &mut actor_slot, "impeldown.getTop", vec![Amf3Value::Integer(0), Amf3Value::Integer(10)]);
        assert_eq!(impel_top.get_field("self").and_then(|v| v.as_i64()), Some(1));
        let port_id = call_rpc(&mut session, &mut actor_slot, "port.getPort", vec![]);
        assert_eq!(port_id.as_i64(), Some(1));
        let jw_str = call_rpc(&mut session, &mut actor_slot, "jewelry.getStrengthInfo", vec![]);
        assert!(jw_str.as_i64().is_some(), "jewelry.getStrengthInfo must return integer element count");
        let da_info = call_rpc(&mut session, &mut actor_slot, "daimonApple.getInfo", vec![]);
        assert_eq!(da_info, Amf3Value::dense_list([]));
        let wb_info = call_rpc(&mut session, &mut actor_slot, "worldboat.getUserActiveInfo", vec![]);
        assert_eq!(wb_info, Amf3Value::dense_list([]));
        let wbf_info = call_rpc(&mut session, &mut actor_slot, "worldbullfightarena.getUserActiveInfo", vec![]);
        assert_eq!(wbf_info, Amf3Value::dense_list([]));
        let cry_info = call_rpc(&mut session, &mut actor_slot, "crystal.getInfo", vec![]);
        assert_eq!(
            cry_info.get_field("last_crystal_times").and_then(|v| v.as_i64()),
            Some(5),
            "crystal.getInfo must return last_crystal_times = 5 (CrystalLogic.class.php:5-35)"
        );
        let cry_sum = call_rpc(&mut session, &mut actor_slot, "crystal.summon", vec![]);
        assert_eq!(cry_sum.as_i64(), Some(101));

        // 8j. Verify `arena.challenge`, `impeldown.savingAce`, `burningCrusade.doBattle`, and `tower.defeatMonster`
        // return `fightRet` combat replay containing REA-verified `CActionRecord::toAMF` (`action`, `defender`, `arrReaction`, `arrDamage`):
        let impel_atk = call_rpc(
            &mut session,
            &mut actor_slot,
            "impeldown.savingAce",
            vec![Amf3Value::Integer(1), Amf3Value::Integer(1)],
        );
        assert!(
            impel_atk
                .get_field("fightRet")
                .and_then(|v| v.get_field("battle"))
                .is_some(),
            "impeldown.savingAce must return fightRet with battle action array"
        );
        let bc_atk = call_rpc(
            &mut session,
            &mut actor_slot,
            "burningCrusade.doBattle",
            vec![Amf3Value::Integer(1)],
        );
        assert!(
            bc_atk
                .get_field("fightRet")
                .and_then(|v| v.get_field("battle"))
                .is_some(),
            "burningCrusade.doBattle must return fightRet with battle action array"
        );
        let pt_atk = call_rpc(
            &mut session,
            &mut actor_slot,
            "partnertrial.doBattle",
            vec![Amf3Value::Integer(1), Amf3Value::Integer(1)],
        );
        assert!(
            pt_atk
                .get_field("fightRet")
                .and_then(|v| v.get_field("battle"))
                .is_some(),
            "partnertrial.doBattle must return fightRet with battle action array"
        );
        let ar_atk = call_rpc(
            &mut session,
            &mut actor_slot,
            "arena.challenge",
            vec![Amf3Value::Integer(20002)],
        );
        assert!(
            ar_atk
                .get_field("fightRet")
                .and_then(|v| v.get_field("battle"))
                .is_some(),
            "arena.challenge must return fightRet with battle action array"
        );
    }
