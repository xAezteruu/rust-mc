# Sonar Anti-Bot Bypass (protocol 774 / MC 1.21.11)

Working bypass for Sonar 2.1.50 bot check (Velocity), reverse-engineered from
source + bytecode. Reference implementation in Python — port the same flow to
Rust for rustcraft.

## Status

- Local rig (Velocity 4 + Sonar 2.1.50 + Paper 1.21.11): **PASS** 2/2, ~8.98s per verify
- voltraz.xyz: kicked mid-gravity (fail reason TBD, see below)

## Files

- `sonar774.py` — full verification client (login → config → gravity → protocol → vehicle)
- `voltraz_test.py` — runner against voltraz.xyz:25565
- `SONAR_BYPASS.md` — this file

Run:

```sh
python3 sonar774.py <name>            # local rig on 127.0.0.1:25565
python3 voltraz_test.py               # production test
```

## Verified packet IDs (protocol 774)

| packet | id | notes |
|---|---|---|
| teleport_confirm (sb) | 0x00 | varint tid |
| client_tick_end (sb) | 0x0C | required ≥1.21.2 after every pos pkt |
| steer_boat (sb) | 0x22 | 2× bool |
| vehicle_move (sb) | 0x21 | ddd ff + bool |
| look (sb) | 0x1F | ff + bool |
| held_item_slot (sb) | 0x34 | **SHORT** payload (decode reads short!) |
| pong (sb) | 0x2C | i32 echo of TransactionPacket ping |
| arm_animation (sb) | 0x3C | varint hand=0 |
| keep_alive (sb) | 0x12 | **LONG 8B** both directions ≥1.12.2 |

Clientbound quirks:
- SetHeldItemPacket cb encode = **varint** (≥1.21.4) but sb decode = short. Wire proof: invalid slot `-1` arrives as `ffffffff0f`.
- KeepAlive play state = long, not varint.
- TransactionPacket (play ping/pong gate) cb = 0x3B at 774.

## Gravity phase (exact server model)

1. Server sends TP1 (`in_air`) then TP2. TP2 raw y is **always** `dyn − in_air`
   (relative regardless of flags). `dyn = in_air + raw_y`.
2. Reply order after TP2: confirm(TP1) was already sent; then
   `pos(dyn)` [sync branch] → `tick_end` → `pos(dyn)` [dy==0 arms `canFall`] →
   `tick_end` → confirm(TP2).
3. Fall ticks: `vy = (vy − 0.08) × 0.98; y += vy`, send pos_look + tick_end each tick.
4. Land exactly at `platformY + blockHeight`, onGround=true, offset must be **exactly 0**
   after `maxMovementTicks` (default 40).

Platform decode from `multi_block_change` (0x46? use registry):
- section key: signed long, bitfield `x:22 | z:22 | y:20` (y in low bits)
- records: **varints**, each `(blockStateId << 12) | (x<<8 | z<<4 | yLocal)`
- platform Y = `secY*16 + yLocal`; blockHeight from block type:

| state id | block | height |
|---|---|---|
| 9250 | enchanting_table | 0.75 |
| 12380 | oak_trapdoor | 0.1875 |
| 9272 | end_portal_frame | 0.8125 |
| 11093 | daylight_detector | 0.375 |
| 9783 / 9984 | cobblestone_wall | 1.5 |
| 13197 | stone_slab | 0.5 |
| 12694 | white_carpet | 0.0625 |

(Sonar's own constants are stale — wire carries real 1.21.11 palette ids.)

## Protocol phase (ProtocolHandler)

1. Server Transaction (ping, i32) → reply play-pong same i32.
2. Server SetHeldItem(-1) marker, then SetHeldItem(expectedSlot) → reply slot as SHORT.
3. Server EntityAnimation(swing) → reply arm_animation hand=0.

## Vehicle phase (VehicleHandler)

Every state change gated by a KeepAlive (**long**):

```
spawn boat + set_passengers + KA1  → reply KA1 → IN_BOAT
IN_BOAT: each tick: steer_boat + vehicle_move + look
         boat motion: m -= 0.04 exact; first move y = in_air - 0.04
after >minimum-packets(2): REMOVE_VEHICLE + KA2 → IN_AIR_AFTER_BOAT
send pos(y <= boatY, onGround=false) → spawn minecart + KA3 → IN_MINECART
IN_MINECART: look only (server auto-counts paddles/moves)
after >2: REMOVE_VEHICLE + KA4 → IN_AIR_AFTER_MINECART
send pos(y <= boatY, onGround=false) → markSuccess
```

Rotation order guard: `rotations >= inputs`, `paddles >= inputs`, `vehicleMoves >= inputs`.

## Known issue (voltraz.xyz)

Kicked during fall (~10 ticks) with brand header "ᴠᴏʟᴛʀᴀᴢ". Full fail reason not yet
captured — enable `fail_reason` event logging (already patched into `sonar774.py`).
Possible causes: different Sonar config (max-movement-ticks, timing), Velocity version
translation, or rate-limit kick. Next step: capture full kick JSON and compare against
local rig messages.
