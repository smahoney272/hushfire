# English wording for the engine and the standard library, for any game.
# A pack can word any of these itself. Keys that end in a pack's own name, such as
# `night-choice-seer` or `phase-began-night`, are tried first and fall back to the general one.
# Seats arrive as the player's name. Yes-or-no details arrive as `yes` or `no`. A name arrives
# as the pack words it under the detail's own name, such as `phase-night` for `$phase`, or else
# as a role, a category or a team.

## Text channels

channel-square = Everyone
channel-dead = The dead
channel-narrator = You and the Narrator
channel-side-rooms = Side rooms
channel-whispers = Whispers

## The story log: phases and facts

phase-began = A new phase begins.
phase-resumed = The game picks up where it left off.
game-ended = The game is over.
game-revealed = Everyone can now see how it really went.
announced-alive = { $alive ->
    [no] { $seat } is dead.
   *[yes] { $seat } is alive.
}
announced-role = { $seat } was the { $role }.
announced-team = { $seat } was on this side: { $team }.
announced-role-list = The roles for this game are set.
announced-drop-in-role = { $seat } has joined as the { $drop-in-role }.
announced-fact = Everyone learned something new.
announced-state-silenced = { $state-silenced ->
    [yes] { $seat } is silenced.
   *[no] { $seat } is no longer silenced.
}
announced-state-voteless = { $state-voteless ->
    [yes] { $seat } can't vote or nominate for now.
   *[no] { $seat } can vote and nominate again.
}

## What a player can't do for now

state-silenced = Silenced
    .help = Can't write in the game's channels, apart from their own line to the Narrator.
state-voteless = Can't vote
    .help = Can't vote or nominate anyone.
seat-joined = { $seat } joined the game, sitting after { $after }.
seat-joined-first = { $seat } joined the game.
seat-left = { $seat } left the game.
seat-moved = { $seat } moved, and now sits after { $after }.
seat-moved-first = { $seat } moved.
told-own-role = You are the { $role }.
told-own-team = Your side: { $team }.
told-own-card = Your cards: { $card }
told-own-fact = You learned something about yourself.
told-role = You learned that { $seat } is the { $role }.
told-team = You learned which side { $seat } is on: { $team }.
told-category = You learned what kind of role { $seat } holds: { $category }.
told-bluffs = Roles not in play, which you could claim: { $bluffs }.
told-fact = You learned something new.

## At a real table: what the Narrator gives a player who was told something
## The facts arrive as for `told-`. `$value` is a name as the pack spells it, such as
## `werewolves`, so a pack can choose a gesture for each, such as a nod for one side.

gesture-own-role = Show them their card: { $role }.
gesture-own-fact = Show them the card.
gesture-role = Point to { $seat }, then show the card: { $role }.
gesture-team = Point to { $seat }, then show their side: { $team }.
gesture-category = Point to { $seat }, then show what kind of role they hold: { $category }.
gesture-bluffs = Show them the cards for roles not in play: { $bluffs }.
gesture-fact = Show them the card.

## The story log: only the Narrator sees these

edited-alive = { $alive ->
    [no] You marked { $seat } as dead.
   *[yes] You marked { $seat } as alive.
}
edited-role = You changed { $seat }'s role to { $role }.
edited-team = You changed { $seat }'s side: { $team }.
edited-fact = You changed a fact by hand.
edited-appearance-fact = You changed how a player appears to abilities.
edited-because = You wrote why: { $why }
rewound = You went back and corrected the game.
chain-stopped = A chain of effects ran too long and was stopped. Decide what happens next.
script-failed = A script this game uses went wrong at line { $line } of { $script }, so its ability used the answer kept for that. Decide whether to change anything.

## Starting and moving on

start-game = Start the game
reveal-game = Show everyone how it went
advance-phase = Move on

## Setup

