export type Box = { x: number; y: number; w: number; h: number; index: number }
export function layout(weights: number[], width: number, height: number): Box[] {
  const sum = weights.reduce((a, b) => a + Math.max(0, b), 0)
  if (sum <= 0 || width <= 0 || height <= 0) return []
  const items = weights
    .map((n, index) => ({ area: (n / sum) * width * height, index }))
    .filter((i) => i.area > 0)
    .sort((a, b) => b.area - a.area)
  const boxes: Box[] = []
  let x = 0,
    y = 0,
    w = width,
    h = height,
    i = 0
  while (i < items.length && w > 0 && h > 0) {
    const vertical = w >= h
    const side = Math.min(w, h)
    const first = i
    let area = 0,
      worst = Infinity
    // Додаємо елементи в ряд, доки пропорції найвужчого прямокутника поліпшуються.
    while (i < items.length) {
      const next = area + items[i].area
      const thickness = next / side
      const score = Math.max(items[first].area / thickness ** 2, thickness ** 2 / items[i].area)
      if (score > worst) break
      worst = score
      area = next
      i++
    }
    const thickness = Math.min(area / side, Math.max(w, h))
    let cursor = 0
    for (let k = first; k < i; k++) {
      const length = k === i - 1 ? side - cursor : items[k].area / thickness
      boxes.push({
        index: items[k].index,
        x: x + (vertical ? 0 : cursor),
        y: y + (vertical ? cursor : 0),
        w: vertical ? thickness : length,
        h: vertical ? length : thickness,
      })
      cursor += length
    }
    if (vertical) {
      x += thickness
      w -= thickness
    } else {
      y += thickness
      h -= thickness
    }
  }
  return boxes
}
export function grid(width: number, height: number, cell: number) {
  const columns = Math.max(1, Math.min(500, Math.floor(width / cell)))
  const rows = Math.max(1, Math.min(Math.floor(500 / columns), Math.floor(height / cell)))
  const w = width / columns,
    h = height / rows
  return Array.from({ length: columns * rows }, (_, index) => ({
    x: (index % columns) * w,
    y: Math.floor(index / columns) * h,
    w,
    h,
    index,
  }))
}
export type Tile = { id: number | null; parent: number; size: string; name: string; ext: string | null }
export type Extension = { ext: string; size: string; count: number }
export type Tree = { root: number; path: string; size: string; tiles: Tile[]; extensions: Extension[] }
export type Region = Box & { header: number; depth: number }
const colors = [
  '#ff8814',
  '#caca0c',
  '#1ddd43',
  '#b74afa',
  '#fa386a',
  '#168bff',
  '#827bff',
  '#f915ce',
  '#ed2217',
  '#2fd0ad',
  '#00e8ef',
  '#a15a16',
  '#8bbd14',
  '#bd2868',
  '#8f5725',
  '#16d8af',
  '#536bfa',
  '#efba3e',
]
export function extensionColor(ext: string, rank: number) {
  if (!ext) return '#989898'
  if (rank >= 0 && rank < colors.length) return colors[rank]
  let hash = 0
  for (const ch of ext) hash = (Math.imul(hash, 31) + ch.charCodeAt(0)) >>> 0
  return 'hsl(' + (hash % 360) + ' 76% 52%)'
}
export function nested(tree: Tree, width: number, height: number): Region[] {
  const children = new Map<number, number[]>()
  tree.tiles.forEach((tile, index) => {
    const list = children.get(tile.parent)
    if (list) list.push(index)
    else children.set(tile.parent, [index])
  })
  const result: Region[] = []
  function place(parent: number, x: number, y: number, w: number, h: number, depth: number) {
    const ids = children.get(parent)
    if (!ids || w < 1 || h < 1) return
    const bounds = layout(
      ids.map((i) => Number(tree.tiles[i].size)),
      w,
      h,
    )
    for (const b of bounds) {
      const index = ids[b.index],
        tile = tree.tiles[index]
      const left = Math.round(x + b.x),
        top = Math.round(y + b.y)
      const width = Math.round(x + b.x + b.w) - left,
        height = Math.round(y + b.y + b.h) - top
      if (width <= 0 || height <= 0) continue
      const expand = tile.id !== null && children.has(tile.id) && width >= 4 && height >= 4 && depth < 64
      const header = expand && width >= 51 && height >= 33 ? 13 : 0
      result.push({ x: left, y: top, w: width, h: height, index, header, depth })
      if (expand && tile.id !== null) {
        const border = width >= 28 && height >= 28 ? 1 : 0
        place(
          tile.id,
          left + border,
          top + header + border,
          width - 2 * border,
          height - header - 2 * border,
          depth + 1,
        )
      }
    }
  }
  place(tree.root, 0, 0, width, height, 0)
  return result
}
