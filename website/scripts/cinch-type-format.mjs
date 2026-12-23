/** Pretty-print and hyperlink the canonical type schemes of checked interfaces.
 * Schemes name every library declaration in full (`data/core.List`); pages show
 * the short name and keep the identity for links. Syntax this parser does not
 * know stays escaped and readable.
 */
import { escapeHtml } from './website-tools.mjs';
const escape = (text) => escapeHtml(text, true);
const IDENTITY = /^((?:[a-z][\w-]*\/)*[a-z][\w-]*)\.(.+)$/;
const QUALIFIED = /(?:[a-z][\w-]*\/)+[a-z][\w-]*\.([A-Za-z_][\w'-]*[!?]?|[^\w\s(),.[\]{}]+)/gu;
const LEXEME = new RegExp([
  String.raw`(?<space>\s+)`,
  String.raw`(?<qualified>(?:[a-z][\w-]*\/)+[a-z][\w-]*\.(?:[A-Za-z_][\w'-]*[!?]?|[^\w\s(),.[\]{}]+))`,
  String.raw`(?<word>[\p{L}_](?:[\p{L}\p{N}_'!?]|-(?=[\p{L}\p{N}_])|\.(?=[\p{L}_]))*)`,
  String.raw`(?<number>-?\p{N}[\p{L}\p{N}_.]*)`,
  String.raw`(?<string>"(?:[^"\\]|\\.)*")`,
  String.raw`(?<mult>%\w+)`,
  String.raw`(?<mark>->|=>|[(),.[\]{}]|[:|](?![^\w\s()[\]{}]))`,
  String.raw`(?<operator>[^\p{L}\p{N}\s(),[\]{}_"]+)`,
].join('|'), 'uy');

const BINDERS = new Set(['forall', 'Sigma']);

/** Split `data/core.List` into its module and name; builtins have no module. */
export function split_identity(identity) {
  const match = IDENTITY.exec(identity);
  return match ? { module: match[1], name: match[2] } : { module: '', name: identity };
}
export const short_name = (identity) => split_identity(identity).name;

export function tokenize(text) {
  const out = [];
  LEXEME.lastIndex = 0;
  for (let match; LEXEME.lastIndex < text.length && (match = LEXEME.exec(text));) {
    const [kind, val] = Object.entries(match.groups).find(([, value]) => value !== undefined);
    if (kind !== 'space') out.push({ kind: kind === 'mark' ? val : BINDERS.has(val) ? 'binder' : kind, val });
  }
  return out;
}

class Parser {
  constructor(tokens) { this.tokens = tokens; this.pos = 0; }
  kind(kind, offset = 0) { return this.tokens[this.pos + offset]?.kind === kind; }
  next() { return this.tokens[this.pos++]; }
  take(kind) { if (!this.kind(kind)) throw new SyntaxError(`expected ${kind}`); return this.next(); }
  parse() {
    const result = this.type();
    if (this.pos !== this.tokens.length) throw new SyntaxError('trailing input');
    return result;
  }
  type() {
    if (this.kind('binder')) return this.binder();
    const lhs = this.operators();
    if (this.kind('=>')) { this.next(); return ['qual', lhs, this.type()]; }
    const mult = this.kind('mult') ? this.next().val : null;
    if (this.kind('->')) { this.next(); return ['arrow', mult, lhs, this.type()]; }
    if (mult) throw new SyntaxError('multiplicity without an arrow');
    return lhs;
  }
  binder() {
    const keyword = this.next().val;
    const binders = [];
    while (!this.kind('.')) {
      if (this.kind('word')) { binders.push([this.next().val, null, false]); continue; }
      const implicit = this.kind('{');
      this.take(implicit ? '{' : '(');
      const name = this.take('word').val;
      this.take(':');
      binders.push([name, this.type(), implicit]);
      this.take(implicit ? '}' : ')');
    }
    this.next();
    return ['forall', binders, this.type(), keyword];
  }
  operators() {
    const items = [this.application()];
    while (this.kind('operator') || this.kind('|') && this.pipes) { items.push(this.next().val, this.application()); }
    return items.length === 1 ? items[0] : ['operators', items];
  }
  application() {
    const row = this.kind('[') ? this.row() : null;
    const items = [];
    for (let atom; (atom = this.kind('[') ? this.row() : this.atom());) items.push(atom);
    if (row) return items.length ? ['effect', row, items.length === 1 ? items[0] : ['app', items]] : row;
    if (!items.length) throw new SyntaxError('expected a type');
    return items.length === 1 ? items[0] : ['app', items];
  }
  /** An effect row prints as written, with its names shortened. */
  row() {
    const parts = [];
    let depth = 0;
    do {
      const token = this.next();
      if (!token) throw new SyntaxError('unclosed effect row');
      if (token.kind === '[') depth++;
      else if (token.kind === ']') depth--;
      parts.push(token);
    } while (depth);
    return ['row', parts];
  }
  atom() {
    if (this.kind('(')) {
      this.next();
      if (this.kind(')')) { this.next(); return ['con', 'Unit']; }
      if (this.kind('->') && this.kind(')', 1)) { this.pos += 2; return ['raw', '(->)']; }
      const elements = [this.element()];
      while (this.kind(',')) { this.next(); elements.push(this.element()); }
      this.take(')');
      return elements.length > 1 ? ['tuple', elements] : elements[0];
    }
    if (this.kind('{')) {
      this.next();
      const binder = this.take('word').val;
      this.take(':');
      const carrier = this.type();
      this.take('|');
      const outer = this.pipes;
      this.pipes = true;
      const predicate = this.type();
      this.pipes = outer;
      this.take('}');
      return ['refine', binder, carrier, predicate];
    }
    if (this.kind('operator') && this.tokens[this.pos].val === '@' && this.kind('(', 1)) { this.next(); return ['argument', this.atom()]; }
    if (this.kind('word') || this.kind('qualified')) {
      const { val } = this.next();
      return [/^\p{Lu}/u.test(short_name(val)) ? 'con' : 'var', val];
    }
    if (this.kind('number') || this.kind('string')) return ['raw', this.next().val];
    return null;
  }
  element() {
    if (this.kind('word') && this.kind(':', 1)) {
      const name = this.next().val;
      this.next();
      return ['named', name, this.type()];
    }
    return this.type();
  }
}

const COMPOUND = new Set(['forall', 'qual', 'arrow', 'effect']);
/** Whether a node needs parentheses where it stands. */
function wrapped(node, context) {
  const [tag] = node;
  if (tag === 'named') return context !== 'element';
  if (context === 'top' || context === 'element') return false;
  if (context === 'constraint') return tag !== 'tuple';
  return COMPOUND.has(tag) || (context !== 'left' && tag === 'operators') || (context === 'argument' && tag === 'app');
}

const plain = {
  text: (text) => text, keyword: (text) => text, variable: (text) => text, operator: (text) => text,
  name: (identity) => short_name(identity),
};
const html = (links) => {
  const span = (kind) => (text) => `<span class="tok-${kind}">${escape(text)}</span>`;
  return {
    text: escape, keyword: span('keyword'), variable: span('variable'), operator: span('operator'),
    name(identity) {
      const name = short_name(identity), href = Object.hasOwn(links, identity) ? links[identity] : undefined;
      if (href) return `<a class="doc-type-link tok-constructor" href="${escape(href)}" title="${escape(identity)}">${escape(name)}</a>`;
      return span(/^\p{Lu}/u.test(name) ? 'constructor' : 'variable')(name);
    },
  };
};

function format(node, context, out) {
  const fmt = (child, ctx = 'top') => format(child, ctx, out);
  let inner;
  switch (node[0]) {
    case 'forall': {
      const binders = node[1].map(([name, kind, implicit]) => {
        const [open, close] = implicit ? '{}' : '()';
        return implicit || kind && !(kind[0] === 'con' && kind[1] === 'Type') ? `${open}${out.variable(name)}: ${fmt(kind)}${close}` : out.variable(name);
      });
      inner = `${out.keyword(node[3])} ${binders.join(' ')}. ${fmt(node[2])}`;
      break;
    }
    case 'qual': inner = `${fmt(node[1], 'constraint')} ${out.operator('=>')} ${fmt(node[2])}`; break;
    case 'arrow': inner = `${fmt(node[2], 'left')}${node[1] ? ` ${out.keyword(node[1])}` : ''} ${out.operator('->')} ${fmt(node[3], 'result')}`; break;
    case 'effect': inner = `${fmt(node[1])} ${fmt(node[2], node[2][0] === 'app' ? 'top' : 'argument')}`; break;
    case 'row': inner = effects(node[1], out); break;
    case 'refine': inner = `{ ${out.variable(node[1])}: ${fmt(node[2])} | ${fmt(node[3])} }`; break;
    case 'named': inner = `${out.variable(node[1])}: ${fmt(node[2])}`; break;
    case 'tuple': inner = `(${node[1].map((element) => fmt(element, 'element')).join(', ')})`; break;
    case 'operators': inner = node[1].map((item) => typeof item === 'string' ? out.operator(item) : fmt(item, 'operand')).join(' '); break;
    case 'app': inner = node[1].map((item) => fmt(item, 'argument')).join(' '); break;
    case 'argument': inner = `@(${fmt(node[1])})`; break;
    case 'con': inner = out.name(node[1]); break;
    case 'var': inner = node[1].includes('/') ? out.name(node[1]) : out.variable(node[1]); break;
    default: inner = out.text(node[1]);
  }
  // A result effect or arrow follows its own arrow without parentheses.
  const bare = context === 'result' && ['arrow', 'effect', 'operators'].includes(node[0]);
  return !bare && wrapped(node, context) ? `(${inner})` : inner;
}
function effects(tokens, out) {
  return tokens.map((token, index) => {
    const previous = tokens[index - 1]?.kind;
    const gap = index && !['[', '('].includes(previous) && !(previous === '.' && token.kind !== '(') && ![']', ')', ',', ':'].includes(token.kind) ? ' ' : '';
    const upper = /^\p{Lu}/u.test(short_name(token.val));
    return gap + (upper || token.kind === 'qualified' ? out.name(token.val) : token.kind === 'word' ? out.variable(token.val) : out.text(token.val));
  }).join('');
}

export function parse_type(scheme) {
  const tokens = tokenize(scheme);
  if (!tokens.length) return null;
  try { return new Parser(tokens).parse(); } catch (error) {
    if (error instanceof SyntaxError) return null;
    throw error;
  }
}
const shorten = (text) => text.trim().replace(QUALIFIED, '$1');
export function pretty_scheme(scheme) {
  const ast = parse_type(scheme);
  return ast ? format(ast, 'top', plain) : shorten(scheme);
}
export function scheme_to_html(scheme, links) {
  const ast = parse_type(scheme);
  return ast ? format(ast, 'top', html(links)) : escape(shorten(scheme));
}
export function format_type_params(params) {
  const render = (out) => (params ?? []).map(({ name, kind }) => kind === 'Type' ? out.variable(name) : `(${out.variable(name)}: ${format(parse_type(kind), 'top', out)})`).join(' ');
  return [render(plain), render(html({}))];
}
/** The class and the outermost type of an instance target, as identities. */
export function extract_instance_heads(target) {
  const ast = parse_type(target);
  const head = (node) => node?.[0] === 'con' ? node[1] : node?.[0] === 'app' ? head(node[1][0]) : null;
  return ast?.[0] === 'app' ? [head(ast[1][0]), head(ast[1][1])] : [head(ast), null];
}
/** Every type and signature a scheme names. */
export function type_names(scheme) {
  return new Set(tokenize(scheme).filter(({ kind, val }) => (kind === 'word' || kind === 'qualified') && /^\p{Lu}/u.test(short_name(val))).map(({ val }) => val));
}
