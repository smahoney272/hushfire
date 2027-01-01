// Prototypes of four moments. Each scene draws where it ends up, and moves there from where it was, so
// skipping, "Calm" and "Off" all finish on the same picture.

const $ = (selector, within = document) => within.querySelector(selector);
const all = (selector, within = document) => [...within.querySelectorAll(selector)];

const flame =
  '<path fill-rule="evenodd" d="M32 3C38 13 50 21 50 38C50 50 42 58 32 58C22 58 14 50 14 38C14 29 19 23 24 18C24 24 26 28 29 29C28 20 29 11 32 3Z"/>';
const fire = (more = "") => `<svg class="fire ${more}" viewBox="0 0 64 64">${flame}</svg>`;
const sleeper =
  '<svg viewBox="0 0 58 84" fill="currentColor"><circle cx="29" cy="18" r="15"/><path d="M4 84C4 52 14 38 29 38S54 52 54 84Z"/></svg>';

const people = [
  ["Ana", "Seer", "town"],
  ["Ben", "Villager", "town"],
  ["Cai", "Werewolf", "shadow"],
  ["Dee", "Villager", "town"],
  ["Eli", "Doctor", "town"],
  ["Fay", "Villager", "town"],
  ["Gus", "Werewolf", "shadow"],
  ["Hana", "Villager", "town"],
];
/** A side is a shape as well as a colour. */
const shapes = {
  town: '<svg viewBox="0 0 32 32"><circle cx="16" cy="16" r="10" fill="currentColor"/></svg>',
  shadow: '<svg viewBox="0 0 32 32"><path d="M16 3L29 16L16 29L3 16Z" fill="currentColor"/></svg>',
};

const seat = (at, face, under = "") => {
  const turn = ((at / people.length) * 2 - 0.5) * Math.PI;
  const where = `--x:${Math.cos(turn).toFixed(3)};--y:${Math.sin(turn).toFixed(3)}`;
  return `<div class="seat" style="${where}"><div class="token">${face}</div>${people[at][0]}${under}</div>`;
};
const table = (seats, middle) => `<div class="table">${middle}${seats.join("")}</div>`;
const initials = people.map(([name], at) => seat(at, `<div class="face">${name[0]}</div>`));
const asleep = people.map((_, at) => seat(at, `<div class="face">${sleeper}</div>`));

let running = [];
let timers = [];
const level = () => $("input[name=motion]:checked").value;

/** Moves something. With less motion it only fades in, and with none it's simply there. */
function move(element, frames, options, calm = { opacity: [0, 1] }) {
  if (level() === "off" || (level() === "calm" && !calm)) return;
  const quiet = level() === "calm";
  const timing = quiet
    ? { duration: 300, easing: "linear", delay: Math.min(options.delay ?? 0, 200) }
    : options;
  running.push(element.animate(quiet ? calm : frames, { fill: "backwards", ...timing }));
}
const say = (words) => ($("#caption").textContent = words);
function stop() {
  running.forEach((animation) => animation.cancel());
  timers.forEach(clearTimeout);
  running = [];
  timers = [];
}

const out = "cubic-bezier(0.2, 0.8, 0.2, 1)";