deal-drawn = The roles were dealt.
roles-revealed = Everyone has been given their role.
role-seen = You confirmed your role.
all-seen = Everyone has seen their role.
setup-failed = This game can't be dealt.
setup-failed-no-count-for-players = This setup doesn't work with this many players.
setup-failed-no-composition-fits = No mix of roles fits this setup's rules.
setup-failed-seat-rules-unmet = No seating fits this setup's rules.
see-role = Read your role, then tap to confirm.
assign-role = Choose { $seat }'s role
swap-roles = Swap two players' roles
deal-roles = Deal at random
cannot-deal-around = The roles you've chosen don't fit together, so the rest can't be dealt at random.
reveal-roles = Show everyone their role
pick-adjustment = Choose how { $role } changes the counts
adjust-option = Option { $option }
adjustment-picked = You chose how { $role } changes the counts.
pick-belief = Choose who { $seat } will think they are
pick-bluffs = { $count ->
    [one] Choose a role not in play to show as a bluff
   *[other] Choose { $count } roles not in play to show as bluffs
}
place-mark = Choose who gets the { $role }'s mark
problem-unassigned = { $seat } has no role yet.
problem-unknown-role = A role in play isn't in this setup.
problem-no-count-row = This setup doesn't say how many of each role to use with this many players.
problem-count-mismatch = This setup's counts want { $want } here, and the deal has { $got }.
problem-too-many-copies = Too many players have this role: { $role }.
problem-required-missing = This role has to be in play: { $role }.
problem-excluded-together = These roles can't be in play together: { $role } and { $with }.
unwished-role = { $seat } would rather not have the role they've been dealt: { $role }.
problem-clashing = These roles can be in play together, but they don't work well: { $role } and { $with }.
problem-needs-missing = This role needs another that isn't in play: { $role }.
problem-seat-rule-broken = The seating breaks one of this setup's rules.
problem-adjustment-unpicked = Choose how this role changes the counts: { $role }.

## Night

night-planning = The Narrator prepares the night.
slot-opened = Someone may be waking: { $role }.
night-reordered = The Narrator changed tonight's order. Still to come: { $next }.
pace-together = From the next night, roles that can't affect each other choose at the same time.
pace-in-turn = From the next night, roles choose one after another.
night-skips = The Narrator skips part of tonight: { $skipped }. Still to come: { $next }.
night-skips-rest = The Narrator skips the rest of tonight: { $skipped }.
woken = You wake as the { $role }.
woken-together = You wake with your group: { $with }.
choice-made = { $by } chose { $target }.
choice-passed = { $by } chose nobody.
dawn = The night ends.
night-choice = { $n ->
    [1] Choose a player
   *[other] Choose { $n } players
}
night-options = { $n ->
    [1] Choose one
   *[other] Choose { $n }
}
night-option = { $value }
night-decoy = Nothing for you to do. Choose anyone, so every phone looks the same.
night-pass = Nobody
begin-waking = Begin the night
close-slot = Send them back to sleep
end-night = End the night
end-night-deaths = End the night, and tell everyone who died: { $seats }
hold-deaths = End the night, and tell them yourself later
night-set-prepared-told = The Narrator prepares each night from the next one. Deaths are told at dawn.
night-set-prepared-checked = The Narrator prepares each night from the next one, and looks over its deaths before they're told.
night-set-prepared-by-hand = The Narrator prepares each night from the next one, and tells of its deaths themself.
night-set-unprepared-told = Nights start at once, and deaths are told at dawn.
night-set-unprepared-checked = Nights start at once, and the Narrator looks over their deaths before they're told.
night-set-unprepared-by-hand = Nights start at once, and the Narrator tells of their deaths themself.
end-night-now = Everything's done, and the night ends when its time is up. End it now
night-decide = Decide for { $holder }: { $ability }
night-decide-false-info = Choose the false answer { $holder } gets: { $ability }. The true answer is { $truth }.
# Hints beside a question about what a player is told: what they and the table have heard already.
hint-table-told = The table has already been told: { $value }. A different answer goes against that.
hint-seat-told = { $seat } was last told: { $value }. A different answer may give something away.
night-decide-info = Choose the answer { $holder } gets, true or false: { $ability }. The true answer is { $truth }.
night-decide-might = Decide whether it happens for { $holder }: { $ability }
night-decide-judge = { $ability } for { $holder }: your note of what you did
night-decide-game = Decide for the game's own rule: { $ability }
night-decide-nothing = Nothing
night-answer = { $by } asks you: { $ability }
night-answer-for = Answer for { $seat }, whom { $holder } asks: { $ability }

