// Generated from the Rust types by crates/hushfire-server/examples/typescript.rs. Don't edit.

/**
 * `POST /api/names/reviews`.
 */
export type AskingReview = { 
/**
 * Which was refused.
 */
part: Part, 
/**
 * It.
 */
text: string, 
/**
 * Why it's fine, if they want to say. At most [`Words::MOST_IN_A_ROOM`] characters.
 */
words: Words, };

/**
 * What a report says is wrong (safety.md section 4).
 */
export type Category = "abuse" | "identity-harassment" | "child-safety" | "threats" | "intimate-images" | "spam" | "cheating" | "underage" | "content-policy" | "other";

/**
 * Which of the things someone gives when they introduce themself.
 */
export type Part = "name" | "pronouns";

/**
 * The answer to a report that was kept.
 */
export type ReportMade = { 
/**
 * Its id. Whoever has it can see what was decided.
 */
report: string, };

/**
 * Why a report from the web form wasn't kept.
 */
export type ReportRefusal = { 
/**
 * Why.
 */
reason: ReportRefused, };

/**
 * Why a report wasn't kept.
 */
export type ReportRefused = "no-words" | "too-long" | "not-here" | "too-many" | "not-refused" | "unavailable";

/**
 * What someone signed in says of a thing they saw outside a room: a photo, a listing or what someone wrote when they asked for a
 * seat.
 */
export type ThingReport = { 
/**
 * What's wrong.
 */
category: Category, 
/**
 * Anything they want to add.
 */
words: Words, };

/**
 * What someone sends with the web form.
 */
export type WebReport = { 
/**
 * What's wrong.
 */
category: Category, 
/**
 * What happened, in their words.
 */
words: Words, 
/**
 * Where: a link or a name.
 */
place?: string, 
/**
 * The game pack it's about, by its fingerprint, if it's about one.
 */
pack?: string, 
/**
 * How to reply to them, if they want a reply.
 */
contact?: string, };

/**
 * What someone wrote. Its `Debug` hides it, so it can't reach the server's logs.
 */
export type Words = string;
