/**
 * The kind of every character of a file for scripts/count-code.mjs: code, comment or string.
 * A comment is told from a string by walking the text, so "//" inside a string is no comment.
 */
export const CODE = 0;
export const COMMENT = 1;
export const STRING = 2;

const WORD = /[\w$]/;

/** Marks `kinds` from `from` up to `to` and gives `to` back. */
function mark(kinds, from, to, kind) {
  kinds.fill(kind, from, to);
  return to;
}

export function endOfLine(text, from) {
  const end = text.indexOf("\n", from);
  return end === -1 ? text.length : end;
}

/** The place after the `end` that closes what began before `from`, or the end of the text. */
function afterNext(text, end, from) {
  const found = text.indexOf(end, from);
  return found === -1 ? text.length : found + end.length;
}

/** The place after a quoted string with backslash escapes that begins at `from`, over as many lines as it has. */
function afterQuoted(text, from, quote) {
  return afterQuotedUntil(text, from, quote, false);
}

/** As `afterQuoted`, but a string that is not closed ends at the end of its line. */
function afterQuotedOnLine(text, from, quote) {
  return afterQuotedUntil(text, from, quote, true);
}

function afterQuotedUntil(text, from, quote, atLineEnd) {
  for (let i = from + 1; i < text.length; i += 1) {
    if (text[i] === "\\") i += 1;
    else if (text[i] === quote) return i + 1;
    else if (atLineEnd && text[i] === "\n") return i;
  }
  return text.length;
}

function afterNestedComment(text, from) {
  let depth = 0;
  for (let i = from; i < text.length; i += 1) {
    if (text.startsWith("/*", i)) {
      depth += 1;
      i += 1;
    } else if (text.startsWith("*/", i)) {
      depth -= 1;
      i += 1;
      if (depth === 0) return i + 1;
    }
  }
  return text.length;
}

/** How far the head of a raw string is searched for its quote, in characters: `br` and its hashes. */
const RAW_HEAD_REACH = 40;