## Day and deadlines

day-started = Day { $day } begins.
deadline-paused = The timer is paused.
deadline-resumed = The timer is running again.
deadline-ran-out = Time is up. The Narrator says when the game goes on.
# Ready to vote, which ends a phase early.
ready-say = I'm ready to vote
ready-take-back = I'm not ready after all
enough-ready = Enough players are ready.
ready-now = { $ready } of { $needed } ready to vote
ready-who = Ready so far: { $seats }
timing-set = { $phase } now has a time limit: { $seconds ->
    [1] 1 second
   *[other] { $seconds } seconds
}.
timing-waits = { $phase } now has a time limit: { $seconds ->
    [1] 1 second
   *[other] { $seconds } seconds
}. The Narrator says when it goes on.
extra-time = From the next timer on, you have { $percent }% longer to answer. The timers are longer for everyone, and nobody else is told why.
extra-time-off = You don't have extra time to answer any more.
timing-off = { $phase } has no time limit now.
decider-narrator = From now on, the Narrator picks the answer for { $ability } whenever there's more than one.
decider-random = From now on, the answer for { $ability } is any allowed one, at random.
decider-true-when-allowed = From now on, the answer for { $ability } is the true one wherever that's allowed.
decider-most-misleading = From now on, the answer for { $ability } is the one furthest from the truth.
game-paused-asked = The game is paused.
game-paused-table-asked = The game is paused, because most players asked.
game-paused-everyone-away = The game is paused, because everyone lost connection.
game-paused-narrator-away = The game is paused, because the Narrator lost connection.
game-resumed = The game carries on.
deadline-extended = The timer has { $seconds } more seconds.
deadline-choice-countdown = Countdown to point
deadline-night-timer = Time to choose
deadline-night-least = The night lasts at least
deadline-vote-timer = Time to vote
deadline-last-shot-timer = Time for a last shot
deadline-reading-timer = Time to read your role
deadline-leader-timer = Time to pick who leads
deadline-proposal-timer = Time to choose a team and vote on it
deadline-contribution-timer = Time to help or harm
deadline-bluff-timer = Time to act or answer
deadline-poll-timer = Time to answer
deadline-trial-timer = Time to speak or judge
deadline-cards-timer = Time to pick cards
pause-deadline = Pause the timer
resume-deadline = Resume the timer
extend-deadline = Add a minute
restart-deadline = Restart the timer

## Voting

