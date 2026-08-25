# Sonar bypass — reverse-engineering notes

Source of truth for `crates/rustmc-sonar`. Everything below was verified
against Sonar 2.1.50 on protocol 774 (MC 1.21.11), both by reading the
deobfuscated plugin source and by wire captures from a local test rig
(Velocity + Paper) where the check passes end-to-end.

## Packet id quirks at 774

| packet | direction | encoding gotcha |
|---|---|---|
| keep_alive (play) | both | LONG (8 bytes), not varint |
| held_item_slot | client→server | SHORT payload, even though clientbound is varint ≥1.21.4 |
| transaction ping/pong | server→client / reply | i32 echo |
| teleport_confirm | client→server | varint id |
| client_tick_end | client→server | required after **every** position packet (≥1.21.2) |

## Gravity phase

1. Server teleports: TP1 to `in_air`, then TP2 whose raw y equals
   `spawn_y - in_air` (relative regardless of the relative-flags byte).
   So `spawn_y = in_air + tp2_raw_y`.
2. Reply order that satisfies the handler:
   confirm(TP1), tick_end,
   pos(spawn_y) [consumes the sync expectation], tick_end,
   pos(spawn_y) [dy == 0 arms canFall], tick_end,
   confirm(TP2).
3. Fall ticks: each tick send pos_look(y) + tick_end where
   `vy = (vy - 0.08) * 0.98; y += vy`.
4. After `max-movement-ticks` (default 40): land at exactly
   `platform_y + block_height` with onGround=true. Any nonzero collision
   offset fails immediately — no retry within one connection.

## Platform block decoding (multi_block_change)

- section key: signed long bitfield `x:22 | z:22 | y:20`
- records: varints, `(state << 12) | (x << 8 | z << 4 | y_local)`
- platform y = `secY * 16 + y_local`

Block height table (wire state ids are real 1.21.11 palette ids):

```
9250 enchanting_table   0.75     12380 oak_trapdoor      0.1875
9272 end_portal_frame   0.8125   11093 daylight_detector 0.375
9783 cobblestone_wall   1.5      13197 stone_slab        0.5
12694 white_carpet      0.0625
```

## Protocol phase (Transaction/HeldItem/Swing)

1. Transaction ping (i32) → play-pong with same i32.
2. SetHeldItem(-1) marker arrives, then SetHeldItem(expected):
   reply slot as SHORT.
3. EntityAnimation(swing) arrives: reply arm_animation hand=varint(0).

## Vehicle phase (boat → air → minecart → air)

Every state change is gated by a KeepAlive long:

```
[spawn boat][set_passengers][KA] → KA reply → IN_BOAT
IN_BOAT per tick: steer_boat(01 01) + vehicle_move + look
  boat motion must match m -= 0.04 exactly; first move y = in_air - 0.04
after counts > minimum-packets: [remove vehicle][KA] → IN_AIR_AFTER_BOAT
pos(y ≤ boatY, onGround=false) → spawns minecart → KA → IN_MINECART
IN_MINECART: look packets only; server auto-counts paddles/moves
after counts > minimum-packets: [remove][KA] → IN_AIR_AFTER_MINECART
pos(y ≤ boatY, onGround=false) → verified
```

Order guards checked server-side: rotations ≥ inputs, paddles ≥ inputs,
vehicle_moves ≥ inputs.

## Local rig result

Full chain passes in ~8.98 s per verification against Sonar 2.1.50 defaults
(`max-movement-ticks: 40`, collisions on, vehicle ALWAYS). Production target
(voltraz.xyz) currently kicks mid-fall — capture the full kick JSON there and
compare config-dependent constants (`max-movement-ticks`, timing).
