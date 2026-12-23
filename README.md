# kum

A line-based, awk-inspired small scripting language. It aims to provide readable
syntax for looping over table/row data, conditional statements, and simple
arithmetic.

> Status: In development. The parser and evaluator support the features listed
> below; see the roadmap for functionality still planned.

## Planned Features

- Three-stage execution model separated by `;;` (start / loop / end)
- Line-based statement execution (separated by `;`)
- Conditional statements (`?->`, `!->`) and `{ ... }` blocks
- Arithmetic, comparison, logical, and text operators
- Column access via `@0`, `@1`, ..., row reference via `@`
- `$print` command
- Silent empty return on undefined values (script-language behavior)

### Column Access
Fields of a table row are accessed via `@n` (zero-based):

| Token | Meaning  |
|-------|----------|
| `@0`  | name     |
| `@1`  | number   |
| `@2`  | description |
| `@`   | whole row (row reference) |
| `@4`  | fifth field of the current row (zero-based index) |

The older `#n` column syntax remains supported. A saved row can be accessed
with `variable@n`, for example `saved = @; $print saved@1`.

### Stages
Code is split into stages by `;;`:

- `start;;loop;;end` → three stages
- `loop;;end` → no start
- `loop` → loop only

If `;;` appears inside a quoted string, it is not treated as a stage separator.
With two stages, the first is the loop and the second is the end stage; only
three or more stages create a begin stage. Stages after the third are ignored.
The begin and end stages run once even when the input has no rows, while the
loop runs once per input row.

### Operators

| Category | Operators | Note |
|----------|-----------|------|
| Assignment | `=` | variable definition |
| Arithmetic | `+ - / * %` | |
| Comparison | `> < >= <=` | numeric only |
| Equality | `== !=` | numeric + textual |
| Text containment | `~` (contains), `!~` (does not contain) | strings, numbers, and booleans are compared by their text |
| Logical | `&& \|\| !` | |
| Conditional | `?->` (if true), `!->` (if false) | `{ ... }` block body |

### Strings
Single or double quotes: `'hello'` or `"hello"`. Both quote styles have the
same behavior. A backslash escapes the matching quote, and the backslash is
removed; the other quote style, operators, `;;`, `;`, `#`, and `@` are treated
as raw data inside a string.

### Commands
`$print expression` is the only implemented command. Use `@n` to access field
`n` of the current row, or assign `@` to a variable to keep the whole row for
later access with `variable@n`.

### Function Calls
Function calls use parentheses and can be nested, so their returned values can
be composed inside other calls:

| Function | Argument | Result |
|----------|----------|--------|
| `$len(value)` | One string | Number of Unicode scalar values in the string (not bytes or grapheme clusters) |
| `$upper(text)` | One string | String converted using Unicode default uppercase mapping |
| `$lower(text)` | One string | String converted using Unicode default lowercase mapping |
| `$red(value)` | One printable value | Value rendered in red using ANSI terminal codes |
| `$green(value)` | One printable value | Value rendered in green using ANSI terminal codes |
| `$blue(value)`, `$yellow(value)`, `$magenta(value)`, `$cyan(value)`, `$white(value)`, `$black(value)` | One printable value | Value rendered in the named ANSI foreground color |
| `$bold(value)`, `$dim(value)`, `$italic(value)`, `$underline(value)` | One printable value | Value rendered with the named ANSI text style |

Calls return values and do not print by themselves. `$print expression` or
`$print(expression)` appends the expression's rendered value to the current
output line without adding a separator or newline. Calls made during one stage
invocation (including a loop iteration) form one line; use `$print(" ")` to add
a space between values.
Color and style functions reset their ANSI formatting after the value. They can
be nested, for example `$red($bold("warning"))`. For example, this prints the
size in red when it exceeds 1000 and green otherwise, followed by a space and
the filename:

```kum
@4 > 1000 -> { $print($red(@4)) } -> { $print($green(@4)) }; $print(" "); $print(@8)
```

`$len`, `$upper`, and `$lower` require strings; they do not implicitly convert
numbers or booleans. Passing `Null` to them propagates `Null`; passing another
unsupported value produces a type mismatch. Color and style functions render
printable values using the same display format as `$print`. Unknown function
names and calls with the wrong number of arguments are syntax errors.

## Command-line usage

Pipe rows to `kum` and provide the script as an argument:

```sh
printf 'Ada 50\nLin 150\n' | kum '@1 > 100 -> { $print @0 }'
```

Use single quotes around scripts containing `$` so the shell does not expand
`$print` as a shell variable:

```sh
ls -la | kum '$print @4'
```

You can also provide the script with `--script` (or `-e`) and select a
single-character field delimiter with `--delimiter` (or `-d`). Whitespace is
the default delimiter:

```sh
printf 'Ada,50\nLin,150\n' | kum --delimiter ',' --script '@1 > 100 -> { $print @0 }'
```

## Examples

Print the name of rows whose number is greater than 400:
`@1 > 400 ?-> { $print @0 }`

Find the name of the row with the largest number:
`biggest = 0 ;; @1 > biggest ?-> { biggest = @1; output = @ } ;; $print output@0`

## Architecture

Parser layers (added incrementally):

1. **Section parser** — splits into stages by `;;` (string-aware)
2. **Line parser** — splits each stage into lines by `;` (`{}` and string-aware)
3. **Statement parser** — parses if/not-if blocks and optional else blocks
4. **Expression parser** — builds expression trees using operator precedence
5. **Evaluator** — evaluates expressions and runs basic scripts

The current parser API is available from the crate root:

```rust
use kum::{line_parser, section_parser, Sections};

let lines = line_parser("a = 1; b = 2");
let sections: Sections = section_parser("start;;loop;;end");
```

Expressions can be parsed independently into an `Expression` tree:

```rust
use kum::{BinaryOperator, Expression, expression_parser};

let expression = expression_parser("@1 > 400 && name ~ 'kum'")?;
assert!(matches!(
    expression,
    Expression::Binary {
        operator: BinaryOperator::And,
        ..
    }
));
```

The `input` module parses one whitespace-delimited record per line by default;
`parse_input_with_delimiter` and `run_script_with_delimiter` accept an alternate
single-character delimiter. Quote fields containing spaces with single or double
quotes. The evaluator supports arithmetic, comparisons, logical and containment
operators, variables, columns, and row field access. `run_script` runs
begin/loop/end stages and supports assignments, conditionals, and `$print`:

```rust
use kum::{parse_input, run_script};

let rows = parse_input("Ada 320\nLin 510")?;
assert_eq!(rows.rows.len(), 2);

let result = run_script("@1 > 400 ?-> { $print @0 }", "Ada 320\nLin 510")?;
assert_eq!(result.output, vec!["Lin"]);
```

Blank or whitespace-only input lines are skipped. With a custom delimiter,
adjacent or trailing delimiters represent empty fields (for example, `a,,b,`
has four fields). Accessing an undefined variable or a missing column evaluates
to `Null`; printing that value emits an empty string, and ordered comparisons
with `Null` evaluate to false.

Expression precedence from highest to lowest is unary (`!`, `-`, `+`),
multiplication/division/modulo, addition/subtraction, ordered comparisons and
containment, equality, `&&`, then `||`. Parentheses override precedence.
Operators at the same level group left-to-right. String, number, boolean,
identifier, column (`@n`), and row (`@`) operands are preserved in the parsed
tree. Input columns that look numeric or boolean are converted to those types
when evaluated; other columns remain strings.

Conditional statements can be parsed with `statement_parser`:

```rust
use kum::{statement_parser, StatementKind};

let statement = statement_parser("@1 > 400 ?-> { $print @0 } -> { $print 'other' }")?;
assert_eq!(statement.kind, StatementKind::If);
```

`?->` and `->` run the first block when the condition is true, while `!->` runs
it when the condition is false. Use `condition ?-> { ... } !-> { ... }` for
true/false branches; `->` is also accepted as an alias for the false branch.
The parser preserves the condition expression as text and splits each process
block into statements.

`Sections` has public `begin`, `loop_`, and `end` fields. `None` means an
optional stage does not exist; `Some(vec![])` means it exists but is empty.

## Errors

Script syntax errors identify the character position in the affected
expression or statement, rather than reporting a misleading line number for
this one-line language. Positions are one-based and relative to the affected
expression or statement. Unterminated strings point to their opening quote;
unclosed blocks point to their opening brace.

## Design Decisions

- **String protection**: single- and double-quoted strings are supported; only
  the matching quote can be escaped with a backslash.
- **Undefined behavior**: undefined values do not error; they silently return empty/Null.
- **`!->` = not-if**; `!?->` is not supported.
- **`$` prefix** separates commands from variables.

## Roadmap

- [x] Section parser (;; splitting)
- [x] Line parser (; splitting)
- [x] Statement parser (if/not-if/else)
- [x] Expression parser (operators, precedence)
- [x] Evaluator (expressions, assignments, conditionals, and `$print`)
- [x] Function calls and built-ins
