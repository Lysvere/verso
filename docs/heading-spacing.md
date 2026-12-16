# Second-level heading spacing

Kitty reserves two terminal cells per ordinary character at scale 2,
even when the font is reduced to 1.5×. Verso groups up to four single-cell
characters of the same style and gives each full group six cells. Short
groups round up to the next pair of cells. Wide characters and multi-codepoint
graphemes keep Kitty’s automatic width.

Run `verso examples/showcase.md` in Kitty with at least 40 reading columns.
“Evening light” should occupy 20 cells instead of 26. “Field notes” stays
at 2×. Line wrapping and vertical spacing are unchanged.
