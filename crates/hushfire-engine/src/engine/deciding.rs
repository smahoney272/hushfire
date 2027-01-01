//! Changing who decides what abilities tell players
//! ([ADR 0085](../../../../docs/adr/0085-changing-who-decides.md)).

use crate::deciding::{Deciders, Decision};
use crate::event::Event;
use crate::input::Actor;
use crate::module::Refusal;
use crate::name;
use crate::timing::Layer;

use super::{Game, Rejection, Run};

impl Game {
    /// The game with the abilities whose answers can be someone's choice, and who decides each
    /// before anything changes.
    #[must_use]
    pub fn with_decisions(mut self, decisions: Vec<Decision>) -> Self {
        self.decisions = decisions;
        self
    }

    /// Who decides what each ability tells players now.
    pub(crate) fn decisions(&self, changed: &Deciders) -> Vec<Decision> {
        let decisions = self.decisions.iter().cloned();
        decisions
            .map(|decision| match changed.get(&decision.ability) {
                Some(by) => Decision {
                    by: *by,
                    from: Layer::Game,
                    ..decision
                },
                None => decision,
            })
            .collect()
    }
}

impl Run<'_> {
    /// Changes who decides from the next answer on. Only a Narrator can, because without one
    /// everyone was told how the game decides.
    pub(super) fn set_deciders(
        &mut self,
        by: &Actor,
        deciders: &Deciders,
    ) -> Result<(), Rejection> {
        if *by != Actor::Facilitator {
            return Err(Rejection::NotAllowed);
        }
        let now = self.game.decisions(&self.state.deciders);
        let mut changes = Vec::new();
        for (ability, decider) in deciders {
            let known = now.iter().find(|d| d.ability == *ability);
            match known.filter(|d| d.choices.contains(decider)) {
                None => return Err(Rejection::Refused(Refusal(name!("bad-decider")))),
                // Setting what's so already says nothing.
                Some(decision) if decision.by == *decider => {}
                Some(_) => changes.push(Event::DeciderSet {
                    ability: ability.clone(),
                    by: *decider,
                }),
            }
        }
        for change in changes {
            self.emit(change)?;
        }
        Ok(())
    }
}
