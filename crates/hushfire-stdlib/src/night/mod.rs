//! Night order: who wakes, in what order, and when they learn the results
//! ([engine sections 3 and 4](../../../../docs/design/engine.md#3-night-actions-and-resolution)).
//!
//! # How a night runs
//!
//! - When a phase that runs [`NightOrder`] starts, it builds tonight's [`Schedule`] from public
//!   facts only: the settings, the published role list and the night number. Every listed role
//!   gets its slot, whether anyone holds it or not. A drop-in role the table was told a seat
//!   holds counts as listed from the next night on
//!   ([ADR 0034](../../../../docs/adr/0034-drop-in-roles.md)).
//! - Each slot opens with a public `slot-opened` event, and every seat it wakes gets a private
//!   `woken` event for each turn it has. A step wakes the seats holding its role, and seats that
//!   believe they hold it (the setup's [`BELIEVES`](crate::setup::BELIEVES) fact), whose
//!   abilities for it malfunction. It also wakes seats holding a borrowed copy of its abilities
//!   (see below). With `pad` on (the default), seats with nothing to do are woken too, so every
//!   phone sees the same prompts. Their choices are echoed back like anyone's, and do nothing.
//! - A seat whose death is public sleeps, unless its step's role has an ability for this phase
//!   with the `dead-ok` flag. Then it wakes in that step, and only those abilities run for it
//!   ([ADR 0040](../../../../docs/adr/0040-shown-alive-and-hidden-deaths.md)). It isn't padded:
//!   everyone knows it's dead.
//! - Woken seats send `choose` commands. Each gets a private `choice-made` echo, and can change
//!   their mind until the slot closes. A seat's second and later turns in a slot carry a `turn`
//!   number, in their `woken` event, their `choose` and its echo.
//! - A slot closes only on a `close-slot` command from the Narrator or the authority's slot timer
//!   (the [`SLOT_TIMER`] policy), or when the module's own [`NIGHT_TIMER`] runs out, if the settings
//!   give slots one. Its steps then resolve, in priority order: each role's abilities
//!   for this phase run with the choice made. Truth changes take effect at once, so later steps see
//!   them. A role with no such ability does nothing by itself, and the Narrator can still tell its
//!   seats a result.
//! - What players learn waits for a **release point**: the end of its slot, or dawn
//!   ([ADR 0013](../../../../docs/adr/0013-release-points.md)). Results are released only in
//!   batches caused by `close-slot` or the timer, whose timing is public, never in a batch caused by a
//!   player's choice or the Narrator's decision. So how quickly someone acted, or whether a role
//!   is in play, can't be read from when anything arrives.
//! - Releasing a death raises the language's `death-told` event for the seat, as every module
//!   that tells the table of a death does. What abilities hearing it do is released at once, as
//!   part of the same release.
//! - After the last slot the module publishes `dawn`, which a phase plan uses as the night's exit.
//!
//! # Commands
//!
//! | Action       | From                                | Args                                         |
//! | ------------ | ----------------------------------- | -------------------------------------------- |
//! | `choose`     | a woken seat                        | a seat, a list of seats, or unit for nothing |
//! | `choose`     | a woken seat, for a later turn      | `{turn, target}`                             |
//! | `choose`     | the Narrator, for a seat            | `{seat, target}`, `target` as the seat's     |
//! | `tell`       | the Narrator                        | `{seat, about?, fact, value, release?}`      |
//! | `close-slot` | the Narrator or [`SLOT_TIMER`]      | the open slot's number                       |
//! | `change-night` | the Narrator                      | `{slot, order}`, as below                    |
//! | `set-pace`   | the Narrator                        | whether roles choose at the same time where they can, from the next night |
//! | `set-night`  | the Narrator                        | whether each night is prepared, and how its deaths are told |
//! | `prepare`    | the Narrator                        | an answer to a question still to come, while they prepare |
//! | `hold-deaths` | the Narrator                       | the slot's number: ends the night with its deaths untold |
//! | `decide`     | the Narrator                        | the answer to the question waiting           |
//! | `answer`     | the seat a turn asks                | its answer                                   |
//!
//! `change-night` puts the slots still to come in another order, or leaves some out, for tonight
//! ([ADR 0077](../../../../docs/adr/0077-changing-tonights-order.md)). `slot` is the open slot, and
//! `order` lists the numbers of those to keep, as they are now. Everyone is told, with
//! [`NIGHT_CHANGED`].
//!
//! Targets are checked only against public facts. Refusing a seat killed earlier tonight would
//! tell the chooser about the death before dawn. For the same reason, a choice the ability itself
//! doesn't allow isn't refused: nothing comes of it. An ability whose choices leave out the dead,
//! for example, gives no result for a seat killed earlier tonight, which hints at the death. Leave
//! that condition out unless it's intended.
//!
//! # Abilities
//!
//! - A step runs the role's abilities whose trigger is `act` with this phase or `any` as its
//!   window, or `phase` with this phase. At most one of them may ask its holder for a choice: of
//!   one seat or several, or of options such as roles. The woken seat's prompt shows what it's
//!   asked, with any options the ability offers, so draw those only from what the holder may
//!   know. Seats are offered from the public table, as before.
//! - An ability may also leave choices to the Narrator (see
//!   [`settings`](settings#the-narrators-choices)). When a closing slot reaches one, nothing in
//!   it resolves yet. The Narrator is asked, and their `decide` closes the slot. A seat that
//!   changes its choice meanwhile cancels the question, and the slot waits for another
//!   `close-slot`.
//! - An ability may also ask other seats, one choice at a time, such as for their consent
//!   ([ADR 0039](../../../../docs/adr/0039-night-turns-ask-other-seats.md)), but never a team.
//!   The slot waits as it does for the Narrator. Only the seat asked is told, with a private
//!   [`NIGHT_ASKED`], and its screen asks it. It answers with `answer`, or the Narrator answers
//!   for it with `decide`. Either way it gets a private [`NIGHT_ANSWERED`], and the slot closes
//!   again. Any other seat's `answer` is refused with `not-asked`. A changed choice withdraws the
//!   question, and only the seat asked is told, with [`NIGHT_ASK_WITHDRAWN`]. Seats are asked
//!   with or without a Narrator.
//! - Seats acting together run the ability once, by the first of them still able to.
//! - When nobody chooses, the step's `default` decides, not the ability's. With no choice, an
//!   ability that needs one doesn't run.
//! - What lasts until `dusk` ends when the night starts, and what lasts until `dawn` ends with it.
//!
//! # Borrowed abilities and first nights
//!
//! [ADR 0024](../../../../docs/adr/0024-borrowed-turns-and-first-nights.md) decided these. Each
//! is a step setting (see [`settings`]), with the usual table practice as its default.
//!
//! - **A borrowed copy** is one a seat holds on top of its role: granted, copied or taken. It
//!   wakes in the step of the role it belongs to, or with `borrowed: with-holder` as another turn
//!   in the holder's own role's step. A seat whose role has no step tonight still wakes where the
//!   copy belongs.
//! - **In a step taken together,** a borrower wakes alone and chooses for itself, and neither it
//!   nor the group learns of the other. With `borrowers: join` it joins the group.
//! - **An ability held twice,** whose copies each run, takes one choice and runs for each copy.
//!   With `doubles: each-choice` the seat has a turn for each.
//! - **A role gained mid-game** with `on-enter: night` owes its seat a first night: in that role's
//!   steps, what runs on the first night runs too, and a first-night step wakes it on a later
//!   night. Such a step keeps a slot on later nights only if the pack can make a seat its role
//!   mid-game, so the night's shape still comes from public facts and the pack. With
//!   `newcomers: skip` it doesn't. What's owed is cleared at dawn.
//! - **A copy granted mid-game** is owed a first night the same way, by default: it wakes in its
//!   role's first-night steps at the next slot that runs them. A `swap` owes one only with
//!   `on-enter: night`.

