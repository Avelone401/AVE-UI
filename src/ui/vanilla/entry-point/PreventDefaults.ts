globalThis.addEventListener("keydown", function (event): void {
  // Prevent refresh
  if (event.key === "F5" || (event.ctrlKey && event.key === "r")) {
    event.preventDefault();
  }

  // Prevent closing the window (Alt+F4 / Cmd+Q on macOS)
  if ((event.altKey && event.key === "F4") || (event.metaKey && event.key === "q")) {
    event.preventDefault();
  }

  // Prevent common Ctrl/Cmd shortcuts
  if (event.ctrlKey || event.metaKey) {
    switch (event.key) {
      case "n": // New window
      case "t": // New tab
      case "w": // Close tab
      case "f": // Find
      case "g": // Find next
      case "p": // print
      case "s": // Save
      case "o": // Open file
      case "j": // downloads
      case "u": // View source
      case "tab": // Switch tabs
        event.preventDefault();
        break;
    }
  }
});

// prevent browser context menu
globalThis.addEventListener("contextmenu", (e) => e.preventDefault(), {
  capture: true,
});

// Prevent drag-and-drop (files, links, images) where the widget doesn't take it. Without the effect
// the drop could be done as a move, and the app where the file comes from would delete it.
globalThis.addEventListener("drop", (e) => e.preventDefault());
globalThis.addEventListener("dragover", (e) => {
  if (e.defaultPrevented) return;
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = "none";
});
globalThis.addEventListener("dragstart", (e) => e.preventDefault());
