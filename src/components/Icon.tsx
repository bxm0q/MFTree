const paths = {
  home: 'M3 4h7v7H3zM14 4h7v4h-7zM3 15h7v5H3zM14 12h7v8h-7z',
  disk: 'M2 14l3-9h14l3 9v4q0 2-2 2H4q-2 0-2-2zM2 14h20M6 17h1m3 0h1',
  large: 'M5 3h10l4 4v14H5zM14 3v5h5M9 14h6m-3-3v6',
  copy: 'M9 9h12v12H9zM5 15H3V3h12v2',
  clean: 'M14 10l6-7M4 14l7-6 6 5-4 8H2l2-7ZM5 14l9 6M8 17l-2 4',
  history: 'M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v5l3 2',
  settings:
    'M9 3l.5-1h5l.7 2.5 2 1.2 2.5-.6 2.4 4.3-1.8 1.9v2l1.7 1.8-2.5 4.2-2.6-.7-1.9 1.1-.6 2.3h-5l-.7-2.5-2-1.1-2.4.6-2.4-4.2 1.8-2v-2L2 9l2.5-4.1 2.5.7 2-1.2zM16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
  folder: 'M3 5h7l2 2h9v13H3zM3 10h18',
  file: 'M5 3h9l5 5v13H5zM14 3v6h5',
  refresh: 'M20 10a8.5 8.5 0 1 0 0 5M20 4v6h-6',
  arrow: 'M5 12h14m-6-6 6 6-6 6',
  up: 'M12 20V4M5 11l7-7 7 7',
  next: 'M9 6l6 6-6 6',
  close: 'M6 6l12 12M6 18 18 6',
  panel: 'M3 4h18v16H3zM9 4v16',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  bin: 'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15m-8 4v7m4-7v7',
  map: 'M3 4h18v16H3zM13 4v16m0-9h8',
  more: 'M5 12h.1m6.9 0h.1m6.9 0h.1',
  scan: 'M3 9V4h5m8 0h5v5m0 6v5h-5m-8 0H3v-5m0-3h18',
  add: 'M12 4v16M4 12h16',
  check: 'M4 12l5 5L20 6',
}
export type IconName = keyof typeof paths
export function Icon({ name, n = 17 }: { name: IconName; n?: number }) {
  return (
    <svg
      width={n}
      height={n}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={name === 'more' ? 3 : 1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      <path d={paths[name]} />
    </svg>
  )
}
