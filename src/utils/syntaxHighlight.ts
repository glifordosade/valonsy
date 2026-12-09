export type SyntaxTokenKind =
  | 'plain'
  | 'keyword'
  | 'string'
  | 'comment'
  | 'number'
  | 'function'
  | 'type'
  | 'property'
  | 'operator'
  | 'tag'
  | 'constant'

export interface SyntaxToken {
  text: string
  kind: SyntaxTokenKind
}

type LangFamily =
  | 'js'
  | 'rust'
  | 'python'
  | 'go'
  | 'clike'
  | 'markup'
  | 'css'
  | 'json'
  | 'config'
  | 'sql'
  | 'markdown'
  | 'generic'

const KEYWORDS = new Set([
  'as', 'async', 'await', 'break', 'case', 'catch', 'class', 'const', 'continue',
  'crate', 'debugger', 'default', 'defer', 'def', 'del', 'delete', 'do', 'dyn',
  'elif', 'else', 'enum', 'except', 'export', 'extends', 'extern', 'finally',
  'fn', 'for', 'from', 'func', 'function', 'global', 'go', 'goto', 'if', 'impl',
  'import', 'in', 'instanceof', 'interface', 'is', 'lambda', 'let', 'loop',
  'match', 'mod', 'module', 'move', 'mut', 'namespace', 'new', 'nonlocal', 'not',
  'of', 'or', 'package', 'pass', 'private', 'protected', 'pub', 'public', 'raise',
  'readonly', 'ref', 'return', 'select', 'static', 'struct', 'super', 'switch',
  'throw', 'throws', 'trait', 'try', 'type', 'typeof', 'unsafe', 'use', 'using',
  'var', 'void', 'where', 'while', 'with', 'yield', 'and',
])

const SQL_KEYWORDS = new Set([
  'SELECT', 'FROM', 'WHERE', 'INSERT', 'INTO', 'VALUES', 'UPDATE', 'SET',
  'DELETE', 'CREATE', 'TABLE', 'ALTER', 'DROP', 'INDEX', 'JOIN', 'LEFT',
  'RIGHT', 'INNER', 'OUTER', 'ON', 'AS', 'AND', 'OR', 'NOT', 'NULL', 'IS',
  'IN', 'LIKE', 'ORDER', 'BY', 'GROUP', 'HAVING', 'LIMIT', 'OFFSET', 'PRIMARY',
  'KEY', 'FOREIGN', 'REFERENCES', 'DISTINCT', 'UNION', 'ALL', 'CASE', 'WHEN',
  'THEN', 'ELSE', 'END', 'BEGIN', 'COMMIT', 'ROLLBACK',
])

const CONSTANTS = new Set([
  'true', 'false', 'null', 'undefined', 'NaN', 'Infinity', 'None', 'True', 'False',
  'Some', 'None', 'Ok', 'Err', 'self', 'Self', 'this', 'iota', 'nil',
])

const BUILTIN_TYPES = new Set([
  'any', 'unknown', 'never', 'string', 'number', 'boolean', 'symbol', 'bigint',
  'object', 'void', 'bool', 'char', 'str', 'String', 'Vec', 'Option', 'Result',
  'Box', 'Rc', 'Arc', 'HashMap', 'HashSet', 'BTreeMap', 'Path', 'PathBuf',
  'i8', 'i16', 'i32', 'i64', 'i128', 'isize', 'u8', 'u16', 'u32', 'u64', 'u128',
  'usize', 'f32', 'f64', 'int', 'float', 'dict', 'list', 'tuple', 'set', 'bytes',
  'Array', 'Record', 'Partial', 'Readonly', 'Promise', 'Map', 'Set', 'Error',
  'int8', 'int16', 'int32', 'int64', 'uint8', 'uint16', 'uint32', 'uint64',
  'float32', 'float64', 'rune', 'byte', 'HTMLElement', 'HTMLInputElement',
])

