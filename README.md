# kum

A line-based, awk-inspired small scripting language. It aims to provide readable
syntax for looping over table/row data, conditional statements, and simple
arithmetic.

> Status: In development. Parser layers are being added incrementally.

## Planned Features

- Three-stage execution model separated by `;;` (start / loop / end)
- Line-based statement execution (separated by `;`)
- Conditional statements (`?->`, `!->`, `!?->`) and `{ ... }` blocks
- Arithmetic, comparison, logical, and text operators
- Column access via `#0`, `#1`, ..., row reference via `@`
- `$`-prefixed function calls (`$print`, ...)
- Silent empty return on undefined values (script-language behavior)

### Column Access
Fields of a table row are accessed via `#n`:

| Token | Meaning  |
|-------|----------|
| `#0`  | name     |
| `#1`  | number   |
| `#2`  | description |
| `@`   | whole row (row reference) |

### Stages
Code is split into stages by `;;`:

- `start;;loop;;end` → three stages
- `loop;;end` → no start
- `loop` → loop only

If `;;` appears inside a string (`'...'`), it is not treated as a stage separator.

### Operators

| Category | Operators | Note |
|----------|-----------|------|
| Assignment | `=` | variable definition |
| Arithmetic | `+ - / * %` | |
| Comparison | `> < >= <=` | numeric only |
| Equality | `== !=` | numeric + textual |
| Text containment | `~` (contains), `!~` (does not contain) | textual only |
| Logical | `&& \|\| !` | |
| Conditional | `?->` (if), `!->` (if false), `!?->` (not-if) | `{ ... }` block body |

### Strings
Single quotes: `'hello'`. All characters inside a string (operators, `;;`, `;`,
`#`, `@`) are treated as raw data.

### Functions
Called with a `$` prefix: `$print #0`

## Examples

Print the name of rows whose number is greater than 400:
`#1 > 400 ?-> { $print #0 }`

Find the name of the row with the largest number:
`biggest = 0 ;; #1 > biggest ?-> { biggest = #1; output = @ } ;; $print output#0`

## Architecture

Parser layers (added incrementally):

1. **Section parser** — splits into stages by `;;` (string-aware)
2. **Line parser** — splits each stage into lines by `;` (`{}` and string-aware)
3. **Statement parser** — parses if/not-if blocks and optional else blocks
4. **Expression parser** — resolves operators and precedence (planned)
5. **Evaluator** — evaluates expressions (planned)

The current parser API is available from the crate root:

```rust
use kum::{line_parser, section_parser, Sections};

let lines = line_parser("a = 1; b = 2");
let sections: Sections = section_parser("start;;loop;;end");
```

Conditional statements can be parsed with `statement_parser`:

```rust
use kum::{statement_parser, StatementKind};

let statement = statement_parser("#1 > 400 ?-> { $print #0 } -> { $print 'other' }")?;
assert_eq!(statement.kind, StatementKind::If);
```

`?->` runs the first block when the condition is true, while `!->` or `!?->`
runs it when the condition is false. Use `condition ?-> { ... } !-> { ... }`
for true/false branches; `->` is also accepted as an alias for the false
branch. The parser preserves the condition expression as text and splits each
process block into statements.

`Sections` has public `begin`, `loop_`, and `end` fields. `None` means an
optional stage does not exist; `Some(vec![])` means it exists but is empty.

## Design Decisions

- **Single string-protection rule**: inside `'...'`, no operator is special.
- **Undefined behavior**: undefined values do not error; they silently return empty/Null.
- **`!?` = not-if**, not else. The else mechanism has not been designed yet.
- **`$` prefix** separates functions from variables.

## Roadmap

- [ ] Section parser (;; splitting)
- [ ] Line parser (; splitting)
- [x] Statement parser (if/not-if/else)
- [ ] Expression parser (operators, precedence)
- [ ] Evaluator
- [ ] Functions ($print, ...)
- [ ] Else mechanism
- [ ] Syntax highlighting
