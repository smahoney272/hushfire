# Text for Folk Werewolf. All wording here is original.
pack-name = Folk Werewolf
    .help = A few of you are werewolves, and everyone else is trying to find them. Each night the werewolves agree on someone to attack, while a few villagers use a power to learn more or keep someone safe. Each day everyone talks it over, then votes on whether to put someone out of the game. The village wins when no werewolves are left. The werewolves win once they're half of everyone still in.
team-village = The village
team-werewolves = The werewolves
role-villager = Villager
    .help = You have no power at night. By day, listen closely, argue well, and vote out the werewolves.
role-werewolf = Werewolf
    .help = Each night, wake with the other werewolves and agree on one player to attack. By day, pass yourself off as a villager.
role-seer = Seer
    .help = Each night, point at one player and learn whether they run with the village or the werewolves.
role-protector = Protector
    .help = Each night, point at one player. If the werewolves attack them tonight, they live to see morning.
role-hunter = Hunter
    .help = When you die, by night or by vote, point at one living player. They fall with you.
role-wise-woman = Wise woman
    .help = Once a game, at night, you may ask the Narrator one question that can be answered yes or no. They answer it truthfully.
setup-village-green = Village green
setup-wise-woman = Village green with the wise woman

# Phases
phase-setup = Setting up
phase-night = Night
phase-morning = Morning
phase-daybreak = Daybreak
phase-discussion = Discussion
phase-voting = Voting
phase-aftermath = Aftermath
phase-dusk = Dusk
phase-began-setup = The village gathers, and the roles are given out.
phase-began-night = Night falls. Everyone closes their eyes.
phase-began-morning = Morning comes, and the village wakes.
phase-began-daybreak = The villagers count who is still standing.
phase-began-discussion = The village talks it over. Who is a werewolf?
phase-began-voting = Time to vote.
phase-began-aftermath = The vote is done.
phase-began-dusk = The sun sets.

# Where players talk
channel-square = Village square
channel-werewolves = The pack
channel-dead = The graveyard

# What each role is asked at night
night-choice-werewolf = Choose someone to attack
night-choice-seer = Choose someone to check
night-choice-protector = Choose someone to protect
night-choice-wise-woman = Ask the Narrator your one question tonight?
night-pass-wise-woman = Not tonight
value-ask = Ask my question

# What the Narrator does for an ability
ability-one-true-answer = the wise woman's question
    .help = The wise woman asks you one question that can be answered yes or no. Answer it truthfully, then write down her question and your answer.

# What the Narrator gives the Seer, without a word
gesture-team = { $value ->
    [werewolves] Nod: yes, a werewolf
   *[village] Shake your head: the village
}

# The Narrator moves on
advance-discussion = End the discussion and start the vote
advance-voting = End the vote with nobody out

# Changes a game can be started with.
modifier-teams-only = Teams only
    .help = When someone dies, everyone learns their team, but not their role.
modifier-secret-ballots = Secret ballots
    .help = Votes are counted in secret. Everyone sees how many votes each player got, and never who cast them.
modifier-clear-majority = Clear majority
    .help = Voting someone out takes more than half of the living players. Otherwise nobody goes.
modifier-steady-nights = Steady nights
    .help = Every night lasts at least a minute, so its length gives nothing away.
