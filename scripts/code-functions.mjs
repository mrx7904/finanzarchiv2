/**
 * The functions of a file for scripts/count-code.mjs, found by their heads and their braces.
 * `code` is the text with every comment and string blanked, so a brace in a string is no brace.
 */
export const OPENING = { "(": ")", "[": "]", "{": "}" };
export const CLOSING = { ")": "(", "]": "[", "}": "{" };

/** The place of the bracket that closes the one at `open`, -1 when none does. */
export function closingOf(code, open) {
  let depth = 0;
  for (let i = open; i < code.length; i += 1) {
    if (OPENING[code[i]]) depth += 1;
    else if (CLOSING[code[i]] && (depth -= 1) === 0) return i;
  }
  return -1;
}

/** The place of the bracket that opens the one at `close`, -1 when none does. */
function openingOf(code, close) {
  let depth = 0;
  for (let i = close; i >= 0; i -= 1) {
    if (CLOSING[code[i]]) depth += 1;
    else if (OPENING[code[i]] && (depth -= 1) === 0) return i;
  }
  return -1;
}

function skipSpace(code, from) {
  let i = from;
  while (i < code.length && /\s/.test(code[i])) i += 1;
  return i;
}

/** The place after the generics that begin at `from` ("<T: Fn() -> U>"), `from` itself when none begin there. */
function afterGenerics(code, from) {
  if (code[from] !== "<") return from;
  let depth = 0;
  for (let i = from; i < code.length; i += 1) {
    if (code[i] === "<") depth += 1;
    else if (code[i] === ">" && code[i - 1] !== "-" && code[i - 1] !== "=" && (depth -= 1) === 0) return i + 1;
  }
  return from;
}

