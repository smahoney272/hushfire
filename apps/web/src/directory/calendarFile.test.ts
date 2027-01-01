import { describe, expect, it } from "vitest";
import { calendarOf } from "./calendarFile";
import type { ListingView } from "./generated/protocol";

const starts = Date.UTC(2027, 0, 6, 19, 30) / 1000;

const listing = (title: string, about: string): ListingView => ({
  id: "l1",
  starts_at: starts,
  says: {
    title,
    about,
    game: "werewolf",
    minutes: 90,
    seats: 12,
    narrated: true,
    talking: "either",
    experience: "new",
    taking: "instant",
    language: "en",
    comforts: [],
    questions: [],
    standby: 0,
    late: false,
    lets_go: false,
  },
  page_opens: false,
  stream_opens: false,
  live: false,
  featured: false,
  features: false,
  by: "Nia",
  space: "Night Owls",
  group: null,
  audience: "mixed",
  mine: false,
  free: 9,
  waiting: 0,
  way: "instant",
  turn: null,
  until: null,
  standby: 0,
  stands_by: false,
  still_coming: null,
  answer_by: null,
  late_to_leave: false,
  kudos: [],
  late_hours: 24,
  weeks: null,
  regular: false,
  trusted: false,
  follows: [],
  called: null,
  room: null,
  address: null,
  seat: null,
});
const file = (title: string, about = "") =>
  calendarOf({
    listings: [listing(title, about)],
    name: "Lantern Club",
    origin: "https://play.example.org",
    now: starts - 60 * 60,
  });
/** Its lines, with those that were carried on joined again. */
const lines = (text: string) => text.replaceAll("\r\n ", "").split("\r\n");

describe("a calendar file", () => {
  it("has when a game starts and ends, and where to find it", () => {
    expect(lines(file("Night of Ash", "Be kind."))).toEqual([
      "BEGIN:VCALENDAR",
      "VERSION:2.0",
      "PRODID:-//Lantern Club//Games//EN",
      "BEGIN:VEVENT",
      "UID:l1@play.example.org",
      "DTSTAMP:20270106T183000Z",
      "DTSTART:20270106T193000Z",
      "DTEND:20270106T210000Z",
      "SUMMARY:Night of Ash",
      "DESCRIPTION:Night Owls\\n\\nBe kind.\\n\\nhttps://play.example.org/games/l1",
      "URL:https://play.example.org/games/l1",
      "END:VEVENT",
      "END:VCALENDAR",
      "",
    ]);
  });

  it("reminds them as long before as they ask", () => {
    const listings = [listing("Ash; or, embers", "")];
    const origin = "https://play.example.org";
    const said = lines(calendarOf({ listings, name: "", origin, now: starts, reminds: 60 }));
    const from = said.indexOf("BEGIN:VALARM");
    expect(said.slice(from, from + 6)).toEqual([
      "BEGIN:VALARM",
      "ACTION:DISPLAY",
      "DESCRIPTION:Ash\\; or\\, embers",
      "TRIGGER:-PT60M",
      "END:VALARM",
      "END:VEVENT",
    ]);
  });

  it("says roughly where a game in person is", () => {
    const online = listing("Embers", "");
    const listings = [{ ...online, says: { ...online.says, area: "Hebden Bridge, Leeds" } }];
    const file = calendarOf({
      listings,
      name: "",
      origin: "https://play.example.org",
      now: starts,
    });
    expect(lines(file)).toContain("LOCATION:Hebden Bridge\\, Leeds");
  });

  it("says where to go, if they play and have been told", () => {
    const game = listing("Embers", "");
    const listings = [
      { ...game, says: { ...game.says, area: "Leeds" }, address: "The Lamp, 12 Quiet Lane" },
    ];
    const file = calendarOf({
      listings,
      name: "",
      origin: "https://play.example.org",
      now: starts,
    });
    expect(lines(file)).toContain("LOCATION:The Lamp\\, 12 Quiet Lane\\, Leeds");
  });

  it("can't be given lines of its own by what a listing says", () => {
    const said = lines(file("Ash; or, \\ embers", "One\r\nEND:VEVENT\nBEGIN:VALARM"));
    expect(said).toContain("SUMMARY:Ash\\; or\\, \\\\ embers");
    expect(said.filter((line) => line === "END:VEVENT")).toHaveLength(1);
    expect(said).not.toContain("BEGIN:VALARM");
  });

  it("has no line over 75 bytes, and cuts no character in two", () => {
    const title = "🔥é火".repeat(30);
    const text = file(title, "x".repeat(500));
    for (const line of text.split("\r\n")) {
      expect(new TextEncoder().encode(line).length).toBeLessThanOrEqual(75);
    }
    expect(lines(text)).toContain(`SUMMARY:${title}`);
  });
});