vote-opened = Voting begins.
runoff-opened = It's a tie, so there's a second vote between { $seats }.
vote-tied = It's a tie between { $seats }.
vote-opened-on = The vote is on { $nominee }.
vote-opened-by = { $by } nominated { $nominee }.
ballot-cast = { $seat } voted { $vote }.
ballot-cast-for = { $seat } voted for { $vote }.
voted = { $seat } voted.
ballot-recorded = You voted { $vote }.
ballot-recorded-for = You voted for { $vote }.
vote-yes = yes
vote-no = no
vote-skip = to skip
vote-closed = Voting is over.
vote-closed-on = { $passed ->
    [yes] The vote on { $nominee } passed, { $yes } to { $no }.
   *[no] The vote on { $nominee } failed, { $yes } to { $no }.
}
leading = Most votes so far, with { $votes }: { $seats }.
executed = { $seat } was voted out.
no-execution = Nobody was voted out.
chosen = { $seat } was chosen.
none-chosen = Nobody was chosen.
exile-called = { $nominee } is called for exile.
exile-called-by = { $by } calls for { $nominee }'s exile.
support-given = { $support ->
    [yes] { $seat } supports it.
   *[no] { $seat } doesn't support it.
}
exile-closed = { $passed ->
    [yes] The call to exile { $nominee } passed, with { $support } supporting and { $needed } needed.
   *[no] The call to exile { $nominee } failed, with { $support } supporting and { $needed } needed.
}
exiled = { $seat } was exiled.
ballots-today = { $ballots ->
    [open] Today, everyone sees how each player votes.
    [hidden-until-close] Today, how each player voted is shown only when each vote closes.
   *[secret] Today's votes are secret: only the totals are told.
}
vote-on-nominee = Vote { $nominee } out?
vote-for-someone = Who should be voted out?
vote-again = It's a tie. Vote again: who should be voted out?
choose-again = It's a tie. Vote again: who should be chosen?
choose-nominee = Choose { $nominee }?
choose-someone = Who should be chosen?
vote-required = You must vote in this one.
vote-must = You must vote for { $nominee }.
vote-spent = You have no votes left. Cast a ballot that won't count.
vote-for-nobody = Nobody
vote-abstain = Abstain
nominate-someone = Nominate a player
nominate-in-private = Nominate a player in private
nomination-sent = { $by } nominated { $nominee } in private.
end-nominations = End nominations and vote on them
nominations-allowed = { $nominations ->
    [0] You can't nominate today.
    [one] You may nominate once today.
   *[other] You may nominate { $nominations } times today.
}
close-vote = Close the vote
break-tie = It's a tie. Who's voted out?
break-tie-choosing = It's a tie. Who's chosen?
end-voting = End voting for today
execute-someone = Put a player out without a vote
choose-without-a-vote = Choose a player without a vote
call-exile = Call for a player's exile
support-exile = Do you support exiling { $nominee }?
close-exile = Close the call for exile
votes-left = { $votes ->
    [one] 1 vote left
   *[other] { $votes } votes left
}

votes-left-told = { $votes ->
    [0] { $seat } has no votes left.
    [one] { $seat } has 1 vote left.
   *[other] { $seat } has { $votes } votes left.
}
own-votes-left = { $votes ->
    [0] You have no votes left.
    [one] You have 1 vote left.
   *[other] You have { $votes } votes left.
}

## Actions by day

day-action = { $by } used { $ability } on { $choice }.
day-action-secret = { $by } used { $ability } on { $choice }.
day-action-alone = { $by } used { $ability }.
day-asked = { $by } asks { $seat }: { $ability }.
day-answered = { $seat } answered { $by }: { $answer }.
day-answered-secret = { $seat } answered { $by }: { $answer }.
day-death = Killed by day: { $seats }.
day-use = Use { $ability }
day-claim = Claim to be the { $claim }: { $ability }
day-answer = { $by } asks you: { $ability }
day-pass = Nobody
day-decide = Decide for { $by }: { $ability }
day-decide-false-info = Choose the false answer { $by } gets: { $ability }. The true answer is { $truth }.
day-decide-info = Choose the answer { $by } gets, true or false: { $ability }. The true answer is { $truth }.
day-decide-judge = { $ability } for { $by }: your note of what you did
# Said a judged ability is done, without writing a note.
judge-done = Done, without a note
# The Narrator's own note on a judged ability, which only they see.
judge-noted = Your note on { $ability } for { $holder }: { $words }
judge-noted-game = Your note on the game's rule { $ability }: { $words }

## Last shot

last-shot-ready = { $seat } may take a last shot.
last-shot = { $by } took { $target } with them.
take-last-shot = Choose one player to take with you
pass-last-shot = Hold your fire

## The Narrator's notes

note = Write a note
# `$words` are the Narrator's own, kept outside the log.
noted = Note: { $words }
note-about = Write a note about { $player }
noted-about = Note about { $about }: { $words }
# Written words are kept for 30 days. This stands in for them afterwards.
text-gone = (no longer kept)

## Secret choices: seats choose at once, in secret, and the choices are revealed together