/** The arguments between two brackets, cut at the commas that stand in no bracket of their own. */
function argumentsOf(code, open, close) {
  const found = [];
  let depth = 0;
  let start = open + 1;
  for (let i = open + 1; i < close; i += 1) {
    const char = code[i];
    if (OPENING[char] || char === "<") depth += 1;
    else if (CLOSING[char] || (char === ">" && code[i - 1] !== "-" && code[i - 1] !== "=")) depth -= 1;
    else if (char === "," && depth === 0) {
      found.push(code.slice(start, i));
      start = i + 1;
    }
  }
  found.push(code.slice(start, close));
  return found.map((one) => one.trim()).filter((one) => one !== "" && !/^&?\s*('\w+\s+)?(mut\s+)?self\b/.test(one));
}

/**
 * The head of a block that is a branch or a loop. In Rust an `if` or a `match` may stand inside an expression
 * (`let x = if ..`); in the window it is the first word of its statement after a label or a `case`, so a word in the
 * text of an element is none.
 */
const BRANCHES = {
  rust: /\b(if|else|match|for|while|loop)\b/,
  script: /^\s*(?:(?:case\s[^:]*|default|[\w$]+)\s*:\s*)?(if|else|for|while|do|switch|try|catch|finally)\b/,
};
/** The head of a block that belongs to a closure of Rust: its arguments `|x|` begin the head, or follow `=`, `(`, `,` or `move`. */
const RUST_CLOSURE = /(?:^|[=(,]|\bmove)\s*\|[^|]*\|/;

/** How far back the head of a block is searched, in characters. */
const HEAD_REACH = 2000;
/** How far back the name or the attributes of a function are searched, in characters. */
const NAME_REACH = 200;
/** How far back the arguments of an arrow are searched, in characters. */
const ARROW_REACH = 400;
/** How far back `function` is searched before the name of a method, in characters. */
const KEYWORD_REACH = 12;

/** What stands before the brace at `at` since its statement began: back to a ";", a brace or an open bracket. */
function headOf(code, at) {
  let depth = 0;
  let from = at - 1;
  for (; from >= 0 && at - from < HEAD_REACH; from -= 1) {
    const char = code[from];
    if (char === ")" || char === "]") depth += 1;
    else if (char === "(" || char === "[") depth -= 1;
    if (depth < 0 || (depth === 0 && (char === ";" || char === "{" || char === "}"))) break;
  }
  const head = code.slice(from + 1, at);
  const arrow = head.lastIndexOf("=>");
  return arrow === -1 ? head : head.slice(arrow + 2);
}

/**
 * How deep the branches and loops of the body between `open` and `close` stand in each other. A struct and an object
 * are no step, and a closure and a function inside it are left out: `inner` holds the places of the braces that open
 * the bodies of the functions of the file, and a closure of Rust is told by its head.
 */
export function depthOf(code, { open, close }, language, inner) {
  const steps = [];
  let deepest = 0;
  let depth = 0;
  for (let i = open + 1; i < close; i += 1) {
    if (code[i] === "{") {
      const head = headOf(code, i);
      if (inner.has(i) || (language === "rust" && RUST_CLOSURE.test(head.trim()))) {
        const end = closingOf(code, i);
        if (end === -1) break;
        i = end;
        continue;
      }
      const step = BRANCHES[language].test(head);
      steps.push(step);
      if (step) deepest = Math.max(deepest, (depth += 1));
    } else if (code[i] === "}" && steps.pop()) {
      depth -= 1;
    }
  }
  return deepest;
}

/**
 * The brackets of the arguments that open at `open`, the brace of the body after them and the brace that closes it,
 * null for a head without a body.
 */
function bodyOf(code, open) {
  const close = code[open] === "(" ? closingOf(code, open) : -1;
  const body = close === -1 ? -1 : bodyAfter(code, close + 1);
  const end = body === -1 ? -1 : closingOf(code, body);
  return end === -1 ? null : { close, body, end };
}

/** The place of the brace that opens the body after a head that ends at `from`, -1 for a head without a body. */
function bodyAfter(code, from) {
  let depth = 0;
  for (let i = from; i < code.length; i += 1) {
    const char = code[i];
    if (char === "(" || char === "[") depth += 1;
    else if (char === ")" || char === "]") depth -= 1;
    else if (depth === 0 && char === ";") return -1;
    else if (depth === 0 && char === "{") return i;
  }
  return -1;
}

function rustFunctions(code) {
  const found = [];
  for (const match of code.matchAll(/\bfn\s+([A-Za-z_]\w*)/g)) {
    const open = afterGenerics(code, skipSpace(code, match.index + match[0].length));
    const brackets = bodyOf(code, open);
    if (!brackets) continue;
    const { close, body, end } = brackets;
    const head = code.slice(Math.max(0, match.index - NAME_REACH), match.index);
    const test = /#\[(?:\w+::)?test\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\s+)?(?:async\s+)?$/.test(head);
    found.push({ name: match[1], start: match.index, body, end, arguments: argumentsOf(code, open, close).length, test });
  }
  return found;
}

const NO_NAME_OF_A_METHOD = new Set(
  ["if", "for", "while", "switch", "catch", "with", "return", "typeof", "function", "await", "new", "do", "else", "super"],
);

function namedFunctions(code) {
  const found = [];
  for (const match of code.matchAll(/\bfunction\b\s*\*?\s*([\w$]*)\s*/g)) {
    const open = afterGenerics(code, match.index + match[0].length);
    const brackets = bodyOf(code, open);
    if (!brackets) continue;
    const { close, body, end } = brackets;
    const name = match[1] || "(function)";
    found.push({ name, start: match.index, body, end, arguments: argumentsOf(code, open, close).length });
  }
  return found;
}

/** What may stand before a brace that opens an object type rather than a body: `: {`, `| {`, `& {`. */
const BEFORE_A_TYPE = new Set([":", "|", "&"]);

/**
 * The place of the brace that opens the body of a method whose arguments close before `from`, past its return type
 * (`): Promise<{ id: number }> {`), -1 when what follows is no body.
 */
function bodyAfterReturnType(code, from) {
  const colon = skipSpace(code, from);
  if (code[colon] !== ":") return colon;
  let depth = 0;
  let last = ":";
  for (let i = colon + 1; i < code.length; i += 1) {
    const char = code[i];
    if (/\s/.test(char)) continue;
    // The body stands after a space, where the "${" of a template that follows a ternary does not.
    if (depth === 0 && char === "{" && /\s/.test(code[i - 1]) && !BEFORE_A_TYPE.has(last)) return i;
    if (OPENING[char] || char === "<") depth += 1;
    else if (CLOSING[char] || (char === ">" && code[i - 1] !== "=")) depth -= 1;
    else if (depth === 0 && (";,?".includes(char) || (char === "=" && code[i + 1] !== ">"))) return -1;
    if (depth < 0) return -1;
    last = char;
  }
  return -1;
}

function methods(code) {
  const found = [];
  for (const match of code.matchAll(/(?<![.\w$])([A-Za-z_$][\w$]*)\s*\(/g)) {
    const open = match.index + match[0].length - 1;
    const close = closingOf(code, open);
    const body = close === -1 ? -1 : bodyAfterReturnType(code, close + 1);
    const before = code.slice(Math.max(0, match.index - KEYWORD_REACH), match.index);
    if (code[body] !== "{" || NO_NAME_OF_A_METHOD.has(match[1]) || /\bfunction\s*\*?\s*$/.test(before)) continue;
    const end = closingOf(code, body);
    if (end === -1) continue;
    found.push({ name: match[1], start: match.index, body, end, arguments: argumentsOf(code, open, close).length });
  }
  return found;
}

/** The brackets of the arguments that end before the arrow at `arrow`, null for one bare name. */
function arrowArguments(code, arrow) {
  const before = code.slice(Math.max(0, arrow - ARROW_REACH), arrow);
  const typed = /\)(\s*:\s*[^(){};=]+)?\s*$/.exec(before);
  if (!typed) return null;
  const close = arrow - before.length + typed.index;
  const open = openingOf(code, close);
  if (open === -1) return null;
  // "(a): (A | B) =>": these brackets are the return type, the arguments close before its colon.
  const returned = /\)\s*:\s*$/.exec(code.slice(Math.max(0, open - ARROW_REACH), open));
  return returned ? arrowArguments(code, open - returned[0].length + 1) : { open, close };
}

function arrowName(code, start) {
  const before = code.slice(Math.max(0, start - NAME_REACH), start);
  const named = /(?:const|let|var)\s+([\w$]+)\s*(?::[^=;]+)?=\s*(?:async\s+)?(?:[\w$.]+\s*\(\s*)*(?:async\s+)?$/.exec(before);
  if (named) return named[1];
  const given = /([\w$.]+)\s*\(\s*(?:[^(){};]*,\s*)?(?:async\s+)?$/.exec(before);
  return given ? `(given to ${given[1]})` : "(arrow)";
}

/** A `describe` only groups tests: its callback is no function to hold to a length. */
function groupsTests(code, start) {
  return /\bdescribe(?:\.\w+)*\s*\(\s*[^;{}]*,\s*(?:async\s+)?$/.test(code.slice(Math.max(0, start - NAME_REACH), start));
}

function arrowFunctions(code) {
  const found = [];
  for (let arrow = code.indexOf("=>"); arrow !== -1; arrow = code.indexOf("=>", arrow + 2)) {
    const body = skipSpace(code, arrow + 2);
    if (code[body] !== "{" && code[body] !== "(") continue;
    const end = closingOf(code, body);
    const brackets = arrowArguments(code, arrow);
    const start = brackets ? brackets.open : arrow - /[\w$]*\s*$/.exec(code.slice(0, arrow))[0].length;
    if (end === -1 || groupsTests(code, start)) continue;
    const count = brackets ? argumentsOf(code, brackets.open, brackets.close).length : 1;
    found.push({ name: arrowName(code, start), start, body, end, arguments: count });
  }
  return found;
}

export function functionsOf(code, language, file) {
  if (language === "rust") return rustFunctions(code);
  if (language !== "script") return [];
  const found = [...namedFunctions(code), ...arrowFunctions(code)];
  // A method is told by "name(...) {", which the text of an element of JSX can look like.
  return file.endsWith(".tsx") ? found : [...found, ...methods(code)];
}
