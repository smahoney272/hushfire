//! What a turn asks each player, and what the Narrator can close.

use hushfire_engine::id::{Name, SeatId};
use hushfire_engine::name;
use hushfire_engine::projection::{PublicView, SeatView};
use hushfire_engine::screen::prompt::{Answer, Args, Choice, Offer, Prompt, PromptKind, Reply};
use hushfire_engine::screen::text::Text;
use hushfire_engine::value::Value;

use super::turn::{Stage, Turn};
use super::{
    ACTION, AIM, ANSWER, BACK, BLOCK, BLUFF_TIMER, BY, BluffSettings, CHALLENGE, CHOOSE, CLAIM,
    CLOSE, COUNT, LET_PASS, SEAT, maybe, open_actions, others,
};
use crate::missions::or_everyone;

/// What a player is asked now, if anything.
pub(super) fn offers(turn: &Turn, settings: &BluffSettings, view: &SeatView) -> Option<Offer> {
    let playing = or_everyone(view.alive(), &view.seats);
    let seat = view.seat;
    let is_asked = match turn.stage {
        Stage::Choosing(_) => seat == turn.by,
        _ => turn.asked.contains(&seat),
    };
    if !is_asked || !playing.contains(&seat) {
        return None;
    }
    let id = format!("{}-{}", view.phases_entered(), stage_id(turn));
    let mut offer = match &turn.stage {
        Stage::Choosing(None) => choose(&id, settings, &playing, turn),
        Stage::Choosing(Some(action)) => aim(&id, action, others(&playing, seat)),
        Stage::Challenge => challenge(&id, turn, seat)?,
        Stage::Block => block(&id, turn, settings, seat)?,
    };
    offer.prompt.deadline = settings.seconds.map(|_| BLUFF_TIMER);
    Some(offer)
}

/// The Narrator's way to go on without whoever hasn't answered.
pub(super) fn close(turn: &Turn, view: &PublicView) -> Offer {
    let key = match turn.stage {
        Stage::Choosing(_) => "turn-close",
        Stage::Challenge => "challenge-close",
        Stage::Block => "block-close",
    };
    let id = format!("{key}-{}-{}", view.phases_entered(), stage_id(turn));
    let kind = PromptKind::Acknowledge;
    Offer {
        prompt: Prompt::offered(id, name!("bluff-close"), kind, Text::new(key)),
        reply: Reply::new(CLOSE, Args::Fixed(Value::Unit)),
    }
}

/// Tells one question in a turn from the next, from what everyone can see.
fn stage_id(turn: &Turn) -> &'static str {
    match (&turn.stage, &turn.block) {
        (Stage::Choosing(_), _) => "turn",
        (Stage::Block, _) => "blocks",
        (Stage::Challenge, None) => "claim",
        (Stage::Challenge, Some(_)) => "block",
    }
}

fn named(name: &Name) -> Value {
    Value::Name(name.clone())
}

fn one_of(choices: Vec<Choice>) -> PromptKind {
    PromptKind::ChooseOptions {
        choices,
        least: 1,
        most: 1,
    }
}

/// A command with the answer, which the Narrator can give for the player.
fn reply(action: Name) -> Reply {
    Reply::new(action, Args::Answer).for_seat(SEAT, Some(ANSWER))
}

fn choose(id: &str, settings: &BluffSettings, playing: &[SeatId], turn: &Turn) -> Offer {
    let coins = turn.coins_of(turn.by);
    let open = open_actions(settings, playing, turn.by, coins);
    let choices = open.into_iter().map(|action| {
        let key = match (action.costs > 0, action.claims.is_some()) {
            (true, true) => "take-action-costing-claiming",
            (true, false) => "take-action-costing",
            (false, true) => "take-action-claiming",
            (false, false) => "take-action",
        };
        Choice {
            id: action.name.clone(),
            wording: Text::new(key)
                .with(ACTION, &named(&action.name))
                .with(CLAIM, &maybe(action.claims.as_ref().map(named)))
                .with(COUNT, &Value::Int(action.costs.into())),
        }
    });
    let kind = one_of(choices.collect());
    let wording = Text::new("choose-action");
    Offer {
        prompt: Prompt::asked(
            format!("action-{id}"),
            name!("choose-action"),
            kind,
            wording,
        ),
        reply: reply(CHOOSE),
    }
}

fn aim(id: &str, action: &Name, at: Vec<SeatId>) -> Offer {
    let kind = PromptKind::one_seat(at);
    let wording = Text::new("aim-action").with(ACTION, &named(action));
    let mut prompt = Prompt::asked(format!("aim-{id}"), name!("aim-action"), kind, wording);
    prompt.pass = Some(Text::new("aim-action-back"));
    Offer {
        prompt,
        reply: reply(AIM).passing(BACK, Value::Unit),
    }
}

fn challenge(id: &str, turn: &Turn, seat: SeatId) -> Option<Offer> {
    let (by, claim) = turn.claimed()?;
    let key = if turn.block.is_some() {
        "challenge-block"
    } else {
        "challenge-claim"
    };
    let wording = Text::new(key)
        .with(BY, &Value::Seat(by))
        .with(CLAIM, &named(&claim))
        .with(ACTION, &named(&turn.taken.as_ref()?.action));
    let mut prompt = Prompt::asked(
        format!("challenge-{id}"),
        name!("challenge-claim"),
        PromptKind::YesNo,
        wording,
    );
    prompt.can_change = true;
    prompt.current = turn.passes.contains(&seat).then_some(Answer::YesNo(false));
    Some(Offer {
        prompt,
        reply: reply(CHALLENGE),
    })
}

fn block(id: &str, turn: &Turn, settings: &BluffSettings, seat: SeatId) -> Option<Offer> {
    let taken = turn.taken.as_ref()?;
    let action = settings.action(&taken.action)?;
    let choices = action.blocked_by.iter().map(|claim| Choice {
        id: claim.clone(),
        wording: Text::new("block-claiming").with(CLAIM, &named(claim)),
    });
    let key = if taken.target == Some(seat) {
        "block-action-at-you"
    } else {
        "block-action"
    };
    let wording = Text::new(key)
        .with(BY, &Value::Seat(turn.by))
        .with(ACTION, &named(&action.name));
    let kind = one_of(choices.collect());
    let mut prompt = Prompt::asked(format!("block-{id}"), name!("block-action"), kind, wording);
    prompt.pass = Some(Text::new("block-action-pass"));
    prompt.can_change = true;
    prompt.current = turn.passes.contains(&seat).then_some(Answer::Pass);
    Some(Offer {
        prompt,
        reply: reply(BLOCK).passing(LET_PASS, Value::Unit),
    })
}
