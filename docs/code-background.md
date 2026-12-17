# Code background

Verso queries OSC 11 once during startup. It blends each RGB channel
8% toward white for dark backgrounds and toward black for light ones.
Ordinary code uses the terminal foreground. Syntax colors remain unchanged.

Open `examples/showcase.md` on dark and light themes. The Rust label,
padding and wrapped lines should share one tint. Search for `main` and
resize the window to check that the match remains visible. Compare with
`--plain` to see the fallback gray.
