#!/usr/bin/env python3
"""Sonar 774 (1.21.11) verification client — full chain, library form.

Chain: gravity fall -> protocol checks (pong/held/swing) -> vehicle (boat ->
air -> minecart -> air) -> success (real join from backend).

All packet IDs resolved at runtime from proto774.json (no hardcoded guesses).
Physics/checks mirrored from Sonar source (GravityHandler/ProtocolHandler/
VehicleHandler). Key facts baked in:
- TP2 y is RELATIVE (bit1): dyn_y = in_air_y + raw_y
- first movement pkt: pos at dyn_y (dy=0), then ConfirmTeleportation(TP2)
- every position pkt must be followed by client_tick_end (>=1.21.2)
- moving pkts: vy=(vy-0.08)*0.98 exactly; exactly max_movement_ticks of them,
  then land pkt onGround=true at PLATFORM_Y+block_height (offset must be 0.0)
- protocol: ping(i32)->pong(i32) ; held_slot(-1,target)->held(short target) ;
  animation->swing(varint 0)
- vehicle: gating keepalives; boat: steer(TT)+vehmove(dy=-0.04/tick)+look per
  tick; air phases: one pos pkt y<=boatY !og ; minecart: look only.
"""
import socket, struct, time, zlib, uuid as U, json

TICK = 0.05
PROTO_JSON = "/root/sonartest/proto774.json"

def varint(n):
    out = b""
    while True:
        b = n & 0x7F; n >>= 7
        out += bytes([b | 0x80]) if n else bytes([b])
        if not n: return out

def rdv(b, i):
    n = sh = 0
    while True:
        c = b[i]; i += 1; n |= (c & 0x7F) << (7 * sh); sh += 1
        if not c & 0x80: return n, i

def sstr(b): return varint(len(b)) + b

def load_ids(path=PROTO_JSON):
    d = json.load(open(path))
    def mp(sec):
        node = d["play"][sec]["types"]["packet"]
        return {v: int(k, 16) for k, v in node[1][0]["type"][1]["mappings"].items()}
    return mp("toServer"), mp("toClient")

