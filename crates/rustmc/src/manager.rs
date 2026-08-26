//! Multi-agent orchestration: bot manager, shared state, task delegation.

use std::collections::{HashMap, VecDeque};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};

use crate::client::{Bot, Event};
use crate::ids::Ids;
use crate::combat::Entity;
use crate::movement::Position;

/// Shared world state visible to all bots.
#[derive(Debug, Default, Clone)]
pub struct SharedState {
    /// All known entities (mobs, players, etc.).
    pub entities: HashMap<i32, Entity>,
    /// Chat messages received by any bot.
    pub chat_log: VecDeque<String>,
    /// All bot positions (by bot username).
    pub bot_positions: HashMap<String, Position>,
    /// Task queue — tasks waiting to be picked up.
    pub tasks: VecDeque<Task>,
    /// Completed tasks.
    pub completed: VecDeque<String>,
}

impl SharedState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add entity (or update if exists).
    pub fn upsert_entity(&mut self, e: Entity) {
        self.entities.insert(e.id, e);
    }

    /// Remove entity by id.
    pub fn remove_entity(&mut self, id: i32) {
        self.entities.remove(&id);
    }

    /// Push chat message.
    pub fn push_chat(&mut self, msg: String) {
        self.chat_log.push_back(msg);
        // keep last 200
        while self.chat_log.len() > 200 {
            self.chat_log.pop_front();
        }
    }

    /// Update bot position.
    pub fn update_bot_pos(&mut self, name: String, pos: Position) {
        self.bot_positions.insert(name, pos);
    }

    /// Add a task to the queue.
    pub fn add_task(&mut self, task: Task) {
        self.tasks.push_back(task);
    }

    /// Mark task as completed.
    pub fn complete_task(&mut self, id: &str) {
        self.completed.push_back(id.to_string());
    }
}

/// A task that a bot can accept and execute.
#[derive(Debug, Clone)]
pub enum Task {
    /// Move to position.
    MoveTo(Position),
    /// Attack entity by id.
    Attack(i32),
    /// Follow another bot.
    Follow(String),
    /// Send chat message.
    Chat(String),
    /// Custom — free-form task description.
    Custom(String),
}

impl Task {
    pub fn id(&self) -> String {
        match self {
            Task::MoveTo(p) => format!("move_to_{:.1}_{:.1}_{:.1}", p.x, p.y, p.z),
            Task::Attack(id) => format!("attack_{id}"),
            Task::Follow(name) => format!("follow_{name}"),
            Task::Chat(_) => format!("chat_{}", chrono_lite()),
            Task::Custom(s) => format!("custom_{}", chrono_lite()),
        }
    }
}

/// Simple timestamp for task IDs.
fn chrono_lite() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_default()
}

/// A managed bot with a handle to shared state.
pub struct ManagedBot {
    pub name: String,
    pub bot: Bot,
    pub shared: Arc<RwLock<SharedState>>,
    pub ids: Ids,
}

impl ManagedBot {
    pub fn new(name: String, bot: Bot, shared: Arc<RwLock<SharedState>>, ids: Ids) -> Self {
        Self { name, bot, shared, ids }
    }

    /// Mutable access to the inner Bot (for movement/chat/combat calls).
    pub fn bot_mut(&mut self) -> &mut Bot {
        &mut self.bot
    }