export function detectLanguage(filePath?: string): LangFamily {
  if (!filePath) return 'generic'
  const lower = filePath.toLowerCase()
  const base = lower.split('/').pop() ?? lower
  if (base === 'dockerfile' || base === 'makefile' || base.endsWith('.mk')) return 'config'
  const dot = base.lastIndexOf('.')
  const ext = dot >= 0 ? base.slice(dot + 1) : ''
  switch (ext) {
    case 'ts':
    case 'tsx':
    case 'js':
    case 'jsx':
    case 'mjs':
    case 'cjs':
      return 'js'
    case 'vue':
    case 'svelte':
    case 'html':
    case 'htm':
    case 'xml':
    case 'svg':
      return 'markup'
    case 'rs':
      return 'rust'
    case 'py':
    case 'pyw':
      return 'python'
    case 'go':
      return 'go'
    case 'c':
    case 'h':
    case 'cpp':
    case 'cc':
    case 'cxx':
    case 'hpp':
    case 'cs':
    case 'java':
    case 'kt':
    case 'kts':
    case 'swift':
    case 'php':
      return 'clike'
    case 'css':
    case 'scss':
    case 'sass':
    case 'less':
      return 'css'
    case 'json':
    case 'jsonc':
    case 'json5':
      return 'json'
    case 'yaml':
    case 'yml':
    case 'toml':
    case 'ini':
    case 'conf':
    case 'env':
    case 'sh':
    case 'bash':
    case 'zsh':
    case 'fish':
    case 'gitignore':
      return 'config'
    case 'sql':
      return 'sql'
    case 'md':
    case 'markdown':
      return 'markdown'
    default:
      return 'generic'
  }
}

