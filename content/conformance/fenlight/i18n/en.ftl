# Text for Fenlight. All wording here is original.
pack-name = Fenlight
team-lantern = The lantern
team-mire = The mire
category-warden = Wardens
category-wanderer = Wanderers
category-thrall = Thralls
category-wisp = The wisp
category-traveller = Travellers
setup-low-tide = Low Tide
setup-long-night = Long Night
setup-mistfall = Mistfall

role-netmender = Netmender
    .help = On the first night you learn two players, and a warden or wanderer one of them is.
role-eelcatcher = Eelcatcher
    .help = On the first night you learn two players, and a thrall one of them is. Each night after, you learn what the player the village drowned that day really was.
role-reed-reader = Reed-reader
    .help = On the first night you learn how many pairs of neighbours belong to the mire. Each night after, you learn how many of your two living neighbours do.
role-lanternkeeper = Lanternkeeper
    .help = Each night, hold your lantern up to two players and learn whether the wisp is among them. One honest player always looks guilty to you. If the wisp takes you, your last look shows you who they really are.
role-wardwife = Wardwife
    .help = Each night after the first, choose another player: the wisp can't take them tonight. If the wisp comes for you, someone else might fall in your place.
role-bog-oak = Bog-oak
    .help = The wisp can't take you. If only three players are left and a day ends with nobody drowned, the lantern wins.
role-harpooner = Harpooner
    .help = Once, by day and in front of everyone, throw your harpoon at a player. If they're the wisp, they die. The first warden to put you forward for drowning is drowned at once instead.
role-hanger-on = Hanger-on
    .help = Each night, choose a patron. Tomorrow your vote only counts when your patron votes yes too. If the village drowns you, the mire wins.
role-sleepwalker = Sleepwalker
    .help = You don't know you're sleepwalking: you think you're a warden, and what you learn is false.
role-fen-hermit = Fen-hermit
    .help = Others may see you as one of the mire. If the village drowns you, the mire wins.
role-mire-brewer = Mire-brewer
    .help = Each night, poison a player until the next dusk: their power fails, and what they learn may be false. Others may see you as a warden.
role-glimmer-eye = Glimmer-eye
    .help = Each night you see every player's true role. If the wisp dies while five or more are alive, you become the new wisp.
role-tide-caller = Tide-caller
    .help = Your coming brings two more wanderers and two fewer wardens. If the wisp dies while five or more are alive, you become the new wisp.
role-corpse-candle = Corpse-candle
    .help = Each night after the first, lure a player into the mire. If you lure yourself, one of your thralls carries the light on. Others may see you as a warden.

# Phases
phase-setup = Setting up
phase-night = Night
phase-morning = Morning
phase-day = Day
phase-check = A death by day
phase-dusk = Dusk
phase-began-setup = Lanterns are lit, and roles handed out.
phase-began-night = The mist rises. Everyone closes their eyes.
phase-began-morning = Morning comes over the fen.
phase-began-day = The village gathers on the causeway.
phase-began-check = Someone has fallen. Does the fen go on?
phase-began-dusk = The light fails.

# What each role is asked at night
night-choice-mire-brewer = Choose someone to poison
night-choice-wardwife = Choose someone to ward
night-choice-corpse-candle = Choose someone to lure
night-choice-lanternkeeper = Choose two players to look at
night-choice-hanger-on = Choose your patron

# Abilities, as the Narrator's board and the story name them
ability-deep-roots = deep roots
ability-stand-fast = standing fast
ability-lure = the lure
ability-read-the-catch = reading the catch
ability-note-the-drowned = noting the drowned
ability-name-the-drowned = naming the drowned
ability-hermits-curse = the hermit's curse
ability-glimmer = the glimmer
ability-catch-the-flame = catching the flame
ability-pick-a-patron = picking a patron
ability-follow-the-patron = following the patron
ability-hangers-fall = the hanger-on's fall
ability-harpoon = the harpoon
ability-hidden-barb = the hidden barb
ability-hold-the-lantern = the lantern
ability-brew = the brew
ability-mend-nets = mending nets
ability-count-the-reeds = counting the reeds
ability-listen-to-the-reeds = listening to the reeds
ability-call-the-tide = calling the tide
ability-ward = the ward
ability-warding = warding

