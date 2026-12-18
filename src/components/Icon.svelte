<script lang="ts" module>
  // Small line icons drawn for this app (24px grid, 1.75 stroke).
  const PATHS = {
    plus: "M12 5v14M5 12h14",
    x: "M6 6l12 12M18 6 6 18",
    check: "M5 12.5l4.5 4.5L19 7",
    search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
    mic: "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21",
    phone:
      "M5 4h3.5l1.5 4-2 1.5a11 11 0 0 0 6.5 6.5L16 14l4 1.5V19a1.5 1.5 0 0 1-1.5 1.5A15.5 15.5 0 0 1 3.5 5.5 1.5 1.5 0 0 1 5 4z",
    message: "M4 5h16v11H9l-5 4V5z",
    voicemail: "M6.5 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM17.5 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM6.5 15.5h11",
    swap: "M4 8h13l-3-3M20 16H7l3 3",
    note: "M6 3h9l4 4v14H6V3zM14 3v5h5M9 13h7M9 17h5",
    keyboard: "M3 6h18v12H3V6zM7 10h.01M11 10h.01M15 10h.01M7 14h10",
    settings:
      "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 13.5l1.6 1.2-2 3.4-1.9-.7a7 7 0 0 1-1.7 1l-.3 2h-4l-.3-2a7 7 0 0 1-1.7-1l-1.9.7-2-3.4 1.6-1.2a7 7 0 0 1 0-3L3 9.3l2-3.4 1.9.7a7 7 0 0 1 1.7-1l.3-2h4l.3 2a7 7 0 0 1 1.7 1l1.9-.7 2 3.4-1.6 1.2a7 7 0 0 1 0 3z",
    clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2",
    flag: "M5 21V4M5 4h11l-2 4 2 4H5",
    alert: "M12 4 2.5 20h19L12 4zM12 10v4M12 17h.01",
    copy: "M9 9h11v11H9V9zM5 15H4V4h11v1",
    record: "M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10z",
    stop: "M7 7h10v10H7z",
    trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0",
    calendar: "M4 6h16v15H4V6zM4 10h16M8 3v4M16 3v4",
    moon: "M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z",
    arrow: "M5 12h14M13 6l6 6-6 6",
    sparkle: "M12 4v4M12 16v4M4 12h4M16 12h4",
    chevron: "M9 6l6 6-6 6",
    board: "M4 5h4v14H4V5zM10 5h4v9h-4V5zM16 5h4v11h-4V5z",
    branch: "M4 7h6c4 0 4 10 8 10h2M4 7h16",
    plan: "M4 6h2M4 12h2M4 18h2M9 6h11M9 12h11M9 18h11",
    lock: "M6 11h12v9H6v-9zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
    download: "M12 4v11M7 10l5 5 5-5M5 20h14",
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 16, fill = false }: { name: IconName; size?: number; fill?: boolean } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={fill ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width="1.75"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={PATHS[name]} />
</svg>
