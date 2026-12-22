# Status bar

The last row shows the filename and the most recent heading at or above
the top of the reading area. Before the first heading, only the filename
appears on the left. The right side shows scroll progress and the help key.

    README.md  ›  Quick start                         12%  │  ? Help

Long labels end in an ellipsis. Narrow windows drop the section, then
the help hint, to keep progress visible. Search replaces the breadcrumb
and progress with the query and match count. While typing, long queries
scroll to keep the last complete characters and caret in view. A reload
failure takes priority over the right side until the file is readable again,
even while previewing a link. Narrow windows show a shorter warning.

## Link preview

Tab selects the first link in view or the next one below it. Shift+Tab
starts from the bottom of the view and moves backward. Both wrap around
the document. The selected label appears in reverse video and its destination
temporarily replaces the available status text. Left and Right scroll the URL
one grapheme at a time without moving the document.

Esc restores the previous status bar. Scrolling, starting a search, or
reloading the file also clears selection. Resizing keeps the link selected.
Search uses displayed labels and hostnames, excluding hidden destinations.