# By day
day-use-harpoon = Throw the harpoon

# Before the reveal
place-mark-decoy = Choose the honest player who will look guilty to the { $role }

# What roles learn
told-might-be = You learned that { $seat } might be the { $might-be }.
told-none-in-play = You learned that nobody holds a role of this kind: { $none-in-play }.
told-wisp-among = { $wisp-among ->
    [yes] You learned that the wisp is one of the two you looked at.
   *[no] You learned that the wisp isn't one of the two you looked at.
}
told-mire-pairs = { $mire-pairs ->
    [0] You learned that no two neighbours both belong to the mire.
    [one] You learned that one pair of neighbours both belong to the mire.
   *[other] You learned that { $mire-pairs } pairs of neighbours both belong to the mire.
}
told-mire-neighbours = { $mire-neighbours ->
    [0] You learned that neither of your living neighbours belongs to the mire.
    [one] You learned that one of your living neighbours belongs to the mire.
   *[other] You learned that both of your living neighbours belong to the mire.
}
told-every-role = You saw every player's true role: { $every-role }.

# At a real table: what the Narrator gives a player who learned something
gesture-might-be = Point to { $seat }, then show the card: { $might-be }.
gesture-none-in-play = Show them that nobody holds a role of this kind: { $none-in-play }.
gesture-wisp-among = { $wisp-among ->
    [yes] Nod: the wisp is one of them.
   *[no] Shake your head: the wisp isn't one of them.
}
gesture-mire-pairs = Hold up this many fingers: { $mire-pairs }.
gesture-mire-neighbours = Hold up this many fingers: { $mire-neighbours }.
gesture-every-role = Let them see the board, with every player's true role.

# Long Night: the second script

# Its roles, and what each one does
role-compass-woman = Compass-woman
    .help = On the first night you learn which way round the circle the nearest player of the mire sits. Each night after, the Narrator tells you which side they think is ahead.
role-ember-taker = Ember-taker
    .help = Each night after the first, choose another player. If they're the wisp, you swap roles and sides, and the old wisp is poisoned for good. Anyone else is safe from the wisp tonight.
role-name-caller = Name-caller
    .help = By day, in front of everyone, name players as the mire. Once a day you may call it: if you've named exactly the thralls and the wisp, the lantern wins. On your first day, if the first player you nominate is executed, the wisp takes nobody that night.
role-stray = Stray
    .help = The thralls know a stray is in play, and one of them may guess who once, in front of everyone. If they're right, the mire wins. When you die, the wisp may swap two players' roles that night.
role-cutthroat = Cutthroat
    .help = Each day, before anyone is nominated, you may kill a player in front of everyone. Each night, choose whether to be drunk until dusk.
role-twin-flame = Twin-flame
    .help = Each night after the first, lure two players into the mire. If you lure yourself, one of your thralls carries the flame on.
role-bog-lurer = Bog-lurer
    .help = Each night after the first, lure a player into the mire. The first wanderer you pick becomes the Bog-lurer and joins the mire, and you die. Someone you lured the night before might come back. Your coming brings one more wanderer and one fewer warden.
role-understudy = Understudy
    .help = On the first night the Narrator shows you a warden in play. Play that part by day: if its player dies and you've kept the part up, you take their ability. After each execution you also hold the executed player's ability, and you're poisoned until the next execution if they were of the mire.
role-well-speaker = Well-speaker
    .help = Each day you may visit the Narrator in private, who tells you two things, one true and one false. Once a game you may ask for advice instead.
role-weir-keeper = Weir-keeper
    .help = Once a game, at night, you may open the weir, choosing the wisp's role and each thrall's, or seek the stray: if the player you pick is the Stray, they become a warden not in play. Choose how, then tell the Narrator the roles or the player.
role-feverling = Feverling
    .help = Don't let on that you're a wanderer, or the Narrator may execute you. When you die, the Narrator gains the ability of one of this script's thralls.
role-knotwife = Knotwife
    .help = One other player is drunk for the whole game. Once a game, by day and in private, guess who. Right, and you learn who the wisp is; wrong, and you're told a false name. Don't let on that you're a wanderer.
