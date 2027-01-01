//! What's shown rather than true: channels, reveals and appearances kept in step with the truth.

use crate::event::Event;
use crate::id::{Fact, Name, SeatId};
use crate::language::ast::Lens;
use crate::language::eval::as_items;
use crate::language::run::{Flow, LangError, Run};
use crate::language::{events, store};
use crate::layers::{Chooser as LookChooser, Look, Subject};
use crate::name;
use crate::value::Value;
use crate::visibility::Visibility;

impl Run<'_> {
    /// The seats in a channel now: its declared members and any added, while it's open.
    pub(crate) fn channel_members(&self, channel: &Name) -> Flow<Vec<SeatId>> {
        let Some(decl) = self.rules.decls.channels.get(channel) else {
            return Err(LangError::UnknownChannel(channel.clone()).into());
        };
        let frame = self.game_frame();
        let mut members = self.seats(&frame, &decl.members)?;
        let rec = store::map(&self.state, Subject::Game, &store::CHANNELS)
            .get(channel)
            .cloned()
            .unwrap_or(Value::Unit);
        members.extend(
            as_items(store::field(&rec, &store::F_MEMBERS).clone())
                .iter()
                .filter_map(Value::as_seat),
        );
        members.sort();
        members.dedup();
        Ok(members)
    }

    /// Tells a channel's members that it opened or closed.
    pub(crate) fn announce_channel(&mut self, channel: &Name, open: bool) -> Flow {
        let members = self.channel_members(channel)?;
        let data = store::record([
            (name!("channel"), Value::Name(channel.clone())),
            (store::F_OPEN, Value::Bool(open)),
        ]);
        self.raise(
            events::CHANNEL_CHANGED,
            data,
            Visibility::Seats(members.into_iter().collect()),
        )
    }

    /// Re-reads every standing view and tells viewers what changed.
    pub(crate) fn refresh_reveals(&mut self) -> Flow {
        let mut list = store::list(&self.state, Subject::Game, &store::REVEALS);
        let mut changed = false;
        let mut tells = Vec::new();
        for rec in &mut list {
            let viewers: Vec<SeatId> = as_items(store::field(rec, &store::F_VIEWERS).clone())
                .iter()
                .filter_map(Value::as_seat)
                .collect();
            let subjects: Vec<SeatId> = as_items(store::field(rec, &store::F_SUBJECTS).clone())
                .iter()
                .filter_map(Value::as_seat)
                .collect();
            let facets: Vec<Name> = as_items(store::field(rec, &store::F_FACETS).clone())
                .iter()
                .filter_map(|v| v.as_name().cloned())
                .collect();
            let lens = match store::field(rec, &store::F_LENS)
                .as_name()
                .map(Name::as_str)
            {
                Some("true") => Lens::True,
                Some("believed") => Lens::Believed,
                _ => Lens::Seen,
            };
            let mut shown = as_items(store::field(rec, &store::F_SHOWN).clone());
            let mut frame = self.game_frame();
            frame.me = store::field(rec, &store::F_SOURCE).as_seat();
            for &subject in &subjects {
                for facet in &facets {
                    let value = self.attr(&frame, &Value::Seat(subject), facet, lens)?;
                    let entry = Value::List(vec![
                        Value::Seat(subject),
                        Value::Name(facet.clone()),
                        value.clone(),
                    ]);
                    let prefix = |e: &Value| {
                        e.as_list().is_some_and(|l| {
                            l.first() == Some(&Value::Seat(subject))
                                && l.get(1) == Some(&Value::Name(facet.clone()))
                        })
                    };
                    if shown.contains(&entry) {
                        continue;
                    }
                    shown.retain(|e| !prefix(e));
                    shown.push(entry);
                    changed = true;
                    let true_value = self.true_facet(&frame, subject, facet)?;
                    for &viewer in &viewers {
                        tells.push(Event::Told {
                            seat: viewer,
                            about: Subject::Seat(subject),
                            fact: Fact(facet.clone()),
                            look: Look {
                                truth: true_value.clone(),
                                shown: value.clone(),
                                chosen_by: if true_value == value {
                                    LookChooser::Truth
                                } else {
                                    LookChooser::Appearance
                                },
                            },
                        });
                    }
                }
            }
            if let Value::Map(m) = rec {
                m.insert(store::F_SHOWN, Value::List(shown));
            }
        }
        if changed {
            self.write(Subject::Game, &store::REVEALS, Value::List(list))?;
            for t in tells {
                self.commit(t)?;
            }
        }
        Ok(())
    }

    /// Keeps the appearance layer in step with presentations to every check, so modules that
    /// look at a seat see them too.
    pub(crate) fn sync_appearance(&mut self, seat: SeatId, facet: &Name) -> Flow {
        let shown = self.presented(seat, facet, |to| to == &Value::Name(store::CHECKS));
        let current = self
            .state
            .appearance
            .seats
            .get(&seat)
            .and_then(|m| m.get(&Fact(facet.clone())))
            .cloned();
        if shown != current {
            self.commit(Event::AppearanceSet {
                seat,
                fact: Fact(facet.clone()),
                appears_as: shown,
            })?;
        }
        Ok(())
    }

    pub(crate) fn sync_appearance_all(&mut self, seat: SeatId) -> Flow {
        let mut facets: Vec<Name> = self
            .state
            .appearance
            .seats
            .get(&seat)
            .map_or_default(|m| m.keys().map(|k| k.0.clone()).collect());
        facets.extend(
            store::list(&self.state, Subject::Seat(seat), &store::PRESENTED)
                .iter()
                .filter_map(|p| store::field(p, &store::F_FACET).as_name().cloned()),
        );
        facets.sort();
        facets.dedup();
        for facet in facets {
            self.sync_appearance(seat, &facet)?;
        }
        Ok(())
    }
}
