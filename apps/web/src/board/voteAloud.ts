/**
 * What a screen reader reads out in a vote, besides the story. The table shows every ballot as it's
 * cast, and reading each one out drowns the discussion, so how much is read is each player's choice
 * (`docs/design/voting.md`, choice 5).
 */
import type { Line, SeatId, Vote } from "@hushfire/engine";
import type { StoryTelling, VoteTelling } from "../settings/settings";

/** The story lines that tell of one player's ballot. */
const ballots: ReadonlySet<string> = new Set([
  "ballot-cast",
  "ballot-cast-for",
  "voted",
  "support-given",
]);

/** The story lines about running the game rather than what happens in it. */
const bookkeeping: ReadonlySet<string> = new Set([
  "timing-set",
  "timing-waits",
  "timing-off",
  "deadline-paused",
  "deadline-resumed",
  "deadline-extended",
  "decider-narrator",
  "decider-random",
  "decider-true-when-allowed",
  "decider-most-misleading",
  "vote-closed",
  "choice-closed",
  "poll-closed",
]);

/** The fewest ballots between one running count and the next. */
const FEWEST = 3;

/** Whether a new line is read out. A player always hears their own ballot, so they know it counted. */
export function isRead(
  { text }: Line,
  telling: VoteTelling,
  you: SeatId | undefined,
  story: StoryTelling = "all",
): boolean {
  if (story === "brief" && bookkeeping.has(text.key)) return false;
  if (telling === "every" || !ballots.has(text.key)) return true;
  const { seat } = text.details;
  return you !== undefined && typeof seat === "object" && "seat" in seat && seat.seat === you;
}

/** Where a vote has got to, for whoever is listening. */
export interface Followed {
  /** How many ballots were in when the count was last read out. */
  counted: number;
  /** Whether it was this player's turn. */
  turn: boolean;
}

/** What to read out about a vote now, in order. */
export type VoteNews =
  | "turn"
  | {
      /** Every ballot that's in, whatever it was. */
      cast: number;
      of: number;
      /** What the table can see is ahead, in a vote whose ballots it sees. */
      ahead?: { yes: number } | { seats: SeatId[]; votes: number };
      needed?: number;
    };

/** Follows a vote to where it is now, and says what's to be read out on the way. */
export function follow(
  before: Followed,
  vote: Vote | undefined,
  you: SeatId | undefined,
  telling: VoteTelling,
): { now: Followed; news: VoteNews[] } {
  if (!vote?.open) return { now: { counted: 0, turn: false }, news: [] };
  const news: VoteNews[] = [];
  const cast = vote.ballots.length;
  const of = vote.voters.length;
  // Fewer than before is another vote, or this one gone back over.
  let counted = cast < before.counted ? 0 : before.counted;
  const often = Math.max(FEWEST, Math.ceil(of / 4));
  // The last ballot brings the result, which says it all.
  if (telling !== "key" && cast < of && cast - counted >= often) {
    counted = cast;
    const ahead = leading(vote);
    news.push({
      cast,
      of,
      ...(ahead && { ahead }),
      ...(vote.needed !== undefined && { needed: vote.needed }),
    });
  }
  const turn = you !== undefined && vote.turn === you;
  if (turn && !before.turn) news.push("turn");
  return { now: { counted, turn }, news };
}

/** What's ahead, by the ballots the table can see. */
function leading({ nominee, totals }: Vote) {
  if (totals.length === 0) return undefined;
  if (nominee !== undefined) return { yes: totals.find(({ pick }) => pick === "yes")?.votes ?? 0 };
  const forSeats = totals.flatMap(({ pick, votes }) =>
    typeof pick === "object" ? [{ seat: pick.seat, votes }] : [],
  );
  const votes = Math.max(0, ...forSeats.map((total) => total.votes));
  if (votes === 0) return undefined;
  return { seats: forSeats.filter((t) => t.votes === votes).map(({ seat }) => seat), votes };
}
