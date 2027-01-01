const main = document.getElementById("main");
const said = document.getElementById("said");
const asked = { where: "any", when: "any", chair: "any", needs: new Set() };
let layout = "circles";

/** Makes an element. Children that are null or false are left out. */
function h(name, props = {}, ...children) {
  const node = document.createElement(name);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === false) continue;
    if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value === true ? "" : value);
  }
  node.append(
    ...children.flat().filter((child) => child !== null && child !== undefined && child !== false),
  );
  return node;
}

/** Makes a drawing, which always says nothing the words beside it don't. */
function drawing(viewBox, className, inside) {
  const holder = document.createElement("div");
  holder.innerHTML = `<svg viewBox="${viewBox}" class="${className}" aria-hidden="true" focusable="false">${inside}</svg>`;
  return holder.firstElementChild;
}

const FLAME =
  "M0-29C6-19 18-11 18 6 18 18 10 26 0 26S-18 18-18 6C-18-3-13-9-8-14-8-8-6-4-3-3-4-12-3-21 0-29Z";

/** The seats round the fire. Someone's seat is a solid figure and a free one is an empty stool, so shape tells them apart. */
function circle(game) {
  const reach = game.seats > 11 ? 84 : 76;
  const seats = Array.from({ length: game.seats }, (_, at) => {
    const angle = (at / game.seats) * Math.PI * 2 - Math.PI / 2;
    const place = `translate(${(Math.cos(angle) * reach).toFixed(1)} ${(Math.sin(angle) * reach).toFixed(1)})`;
    return at < game.taken
      ? `<g class="sitter" transform="${place}"><circle cy="-6" r="5.5"/><path d="M-10 11C-10 3-6 0 0 0S10 3 10 11Z"/></g>`
      : `<g class="stool" transform="${place}"><ellipse cy="-3" rx="10" ry="4"/><path d="M-7 0-9 10M7 0 9 10M-8 5H8"/></g>`;
  });
  const near = game.soon === undefined ? 0.75 : game.soon < 60 ? 1.35 : 1;
  return drawing(
    "-104 -104 208 208",
    "circle",
    `<radialGradient id="light-${game.id}"><stop offset="0"/><stop offset="1" stop-opacity="0"/></radialGradient><circle class="light" fill="url(#light-${game.id})" r="${near * 76}"/><path class="logs" d="M-20 30 20 22M-20 22 20 30"/><path class="flame" transform="scale(${near})" d="${FLAME}"/>${seats.join("")}`,
  );
}

/** Rooftops cut from paper, with a lit window for each game tonight. */
function skyline() {
  const tonight = GAMES.filter((game) => game.day === "Tonight").length;
  const windows = [
    [212, 92],
    [486, 70],
    [742, 96],
    [930, 78],
    [1090, 100],
  ];
  const lit = windows.map(
    ([x, y], at) =>
      `<rect class="${at < tonight ? "lit" : "unlit"}" x="${x}" y="${y}" width="16" height="22" rx="8"/>`,
  );
  return drawing(
    "0 0 1200 150",
    "skyline",
    `<path class="far" d="M0 150V96l60-34 60 34V78h70V54l44-26 44 26v40h90l50-38 50 38V66h60V40h14v26h70l56-40 56 40v34h110V72l48-30 48 30v22h80V60l52-32 52 32v30h86v60Z"/>
     <path class="near" d="M0 150v-26l84-10V96l60-36 60 36h50v26h130V84l118-44 118 44v36h70V98l70-40 70 40h40V84l60-34 60 34v36h40v-18l60-34 60 34v18h50v30Z"/>${lit.join("")}`,
  );
}

const free = (game) => game.seats - game.taken;
const count = (number, one, many) => `${number} ${number === 1 ? one : many}`;

/** Everything the drawing of the seats shows, in words. */
function seatsInWords(game) {
  const parts = [`${game.taken} of ${game.seats} chairs taken`];
  parts.push(free(game) ? `${free(game)} free` : "none free");
  if (game.waiting) parts.push(`${game.waiting} waiting`);
  if (game.standby) parts.push(`${game.standby} on standby`);
  return parts.join(", ");
}

