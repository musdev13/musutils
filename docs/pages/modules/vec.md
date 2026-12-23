# vec

Pagination, JSON table rendering, and value compaction.

## Enable

```toml
[dependencies]
```

`vec` has no inter-module dependencies.

When `vec` is enabled, its public items are re-exported at `musutils::vec::*`:

```rust
use musutils::vec::{get_page, page, json_as_table, print_json_as_table, compact_json_value, PageError, TableError};
```

## Purpose


- Pagination gets a **1-based** variant (`page`) that returns a typed `Result`, alongside the original **0-based** `get_page`.
- Table rendering gets a string-returning, layout-aware `json_as_table` that works out column widths from the data, plus the original `print_json_as_table` re-implemented on top of it.
- `compact_json_value` turns a `Value` into a short single-line string — used by `json_as_table` for cells, and useful on its own for logs and CLI output.

## Pagination

### `get_page`

```rust
pub fn get_page<T: Clone>(items: &[T], page: u32, count: u32) -> Vec<T>
```


```rust
use musutils::vec::get_page;

let v = vec![1, 2, 3, 4, 5];
assert_eq!(get_page(&v, 0, 2), vec![1, 2]);
assert_eq!(get_page(&v, 1, 2), vec![3, 4]);
```


### `page`

```rust
pub fn page<T: Clone>(items: &[T], page: u32, per_page: u32) -> Result<Vec<T>, PageError>
```

**1-based** pagination with typed errors.

- `page == 0` → `Ok(Vec::new())` (empty result). Pages are numbered starting from 1.
- `per_page == 0` → `Err(PageError::ZeroPerPage)`.
- Otherwise → `Ok(items.iter().skip((page - 1) * per_page).take(per_page).cloned().collect())`.
- The skip amount uses `saturating_mul`, so extremely large `page` / `per_page` values produce an empty result rather than a panic.
- Pages past the end produce an empty `Vec`.

```rust
use musutils::vec::page;

let v = vec![1, 2, 3, 4, 5];
assert_eq!(page(&v, 1, 2).unwrap(), vec![1, 2]);
assert_eq!(page(&v, 2, 2).unwrap(), vec![3, 4]);
assert_eq!(page(&v, 3, 2).unwrap(), vec![5]);
assert!(page(&v, 0, 2).unwrap().is_empty());
assert!(page(&v, 1, 0).is_err());
```

### `PageError`

```rust
pub enum PageError {
    ZeroPerPage,
}
```

Implements `Debug`, `Display`, `Error`. Only one variant exists: `ZeroPerPage`, returned by `page` when `per_page == 0`.

```rust
use musutils::vec::{page, PageError};

let err = page(&[1, 2, 3], 1, 0).unwrap_err();
assert!(matches!(err, PageError::ZeroPerPage));
```

## Value compaction

### `compact_json_value`

```rust
pub fn compact_json_value(v: &Value, max_len: usize) -> String
```

Turns a `serde_json::Value` into a short single-line string:

| Input | Output |
|---|---|
| `String(s)` | `s` verbatim |
| `Null` | `-` |
| `Bool` / `Number` | their text form (`true`, `42`, `3.5`) |
| `Array<all strings>` | the strings joined with `, ` (`a, b, c`) |
| `Array` of anything else, or mixed | `<len> items` (`2 items`) |
| empty array | `[]` |
| `Object` | `{<len> fields}` (`{2 fields}`) |

`max_len` truncates the result to that many **characters** (Unicode-safe), replacing the last character with `…`. `max_len == 0` disables truncation.

```rust
use musutils::vec::compact_json_value;
use serde_json::json;

assert_eq!(compact_json_value(&json!(["a", "b"]), 64), "a, b");
assert_eq!(compact_json_value(&json!([{"a": 1}, {"b": 2}]), 64), "2 items");
assert_eq!(compact_json_value(&json!({"a": 1, "b": 2}), 64), "{2 fields}");
assert_eq!(compact_json_value(&json!(null), 64), "-");
assert_eq!(compact_json_value(&json!("abcdefghij"), 5).chars().count(), 5);
```

`json_as_table` uses this function for every cell, so arrays and objects never spill raw JSON into the table.

## Table rendering

### `json_as_table`

```rust
pub fn json_as_table(json_vec: &[Value]) -> Result<String, TableError>
```

Renders a vector of JSON objects as a text table and returns it as a `String`.

Column discovery:

- The **union** of keys across **all** objects is collected, in first-encounter order across the slice.
- Non-object elements are ignored for column discovery and row rendering.

Column width:

- The width of a column is the maximum of:
  - the length of its header (in `chars`, not bytes — Unicode-safe),
  - the length of each cell rendered by [`compact_json_value`](#compact_json_value).
- The rendered cell for a missing key is `"N/A"`, which participates in width computation.

Output layout:

- Header row: headers padded to column width, joined with `" | "`.
- Separator row: `"-"` repeated to the total header width (in `chars`).
- One row per object, cells padded to column width, joined with `" | "`.
- A second separator row identical to the first.
- No trailing newline after the final separator.

Cell rendering:

- Every value goes through `compact_json_value(v, 64)`, so strings appear verbatim, arrays appear as `a, b, c` or `N items`, objects as `{N fields}`, `null` as `-`.
- The result is truncated to 64 characters with `…`.
- Line breaks and tabs in cells and headers are shown as spaces, so each object takes one line.

Errors:

- `TableError::Empty` when `json_vec` is empty.
- `TableError::NoFields` when no element is an object or all objects are empty.

```rust
use musutils::vec::json_as_table;
use serde_json::json;

let data = vec![
    json!({"a": 1, "b": "x"}),
    json!({"a": 22, "b": "yy"}),
];
let table = json_as_table(&data).unwrap();
println!("{table}");
```

Unicode keys and values are measured in characters, so the separator line matches the header width even when the header contains non-ASCII text:

```rust
use musutils::vec::json_as_table;
use serde_json::json;

let data = vec![json!({"имя": "значение"})];
let table = json_as_table(&data).unwrap();
let mut lines = table.lines();
let header = lines.next().unwrap();
let sep = lines.next().unwrap();
assert_eq!(header.chars().count(), sep.chars().count());
```

### `print_json_as_table`

```rust
pub fn print_json_as_table(json_vec: &[Value])
```


- `No data to display.` for `TableError::Empty`,
- `No fields to display.` for `TableError::NoFields`.

```rust
use musutils::vec::print_json_as_table;
use serde_json::json;

print_json_as_table(&[json!({"a": 1}), json!({"a": 2})]);
```

### `TableError`

```rust
pub enum TableError {
    Empty,
    NoFields,
}
```

Implements `Debug`, `Display`, `Error`.

- `Empty` — returned when the input slice is empty.
- `NoFields` — returned when no object with at least one key is present.

```rust
use musutils::vec::{json_as_table, TableError};

assert!(matches!(json_as_table(&[]), Err(TableError::Empty)));
assert!(matches!(json_as_table(&[serde_json::json!("x")]), Err(TableError::NoFields)));
```