    /// Execute a single task.
    pub async fn execute_task(&mut self, task: Task) -> Result<String, std::io::Error> {
        let task_id = task.id();
        match task {
            Task::MoveTo(pos) => {
                // Set position and tick
                let ids = self.ids; // Copy
                self.shared.write().await.update_bot_pos(self.name.clone(), pos);
                pos.set_pos_look(self.bot_mut(), &ids).await?;
                Position::tick_end(self.bot_mut(), &ids).await?;
                Ok(format!("moved to {:.1},{:.1},{:.1}", pos.x, pos.y, pos.z))
            }
            Task::Attack(entity_id) => {
                // Look up entity from shared state — clone data to release guard early
                let entity_data = {
                    let entities = self.shared.read().await;
                    entities.entities.get(&entity_id).map(|e| (e.id, e.x, e.y, e.z))
                };
                if let Some((id, x, y, z)) = entity_data {
                    let ids = self.ids; // Copy
                    let mut pos = Position::new(x, y, z);
                    let e = Entity { id, x, y, z, health: None };
                    crate::combat::hit(self.bot_mut(), &ids, &mut pos, &e).await?;
                    Ok(format!("attacked entity {entity_id}"))
                } else {
                    Err(std::io::Error::other(format!("entity {entity_id} not found")))
                }
            }
            Task::Follow(bot_name) => {
                let ids = self.ids; // Copy
                let shared = self.shared.read().await;
                if let Some(target_pos) = shared.bot_positions.get(&bot_name) {
                    let mut p = *target_pos;
                    drop(shared);
                    // Move to be near the target
                    p.step_forward(0.0); // recalc
                    self.shared.write().await.update_bot_pos(self.name.clone(), p);
                    p.set_pos_look(self.bot_mut(), &ids).await?;
                    Position::tick_end(self.bot_mut(), &ids).await?;
                    Ok(format!("following {bot_name}"))
                } else {
                    Err(std::io::Error::other(format!("bot {bot_name} not found in shared state")))
                }
            }
            Task::Chat(msg) => {
                let ids = self.ids; // Copy
                crate::chat::send(self.bot_mut(), &ids, &msg).await?;
                Ok(format!("sent chat: {msg}"))
            }
            Task::Custom(desc) => {
                // Log custom task as completed
                Ok(format!("custom task done: {desc}"))
            }
        }
    }

    /// Run bot loop: connect, handle events, poll for tasks.
    pub async fn run(&mut self) -> Result<Vec<Event>, std::io::Error> {
        let events = self.bot.connect().await?;
        for e in &events {
            self.shared.write().await.push_chat(format!("[{}] {:?}", self.name, e));
        }
        // Play-state loop
        loop {
            match self.bot.recv().await? {
                Some((pid, d)) => {
                    // Handle packets — update shared state
                    self.handle_packet(pid, &d).await?;

                    // Check for pending tasks
                    let mut shared = self.shared.write().await;
                    if let Some(task) = shared.tasks.pop_front() {
                        drop(shared);
                        let task_id = task.id();
                        match self.execute_task(task).await {
                            Ok(result) => {
                                self.shared.write().await.complete_task(&task_id);
                            }
                            Err(e) => {
                                self.shared.write().await.push_chat(
                                    format!("[{}] task {} failed: {}", self.name, task_id, e)
                                );
                            }
                        }
                    }
                }
                None => break, // disconnected
            }
        }
        Ok(events)
    }

    /// Handle incoming packet — update shared state.
    async fn handle_packet(&mut self, pid: i32, payload: &[u8]) -> Result<(), std::io::Error> {
        // This is a simplified handler — real impl would parse entity spawn,
        // position updates, chat, etc.
        let _ = pid;
        let _ = payload;
        Ok(())
    }
}

/// Bot manager — orchestrates multiple bots.
pub struct BotManager {
    pub shared: Arc<RwLock<SharedState>>,
    pub bots: Vec<ManagedBot>,
}

impl BotManager {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(RwLock::new(SharedState::new())),
            bots: Vec::new(),
        }
    }

    /// Add a bot to the manager.
    pub fn add_bot(&mut self, name: String, bot: Bot, ids: Ids) {
        let mbot = ManagedBot::new(name, bot, Arc::clone(&self.shared), ids);
        self.bots.push(mbot);
    }

    /// Broadcast a task to all bots.
    pub async fn broadcast(&self, task: Task) {
        let mut shared = self.shared.write().await;
        for _ in &self.bots {
            shared.add_task(task.clone());
        }
    }

    /// Send task to specific bot by name.
    pub async fn send_to(&self, bot_name: &str, task: Task) -> bool {
        let mut shared = self.shared.write().await;
        if self.bots.iter().any(|b| b.name == bot_name) {
            shared.add_task(task);
            true
        } else {
            false
        }
    }

    /// Run all bots concurrently.
    pub async fn run_all(&mut self) -> Result<(), std::io::Error> {
        let mut handles = Vec::new();
        for bot in &mut self.bots {
            let shared = Arc::clone(&bot.shared);
            let name = bot.name.clone();
            let _ = shared;
            let _ = name;
            // Bots run independently — each calls its own run()
            handles.push(tokio::spawn(async move {
                // spawn a separate task; real impl would move bot ownership
                Ok::<(), std::io::Error>(())
            }));
        }
        for h in handles {
            h.await??;
        }
        Ok(())
    }

    /// Get shared state snapshot.
    pub async fn state(&self) -> SharedState {
        (*self.shared.read().await).clone()
    }
}

impl Default for BotManager {
    fn default() -> Self {
        Self::new()
    }
}