choice-kind = Start a secret choice: what kind?
choice-kind-live-or-die = Live or die
choice-kind-poll = A secret poll
choice-kind-duel = A game of hands, between two
choice-kind-point = Everyone points
choice-kind-countdown = Everyone points before a countdown runs out
choice-who-live-or-die = Who chooses to live or die?
choice-who-poll = Who is asked to join?
choice-who-duel = Which two play?
choice-who-point = Who points?
choice-who-countdown = Who points on the countdown?
choice-close = Close the choice and reveal it
choice-more-time = Give everyone { $seconds } more seconds
choice-waiting = Still to choose: { $seats }
# A choice an ability leaves to the Narrator after a round's result, with a random one filled in.
choice-decide = Decide for { $ability }: a random choice is filled in, which you can change
# What each seat asked is asked, on its own screen.
choice-live-or-die = Do you choose to live or to die?
choice-poll = Will you join?
choice-duel = Play a hand
choice-point = Point at someone
choice-countdown = Point at someone before the countdown runs out
choice-live = Live
choice-die = Die
choice-stone = Stone
choice-blade = Blade
choice-net = Net
choice-yes = Yes, join
choice-no = No, stay out
choice-asked-live-or-die = { $seats } must each choose, in secret, to live or to die.
choice-asked-duel = { $seats } play a game of hands.
choice-asked-point = { $seats } will each point at someone.
choice-asked-countdown = The countdown has started: { $seats } will each point at someone before it runs out.
poll-asked = { $seats } are asked, in secret, whether to join.
chose = { $seat } chose: { $choice }
choice-closed = The secret choice is closed.
poll-closed = The secret poll is closed.
live-or-die-result =
    { $all-live ->
        [yes] Everyone chose to live.
       *[no] Not everyone chose to live.
    }
poll-result =
    { $all-joined ->
        [yes] Everyone joined.
       *[no] Not everyone joined.
    }
duel-result = The hands: { $hands }. { $winner } wins.
duel-drawn = The hands: { $hands }. It's a draw.
pointing-result = Who pointed where: { $points }. { $most } was pointed at most.
pointing-tied = Who pointed where: { $points }. Nobody was pointed at most.

## Team missions: who leads, proposing a team, helping or harming in secret, and tracks

leads = Leads
leader-choosing = { $by } picks who leads next.
leader-chosen = { $leader } leads.
choose-leader = Pick who leads next
proposed-for-team = Proposed for the team
on-the-team = On the team
proposal-opened = { $size ->
    [one] { $leader } proposes a team of 1.
   *[other] { $leader } proposes a team of { $size }.
}
propose-team = { $size ->
    [one] Pick 1 player for the team
   *[other] Pick { $size } players for the team
}
team-proposed = { $leader } proposed this team: { $team }.
vote-on-team = { $leader } proposes { $team }. Do you approve this team?
team-vote = You voted { $vote } on the team.
team-vote-close = Count the votes on the team now
team-vote-closed = The vote on the team: { $yes } yes, { $no } no. For: { $for }. Against: { $against }.
team-vote-closed-none-for = The vote on the team: { $yes } yes, { $no } no. Nobody voted for it.
team-vote-closed-none-against = The vote on the team: { $yes } yes, { $no } no. Nobody voted against it.
team-vote-closed-secret = The vote on the team: { $yes } yes, { $no } no.
team-approved = The team is approved: { $team }.
team-rejected = { $rejections ->
    [one] The team was turned down.
   *[other] The team was turned down. That's { $rejections } in a row.
}
team-rejected-limited = The team was turned down. That's { $rejections } in a row, and the limit is { $limit }.
proposals-failed = { $rejections } teams were turned down in a row, so there's no team this time.
contributions-asked = { $needed ->
    [one] { $seats } each help or harm, in secret. It fails if anyone harms it.
   *[other] { $seats } each help or harm, in secret. It fails if { $needed } or more harm it.
}
contribution = In secret: do you help, or harm?
contribution-help = Help
contribution-harm = Harm
contributed = { $seat } chose: { $contribution }
contribution-close = Count what the team did now
contributions-counted = Harmed by: { $harmed-by }.
contributions-counted-none = Nobody harmed it.
harmed-in-secret = Chose to harm.
went-back = The game was taken back a way and put right.
chain-was-stopped = A chain of effects ran too long and was stopped.
changed-alive = { $alive ->
    [yes] { $seat } was brought back to life by hand.
   *[no] { $seat } was marked dead by hand.
}
changed-role = { $seat }'s role was changed to { $role } by hand.
changed-team = { $seat }'s side was changed by hand: { $team }.
changed-fact = Something was changed by hand.
drawn-again = { $times ->
    [one] The roles were drawn once more, as the first draw broke the setup's rules.
   *[other] The roles were drawn { $times } more times, as earlier draws broke the setup's rules.
}
contributions-passed = It passed. Helped: { $helps }. Harmed: { $harms }.
contributions-passed-untold = It passed.
contributions-failed = It failed. Helped: { $helps }. Harmed: { $harms }.
contributions-failed-untold = It failed.
track-now = { $track }: { $at } of { $end }
track-now-endless = { $track }: { $at }
track-moved = { $track } stands at { $at } of { $end }.
track-moved-endless = { $track } stands at { $at }.

