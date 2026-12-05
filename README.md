# ansi.rs

**[Status]** Experimental

A TUI library. Includes a workspace of libraries with many related utilities:
Low-level ANSI escape code primitives, geometry, terminal operations, and more.

## Crates

| Crate                         | Description                                                                    |
|-------------------------------|--------------------------------------------------------------------------------|
| [`main`](src/)                | TUI library, renderer, app runtime.                                            |
| [`ansi`](crates/ansi)         | ANSI escape code primitives: 4/8/24-bit colors, SGR attributes, CSI sequences. |
| [`geometry`](crates/geometry) | Geometric primitives — `Point`, `Size`, `Rect`, `Edges`, `Sides`               |
| [`terminal`](crates/terminal) | Terminal operations, capability detection, event readers                       |
| [`utils`](crates/utils)       | Shared utilities                                                               |

Use `just` to run various tasks:

- `just build`
- `just run [name]`
- `just dev [name]`
- `just fmt`
- `just clean`