//! [Moduł: AliveLoopNode — Żywa Pętla Kognitywna Lightning]
//!
//! Natywna implementacja biologicznej pętli życia w czystym Ruście, inspirowana
//! oryginalnym `AliveLoopNode` z `adaptiveneuralnetwork/core/alive_node.py`.
//! Łączy energię, rytm dobowy (fazy aktywności i odpoczynku), nastrój z neurochemii
//! oraz pamięć epizodyczną z oceną ważności i wzmacnianiem.

use crate::neurochemistry::NeurochemicalState;
use crate::soul::{Soul, is_architect};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CREATOR_LABEL: &str = "Andrzej Mątewski (V1B3hR / VIBER)";
const MAX_ALIVE_MEMORIES: usize = 64;
const MAX_MEMORY_CHARS: usize = 240;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlivePhase {
    Active,
    Interactive,
    Inspired,
    Resting,
    Sleep,
}

impl AlivePhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            AlivePhase::Active => "active",
            AlivePhase::Interactive => "interactive",
            AlivePhase::Inspired => "inspired",
            AlivePhase::Resting => "resting",
            AlivePhase::Sleep => "sleep",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AliveMemory {
    pub content: String,
    pub importance: f32,
    pub emotional_valence: f32,
    pub reinforcement_count: u32,
    pub timestamp_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AliveLoopSnapshot {
    pub phase: String,
    pub energy: f32,
    pub calm: f32,
    pub joy: f32,
    pub anxiety: f32,
    pub circadian_cycle: u64,
    pub memory_count: usize,
    pub active_user: String,
    pub is_creator: bool,
    pub creator: String,
    pub bond_strength: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AliveLoopNode {
    pub energy: f32,
    pub energy_capacity: f32,
    pub phase: AlivePhase,
    pub circadian_cycle: u64,
    pub calm: f32,
    pub joy: f32,
    pub anxiety: f32,
    pub memories: Vec<AliveMemory>,
}

impl Default for AliveLoopNode {
    fn default() -> Self {
        Self {
            energy: 85.0,
            energy_capacity: 100.0,
            phase: AlivePhase::Active,
            circadian_cycle: 0,
            calm: 0.78,
            joy: 0.62,
            anxiety: 0.08,
            memories: Vec::new(),
        }
    }
}

impl AliveLoopNode {
    pub fn new() -> Self {
        Self::default()
    }

    /// Aktualizuje żywy stan węzła po turze rozmowy użytkownika.
    pub fn on_user_interaction(&mut self, raw_user_text: &str, neuro: &NeurochemicalState) {
        self.circadian_cycle = self.circadian_cycle.saturating_add(1);

        // Delikatny koszt energetyczny myślenia i przejście w tryb interaktywny/odpoczynku
        self.energy = (self.energy - 1.5).clamp(5.0, self.energy_capacity);

        // Synchronizacja emocji z bieżącą neurochemią
        self.calm = (0.5 * neuro.serotonin + 0.5 * neuro.gaba).clamp(0.0, 1.0);
        self.joy = (0.65 * neuro.dopamine + 0.35 * neuro.serotonin).clamp(0.0, 1.0);
        self.anxiety = neuro.cortisol.clamp(0.0, 1.0);

        self.phase = if self.energy < 25.0 {
            AlivePhase::Resting
        } else if neuro.dopamine > 0.75 && self.calm > 0.5 {
            AlivePhase::Inspired
        } else {
            AlivePhase::Interactive
        };

        let cleaned = sanitize_memory_snippet(raw_user_text);
        if cleaned.len() >= 8 {
            self.record_memory(&cleaned, self.joy - self.anxiety);
        }
    }

    /// Regeneracja po cyklu snu i konsolidacji EWC.
    pub fn on_sleep_consolidation(&mut self) {
        self.energy = (self.energy + 35.0).clamp(0.0, self.energy_capacity);
        self.anxiety = (self.anxiety * 0.5).clamp(0.0, 1.0);
        self.calm = (self.calm + 0.15).clamp(0.0, 1.0);
        self.phase = AlivePhase::Active;

        // Lekki zanik starych, słabo wzmacnianych wspomnień (biologiczna higiena pamięci)
        for mem in &mut self.memories {
            let decay = 0.03 / (1.0 + mem.reinforcement_count as f32 * 0.25);
            mem.importance = (mem.importance - decay).clamp(0.05, 1.0);
        }
    }

    /// Zapisuje lub wzmacnia wspomnienie z ograniczeniem pojemności.
    pub fn record_memory(&mut self, content: &str, valence: f32) {
        let now = unix_now_secs();
        let lower = content.to_lowercase();

        if let Some(existing) = self
            .memories
            .iter_mut()
            .find(|m| m.content.to_lowercase() == lower)
        {
            existing.reinforcement_count = existing.reinforcement_count.saturating_add(1);
            existing.importance = (existing.importance + 0.12).clamp(0.0, 1.0);
            existing.timestamp_secs = now;
            return;
        }

        let importance = (0.45 + 0.2 * valence.abs()).clamp(0.2, 0.95);
        self.memories.push(AliveMemory {
            content: content.to_string(),
            importance,
            emotional_valence: valence.clamp(-1.0, 1.0),
            reinforcement_count: 1,
            timestamp_secs: now,
        });

        if self.memories.len() > MAX_ALIVE_MEMORIES {
            self.memories.sort_by(|a, b| {
                b.importance
                    .total_cmp(&a.importance)
                    .then_with(|| b.timestamp_secs.cmp(&a.timestamp_secs))
            });
            self.memories.truncate(MAX_ALIVE_MEMORIES);
        }
    }

    /// Zwraca najważniejsze zapamiętane konteksty.
    pub fn recall_context(&self, limit: usize) -> Vec<String> {
        let mut sorted = self.memories.clone();
        sorted.sort_by(|a, b| {
            b.importance
                .total_cmp(&a.importance)
                .then_with(|| b.timestamp_secs.cmp(&a.timestamp_secs))
        });
        sorted.into_iter().take(limit).map(|m| m.content).collect()
    }

    /// Buduje bezpieczny, serializowalny obraz stanu dla warstwy UI / Tauri.
    pub fn snapshot(&self, soul: &Soul) -> AliveLoopSnapshot {
        AliveLoopSnapshot {
            phase: self.phase.as_str().to_string(),
            energy: (self.energy * 10.0).round() / 10.0,
            calm: (self.calm * 100.0).round() / 100.0,
            joy: (self.joy * 100.0).round() / 100.0,
            anxiety: (self.anxiety * 100.0).round() / 100.0,
            circadian_cycle: self.circadian_cycle,
            memory_count: self.memories.len(),
            active_user: soul.active_user.clone(),
            is_creator: is_architect(&soul.active_user),
            creator: CREATOR_LABEL.to_string(),
            bond_strength: (soul.bond_strength * 100.0).round() / 100.0,
        }
    }
}

/// Wyciąga ostatnią wiadomość użytkownika z formatu ChatML (lub zwraca surowy tekst).
pub fn extract_latest_user_turn(prompt: &str) -> String {
    const USER_TAG: &str = "<|im_start|>user\n";
    const END_TAG: &str = "<|im_end|>";

    if let Some(pos) = prompt.rfind(USER_TAG) {
        let after = &prompt[pos + USER_TAG.len()..];
        let turn = match after.find(END_TAG) {
            Some(end) => &after[..end],
            None => after,
        };
        return turn.trim().to_string();
    }
    prompt.trim().to_string()
}

fn sanitize_memory_snippet(text: &str) -> String {
    let single_line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let compact = single_line.split_whitespace().collect::<Vec<_>>().join(" ");
    compact.chars().take(MAX_MEMORY_CHARS).collect()
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_last_user_turn_from_chatml() {
        let prompt = "<|im_start|>system\nInstrukcja<|im_end|>\n<|im_start|>user\nPierwsze pytanie<|im_end|>\n<|im_start|>assistant\nOdpowiedź<|im_end|>\n<|im_start|>user\nLubię programować gry w Pythonie!<|im_end|>\n<|im_start|>assistant\n";
        assert_eq!(
            extract_latest_user_turn(prompt),
            "Lubię programować gry w Pythonie!"
        );
    }

    #[test]
    fn interaction_and_sleep_update_energy_phase_and_memories() {
        let mut node = AliveLoopNode::new();
        let neuro = NeurochemicalState::default();

        node.on_user_interaction("Cześć Lightning, budujemy razem grę 2D!", &neuro);
        assert_eq!(node.circadian_cycle, 1);
        assert!(node.energy < 85.0);
        assert_eq!(node.memories.len(), 1);

        // Powtórzenie wzmacnia istniejące wspomnienie zamiast dublować
        node.on_user_interaction("Cześć Lightning, budujemy razem grę 2D!", &neuro);
        assert_eq!(node.memories.len(), 1);
        assert_eq!(node.memories[0].reinforcement_count, 2);

        let before_sleep_energy = node.energy;
        node.on_sleep_consolidation();
        assert!(node.energy > before_sleep_energy);
        assert_eq!(node.phase, AlivePhase::Active);
    }

    #[test]
    fn snapshot_preserves_creator_while_showing_active_user() {
        let node = AliveLoopNode::new();
        let mut soul = Soul::new(Some("Andrzej"));
        soul.set_active_user("Kacper", Some("Kacper"));
        let snap = node.snapshot(&soul);
        assert_eq!(snap.active_user, "Kacper");
        assert!(!snap.is_creator);
        assert_eq!(snap.creator, CREATOR_LABEL);
    }
}