## The Narrator's records: claims, madness, statements and a secret word

# Passing on the question about a seat the Narrator picked.
record-cancel = Never mind
claim-who = Record a claim: who made it?
claim-role = What did { $seat } claim to be?
claimed = { $seat } claimed to be the { $role }.
mad-who = Add to the madness ledger: who?
# `$seat` must keep up the Narrator's own words, such as "is the Seer".
mad-about = What must { $seat } keep up?
madness-end = Take them out of the ledger
madness-noted = { $seat } must keep up: { $about }
madness-ended = { $seat } is out of the madness ledger.
madness-verdict = Did { $seat } break madness today? ({ $about })
madness-judged =
    { $broke ->
        [yes] { $seat } broke madness.
       *[no] { $seat } kept up madness.
    }
statement-who = Judge a statement: whose?
statement-true = Was { $seat }'s statement true?
statement-judged =
    { $true ->
        [yes] { $seat }'s statement was true.
       *[no] { $seat }'s statement was false.
    }
secret-word = The secret word or phrase
secret-word-set = The secret word is now: { $words }
secret-word-said =
    { $count ->
        [0] Who said "{ $words }"?
        [one] Who said "{ $words }"? Said once today.
       *[other] Who said "{ $words }"? Said { $count } times today.
    }
secret-word-spoken =
    { $count ->
        [one] { $seat } said the secret word, the first time today.
       *[other] { $seat } said the secret word, { $count } times today.
    }
# What the Narrator has recorded about a seat, beside its truth.
record-claimed = Claimed: { $claimed }
record-mad-about = Must keep up: { $about }
record-madness-verdict =
    { $broke ->
        [yes] Broke madness on day { $day }.
       *[no] Kept up madness on day { $day }.
    }
record-statement-verdict =
    { $true ->
        [yes] Said something true on day { $day }.
       *[no] Said something false on day { $day }.
    }

## Two Narrators, one who lies: each seat asks one of them, in front of everyone

narrator-1 = Narrator 1
narrator-2 = Narrator 2
# The same two, as a detail of a sentence.
narrator-narrator-1 = Narrator 1
narrator-narrator-2 = Narrator 2
asks-narrator-1 = Narrator 1
asks-narrator-2 = Narrator 2
truthful-narrator-1 = Narrator 1
truthful-narrator-2 = Narrator 2
ask-narrator = Which Narrator do you ask?
# A seat's label on the table. `$truthful` is whether the table believes that Narrator tells the truth.
asks-narrator =
    { $truthful ->
        [yes] Asks { $narrator }, who tells the truth
       *[no] Asks { $narrator }, who lies
    }