class Client:
    def __init__(self, name="RustTeru", host="127.0.0.1", port=25565,
                 max_ticks=40, block_h=1.0, platform_y=None,
                 deadline_s=45, verbose=True):
        self.name, self.host, self.port = name, host, port
        self.max_ticks, self.block_h = max_ticks, block_h
        self.plat_override = platform_y
        self.deadline = deadline_s
        self.verbose = verbose
        self.S, self.C = load_ids()
        # names that differ between proto774.json and Sonar's registry
        self.S["client_tick_end"] = 0x0C             # Sonar: map(0x0C, 1_21_6)
        self.C["ping"] = 0x3B                        # TransactionPacket cb: map(0x3B, 1_21_9)
        self.C["held_item_slot"] = 0x67              # SetHeldItem cb: map(0x67, 1_21_9)
        self.C["animation"] = 0x02                   # EntityAnimation cb: map(0x02, 1_21_5)
        self.events = []

    def ev(self, tag, **kw):
        t = time.time() - self.t0
        self.events.append((t, tag, kw))
        if self.verbose:
            xs = " ".join(f"{k}={v}" for k, v in kw.items())
            print(f"[{t:6.2f}] {tag} {xs}")

    # ---------- wire ----------
    def _send(self, pid, payload=b""):
        body = varint(pid) + payload
        if self.thr >= 0:
            fb = (varint(len(body)) + zlib.compress(body)) if len(body) > self.thr else varint(0) + body
        else:
            fb = body
        self.s.sendall(varint(len(fb)) + fb)

    def _frames(self):
        while True:
            try:
                ln, j = rdv(self.buf, 0)
            except IndexError:
                return
            if len(self.buf) < j + ln: return
            fr = self.buf[j:j+ln]; self.buf = self.buf[j+ln:]
            if self.thr >= 0:
                dl, k = rdv(fr, 0)
                raw = fr[k:]
                if dl > 0: raw = zlib.decompress(raw)
            else:
                raw = fr
            pid, k = rdv(raw, 0)
            yield pid, raw[k:]

    # ---------- helpers ----------
    def pos_look(self, y, og):
        return struct.pack(">ddd", self.px, y, self.pz) + \
               struct.pack(">ff", self.yaw, self.pitch) + bytes([1 if og else 0])

    # ---------- main ----------
    def run(self):
        self.t0 = time.time()
        self.thr = -1
        self.buf = b""
        # gravity
        self.in_air = None; self.dyn = None; self.tp2 = None
        self.px = self.pz = 8.0; self.yaw = 0.0; self.pitch = -90.0
        self.y = None; self.vy = 0.0; self.mtick = 0
        self.plat = self.plat_override
        self.gstage = 0          # 0 idle 2 falling 3 landed
        self.next_tick = 0.0
        self.land_sent = False
        # protocol
        self.pstage = 0          # 1 wait ping, 2 wait held-target
        # vehicle
        self.veh_pending = None  # 'spawn' awaiting gating KA
        self.veh_state = None    # boat / air1 / minecart / air2
        self.veh_remove = False
        self.veh_round = 0
        self.boat_y = None; self.boat_m = 0.0; self.veh_next = 0.0
        self.air_done = False

        try:
            self.s = socket.create_connection((self.host, self.port), timeout=10)
            self.s.settimeout(0.2)
        except OSError as e:
            self.ev("connect_error", err=str(e)); return self._summary(False)

        hs = varint(774) + sstr(self.host.encode()) + struct.pack(">H", self.port) + varint(2)
        self._send(0x00, hs)
        u = U.uuid3(U.NAMESPACE_OID, "offline-" + self.name)
        self._send(0x00, sstr(self.name.encode()) + u.bytes)
        self.phase = "login"

        try:
            while time.time() - self.t0 < self.deadline:
                got = b""
                try:
                    got = self.s.recv(65536)
                except socket.timeout:
                    pass
                except OSError as e:
                    self.ev("net_error", err=str(e)); break
                if got:
                    self.buf += got
                    for pid, d in self._frames():
                        if not self._handle(pid, d):
                            return self._summary(False)
                self._ticker()
                if self.success:
                    break
        finally:
            try: self.s.close()
            except Exception: pass
        return self._summary(bool(getattr(self, "success", False)))

    def _summary(self, ok):
        tags = [e[1] for e in self.events]
        return {"ok": ok, "platform_y": self.plat,
                "dyn_y": self.dyn, "events": self.events,
                "reached": (("vehicle" if self.veh_state else
                             "protocol" if self.pstage else
                             "gravity" if self.gstage else "login"))}

    # ---------- packet handlers ----------
    def _handle(self, pid, d):
        C, S = self.C, self.S
        ph = self.phase
        if ph == "login":
            if pid == 0x03:
                self.thr, _ = rdv(d, 0); self.ev("compression", thr=self.thr)
            elif pid == 0x02:
                self.ev("login_success"); self._send(0x03); self.phase = "config"
            elif pid == 0x04: self._send(0x02, d[:16])
            elif pid == 0x05: self._send(0x01, d[:4])
            elif pid == 0x00:
                self.ev("login_disc", raw=d[:80].hex()); return False
            return True
        if ph == "config":
            if pid == C.get("registry_data", 0x07) and not getattr(self, "_cfgsent", False):
                self._cfgsent = True
                settings = sstr(b"en_US") + bytes([12]) + varint(0) + \
                    bytes([1, 0xFF]) + varint(1) + bytes([1, 1]) + varint(0)
                self._send(0x00, settings)
                self._send(0x02, sstr(b"minecraft:brand") + b"vanilla")
                self.ev("cfg_settings_brand")
            elif pid == 0x03:  # finish_configuration
                self.ev("finish_config"); self._send(0x03); self.phase = "play"
            elif pid == 0x04: self._send(0x04, d[:8])
            elif pid == 0x05: self._send(0x05, d[:4])
            elif pid == 0x02:
                self.ev("cfg_disc", raw=d[:80].hex()); return False
            return True

        # ---- PLAY ----
        if pid == C["login"]:
            self.ev("join_game"); self.pstage = 0
        elif pid == C["keep_alive"]:
            # VehicleHandler gates each state change behind a KeepAlive
            # 1.12.2+: BOTH directions LONG (8B)
            kid = struct.unpack(">q", d[:8])[0]
            self._send(S["keep_alive"], struct.pack(">q", kid))
            if self.veh_pending == "spawn":
                self.veh_pending = None
                self.veh_state = "boat"
                self.boat_y = self.in_air; self.boat_m = 0.0
                self.veh_n = 0; self.veh_next = time.time()
                self.ev("vehicle_phase", state="boat")
            elif self.veh_pending in ("air1", "air2", "minecart"):
                st = self.veh_pending; self.veh_pending = None
                self.veh_state = st
                self.veh_n = 0; self.veh_next = time.time()
                if st == "minecart":
                    self.ev("vehicle_phase", state="minecart")
                else:
                    self.ev("vehicle_phase", state=st)
        elif pid == C["position"]:
            tid, j = rdv(d, 0)
            x, y, z, dx, dy, dz = struct.unpack(">dddddd", d[j:j+48])
            yw, pt = struct.unpack(">ff", d[j+48:j+56])
            rel = d[j+56]
            if self.tp1_done if hasattr(self, "tp1_done") else True:
                pass
            if not any(e[1] == "tp1" for e in self.events):
                self.in_air = y; self.px, self.pz = x, z
                self.yaw, self.pitch = yw, pt
                self.ev("tp1", y=y)
                # TP2 arrives immediately; precompute sync pos now, send after conf1
                self.dyn = None
                self._send(0x00, varint(tid))     # confirm TP1
                self._send(S["client_tick_end"])
            else:
                # Sonar sends TP2 y as in_air-relative regardless of rel bit
                self.dyn = self.in_air + y if abs(y) < self.in_air else y
                self.ev("tp2", raw=y, dyn=self.dyn, rel=rel)
                self.tp2 = tid
                # order: conf1 already sent -> pos(sync dy=0) consumes expectation,
                # then on TP2 arrival: confirm(TP2), then fall ticks.
                self._send(S["position_look"], self.pos_look(self.dyn, False))
                self._send(S["client_tick_end"])
                self._send(0x00, varint(tid))     # confirm TP2
                self.y = self.dyn; self.vy = 0.0; self.mtick = 0
                self.gstage = 2
                # pos#2: sync branch (checkMovement false->true, y=dyn)
                self._send(S["position_look"], self.pos_look(self.dyn, False))
                self._send(S["client_tick_end"])
                # pos#3: deltaY==0 real path -> arms canFall
                self._send(S["position_look"], self.pos_look(self.dyn, False))
                self._send(S["client_tick_end"])
                self.ev("conf_sync_conf")
                self.next_tick = time.time() + TICK * 2
        elif pid == C["multi_block_change"]:
            if self.plat is None:
                try:
                    # 1.21.11: bitfield long (x22 z22 y20) + varint records
                    sec = int.from_bytes(d[0:8], 'big', signed=True)
                    y12 = sec & ((1 << 20) - 1)
                    cnt, j = rdv(d, 8)
                    rec, _ = rdv(d, j)
                    state = rec >> 12
                    # blockState packing (BlockUpdate.java): x<<8 | z<<4 | yLocal
                    wy = y12 * 16 + (rec & 15)
                    if 1 <= wy <= 255:
                        self.plat = wy
                        # heights: Sonar BlockType.java (774 ids)
                        if state == 9250:
                            self.block_h = 0.75       # enchanting_table
                        elif state == 12380:
                            self.block_h = 0.1875     # oak_trapdoor
                        elif state == 9272:
                            self.block_h = 0.8125     # end_portal_frame
                        elif state == 11093:
                            self.block_h = 0.375      # daylight_detector
                        elif state in (9984, 9783):
                            self.block_h = 1.5        # cobblestone_wall
                        elif state == 13197:
                            self.block_h = 0.5        # stone_slab
                        elif state == 12694:
                            self.block_h = 0.0625     # white_carpet
                        else:
                            self.ev("unknown_block_state", state=state)
                        self.ev("platform_wire", y=wy, state=state, h=self.block_h,
                                sec=hex(sec), raw=d[:16].hex())
                except Exception:
                    pass
        elif pid == C["set_passengers"]:
            if self.veh_state is None:
                self.veh_pending = "spawn"
            elif self.veh_state == "air1":
                self.veh_pending = "minecart"
        elif pid == C["entity_destroy"]:
            if self.veh_state == "boat":
                self.veh_pending = "air1"
            elif self.veh_state == "minecart":
                self.veh_pending = "air2"
        elif pid == C["ping"]:  # protocol check T1/T2
            val = struct.unpack(">i", d[:4])[0]
            self._send(S["pong"], struct.pack(">i", val))
            self.pstage = 2
            self.ev("proto_ping", id=val)
        elif pid == C["held_item_slot"]:
            # 1.21.4+: BOTH directions VARINT (Sonar encode writes VarInt;
            # wire proof: -1 arrived as ff ff ff ff 0f)
            slot, _j = rdv(d, 0)
            if slot == -1 or slot >= (1 << 31):
                slot = -1
            if slot == -1:
                self.ev("held_invalid_marker", raw=d[:12].hex())
            elif self.pstage == 2:
                # serverbound SetHeldItemPacket.decode reads SHORT (all versions)
                self._send(S["held_item_slot"], struct.pack(">h", slot))
                self.pstage = 1
                self.ev("held_reply", slot=slot)
        elif pid == C["animation"]:
            self._send(S["arm_animation"], varint(0))
            self.ev("swing_sent")
        elif pid == C["kick_disconnect"]:
            self.ev("kicked", raw=d[:120].hex())
            try:
                import re as _re
                m = _re.findall(rb"failed the bot check for[^\"]*", d)
                if m:
                    self.ev("fail_reason", msg=m[0].decode(errors="replace"))
            except Exception:
                pass
            return False
        elif pid == C["player_rotation"]:
            pass
        elif self.pstage >= 2:
            self.ev("play_pkt_unhandled", pid=hex(pid), n=len(d), head=d[:8].hex())
        return True

    # ---------- wall-clock driver ----------
    def _ticker(self):
        now = time.time()
        # gravity fall
        if self.gstage == 2 and now >= self.next_tick and not self.land_sent:
            self.next_tick = now + TICK
            # Sonar's expected motion: (lastDeltaY - 0.08) * 0.98 (client physics)
            self.vy = (self.vy - 0.08) * 0.98
            self.y += self.vy
            self.mtick += 1
            self._send(self.S["position_look"], self.pos_look(self.y, False))
            self._send(self.S["client_tick_end"])
            if self.mtick % 10 == 0:
                self.ev("fall", tick=self.mtick, y=round(self.y, 3))
            if self.mtick >= self.max_ticks:
                self.land_sent = True
                plat = self.plat if self.plat is not None else round(self.y - 1)
                land_y = plat + self.block_h
                self._send(self.S["position_look"], self.pos_look(land_y, True))
                self._send(self.S["client_tick_end"])
                self.gstage = 3
                self.ev("land", y=land_y, plat=plat, h=self.block_h)
        # vehicle phases
        if self.veh_state == "boat" and now >= self.veh_next:
            self.veh_next = now + TICK
            # boat gravity: motion = last - 0.04 (exact), first move y = in_air - 0.04
            self.boat_m -= 0.03999999910593033
            self.boat_y += self.boat_m
            self._send(self.S["steer_boat"], b"\x01\x01")
            self._send(self.S["vehicle_move"],
                       struct.pack(">ddd", self.px, self.boat_y, self.pz) +
                       struct.pack(">ff", self.yaw, self.pitch) + b"\x00")
            self._send(self.S["look"],
                       struct.pack(">ff", self.yaw, self.pitch) + b"\x00")
            self.veh_n += 1
            if self.veh_n % 5 == 0:
                self.ev("boat_tick", y=round(self.boat_y, 3))
        elif self.veh_state == "minecart" and now >= self.veh_next:
            self.veh_next = now + TICK
            # minecart: rotations only; paddles/vehicleMoves auto-increment server-side
            self._send(self.S["look"],
                       struct.pack(">ff", self.yaw, self.pitch) + b"\x00")
            self.veh_n += 1
        elif self.veh_state == "air1" and not getattr(self, "air1_done", False):
            self.air1_done = True
            # pos with y <= boatY, onGround=false -> triggers minecart spawn
            self._send(self.S["position_look"], self.pos_look(self.boat_y, False))
            self.ev("air1_drop", y=round(self.boat_y, 3))
        elif self.veh_state == "air2" and not getattr(self, "air2_done", False):
            self.air2_done = True
            self._send(self.S["position_look"], self.pos_look(self.boat_y, False))
            self.ev("air2_drop", y=round(self.boat_y, 3))

    @property
    def success(self):
        # full pass = final air drop after minecart (Sonar markSuccess)
        return any(e[1] == "air2_drop" for e in self.events)


def run(**kw):
    return Client(**kw).run()

if __name__ == "__main__":
    import sys
    name = sys.argv[1] if len(sys.argv) > 1 else "RustTeru"
    host = sys.argv[5] if len(sys.argv) > 5 else "127.0.0.1"
    port = int(sys.argv[6]) if len(sys.argv) > 6 else 25565
    mt = int(sys.argv[2]) if len(sys.argv) > 2 else 40
    bh = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0
    py = int(sys.argv[4]) if len(sys.argv) > 4 and sys.argv[4] != "-" else None
    r = run(name=name, max_ticks=mt, block_h=bh, platform_y=py,
            host=host, port=port, deadline_s=60)
    print("RESULT:", r["ok"], "reached:", r["reached"],
          "plat:", r["platform_y"], "dyn:", r["dyn_y"])
