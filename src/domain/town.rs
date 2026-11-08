//! Bounded Domain: `town` (Real-Time Town Movement, Town NPCs, Port Berths, Resource Plunder, Vassal).
//!
//! Ground-Truth References:
//! - `legacy-ref/rpcfw/conf/Framework.cfg.php` (`L303, L366, L392, L401`):
//!   `city.enterTown`, `city.moveInTown`, `town.move`, `port.enterPort`, `vassal.conquer`.
//! - `legacy-ref/lcserver/conf/game20002.xml` (`L149-L161`):
//!   `<enter_callback>town.addPlayer</enter_callback>`, `<npc_config_file>data/npc.csv</npc_config_file>`.
//! - `legacy-ref/rpcfw/module/city/City.class.php` (`L76-L110`):
//!   `City::enterTown` emits `enterTown` to `lcserver` and returns `null`.
//! - `legacy-ref/rpcfw/module/user/script/readNpcTown.php` (`L32-L54`):
//!   Maps `npc.csv` / `npc.xml` `(npcid, mapid, tx, ty)` into per-town NPC coordinates.
//! - `legacy-ref/rpcfw/module/user/UserLogic.class.php` (`L91-L120`): `splitInt($ret['last_xy'])`.

use crate::actor::PlayerSessionActor;
use crate::amf3::Amf3Value;

/// Split packed `last_xy` (`(x << 16) | y`) into `(x, y)` (`UserLogic.class.php:91`).
#[inline]
pub const fn unpack_town_xy(packed_xy: u32) -> (u16, u16) {
    (((packed_xy >> 16) & 0xFFFF) as u16, (packed_xy & 0xFFFF) as u16)
}

/// Static `(npcid, tx, ty)` table per `town_id` (`mapid`) extracted verbatim from `npc.xml` / `npc.csv`
/// (`legacy-ref/rpcfw/module/user/script/readNpcTown.php:32-54`, `legacy-ref/lcserver/conf/game20002.xml:159`,
/// and verified against `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:188`).
pub fn town_npcs(town_id: u32) -> &'static [(u32, u16, u16)] {
    match town_id {
        1 => &[(8, 17, 14), (9, 25, 14), (14, 33, 14), (13, 40, 14), (12, 46, 14)],
        2 => &[(104, 10, 13), (102, 18, 14), (103, 28, 13), (107, 39, 13), (105, 51, 13)],
        3 => &[
            (208, 10, 14),
            (205, 16, 14),
            (209, 20, 14),
            (214, 28, 16),
            (213, 33, 14),
            (106, 36, 14),
            (204, 42, 14),
            (210, 48, 15),
            (211, 54, 15),
            (212, 60, 14),
        ],
        4 => &[
            (303, 10, 15),
            (305, 18, 14),
            (312, 23, 16),
            (302, 29, 14),
            (301, 36, 14),
            (304, 44, 14),
            (310, 51, 15),
            (311, 59, 15),
        ],
        5 => &[
            (409, 10, 14),
            (405, 18, 14),
            (402, 26, 14),
            (410, 34, 15),
            (412, 39, 15),
            (404, 45, 14),
            (408, 53, 14),
            (411, 60, 14),
        ],
        6 => &[
            (501, 10, 16),
            (505, 18, 16),
            (502, 26, 16),
            (508, 34, 16),
            (512, 38, 15),
            (504, 44, 15),
            (503, 50, 15),
            (509, 56, 15),
            (510, 64, 15),
            (511, 70, 15),
        ],
        7 => &[
            (609, 10, 15),
            (605, 18, 14),
            (611, 26, 14),
            (602, 34, 14),
            (604, 42, 14),
            (608, 50, 14),
            (612, 57, 14),
            (610, 64, 15),
        ],
        8 => &[
            (705, 6, 14),
            (702, 14, 14),
            (703, 22, 14),
            (704, 29, 14),
            (709, 34, 16),
            (701, 40, 14),
            (706, 46, 14),
            (707, 54, 14),
            (708, 62, 14),
        ],
        9 => &[
            (805, 12, 15),
            (801, 22, 15),
            (804, 29, 15),
            (809, 34, 17),
            (803, 40, 15),
            (806, 46, 15),
            (807, 54, 15),
            (808, 62, 16),
        ],
        10 => &[
            (904, 14, 14),
            (901, 22, 14),
            (903, 30, 14),
            (902, 38, 14),
            (905, 46, 14),
            (906, 54, 14),
            (907, 63, 14),
            (908, 69, 14),
        ],
        11 => &[
            (1104, 14, 13),
            (1101, 22, 13),
            (1103, 30, 13),
            (1102, 42, 13),
            (1105, 47, 13),
            (1106, 54, 14),
            (1107, 67, 13),
            (1108, 75, 13),
        ],
        12 => &[
            (1201, 14, 14),
            (1202, 21, 14),
            (1203, 32, 14),
            (1208, 40, 14),
            (1204, 47, 14),
            (1205, 54, 14),
            (1206, 60, 14),
            (1207, 68, 14),
        ],
        13 => &[
            (1301, 15, 14),
            (1302, 24, 14),
            (1303, 32, 14),
            (1304, 39, 14),
            (1305, 47, 14),
            (1306, 54, 14),
            (1308, 61, 14),
            (1307, 68, 14),
        ],
        14 => &[
            (1401, 16, 13),
            (1402, 30, 12),
            (1403, 36, 13),
            (1404, 45, 14),
            (1405, 51, 14),
            (1406, 58, 13),
            (1407, 68, 13),
        ],
        19 => &[
            (9107, 22, 14),
            (9106, 28, 14),
            (9104, 35, 14),
            (9103, 43, 14),
            (9101, 50, 14),
            (9105, 57, 14),
            (9102, 64, 14),
        ],
        20 => &[(9002, 6, 14), (9004, 14, 13), (9001, 23, 13), (9003, 33, 13)],
        _ => &[],
    }
}

/// Build the `town.addPlayer` server-push `ret` payload for all NPCs in `town_id`
/// (`legacy-ref/lcserver/conf/game20002.xml:151`, `tests/fixtures/sessions/2026-11-06-login-create-character-enter-town.log:188`).
/// In `TownModule.swf` (`TownProxy.addPlayer`), entities with `uid < 10000` are spawned as `PlayerType.npc`.
pub fn build_town_add_player_push(town_id: u32) -> Amf3Value {
    let entries: Vec<Amf3Value> = town_npcs(town_id)
        .iter()
        .map(|&(npc_uid, x, y)| {
            Amf3Value::assoc_map([
                ("uid", Amf3Value::Integer(npc_uid as i32)),
                ("pid", Amf3Value::Integer(1)),
                ("x", Amf3Value::Integer(x as i32)),
                ("y", Amf3Value::Integer(y as i32)),
                (
                    "extra",
                    Amf3Value::assoc_map(std::iter::empty::<(&str, Amf3Value)>()),
                ),
            ])
        })
        .collect();
    Amf3Value::dense_list(entries)
}

/// Handle `city.moveInTown` / `town.move` (`Framework.cfg.php:303, 392`).
pub fn move_in_town(
    actor: &mut PlayerSessionActor,
    town_id: u32,
    target_x: u16,
    target_y: u16,
) -> Amf3Value {
    actor.move_in_town(town_id, target_x, target_y);
    Amf3Value::assoc_map([
        ("ret", Amf3Value::String("ok".to_string())),
        ("town_id", Amf3Value::Integer(town_id as i32)),
        ("x", Amf3Value::Integer(target_x as i32)),
        ("y", Amf3Value::Integer(target_y as i32)),
    ])
}