narrators-ready = Two Narrators: { $truthful } tells the truth, and the other lies.
asked-narrator = { $seat } now asks { $narrator }.
announced-asks = { $seat } asks { $asks }.
announced-truthful = { $truthful } tells the truth now.
narrators-swapped = The Narrators swapped: { $truthful } tells the truth now.
# Only the Narrator sees this: the table still believes the truth-teller is the other one.
narrators-swapped-secretly = You swapped the Narrators in secret: { $truthful } tells the truth now.
# The Narrator's offer, once a game. `$truthful` is the one who tells the truth before the swap.
swap-narrators = Swap the Narrators ({ $truthful } tells the truth now)

## Cards: decks, hands and picking cards. A pack words each card as `card-<name>`, and any zone of its own as `zone-<name>`.

card-none = none
zone-deck = the deck
zone-discard = the discard pile
cards-in-hand = { $count ->
    [one] 1 card
   *[other] { $count } cards
}
deck-filled = Shuffled { $count } cards. They're in this pile: { $zone }.
deck-refilled = This pile ran short, so { $count } used cards were shuffled in: { $zone }.
cards-dealt = { $count ->
    [one] 1 card was dealt. To: { $seats }.
   *[other] { $count } cards were dealt. To: { $seats }.
}
cards-asked = Picking cards: { $seats }.
pick-card = { $card }
pick-cards = { $count ->
    [one] Pick a card to put here, unseen: { $zone }
   *[other] Pick { $count } cards to put here, unseen: { $zone }
}
pick-cards-shown = { $count ->
    [one] Pick a card to put here, for everyone to see: { $zone }
   *[other] Pick { $count } cards to put here, for everyone to see: { $zone }
}
card-played = { $seat } put down { $card }. It's here now: { $zone }.
cards-put = { $count ->
    [one] { $seat } put down a card, unseen. It's here now: { $zone }.
   *[other] { $seat } put down { $count } cards, unseen. They're here now: { $zone }.
}
# An ability moved cards face down. Only whoever had them, or has them now, is told.
card-moved = Cards went to or from your hand.
hand-given = { $seat } gave their cards to { $to }.
cards-close = Pick the rest at random

## Polls: a question that isn't about a player

poll-opened = Everyone asked answers in secret: { $question }
answer-yes = Yes
answer-no = No
poll-answered = You answered: { $answer }.
poll-ballots = Answers: { $ballots }.
answer-counted = { $answer }: { $count }.
poll-decided = { $question } The answer: { $answer }.
poll-undecided = { $question } No answer won.
poll-passed = { $question } It passed.
poll-failed = { $question } It didn't pass.
poll-close = Count the answers now

## Scores: points over several rounds, and who wins the match

points-scored = { $points ->
    [one] { $seat } gets 1 point, and has { $total } now.
   *[other] { $seat } gets { $points } points, and has { $total } now.
}
points-lost = { $points ->
    [one] { $seat } loses 1 point, and has { $total } now.
   *[other] { $seat } loses { $points } points, and has { $total } now.
}
round-scored = Round { $round } is over.
next-round = Round { $round } begins.
match-won = The match is over. Most points: { $seats }, with { $total }.
score-held = { $total ->
    [one] 1 point
   *[other] { $total } points
}

## Trials: a player defends themselves, and then everyone else judges them

on-trial = On trial
trial-opened = { $seat } is on trial, and speaks first.
rest-defence = You're on trial. Finish your defence
judging-opened = The defence is over. Now everyone else judges { $seat }.
judge-accused = What do you say about { $seat }?
judge-guilty = Guilty
judge-innocent = Innocent
judge-abstain = Abstain
verdict-guilty = guilty
verdict-innocent = innocent
verdict-abstain = abstained
judged = You chose: { $verdict }.
trial-counted = Guilty: { $guilty }. Innocent: { $innocent }. Abstained: { $abstain }. { $ballots }.
trial-counted-secret = Guilty: { $guilty }. Innocent: { $innocent }. Abstained: { $abstain }.
convicted = { $seat } is found guilty.
acquitted = { $seat } is let go.
trial-dropped = There's nobody to try.
defence-close = End the defence
judging-close = Count the verdicts now

