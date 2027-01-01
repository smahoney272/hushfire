import type {
  AskingReview,
  ThingReport,
  ReportMade,
  ReportRefusal,
  WebReport,
} from "./generated/protocol";
import type { Reporting } from "./ReportForm";

/** Sends the web form, and says what became of it. */
export const sendReport = (report: WebReport) => send("/api/reports", report);

/** Asks a moderator to allow a name or pronouns, and says what became of that. */
export const askReview = (asking: AskingReview) => send("/api/names/reviews", asking);

/** Reports a space or a group to whoever looks after it, by its path, and says what became of it. */
export const sendPlaceReport = (at: string, report: ThingReport) => send(`${at}/report`, report);

/** Reports a photo seen outside a room, and says what became of it. */
export const sendPhotoReport = (photo: string, report: ThingReport) =>
  send(`/api/photos/${photo}/report`, report);

/** Reports a game listed for everyone, and says what became of it. */
export const sendListingReport = (listing: string, report: ThingReport) =>
  send(`/api/listings/${listing}/report`, report);

/** Reports what someone wrote when they asked for a seat in a listed game, and says what became of it. */
export const sendSeatReport = (listing: string, seat: string, report: ThingReport) =>
  send(`/api/listings/${listing}/seats/${seat}/report`, report);

/** Reports a setup published for everyone, and says what became of it. */
export const sendSetupReport = (setup: string, report: ThingReport) =>
  send(`/api/setups/${setup}/report`, report);

/** Reports a listing's template published for everyone, and says what became of it. */
export const sendTemplateReport = (template: string, report: ThingReport) =>
  send(`/api/templates/${template}/report`, report);

/** Reports what a Narrator wrote about a game, and says what became of it. */
export const sendNoteReport = (note: string, report: ThingReport) =>
  send(`/api/account/notes/${note}/report`, report);

/** Reports a direct message, and says what became of it. */
export const sendMessageReport = (conversation: string, message: string, report: ThingReport) =>
  send(`/api/messages/${conversation}/of/${message}/report`, report);

/** Reports what a space's moderator wrote to a member. */
export const sendTeamMessageReport = (thread: string, message: string, report: ThingReport) =>
  send(`/api/team-messages/${thread}/of/${message}/report`, report);

async function send(
  path: string,
  report: WebReport | AskingReview | ThingReport,
): Promise<Reporting> {
  try {
    const response = await fetch(path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(report),
    });
    const body: unknown = await response.json();
    if (response.status === 201) return { kept: (body as ReportMade).report };
    return { refused: (body as Partial<ReportRefusal>).reason ?? "unavailable" };
  } catch {
    // No connection, or something other than the server answered.
    return { refused: "unavailable" };
  }
}
