# Text for Folk Mafia. All wording here is original.
pack-name = Folk Mafia
    .help = A few of you are the mafia, and the rest of the town is trying to find them. Each night the mafia agree on someone to get rid of, while a few of the town use a power to learn more or keep someone safe. Each day everyone talks, and can vote for someone or change their vote until the day ends. More than half of you have to agree to put someone out. The town wins when no mafia are left. The mafia win once they're half of everyone still in.
team-town = The town
team-mafia = The mafia
role-citizen = Citizen
    .help = You have no power at night. By day, ask questions, weigh up the answers, and vote the mafia out.
role-doctor = Doctor
    .help = Each night, choose another player to look after. If someone tries to kill them tonight, they pull through.
role-detective = Detective
    .help = Each night, look into another player and learn which side they seem to be on. A drifter looks guilty, but isn't.
role-vigilante = Vigilante
    .help = Once a game, at night, you may shoot another player. Be sure: you might hit one of your own.
role-drifter = Drifter
    .help = You're innocent, but nothing about you adds up. If the detective looks into you, you seem to be the mafia's.
role-mobster = Mobster
    .help = Each night, agree with the rest of the mafia on one player to get rid of. By day, act like an honest citizen.
setup-small-town = Folk Mafia: small town
setup-big-city = Folk Mafia: big city

# Phases
phase-setup = Setting up
phase-night = Night
phase-daybreak = Daybreak
phase-day = Day
phase-dusk = Dusk
phase-began-setup = Newcomers settle in, and everyone is given a role.
phase-began-night = The street lights come on. Everyone closes their eyes.
phase-began-daybreak = The town wakes to the morning paper.
phase-began-day = Talk it over and vote. You can change your vote until the day ends, and it takes more than half of the living.
phase-began-dusk = The shops pull down their shutters.

# Where players talk
channel-main-street = Main street
channel-back-room = The back room
channel-dead = The cemetery

# What each role is asked at night
night-choice-mobster = Choose someone to get rid of
night-choice-doctor = Choose someone to look after
night-choice-detective = Choose someone to look into
night-choice-vigilante = Shoot someone tonight?
night-pass-vigilante = Hold your fire

# What the Narrator gives the Detective, without a word
gesture-team = { $value ->
    [mafia] Nod: yes, the mafia
   *[town] Shake your head: the town
}

# The Narrator moves on
advance-day = End the day with nobody out

# Changes a game can be started with.
modifier-teams-only = Teams only
    .help = When someone dies, everyone learns their team, but not their role.
modifier-secret-ballots = Secret ballots
    .help = Votes are counted in secret. Everyone sees how many votes each player got, and never who cast them.
modifier-steady-nights = Steady nights
    .help = Every night lasts at least a minute, so its length gives nothing away.