mod order;
mod parallel;
mod record;
pub mod schedule;
mod screen;
pub mod settings;

pub use crate::day::ALIVE;
pub use crate::setup::{ROLE, ROLE_LIST};
use hushfire_engine::id::{DeadlineId, Fact, ModuleId, Name};
use hushfire_engine::name;

pub use order::{NightOrder, change_night, set_night, set_pace, untold_death};
// The day's actions ask and answer as the night does.
pub(crate) use order::{ask_value, fits, offers_seats, option_id, option_value};
pub(crate) use order::{number, turns};
pub(crate) use record::{Question, choices_value, kind_name, question as question_value};
pub(crate) use record::{read_choices, read_question};
pub use schedule::{PublicFacts, Schedule, Slot};
pub(crate) use screen::{hints, options as option_choices, with_truth};
pub use settings::{
    Acts, Borrowed, Borrowers, Doubles, Fallback, KilledEarlier, NarratorChoices, Newcomers,
    NightSettings, Nights, Release, SettingsError, StepSpec, Style,
};

/// The night order module's identifier.
pub const MODULE: ModuleId = ModuleId(name!("night-order"));

/// The truth fact on the game where the module keeps its working record. Truth viewers only.
pub const RECORD: Fact = Fact(name!("night-order"));

/// The timer for an open slot, when the settings give slots one.
pub const NIGHT_TIMER: DeadlineId = DeadlineId(SLOT_TIMER);

