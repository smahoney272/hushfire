# Text for Gaslight Row. All wording here is original.
pack-name = Gaslight Row
team-row = The row
team-syndicate = The syndicate
team-chapel = The chapel
team-fire = The firebug
team-farce = The mountebank
role-lodger = Lodger
    .help = You rent a room and sleep all night. Work out who's lying, and vote.
role-inspector = Inspector
    .help = Each night, learn which side one player seems to be on. A forger's papers can fool you.
role-physician = Physician
    .help = Each night, call on one other player. They survive any attack but a fire.
role-turnkey = Turnkey
    .help = Each night, lock one other player in, so whatever they'd do doesn't happen. The ringleader has a key.
role-watchman = Watchman
    .help = Each night, watch one other player's door, and learn who came to it.
role-cabman = Cabman
    .help = Each night, drive two players to each other's homes. Whoever comes for one of them finds the other.
role-constable = Constable
    .help = By day, pick someone to hold tonight. You can talk all night, and they aren't told who has them. They do nothing, and nothing gets to them.
role-bell-ringer = Bell-ringer
    .help = At night you can talk with the dead. Neither of you sees who's writing.
role-ringleader = Ringleader
    .help = Each night, have one other player attacked. Bodyguards see off the first kind of trouble, and locks don't hold you.
role-forger = Forger
    .help = Each night, plant papers on one other player, so they seem to be the syndicate's. If they die, the will you wrote is found with them, not their own.
role-firebug = Firebug
    .help = Each night, soak another player's home in lamp oil, or pick yourself to light them all, and their wills with them. You win when at least half of those left alive are you.
role-preacher = Preacher
    .help = Each night, win one player over, until there are three of you. Everyone you win over does the same with you. The syndicate, the firebug and the mountebank won't listen.
role-mountebank = Mountebank
    .help = You want to be found guilty. Be convicted at a trial, and you win alone.
setup-long-fog = Gaslight Row

phase-setup = Setting up
phase-night = Night
phase-morning = Morning
phase-day = Day
phase-trial = The trial
phase-evening = Evening
phase-began-night = The lamps go out, and the fog comes down.
phase-began-day = The fog lifts.
phase-began-trial = The street gathers to judge one of its own.

state-deafened = Deafened
    .help = Can't hear or read what the other players say.
announced-state-deafened = { $state-deafened ->
    [yes] { $seat } can't hear a thing.
   *[no] { $seat } can hear again.
}

channel-street = The street
channel-cellar = The cellar
channel-vestry = The vestry
channel-dead = The dead
channel-belfry = The belfry
channel-lock-up = The lock-up
channel-narrator = The Narrator
channel-whispers = Whispers

told-visitors = { $visitors ->
    [none] Nobody came to { $seat }'s door.
   *[other] At { $seat }'s door: { $visitors }.
}
day-use-hold = Hold someone tonight

ability-look-into = looking into someone
ability-house-call = the house call
ability-lock-in = locking someone in
ability-keep-watch = keeping watch
ability-drive = the cab ride
ability-hold = holding someone
ability-contract = the contract
ability-plant-papers = planting papers
ability-lamp-oil = the lamp oil
ability-sermon = the sermon
ability-treatment = treatment
ability-bodyguards = bodyguards
ability-thick-walls = the lock-up's walls
ability-kept-in = being kept in
ability-wrong-door = the wrong door
ability-last-laugh = the last laugh
