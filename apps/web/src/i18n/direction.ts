/** Which way a language is written, and keeping words written the other way in their place. */

const rightToLeft = new Set(["Adlm", "Arab", "Hebr", "Nkoo", "Rohg", "Syrc", "Thaa"]);

/** The way a language such as `ar` or `pt-BR` is written. */
export function directionOf(language: string): "ltr" | "rtl" {
  try {
    const { script = "" } = new Intl.Locale(language).maximize();
    return rightToLeft.has(script) ? "rtl" : "ltr";
  } catch {
    return "ltr";
  }
}

const strong = {
  rtl: /[\p{Script=Adlam}\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Nko}\p{Script=Hanifi_Rohingya}\p{Script=Syriac}\p{Script=Thaana}]/u,
  ltr: /[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{Script=Han}\p{Script=Hangul}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Devanagari}]/u,
};

/**
 * Words to put in a sentence. Any with letters written the other way are kept apart, so that they can't
 * reorder the sentence around them: a Hebrew name before a number, say, in English.
 */
export function placed(words: string, language: string): string {
  const other = directionOf(language) === "rtl" ? "ltr" : "rtl";
  // First strong isolate, then pop directional isolate.
  return strong[other].test(words) ? `\u2068${words}\u2069` : words;
}
