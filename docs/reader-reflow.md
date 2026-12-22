# Keeping the reading position

On a Markdown reload, Verso looks for a unique passage from the top of the
old viewport in the new searchable text. If it finds one, the viewport and
an active match inside that passage follow the text. If the passage changed
or occurs more than once, Verso falls back to the logical block and offset.
Link selection and failed image lookups belong to the old document and are
cleared immediately, even if the pane is too small to draw.

Height-only changes reuse the page unless a block image can change size or
a heading crosses the minimum height for scaled text. When wrapping changes,
Verso keeps the logical anchor but releases the old page before building the
new one.

To check reload behavior, search for a unique phrase halfway through a file,
then insert paragraphs above the viewport. The phrase should stay in view.
To check resize behavior, select the Gallery link at the end of the showcase,
narrow the window until the table stacks, and widen it again. The destination
should remain visible.

## Rendering and search

Verso keeps listening for outstanding terminal replies after the first draw.
Late graphics and sizing replies can update the layout without entering the
search prompt. On reload, image cache keys include file identity and change
time, so replacing an image at the same dimensions refreshes its pixels.

Search treats both lowercase forms of Greek sigma alike. Highlighting styles
whole grapheme clusters so a match does not split accents or joined emoji.

For recognized code fences longer than 128 lines, Verso lays out searchable
text first and colors lines as they come into view. The parser caches its
progress across resizes. The first jump far into a block still needs to parse
the intervening lines to preserve multiline comments and strings.
