# Teal TX language

TX is an interpreted language built into Teal+. Source files use the `.TX` extension (the CLI accepts the extension case-insensitively). It combines familiar syntax ideas without claiming compatibility with Python, C++, Rust, or C#.

## Run and check

```powershell
teal tx check .\main.TX
teal tx run .\main.TX
teal tx test .\tests\basic.TX
teal tx eval 'print(2 ** 10);'

teal new hello --template tx
cd hello
teal build
teal test
teal run
```

`teal build` parses `main.TX`; it does not produce native machine code. `teal test` runs each `.TX` file directly inside the project's `tests` folder. A failing assertion or runtime error causes a nonzero command exit.

VS Code syntax highlighting and snippets are provided by the local extension in `editors/vscode-teal-tx/`. It does not provide a language server, formatter, debugger, or compiler.

## Syntax

```tx
# Hash, //, and nested /* block */ comments are accepted.
let answer: int = 42;          // immutable binding
var total: int = 0;            // mutable binding

fn square(value: int) -> int {
    return value * value;
}

struct Point {
    x: int;
    y: int;

    fn sum() -> int {
        return self.x + self.y;
    }
}

enum Color { Red, Green, Blue }

let point = Point(3, 4);
let values = [square(1), square(2), point.sum()];
let even_squares = [value for value in values if value % 2 == 0];

for value in even_squares {
    print(value);
}

let selected = "ready" if answer > 0 else "waiting";
match Color.Green {
    case Color.Red => { print("red"); }
    case _ => { print(selected); }
}

try {
    assert(answer == 42, "unexpected answer");
} catch (error) {
    print(error);
}
```

Statements end with `;`, including `return`, `break`, `continue`, `pass`, `throw`, and expression statements. Blocks use braces. Variables, parameters, and struct fields may have type annotations. Built-in annotations include `int`/`i64`, `float`/`f64`, `number`, `bool`, `string`, `array`/`list`, `tuple`, `set`, `map`/`dict`, `null`, and `any`; declared struct and enum names are also accepted.

The lexer supports identifiers, signed 64-bit integer and floating-point literals (including exponents and digit separators), quoted strings with common escapes, and source-positioned diagnostics. Values include null, booleans, numbers, strings, arrays, tuples, sets, maps, enums, structs, and functions. Operators include arithmetic, exponentiation, comparisons, assignment and compound assignment, boolean and bitwise operations, shifts, and membership with `in`. `/` performs true division.

## Standard library

The built-ins now cover output and conversion (`print`, `str`, `int`, `float`, `bool`, `type`, `repr`, `to_array`, `to_tuple`, `to_set`, `to_map`, `copy`); numeric work (`abs`, `min`, `max`, `sum`, `round`, `floor`, `ceil`, `sqrt`, `pow`, `clamp`, `is_number`, `is_finite`, `is_nan`); sequence work (`range`, `range_inclusive`, `first`, `last`, `reverse`, `sort`, `unique`, `enumerate`, `zip`, `take`, `drop`, `chunk`, `flatten`, `count`, `find`, `find_index`, `partition`, `repeat`, `all`, `any`, `filter`, `transform`, `reduce`); string work (`join`, `split`, `replace`, `trim`, `starts_with`, `ends_with`, `contains`, `chars`, `ord`, `chr`, `is_string`); collection access (`keys`, `values`, `items`, `merge`, `is_empty`, `is_array`, `is_map`, `is_set`, `is_tuple`); assertions (`assert`, `assert_eq`, `assert_ne`, `assert_approx`); and JSON (`json_encode`, `json_decode`).

Arrays provide `push`, `pop`, `clear`, `extend`, `insert`, `remove`, `contains`, `reverse`, `sort`, `unique`, `slice`, `count`, and `take`, plus the `length`, `len`, and `is_empty` properties. Sets provide `add`, `remove`, `contains`, `union`, `intersection`, `difference`, and `symmetric_difference`. Maps provide `keys`, `values`, `items`, `has`, `get`, `remove`, `clear`, `set`, `set_default`, and `merge`. Strings provide `upper`, `lower`, `trim`, `contains`, `starts_with`, `ends_with`, `replace`, `split`, `chars`, `count`, `repeat`, `is_digit`, and `is_alpha`, plus `length`, `len`, and `is_empty` properties.

`sort` orders numbers or strings and rejects incomparable values. `range` uses an exclusive end; `range_inclusive` includes its end. `to_map` accepts a map or an iterable of two-item pairs with string keys. JSON maps to TX maps and JSON arrays to TX arrays; struct fields encode as JSON objects and enum members encode as `"Enum.Variant"`. Unsupported values such as functions fail with an explicit conversion error.

## Current limitations

TX is a small standalone dialect with an interpreter, not an implementation of any source language named above. It currently has no imports/modules, package ecosystem, async/await, generators, decorators, Python-style indentation blocks, C++ templates or native compilation, Rust ownership/borrowing or macros, C# properties/events, inline assembly, or FFI. Type annotations check values at runtime and do not provide static type checking. Floating-point and collection behavior is intentionally smaller than the corresponding standard libraries in those languages. Loops, ranges, and comprehensions have a 100,000-item safety limit; function calls are limited to 64 nested levels, and repeated strings are capped at 1,000,000 bytes.

The implementation lives in `src/tx/`; focused interpreter, parser, lexer, and project tests run with `cargo test --all-targets`.