/** The place after a raw string of Rust (r"..", r#".."#, br"..") that begins at `from`, or 0 when none begins there. */
function afterRawString(text, from) {
  const head = /^b?r(#*)"/.exec(text.slice(from, from + RAW_HEAD_REACH));
  if (!head || (from > 0 && WORD.test(text[from - 1]))) return 0;
  return afterNext(text, `"${head[1]}`, from + head[0].length);
}

/** The place after a character of Rust ('a', '\n', '\u{1F600}') that begins at `from`, or 0 for a lifetime. */
function afterCharacter(text, from) {
  if (text[from + 1] === "\\") return afterNext(text, "'", from + 3);
  const width = text.codePointAt(from + 1) > 0xffff ? 2 : 1;
  return text[from + 1 + width] === "'" ? from + width + 2 : 0;
}

function kindsOfRust(text) {
  const kinds = new Uint8Array(text.length);
  for (let i = 0; i < text.length; ) {
    const raw = text[i] === "r" || text[i] === "b" ? afterRawString(text, i) : 0;
    const character = text[i] === "'" ? afterCharacter(text, i) : 0;
    if (text.startsWith("//", i)) i = mark(kinds, i, endOfLine(text, i), COMMENT);
    else if (text.startsWith("/*", i)) i = mark(kinds, i, afterNestedComment(text, i), COMMENT);
    else if (raw) i = mark(kinds, i, raw, STRING);
    else if (text[i] === '"') i = mark(kinds, i, afterQuoted(text, i, '"'), STRING);
    else if (character) i = mark(kinds, i, character, STRING);
    else i += 1;
  }
  return kinds;
}

const BEFORE_A_PATTERN = new Set(["(", ",", "=", ":", "[", "!", "&", "|", "?", "{", ";", "+", "-", "*", "%", "~", "^"]);

/** Whether a slash at `at` begins a regular expression: nothing or an operator stands before it, never a value. */
function beginsPattern(text, kinds, at) {
  if (text[at + 1] === ">") return false;
  let before = at - 1;
  while (before >= 0 && (kinds[before] === COMMENT || /\s/.test(text[before]))) before -= 1;
  if (before >= 0 && kinds[before] === STRING) return false;
  if (before < 0 || BEFORE_A_PATTERN.has(text[before]) || text.startsWith("=>", before - 1)) return true;
  return /\b(return|typeof|case|of|in)$/.test(text.slice(Math.max(0, before - 6), before + 1));
}

function afterPattern(text, from) {
  let inClass = false;
  for (let i = from + 1; i < text.length && text[i] !== "\n"; i += 1) {
    if (text[i] === "\\") i += 1;
    else if (text[i] === "[") inClass = true;
    else if (text[i] === "]") inClass = false;
    else if (text[i] === "/" && !inClass) return i + 1;
  }
  return from + 1;
}

/** The place where the text of a template literal stops: after its backtick, or after the "${" of a value. */
function afterTemplateText(text, from) {
  for (let i = from; i < text.length; i += 1) {
    if (text[i] === "\\") i += 1;
    else if (text[i] === "`") return { end: i + 1, value: false };
    else if (text.startsWith("${", i)) return { end: i + 2, value: true };
  }
  return { end: text.length, value: false };
}

function kindsOfScript(text) {
  const kinds = new Uint8Array(text.length);
  const openBracesPerValue = [];
  const template = (from, start) => {
    const { end, value } = afterTemplateText(text, start);
    mark(kinds, from, value ? end - 2 : end, STRING);
    if (value) openBracesPerValue.push(0);
    return end;
  };
  for (let i = 0; i < text.length; ) {
    const char = text[i];
    // "http://" in the text of an element is an address, no comment.
    if (text.startsWith("//", i) && text[i - 1] !== ":") i = mark(kinds, i, endOfLine(text, i), COMMENT);
    else if (text.startsWith("/*", i)) i = mark(kinds, i, afterNext(text, "*/", i + 2), COMMENT);
    else if (char === '"' || char === "'") i = mark(kinds, i, afterQuotedOnLine(text, i, char), STRING);
    else if (char === "`") i = template(i, i + 1);
    else if (char === "/" && beginsPattern(text, kinds, i)) i = mark(kinds, i, afterPattern(text, i), STRING);
    else if (char === "}" && openBracesPerValue.at(-1) === 0) {
      openBracesPerValue.pop();
      i = template(i + 1, i + 1);
    } else {
      if (openBracesPerValue.length > 0 && char === "{") openBracesPerValue[openBracesPerValue.length - 1] += 1;
      if (openBracesPerValue.length > 0 && char === "}") openBracesPerValue[openBracesPerValue.length - 1] -= 1;
      i += 1;
    }
  }
  return kinds;
}

/** A language with one kind of comment and plain strings: CSS, TOML, HTML. */
function kindsOfPlain(text, { line, open, close, quotes }) {
  const kinds = new Uint8Array(text.length);
  for (let i = 0; i < text.length; ) {
    if (line && text.startsWith(line, i)) i = mark(kinds, i, endOfLine(text, i), COMMENT);
    else if (open && text.startsWith(open, i)) i = mark(kinds, i, afterNext(text, close, i + open.length), COMMENT);
    else if (quotes.includes(text[i])) i = mark(kinds, i, afterQuotedOnLine(text, i, text[i]), STRING);
    else i += 1;
  }
  return kinds;
}

const PLAIN = {
  css: { open: "/*", close: "*/", quotes: ['"', "'"] },
  toml: { line: "#", quotes: ['"', "'"] },
  html: { open: "<!--", close: "-->", quotes: [] },
};

export function kindsOf(text, language) {
  if (language === "rust") return kindsOfRust(text);
  if (language === "script") return kindsOfScript(text);
  return kindsOfPlain(text, PLAIN[language]);
}