const runBy = (game) =>
  game.runs ? `${game.runs} narrates` : `No Narrator: the rules run it. ${game.host} hosts`;

function startsIn(game) {
  if (game.soon === undefined) return `${game.day}, ${game.time}`;
  const hours = Math.floor(game.soon / 60);
  const minutes = game.soon % 60;
  const left = [
    hours && count(hours, "hour", "hours"),
    minutes && count(minutes, "minute", "minutes"),
  ];
  return `${game.day}, ${game.time}, in ${left.filter(Boolean).join(" ")}`;
}

function tags(game) {
  return h(
    "ul",
    { class: "tags", "aria-label": "Accessibility" },
    game.access.map((tag) =>
      h("li", { class: asked.needs.has(tag) ? "wanted" : "" }, ACCESS[tag][0]),
    ),
  );
}

/** Why this is near the top: only what the listing says and what was asked for, never who's looking. */
function why(game) {
  const reasons = [];
  if (game.soon !== undefined) reasons.push("it starts soon");
  if (free(game)) reasons.push("it has a free chair");
  const met = [...asked.needs].filter((need) => game.access.includes(need));
  if (met.length) reasons.push(`it has ${met.map((need) => `“${ACCESS[need][0]}”`).join(" and ")}`);
  if (!reasons.length) return "Why it's here: nothing better matched what you asked for.";
  const last = reasons.pop();
  return `Why it's here: ${reasons.length ? `${reasons.join(", ")} and ${last}` : last}.`;
}

function link(game) {
  return h("a", { href: `#${game.id}` }, game.title);
}

function place(game) {
  return game.where === "online" ? `Online. ${game.how}` : `In person. ${game.area}`;
}

function invite(game, first) {
  return h(
    "li",
    { class: `invite${first ? " first" : ""}${game.soon === undefined ? "" : " soon"}` },
    h("div", { class: "ring" }, circle(game), h("p", { class: "seats" }, seatsInWords(game))),
    h(
      "div",
      { class: "words" },
      h("p", { class: "when" }, startsIn(game)),
      h("h3", {}, link(game)),
      h("p", { class: "what" }, `${game.game}. ${runBy(game)}.`),
      h("p", { lang: game.lang }, game.pitch),
      h("p", { class: "what" }, `${place(game)}.${game.price ? ` ${game.price} to play.` : ""}`),
      h("p", { class: "what" }, `${game.audience}. ${game.level}. In ${game.language}.`),
      tags(game),
      first && h("p", { class: "why" }, why(game)),
    ),
  );
}

function circles(games, first = games[0]) {
  const days = [...new Set(games.map((game) => game.day))];
  return days.map((day) =>
    h(
      "section",
      { "aria-label": day },
      h("h2", {}, day),
      h(
        "ul",
        { class: "invites" },
        games.filter((game) => game.day === day).map((game) => invite(game, game === first)),
      ),
    ),
  );
}

/** Tonight laid out along the clock, so it's plain which games overlap. */
function evening(games) {
  const from = 7;
  const till = 12;
  const tonight = games.filter((game) => game.day === "Tonight");
  const later = games.filter((game) => game.day !== "Tonight");
  const across = (hour) => `${((hour - from) / (till - from)) * 100}%`;
  return [
    h(
      "section",
      { "aria-label": "Tonight" },
      h("h2", {}, "Tonight"),
      tonight.length === 0 && h("p", {}, "Nothing tonight that matches."),
      h(
        "div",
        { class: "clock" },
        h(
          "div",
          { class: "hours", "aria-hidden": "true" },
          [7, 8, 9, 10, 11].map((hour) =>
            h("span", { style: `inset-inline-start: ${across(hour)}` }, `${hour} pm`),
          ),
        ),
        h(
          "ul",
          { class: "lanes" },
          tonight.map((game) =>
            h(
              "li",
              {
                style: `--from: ${across(game.at)}; --long: ${(game.hours / (till - from)) * 100}%`,
              },
              h("span", { class: "burn", "aria-hidden": "true" }),
              h(
                "div",
                { class: "lane" },
                h("h3", {}, link(game)),
                h("p", {}, `${game.time}, about ${long(game)}. ${game.game}.`),
                h("p", { class: "seats" }, seatsInWords(game)),
              ),
            ),
          ),
        ),
      ),
    ),
    later.length > 0 && circles(later, null),
  ].flat();
}