const scenes = {
  night: {
    why: "The light is drawn in from the edges until only an ember is left, and night is there when it's gone. Everyone's screen does the same. The words are read out at the start, so nobody waits for the picture. Calm only fades from day to night.",
    before: () => `<div class="layer day">${table(initials, fire())}</div>`,
    after: () =>
      `<div class="layer day">${table(initials, fire())}</div>
       <div class="layer night falling asleep">${table(asleep, fire("low"))}<p class="moment words">Night falls</p></div>`,
    play(stage) {
      say("Night falls. Close your eyes.");
      const night = $(".falling", stage);
      move(night, { "--light": ["112%", "20%", "0%"] }, { duration: 1900, easing: "ease-in-out" });
      move(
        $(".day .fire", stage),
        { transform: ["scale(1)", "scale(1.12, 0.9)", "scale(0.4)"] },
        { duration: 1700, easing: "ease-in" },
        null,
      );
      move(
        $(".words", stage),
        { opacity: [0, 1], transform: ["translateY(14px)", "none"] },
        { duration: 600, delay: 1200, easing: out },
      );
    },
  },
  wake: {
    why: "An eye opens on the question. Every phone does this at the same moment with the same light, whether or not its player is really awake, so a glance across a dark room gives nothing away. It never buzzes or brightens for one person alone.",
    before: () => phones(""),
    after: () =>
      phones(`<div class="ask"><p class="moment">Choose someone</p>
        ${["Ana", "Cai", "Eli"].map((name) => `<span class="pick">${name}</span>`).join("")}</div>`),
    play(stage) {
      say("Open your eyes. Choose someone.");
      for (const ember of all(".ember", stage))
        move(
          ember,
          { transform: ["scale(1)", "scale(1.5)", "scale(1)"] },
          { duration: 450, easing: "ease-in-out" },
          null,
        );
      for (const ask of all(".ask", stage))
        move(
          ask,
          {
            clipPath: [
              "ellipse(0% 0% at 50% 50%)",
              "ellipse(62% 5% at 50% 50%)",
              "ellipse(64% 3% at 50% 50%)",
              "ellipse(110% 90% at 50% 50%)",
            ],
          },
          { duration: 900, delay: 300, easing: "ease-in-out" },
        );
    },
  },
  knock: {
    why: "Three raps shake a paper door, with light under it from whoever waits outside. The buttons are there from the first rap. Letting them in swings the door open, and “Just a moment” hangs a tag on the handle that stays until you answer. Try all three.",
    before: () => door(true),
    after: () => door(false),
    play(stage) {
      say("Kofi is knocking.");
      for (const [at, delay] of [0, 210, 520].entries()) {
        move(
          $(".door", stage),
          { transform: ["none", "translateX(-5px) rotate(-0.8deg)", "translateX(2px)", "none"] },
          { duration: 170, delay, fill: "none" },
          null,
        );
        move(
          all(".rap", stage)[at],
          { opacity: [0.9, 0], transform: ["scale(0.3)", "scale(2)"] },
          { duration: 420, delay, easing: out, fill: "none" },
          null,
        );
      }
      move($(".sill", stage), { opacity: [0, 1], scale: ["0.2 1", "1 1"] }, { duration: 500 });
      for (const button of all(".answers button", stage)) button.onclick = () => answer(button);
    },
  },
  reveal: {
    why: "Every token turns over in seat order, each a beat after the last, and then the fire flares for whoever won. A side is a colour, a shape and a word. The result is read out at once, and the rest can be skipped. Calm fades them all in together.",
    before: () => `<div class="layer night">${table(initials, fire())}</div>`,
    after: () =>
      `<div class="layer night">${table(
        people.map(([name, role, side], at) =>
          seat(
            at,
            `<div class="face back">${name[0]}</div><div class="face shown ${side}">${shapes[side]}</div>`,
            `<span class="role ${side}">${role}</span>`,
          ),
        ),
        fire(),
      )}<p class="moment words">The village wins</p></div>`,
    play(stage) {
      say("The village wins. Cai and Gus were the Werewolves.");
      const step = 130;
      const turned = people.length * step + 350;
      all(".seat", stage).forEach((each, at) => {
        const delay = at * step;
        const turn = { duration: 480, delay, easing: out };
        move($(".back", each), { transform: ["none", "rotateY(180deg)"] }, turn, null);
        move(
          $(".shown", each),
          { transform: ["rotateY(-180deg)", "rotateY(-60deg) scale(1.18)", "none"] },
          turn,
        );
        move($(".role", each), { opacity: [0, 1] }, { duration: 200, delay: delay + 260 });
      });
      move(
        $(".fire", stage),
        { transform: ["none", "scale(1.7, 1.9)", "scale(0.92, 1.05)", "none"] },
        { duration: 800, delay: turned, easing: out },
        null,
      );
      move(
        $(".words", stage),
        { opacity: [0, 1], transform: ["scale(0.8)", "none"] },
        { duration: 450, delay: turned, easing: out },
      );
    },
  },
};

function phones(ask) {
  const one = (who) =>
    `<figure class="phone"><figcaption>${who}</figcaption><div class="screen"><svg class="ember" viewBox="0 0 64 64">${flame}</svg>${ask}</div></figure>`;
  return `<div class="layer night"><div class="phones">${one("Awake")}${one("Asleep")}</div></div>`;
}

function door(quiet) {
  const answers = ["Let in", "Just a moment", "Not now"];
  return `<div class="layer night"><div class="door-side">
    <p class="moment" style="font-size:32px;${quiet ? "visibility:hidden" : ""}">Kofi is knocking</p>
    <div class="frame"><svg class="visitor" viewBox="0 0 58 84"><circle cx="29" cy="18" r="15"/><path d="M4 84C4 52 14 38 29 38S54 52 54 84Z"/></svg>
      <div class="door"></div><i class="rap"></i><i class="rap"></i><i class="rap"></i>
      <span class="tag" hidden>Just a moment</span></div>
    <div class="sill" ${quiet ? 'style="visibility:hidden"' : ""}></div>
    <div class="answers" ${quiet ? 'style="visibility:hidden"' : ""}>${answers.map((a) => `<button type="button">${a}</button>`).join("")}</div>
  </div></div>`;
}

function answer(button) {
  const stage = $("#stage");
  const leaf = $(".door", stage);
  const tag = $(".tag", stage);
  const sill = $(".sill", stage);
  if (button.textContent === "Just a moment") {
    say("Kofi can see you'll be a moment.");
    tag.hidden = false;
    move(
      tag,
      { transform: ["rotate(24deg)", "rotate(-14deg)", "rotate(7deg)", "none"] },
      { duration: 800, easing: "ease-out" },
    );
    return;
  }
  tag.hidden = true;
  $(".answers", stage).style.visibility = "hidden";
  if (button.textContent === "Let in") {
    say("Kofi is here.");
    leaf.style.transform = "rotateY(-78deg)";
    move(
      leaf,
      { transform: ["none", "rotateY(-86deg)", "rotateY(-78deg)"] },
      { duration: 800, easing: out },
    );
    return;
  }
  say("Kofi has gone.");
  sill.style.opacity = 0;
  move(sill, { opacity: [1, 0] }, { duration: 500 }, { opacity: [1, 0] });
}

function show(which) {
  stop();
  const scene = scenes[which];
  $("#why").textContent = scene.why;
  $("#stage").innerHTML = scene.before();
  say("");
}
function play() {
  const which = $("input[name=scene]:checked").value;
  show(which);
  // A moment to see where it starts.
  timers.push(
    setTimeout(
      () => {
        $("#stage").innerHTML = scenes[which].after();
        scenes[which].play($("#stage"));
      },
      level() === "off" ? 0 : 350,
    ),
  );
}

if (matchMedia("(prefers-reduced-motion: reduce)").matches) $("input[value=calm]").checked = true;
$("#play").onclick = play;
$("#skip").onclick = () => running.forEach((animation) => animation.finish());
for (const input of all("input[name=scene]")) input.onchange = () => show(input.value);
show("night");