/// The timer for the whole night, when the settings give it a least length.
pub const NIGHT_LEAST: DeadlineId = DeadlineId(name!("night-least"));

/// The policy the authority's slot timer acts as when it closes a slot.
pub const SLOT_TIMER: Name = name!("night-timer");

/// Public: a slot opened. Data: `{night, slot, slots, roles, planning}`.
pub const SLOT_OPENED: Name = name!("slot-opened");

/// Private to the seat woken: `{role, with}`, where `role` is unit for a padded wake and `with`
/// lists the group for a step taken together.
pub const WOKEN: Name = name!("woken");

/// Private to the chooser, or the group choosing together: `{by, target}`.
pub const CHOICE_MADE: Name = name!("choice-made");

/// Public: the night ended. Data: `{night}`. Phase plans use it as the night's exit.
pub const DAWN: Name = name!("dawn");

/// Public: the Narrator changed what's left of tonight. Data: `{skipped, next, slots}`, with the
/// roles left out, the roles still to come in their new order, and how many slots tonight has now.
pub const NIGHT_CHANGED: Name = name!("night-changed");

/// The `choose` action.
pub const CHOOSE: Name = name!("choose");

/// The `tell` action.
pub const TELL: Name = name!("tell");

/// Public: the Narrator changed whether roles choose at the same time, from the next night on.
/// Data: `{parallel}`.
pub const PACE_CHANGED: Name = name!("pace-changed");

/// The `set-pace` action.
pub const SET_PACE: Name = name!("set-pace");

/// What only the Narrator learns: they changed whether each night opens with a step to prepare it, or how its deaths are
/// told. Data: `{plans, deaths}`, as both are now.
pub const NIGHT_SET: Name = name!("night-set");

/// The `set-night` action.
pub const SET_NIGHT: Name = name!("set-night");

/// The `prepare` action: the Narrator's answer to a question that hasn't come up yet.
pub const PREPARE: Name = name!("prepare");

/// The `hold-deaths` action: the night ends, and its deaths are left for the Narrator to tell.
pub const HOLD_DEATHS: Name = name!("hold-deaths");

/// The `change-night` action.
pub const CHANGE_NIGHT: Name = name!("change-night");

/// The `close-slot` action.
pub const CLOSE_SLOT: Name = name!("close-slot");

/// The `decide` action: the Narrator's answer to what the open slot is waiting for, their own
/// question or a seat's.
pub const DECIDE: Name = name!("decide");

/// The `answer` action: a seat's answer to what an ability asks it at night (ADR 0039).
pub const ANSWER: Name = name!("answer");

/// Private to the seat asked: an ability asks it something, and the slot waits for its answer.
/// Data: `{by, seat, ability, ask}`, where `by` is unit for one of the game's own rules and
/// `ask` is as a `woken` event carries it.
pub const NIGHT_ASKED: Name = name!("night-asked");

/// Private to the seat asked: its answer, given by it or by the Narrator for it. Data:
/// `{seat, answer}`.
pub const NIGHT_ANSWERED: Name = name!("night-answered");

/// Private to the seat asked: the question is no longer asked, because the seat that chose
/// changed its choice. Data: `{seat}`.
pub const NIGHT_ASK_WITHDRAWN: Name = name!("night-ask-withdrawn");
