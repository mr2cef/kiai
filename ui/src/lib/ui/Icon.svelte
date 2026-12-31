<script lang="ts">
  // Thin line icons (24×24, 1.5 stroke), drawn for Kiai.
  export type Name =
    | "plus"
    | "review"
    | "folder"
    | "save"
    | "sliders"
    | "chip"
    | "close"
    | "first"
    | "prev"
    | "next"
    | "last"
    | "undo"
    | "flag"
    | "pass"
    | "play"
    | "pause"
    | "volume"
    | "mute"
    | "gear"
    | "download"
    | "trash"
    | "redo"
    | "triangle"
    | "square"
    | "circle"
    | "cross"
    | "arrow"
    | "line";
  let { name, size = 16 }: { name: Name; size?: number } = $props();

  const PATHS: Record<Name, string> = {
    plus: "M12 5v14M5 12h14",
    review: "M4 19V5M4 19h16M7.5 15l3.5-4.5 3 2.5 4.5-6",
    folder:
      "M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z",
    save: "M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14",
    sliders: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
    chip: "M8 8h8v8H8zM5 10h3M5 14h3M16 10h3M16 14h3M10 5v3M14 5v3M10 16v3M14 16v3",
    close: "M6 6l12 12M18 6 6 18",
    first: "M7 6v12M17 6l-7 6 7 6",
    prev: "M15 6l-6 6 6 6",
    next: "M9 6l6 6-6 6",
    last: "M17 6v12M7 6l7 6-7 6",
    undo: "M9 7 5 11l4 4M5 11h9a5 5 0 0 1 0 10h-2",
    flag: "M6 21V4M6 4h10l-2 4 2 4H6",
    pass: "M5 12h14M14 7l5 5-5 5",
    play: "M8 5.5v13l10-6.5z",
    pause: "M9 6v12M15 6v12",
    volume:
      "M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11",
    mute: "M4 9.5h3.5L12 6v12l-4.5-3.5H4zM16 9.5l5 5M21 9.5l-5 5",
    gear: "M10.5 5.5L10.6 2.9L13.4 2.9L13.5 5.5L15.6 6.3L17.5 4.6L19.4 6.5L17.7 8.4L18.5 10.5L21.1 10.6L21.1 13.4L18.5 13.5L17.7 15.6L19.4 17.5L17.5 19.4L15.6 17.7L13.5 18.5L13.4 21.1L10.6 21.1L10.5 18.5L8.4 17.7L6.5 19.4L4.6 17.5L6.3 15.6L5.5 13.5L2.9 13.4L2.9 10.6L5.5 10.5L6.3 8.4L4.6 6.5L6.5 4.6L8.4 6.3zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6",
    download: "M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14",
    redo: "M15 7l4 4-4 4M19 11h-9a5 5 0 0 0 0 10h2",
    triangle: "M12 5l8 14H4z",
    square: "M6 6h12v12H6z",
    circle: "M5 12a7 7 0 1 0 14 0a7 7 0 1 0-14 0",
    cross: "M6 6l12 12M18 6 6 18",
    arrow: "M5 19 19 5M10 5h9v9",
    line: "M5 19 19 5",
    trash: "M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12M10.5 10.5v5M13.5 10.5v5",
  };
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    display: inline-block;
    vertical-align: -0.2em;
    flex: none;
  }
</style>