## Claims and challenges: taking an action by claiming something, and answering it
## A pack words each action as `action-<name>` and each claim as `claim-<name>`.

takes-turn = Taking a turn
turn-opened = It's { $by }'s turn.
choose-action = Your turn: what do you do?
take-action = { $action }
take-action-claiming = { $action } (you claim: { $claim })
take-action-costing = { $count ->
    [one] { $action } (costs 1 coin)
   *[other] { $action } (costs { $count } coins)
}
take-action-costing-claiming = { $count ->
    [one] { $action } (costs 1 coin, and you claim: { $claim })
   *[other] { $action } (costs { $count } coins, and you claim: { $claim })
}
aim-action = { $action }: who is it aimed at?
aim-action-back = Pick something else
action-taken = { $by } acts: { $action }.
action-taken-at = { $by } acts: { $action }, aimed at { $target }.
action-taken-claiming = { $by } acts: { $action }. They claim: { $claim }.
action-taken-at-claiming = { $by } acts: { $action }, aimed at { $target }. They claim: { $claim }.
challenge-claim = { $by } acts: { $action }. They claim: { $claim }. Do you challenge the claim?
challenge-block = { $by } blocks this: { $action }. They claim: { $claim }. Do you challenge the claim?
block-action = { $by } acts: { $action }. Do you block it?
block-action-at-you = { $by } acts: { $action }, aimed at you. Do you block it?
block-claiming = Block it (you claim: { $claim })
block-action-pass = Let it happen
let-pass = You let it pass.
action-blocked = { $by } blocks it. They claim: { $claim }.
claim-challenged = { $by } challenges { $against }.
claim-proved = { $by }'s claim is true: { $claim }. { $challenger } loses the challenge.
claim-disproved = { $by }'s claim is false: { $claim }. { $challenger } wins the challenge.
action-stood = It goes ahead: { $action }.
action-stopped = It doesn't happen: { $action }.
turn-passed = { $by }'s turn passes.
coins-held = { $count ->
    [one] 1 coin
   *[other] { $count } coins
}
coins-paid = { $count ->
    [one] { $seat } paid 1 coin.
   *[other] { $seat } paid { $count } coins.
}
coins-returned = { $count ->
    [one] { $seat } got 1 coin back.
   *[other] { $seat } got { $count } coins back.
}
coins-gained = { $count ->
    [one] { $seat } gained 1 coin.
   *[other] { $seat } gained { $count } coins.
}
coins-taken = { $count ->
    [one] { $seat } took 1 coin from { $from }.
   *[other] { $seat } took { $count } coins from { $from }.
}
turn-close = Pass this turn
challenge-close = Go on without waiting for challenges
block-close = Go on without waiting for a block

## The end

team-won = { $team } won.
teams-won = { $teams } won together.
game-drawn = The game ended in a draw.
declare-winner = Declare a winner

## Why an answer didn't count

refused-prompt-closed = That's no longer being asked.
refused-bad-timer = That time limit isn't one this game allows.
refused-bad-decider = That ability's answers can't be decided that way.
refused-bad-answer = That isn't one of the choices.
refused-not-allowed = You can't do that.
refused-needs-confirmation = That undoes something hard to undo at the table. Confirm it to go ahead.
refused-text-not-kept = Written words can't be kept in this game yet.
refused-note-needed = Write a note of what you did to say it's done.
refused-paused = The game is paused.
refused-not-now = That can't happen now.
refused-narrator-away = The Narrator's device is away, so this can't count yet. Ask the Narrator.
refused-still-here = They're still connected, so their seat can't be given away.
refused-no-asks-left = You've asked to pause as often as you can in one game.
refused-you-played = You've played in this game, so you can't put it right.
refused-not-the-lead = Only the Narrator who leads can go back.
refused-not-waiting = They already have a seat, or aren't in the room.
refused-cant-be-exiled = Only a player who joined later, as a role the table was told, can be called for exile.
refused-not-started = The game hasn't started.
refused-already-started = The game has already started.
refused-game-over = The game is over.
refused-internal-error = Something went wrong. Try again.