function long(game) {
  const minutes = game.hours * 60;
  return minutes < 60 ? `${minutes} minutes` : count(game.hours, "hour", "hours");
}

function list(games) {
  const heads = ["Game", "Starts", "Chairs", "Where", "Accessibility"];
  return [
    h(
      "div",
      { class: "scroll", tabindex: "0", role: "region", "aria-label": "Games" },
      h(
        "table",
        {},
        h(
          "thead",
          {},
          h(
            "tr",
            {},
            heads.map((head) => h("th", { scope: "col" }, head)),
          ),
        ),
        h(
          "tbody",
          {},
          games.map((game) =>
            h(
              "tr",
              {},
              h("th", { scope: "row" }, link(game), h("span", {}, `${game.game}. ${runBy(game)}.`)),
              h("td", {}, startsIn(game)),
              h("td", {}, seatsInWords(game)),
              h("td", {}, place(game)),
              h("td", {}, game.access.map((tag) => ACCESS[tag][0]).join(", ")),
            ),
          ),
        ),
      ),
    ),
  ];
}

function matching() {
  return GAMES.filter(
    (game) =>
      (asked.where === "any" || game.where === asked.where) &&
      (asked.when === "any" || game.day === asked.when) &&
      (asked.chair === "any" || free(game) > 0) &&
      [...asked.needs].every((need) => game.access.includes(need)),
  );
}

const LAYOUTS = { circles, evening, list };

function showGames(tell) {
  const games = matching();
  const found = document.getElementById("found");
  const words = games.length
    ? `${count(games.length, "game", "games")} to sit down at`
    : "No games match";
  document.getElementById("how-many").textContent = words;
  if (tell) said.textContent = words;
  found.replaceChildren(
    ...(games.length
      ? LAYOUTS[layout](games).filter(Boolean)
      : [
          h(
            "p",
            { class: "none" },
            "Nobody has lit that fire yet. Ask for a little less, or start a game of your own.",
          ),
        ]),
  );
}

function pick(name, label, options) {
  const change = (event) => {
    asked[name] = event.target.value;
    showGames(true);
  };
  return h(
    "select",
    { "aria-label": label, onchange: change },
    options.map(([value, words]) => h("option", { value, selected: asked[name] === value }, words)),
  );
}

function need(tag) {
  const change = (event) => {
    if (event.target.checked) asked.needs.add(tag);
    else asked.needs.delete(tag);
    showGames(true);
  };
  return h(
    "label",
    {},
    h("input", { type: "checkbox", checked: asked.needs.has(tag), onchange: change }),
    ACCESS[tag][0],
  );
}

function directory() {
  document.title = "Find a game";
  main.replaceChildren(
    h("header", { class: "dusk" }, skyline(), h("h1", {}, "Who’s got a chair free?")),
    h(
      "form",
      {
        class: "ask",
        "aria-label": "Choose which games to see",
        onsubmit: (event) => event.preventDefault(),
      },
      h(
        "p",
        { class: "sentence" },
        "Show me ",
        pick("where", "Where", [
          ["any", "all"],
          ["online", "online"],
          ["in-person", "in-person"],
        ]),
        " games ",
        pick("when", "When", [
          ["any", "any day"],
          ["Tonight", "tonight"],
          ["Tomorrow", "tomorrow"],
          ["Saturday", "on Saturday"],
        ]),
        " with ",
        pick("chair", "Chairs", [
          ["any", "or without a free chair"],
          ["free", "a free chair"],
        ]),
        ".",
      ),
      h("fieldset", {}, h("legend", {}, "And I need"), Object.keys(ACCESS).map(need)),
    ),
    h("p", { id: "how-many", class: "how-many" }),
    h("div", { id: "found" }),
  );
  showGames(false);
}