role-tollbearer = Tollbearer
    .help = On the first night, learn which way round the table the nearest player of the mire sits. If the wisp kills you, everyone is told, and from then on you nominate twice a day and your vote counts twice, dead though you are.
role-bargainer = Bargainer
    .help = Each night, choose whether tomorrow's votes are secret: everyone sees who votes, but only the totals are told. Once a game, by day and in private, make a wish to the Narrator, who may grant it.
role-powder-keg = Powder-keg
    .help = If you're executed, you don't die yet: you play a game of hands with whoever nominated you. Win, and you live. Lose, and the powder blows: you die, and so do all but three of the living, whom the Narrator chooses. Those three then point at each other on a countdown, and whoever is pointed at most dies too.

role-peddler = Peddler
    .help = A traveller. Each night, choose a player: if they agree to trade, you learn their role, and the Narrator may decide you both die. Once a day you may pick a living neighbour, who dies if your other living neighbour agrees.
role-hangmans-mate = Hangman's mate
    .help = A traveller. After the day's first execution, you may nominate once more. While you live, only you and the dead vote, and one vote is enough.

# What each role is asked at night
night-choice-cutthroat = Do you choose to be drunk until dusk?
night-choice-ember-taker = Choose someone to hold the ember
night-choice-twin-flame = Choose two players to lure
night-choice-bog-lurer = Choose someone to lure
night-choice-stray = The stray has fallen: you may choose two players to swap roles
night-choice-bargainer = Do you choose to make tomorrow's votes secret?
night-choice-peddler = Choose a player to offer a trade
night-choice-weir-keeper = You may work the weir: choose how, then tell the Narrator the roles or the player

# Abilities, as the Narrator's board and the story name them
ability-take-a-bearing = taking a bearing
ability-read-the-wind = reading the wind
ability-take-the-ember = taking the ember
ability-hold-the-ember = holding the ember
ability-call-a-name = calling a name
ability-call-the-mire = calling out the mire
ability-first-word = the first word
ability-hush-the-night = hushing the night
ability-hushed-night = the hushed night
ability-stray-scent = the stray's scent
ability-stray-falls = the stray's fall
ability-swap-the-strays = swapping two players
ability-guess-the-stray = guessing the stray
ability-drink-deep = drinking deep
ability-cut-a-throat = cutting a throat
ability-watch-the-nominations = watching the nominations
ability-twin-lure = the twin lure
ability-lure-into-the-bog = the bog's lure
ability-learn-a-part = learning a part
ability-take-the-part = taking the part
ability-hold-the-last-word = holding the last word
ability-visit-the-well = visiting the well
ability-ask-the-well = asking the well for advice
ability-work-the-weir = working the weir
ability-tie-a-knot = tying a knot
ability-guess-the-knot = guessing the knot
ability-make-a-wish = making a wish
    .help = The Bargainer has made a wish aloud. If you granted it, do whatever granting it takes. You may write down the wish and what you did; only you see it.
ability-strike-a-bargain = striking a bargain
ability-secret-votes = the secret votes
ability-toll-bearing = the toll's bearing
ability-toll-the-bell = the bell tolling
ability-toll-nominations = the toll's nominations
ability-toll-votes = the toll's votes
ability-understudy-takes-the-first-word = the Understudy taking the first word
ability-understudy-hushes-the-night = the Understudy hushing the night
ability-mark-the-nominator = marking the nominator
ability-light-the-fuse = lighting the fuse
ability-the-fuse-goes-out = the fuse going out
ability-the-powder-blows = the powder blowing
ability-the-last-spark = the last spark
ability-hawk-wares = hawking wares
ability-settle-a-score = settling a score
ability-tie-another-noose = tying another noose
ability-hold-the-rope = holding the rope
ability-no-majority = the one vote
ability-the-fever-passes = the fever passing
ability-the-fever-gift = the Feverling's gift
    .help = The Feverling has died. You may give the Powder-keg's ability to a living thrall, who is told at dawn, or give it to nobody.