function isIdentStart(ch: string): boolean {
  return (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || ch === '_' || ch === '$'
}

function isIdentChar(ch: string): boolean {
  return isIdentStart(ch) || (ch >= '0' && ch <= '9')
}

function isDigit(ch: string): boolean {
  return ch >= '0' && ch <= '9'
}

function isHexDigit(ch: string): boolean {
  return isDigit(ch) || (ch >= 'a' && ch <= 'f') || (ch >= 'A' && ch <= 'F') || ch === '_'
}

function pushToken(out: SyntaxToken[], text: string, kind: SyntaxTokenKind) {
  if (!text) return
  const prev = out[out.length - 1]
  if (prev && prev.kind === kind) {
    prev.text += text
  } else {
    out.push({ text, kind })
  }
}

export function tokenizeCodeLine(line: string, filePath?: string): SyntaxToken[] {
  if (!line) return []
  const lang = detectLanguage(filePath)
  const out: SyntaxToken[] = []
  const len = line.length
  let i = 0

  // Markdown heading / blockquote quick highlight
  if (lang === 'markdown') {
    const trimmed = line.trimStart()
    if (trimmed.startsWith('#')) {
      return [{ text: line, kind: 'keyword' }]
    }
    if (trimmed.startsWith('>')) {
      return [{ text: line, kind: 'comment' }]
    }
  }

  let prevNonSpace = ''

  while (i < len) {
    const ch = line[i]
    const next = i + 1 < len ? line[i + 1] : ''

    // Whitespace
    if (ch === ' ' || ch === '\t') {
      let j = i + 1
      while (j < len && (line[j] === ' ' || line[j] === '\t')) j++
      pushToken(out, line.slice(i, j), 'plain')
      i = j
      continue
    }

    // Comments
    if (ch === '/' && next === '/') {
      pushToken(out, line.slice(i), 'comment')
      break
    }
    if (ch === '/' && next === '*') {
      const end = line.indexOf('*/', i + 2)
      if (end >= 0) {
        pushToken(out, line.slice(i, end + 2), 'comment')
        i = end + 2
        continue
      }
      pushToken(out, line.slice(i), 'comment')
      break
    }
    if (line.startsWith('<!--', i)) {
      const end = line.indexOf('-->', i + 4)
      if (end >= 0) {
        pushToken(out, line.slice(i, end + 3), 'comment')
        i = end + 3
        continue
      }
      pushToken(out, line.slice(i), 'comment')
      break
    }
    if (
      ch === '#' &&
      (lang === 'python' || lang === 'config' || lang === 'generic') &&
      !(lang === 'generic' && next === '[')
    ) {
      // C/Rust preprocessor or attribute #[...] vs # comment
      if (lang === 'generic' && /^#(include|define|ifdef|ifndef|endif|pragma)\b/.test(line.slice(i))) {
        // highlight preprocessor directive as keyword
        let j = i + 1
        while (j < len && isIdentChar(line[j])) j++
        pushToken(out, line.slice(i, j), 'keyword')
        i = j
        continue
      }
      pushToken(out, line.slice(i), 'comment')
      break
    }
    if (ch === '-' && next === '-' && lang === 'sql') {
      pushToken(out, line.slice(i), 'comment')
      break
    }

    // CSS hex colors or Rust #[attr]
    if (ch === '#' && (lang === 'css' || lang === 'markup')) {
      let j = i + 1
      while (j < len && isHexDigit(line[j]) && line[j] !== '_') j++
      if (j > i + 1) {
        pushToken(out, line.slice(i, j), 'number')
        i = j
        prevNonSpace = line[j - 1]
        continue
      }
    }

    // Strings: ", ', `
    if (ch === '"' || ch === "'" || ch === '`') {
      // Rust lifetime like `'a` or `'static` when single quote has no closing quote nearby
      if (ch === "'" && lang === 'rust') {
        let j = i + 1
        if (j < len && isIdentStart(line[j])) {
          while (j < len && isIdentChar(line[j])) j++
          if (j >= len || line[j] !== "'") {
            pushToken(out, line.slice(i, j), 'type')
            i = j
            prevNonSpace = line[j - 1]
            continue
          }
        }
      }
      const quote = ch
      let j = i + 1
      while (j < len) {
        if (line[j] === '\\' && j + 1 < len) {
          j += 2
          continue
        }
        if (line[j] === quote) {
          j++
          break
        }
        j++
      }
      const strText = line.slice(i, j)
      // Check if JSON / JS object property key: `"foo":`
      let k = j
      while (k < len && (line[k] === ' ' || line[k] === '\t')) k++
      const isKey = (lang === 'json' || lang === 'js' || lang === 'config') && line[k] === ':' && line[k + 1] !== ':'
      pushToken(out, strText, isKey ? 'property' : 'string')
      i = j
      prevNonSpace = strText[strText.length - 1] ?? quote
      continue
    }

    // HTML / Vue / JSX closing or opening tag `<tag` / `</tag`
    if (ch === '<' && (lang === 'markup' || lang === 'js')) {
      const closeSlash = next === '/'
      const startIdx = closeSlash ? i + 2 : i + 1
      if (startIdx < len && ((line[startIdx] >= 'a' && line[startIdx] <= 'z') || (line[startIdx] >= 'A' && line[startIdx] <= 'Z'))) {
        let j = startIdx
        while (j < len && (isIdentChar(line[j]) || line[j] === '-' || line[j] === '.')) j++
        pushToken(out, line.slice(i, startIdx), 'operator')
        const tagName = line.slice(startIdx, j)
        const isComponent = tagName[0] >= 'A' && tagName[0] <= 'Z'
        pushToken(out, tagName, isComponent ? 'type' : 'tag')
        i = j
        prevNonSpace = tagName[tagName.length - 1] ?? '<'
        continue
      }
    }

    // Decorators / Vue directives (`@click`, `@Component`)
    if (ch === '@' && next && isIdentStart(next)) {
      let j = i + 1
      while (j < len && (isIdentChar(line[j]) || line[j] === ':' || line[j] === '-')) j++
      pushToken(out, line.slice(i, j), lang === 'markup' ? 'property' : 'keyword')
      i = j
      prevNonSpace = line[j - 1]
      continue
    }

    // Numbers
    if (isDigit(ch) || (ch === '.' && isDigit(next))) {
      let j = i
      if (ch === '0' && (next === 'x' || next === 'X' || next === 'b' || next === 'B' || next === 'o' || next === 'O')) {
        j += 2
        while (j < len && isHexDigit(line[j])) j++
      } else {
        while (j < len && (isDigit(line[j]) || line[j] === '_')) j++
        if (j < len && line[j] === '.' && j + 1 < len && isDigit(line[j + 1])) {
          j++
          while (j < len && (isDigit(line[j]) || line[j] === '_')) j++
        }
        if (j < len && (line[j] === 'e' || line[j] === 'E')) {
          j++
          if (j < len && (line[j] === '+' || line[j] === '-')) j++
          while (j < len && isDigit(line[j])) j++
        }
      }
      // CSS units or Rust numeric suffixes (px, rem, em, vh, vw, ms, s, u32, usize, f64, %)
      let suffixEnd = j
      if (j < len && line[j] === '%') {
        suffixEnd = j + 1
      } else if (j < len && isIdentStart(line[j])) {
        let s = j
        while (s < len && isIdentChar(line[s])) s++
        suffixEnd = s
      }
      pushToken(out, line.slice(i, suffixEnd), 'number')
      i = suffixEnd
      prevNonSpace = line[suffixEnd - 1]
      continue
    }

    // Identifiers, keywords, functions, types, properties
    if (isIdentStart(ch) || (lang === 'css' && ch === '-' && next && isIdentStart(next))) {
      let j = i + 1
      while (
        j < len &&
        (isIdentChar(line[j]) || ((lang === 'css' || lang === 'markup' || lang === 'config') && line[j] === '-'))
      ) {
        j++
      }
      const word = line.slice(i, j)
      let k = j
      while (k < len && (line[k] === ' ' || line[k] === '\t')) k++
      const after = k < len ? line[k] : ''
      const afterTwo = k + 1 < len ? line.slice(k, k + 2) : ''

      let kind: SyntaxTokenKind = 'plain'
      if (lang === 'sql' && SQL_KEYWORDS.has(word.toUpperCase())) {
        kind = 'keyword'
      } else if (KEYWORDS.has(word)) {
        kind = 'keyword'
      } else if (CONSTANTS.has(word)) {
        kind = 'constant'
      } else if (BUILTIN_TYPES.has(word)) {
        kind = 'type'
      } else if (lang === 'rust' && after === '!') {
        kind = 'function'
      } else if (after === '(') {
        kind = 'function'
      } else if (
        (after === ':' && afterTwo !== '::') ||
        (lang === 'markup' && after === '=') ||
        (lang === 'css' && after === ':')
      ) {
        kind = 'property'
      } else if (lang === 'css' && word.startsWith('--')) {
        kind = 'property'
      } else if (prevNonSpace === '.') {
        kind = after === '(' ? 'function' : 'property'
      } else if (word[0] >= 'A' && word[0] <= 'Z' && /[a-z]/.test(word)) {
        kind = 'type'
      } else if (word.length > 1 && /^[A-Z0-9_]+$/.test(word)) {
        kind = 'constant'
      }

      pushToken(out, word, kind)
      i = j
      prevNonSpace = word[word.length - 1] ?? ''
      continue
    }

    // Operators and punctuation
    if ('=<>!+-*/%&|^~?:;,.(){}[]'.includes(ch)) {
      let j = i + 1
      if (
        (ch === '=' && (next === '=' || next === '>')) ||
        (ch === '!' && next === '=') ||
        (ch === '<' && (next === '=' || next === '<')) ||
        (ch === '>' && (next === '=' || next === '>')) ||
        (ch === ':' && next === ':') ||
        (ch === '-' && next === '>') ||
        (ch === '&' && next === '&') ||
        (ch === '|' && next === '|')
      ) {
        j = i + 2
        if (j < len && (line[j] === '=' || line[j] === '>')) j++
      }
      pushToken(out, line.slice(i, j), 'operator')
      i = j
      prevNonSpace = line[j - 1]
      continue
    }

    // Fallback single char
    pushToken(out, ch, 'plain')
    i++
    prevNonSpace = ch
  }

  return out
}