const JOINING = {
  instant: [
    "Pull up a chair",
    "You're in as soon as you sit down.",
    "You're in. We'll remind you before it starts.",
  ],
  request: [
    "Ask for a chair",
    "Whoever runs it reads your answer and says yes or no.",
    "Asked. We'll tell you when they answer.",
  ],
  wait: [
    "Join the waitlist",
    "If someone leaves, the next person waiting is offered the chair.",
    "You're on the waitlist, fourth in line.",
  ],
};

function joining(game) {
  const [button, what, done] = JOINING[free(game) ? game.join : "wait"];
  const send = (event) => {
    event.preventDefault();
    const sent = h("p", { class: "sent", tabindex: "-1" }, done);
    event.target.replaceWith(sent);
    sent.focus();
  };
  return h(
    "form",
    { class: "join", "aria-labelledby": "join", onsubmit: send },
    h(
      "h2",
      { id: "join" },
      free(game) ? `${count(free(game), "chair is", "chairs are")} free` : "Every chair is taken",
    ),
    h("p", {}, what),
    game.join === "request" && [
      h("label", { for: "played" }, `Have you played ${game.game} before?`),
      h("input", { id: "played", type: "text", autocomplete: "off" }),
    ],
    h("label", { for: "note" }, "Anything they should know (optional)"),
    h("textarea", { id: "note", rows: "3", "aria-describedby": "note-who" }),
    h(
      "p",
      { id: "note-who", class: "hint" },
      `Only ${game.runs ?? game.host} sees this. You could say you're new, or that you need extra time.`,
    ),
    h("button", { type: "submit" }, button),
    game.price &&
      h("p", { class: "hint" }, `It costs ${game.price}, paid on the organiser's own site.`),
  );
}

function listing(game) {
  document.title = `${game.title}: find a game`;
  const facts = [
    ["Starts", `${startsIn(game)}. ${game.repeats ?? "Just this once"}.`],
    ["Lasts", `About ${long(game)}`],
    ["Game", `${game.game}. ${game.setup}.`],
    [
      "Where",
      game.where === "online"
        ? place(game)
        : `${place(game)}. You get the address once you have a chair.`,
    ],
    ["Run by", `${runBy(game)}, for ${game.group}.`],
    ["Who it's for", `${game.audience}. ${game.level}.`],
    ["Language", game.language],
  ];
  main.replaceChildren(
    h("p", { class: "back" }, h("a", { href: "#" }, "Back to all games")),
    h(
      "article",
      { class: `page${game.soon === undefined ? "" : " soon"}` },
      h(
        "header",
        {},
        h("p", { class: "when" }, startsIn(game)),
        h("h1", {}, game.title),
        h("p", { class: "pitch", lang: game.lang }, game.pitch),
      ),
      h("div", { class: "ring" }, circle(game), h("p", { class: "seats" }, seatsInWords(game))),
      h(
        "div",
        { class: "about" },
        h("h2", {}, "About the game"),
        h(
          "dl",
          {},
          facts.map(([name, words]) => h("div", {}, h("dt", {}, name), h("dd", {}, words))),
        ),
        h("h2", {}, "Playing comfortably"),
        h(
          "ul",
          { class: "comfort" },
          game.access.map((tag) =>
            h("li", {}, h("strong", {}, ACCESS[tag][0]), h("span", {}, ACCESS[tag][1])),
          ),
        ),
        h(
          "p",
          { class: "hint" },
          "Need something that isn't here? Say so when you ask for a chair.",
        ),
        h("p", {}, h("a", { href: `#${game.id}` }, "Report this listing")),
      ),
      joining(game),
    ),
  );
}

function show(moved) {
  const game = GAMES.find((one) => one.id === location.hash.slice(1));
  if (location.hash === "#main") return;
  if (game) listing(game);
  else directory();
  if (moved) {
    window.scrollTo(0, 0);
    main.focus({ preventScroll: true });
  }
}

for (const input of document.querySelectorAll("[name=theme]")) {
  input.addEventListener("change", () => (document.body.className = input.value));
}
for (const input of document.querySelectorAll("[name=layout]")) {
  input.addEventListener("change", () => {
    layout = input.value;
    if (document.getElementById("found")) showGames(false);
  });
}
window.addEventListener("hashchange", () => show(true));
show(false);