# Abilities used by day
day-use-call-a-name = Name someone as the mire
day-use-call-the-mire = Call it: the players named are the mire
day-use-cut-a-throat = Kill someone, in front of everyone
day-use-guess-the-stray = Guess who the stray is
day-use-guess-the-knot = Guess who's in the knot
day-use-visit-the-well = Visit the Narrator for two statements
day-use-ask-the-well = Ask the Narrator for advice, once a game
day-use-make-a-wish = Make a wish, once a game
day-use-settle-a-score = Kill a neighbour, if your other neighbour agrees

# What players are told, and how the Narrator tells them at a real table
# A name a player is told is worded before the message is, as `bearing-clockwise` for a bearing.
told-bearing = You learned that the nearest player of the mire sits { $bearing } from you.
gesture-bearing = Point { $bearing } round the circle.
bearing-clockwise = clockwise
bearing-counter-clockwise = counter-clockwise
told-ahead = The Narrator thinks { $ahead } is ahead.
gesture-ahead = Tell them who you think is ahead: { $ahead }.
ahead-lantern = the lantern
ahead-mire = the mire
ahead-neither = neither side
told-stray-in-play = You learned that a stray is in play.
gesture-stray-in-play = Show them the stray's card: one is in play.
told-part = You learned the part you must play: { $part }.
told-gift = The fever has passed to you: you now hold the { $gift }'s ability as well as your own.
gesture-part = Show them the card of the part they must play: { $part }.
told-wisp-is = You learned that { $wisp-is } is the wisp.
gesture-wisp-is = Point to the player who is the wisp: { $wisp-is }.
announced-tolled = The wisp took { $seat }, and the bell tolls: from now on they nominate twice a day and their vote counts twice.

# Interaction rules, shown to everyone on the role sheet
rule-understudy-takes-the-first-word = Once the Understudy holds the Name-caller's abilities, the first player it nominates is its first word, whatever the day.
rule-understudy-hushes-the-night = If the Understudy's first word is executed the same day it's nominated, the wisp kills nobody that night.
rule-the-fever-gift = When the Feverling dies, the Narrator may give the Powder-keg's ability to a living thrall before the next dawn.

# The Powder-keg's game, as everyone is told it
fuse-lit = { $seat } doesn't die: their fuse is lit. They play a game of hands with { $against }.
fuse-out = { $seat } won: the fuse goes out, and nobody is executed today.
powder-blew = { $seat } lost, and the powder blows. The three left alive point on a countdown: whoever is pointed at most dies too.
powder-spent = The powder is spent.
told-wish-granted = { $wish-granted ->
    [yes] Your wish is granted.
   *[no] Your wish isn't granted.
}
gesture-wish-granted = { $wish-granted ->
    [yes] Nod: the wish is granted.
   *[no] Shake your head: the wish isn't granted.
}

# Names the Narrator chooses between
value-clockwise = Clockwise
value-counter-clockwise = Counter-clockwise
value-neither = Neither side
value-open-the-weir = Open the weir
value-seek-the-stray = Seek the stray
# How the Weir-keeper's choice is told back: "Ana chose to open the weir."
target-open-the-weir = to open the weir
target-seek-the-stray = to seek the stray

# Mistfall: the third script

# Its roles, and what each one does
role-vigil-keeper = Vigil-keeper
    .help = Each night you learn how many of your two living neighbours belong to the mire. Your vigil goes on after you die: you still wake for it.
role-mudlark = Mudlark
    .help = When you learn that you have died, you may cry out from the mud, once, by day and in front of everyone: name another player, and if they belong to the mire, they die.
role-mist-weaver = Mist-weaver
    .help = Each night after the first, you may smother another player. They die unseen: nobody is told, not even them, and their abilities fail. Once a game, by day and unseen, you may lift the mist, and everyone learns of the deaths you hid.

# What each role is asked at night
night-choice-mist-weaver = You may choose someone to smother

# Abilities, as the Narrator's board and the story name them
ability-keep-vigil = keeping vigil
ability-wake-in-the-mud = waking in the mud
ability-cry-from-the-mud = the cry from the mud
ability-smother = smothering
ability-lift-the-mist = lifting the mist

# By day
day-use-cry-from-the-mud = Cry out from the mud: name a player
day-use-lift-the-mist = Lift the mist, once a game
