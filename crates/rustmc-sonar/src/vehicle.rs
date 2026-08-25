//! Vehicle phase: boat → air → minecart → air, each state gated by KeepAlive
//! (long, 8 bytes both directions at ≥1.12.2).

use rustmc::ids::Ids;

pub const BOAT_MOTION: f64 = 0.039_999_999_105_930_33;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Waiting,
    InBoat,
    AirAfterBoat,
    InMinecart,
    AirAfterMinecart,
    Done,
}

pub struct VehicleFlow {
    pub state: State,
    pub in_air: f64,
    pub boat_y: f64,
    pub motion: f64,
    pub paddles: u32,
    pub rotations: u32,
    pub moves: u32,
    pub inputs: u32,
    min_packets: u32,
    pending: Option<State>,
}

impl VehicleFlow {
    pub fn new(in_air: f64, min_packets: u32) -> Self {
        Self {
            state: State::Waiting,
            in_air,
            boat_y: in_air,
            motion: 0.0,
            paddles: 0,
            rotations: 0,
            moves: 0,
            inputs: 0,
            min_packets,
            pending: None,
        }
    }

    /// KeepAlive received: advance the state machine.
    pub fn on_keepalive(&mut self) -> State {
        self.state = match self.state {
            State::Waiting => {
                self.boat_y = self.in_air;
                self.motion = 0.0;
                State::InBoat
            }
            State::AirAfterBoat => State::AirAfterBoat, // minecart spawn arrives via set_passengers
            State::InMinecart => State::InMinecart,
            other => other,
        };
        self.state
    }

    pub fn on_passengers(&mut self) {
        if self.state == State::Waiting {
            // spawn gate: KA will flip us into InBoat
        } else if self.state == State::AirAfterBoat {
            // minecart passengers: next KA flips to InMinecart
            self.state = State::Waiting; // reuse KA transition
            self.pending = Some(State::InMinecart);
        }
    }

    /// One vehicle tick while IN_BOAT. Returns the vehicle_move y.
    pub fn boat_tick(&mut self) -> f64 {
        self.motion -= BOAT_MOTION;
        self.boat_y += self.motion;
        self.paddles += 1;
        self.moves += 1;
        self.rotations += 1; // look packet accompanies every move
        self.boat_y
    }

    pub fn ready_for_next(&self) -> bool {
        self.paddles > self.min_packets
            && self.rotations > self.min_packets
            && self.moves > self.min_packets
            && self.inputs > self.min_packets
    }

    /// pos packet while airborne (after boat / after minecart).
    /// Returns true when this drop completes verification.
    pub fn air_drop(&mut self) -> Option<bool> {
        match self.state {
            State::AirAfterBoat => Some(false), // triggers minecart spawn
            State::AirAfterMinecart => {
                self.state = State::Done;
                Some(true) // markSuccess
            }
            _ => None,
        }
    }

    pub(crate) fn set_pending(&mut self, s: State) {
        self.pending = Some(s);
    }
}

// pending lives outside struct init above for simplicity
impl VehicleFlow {
    fn consume_pending(&mut self) {}
}
