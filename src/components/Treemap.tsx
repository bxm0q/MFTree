import { t } from '../lib/i18n'
import { useEffect, useMemo, useRef, useState } from 'react'
import { api, type Row } from '../lib/api'
import { size } from '../lib/format'
import { grid, nested, extensionColor, type Tree, type Tile, type Box } from '../lib/treemap'
type MapPage = { rows: Row[]; total: number; offset: number }
const scales = [16, 24, 40, 64, 100, 160, 240]

function label(ctx: CanvasRenderingContext2D, b: Box, text: string) {
  if (b.w < 38 || b.h < 11) return
  ctx.save()
  ctx.beginPath()
  ctx.rect(b.x + 2, b.y, b.w - 4, b.h)
  ctx.clip()
  ctx.fillStyle = '#fff'
  ctx.font = '11px Segoe UI'
  ctx.shadowColor = '#000'
  ctx.shadowBlur = 2
  ctx.fillText(text, b.x + 3, b.y + 10)
  ctx.restore()
}
function shade(ctx: CanvasRenderingContext2D, b: Box, folder: boolean) {
  if (b.w < 3 || b.h < 3) return
  ctx.save()
  ctx.translate(b.x, b.y)
  ctx.scale(b.w, b.h)
  const g = ctx.createRadialGradient(0.48, 0.48, 0, 0.5, 0.5, 0.71)
  g.addColorStop(0, folder ? '#ffffff09' : '#ffffff30')
  g.addColorStop(0.33, '#00000005')
  g.addColorStop(1, folder ? '#00000048' : '#00000091')
  ctx.fillStyle = g
  ctx.fillRect(0, 0, 1, 1)
  ctx.restore()
}
type Props = {
  id: number
  parent: number
  units: string
  selected?: number
  tree?: Tree
  highlight?: string
  clear: () => void
  height: number
  resize: (v: number) => void
  choose: (row: Pick<Row, 'parent' | 'id' | 'dir'>, double: boolean) => void
  notify: (s: string) => void
}
export function Treemap({
  id,
  parent,
  units,
  selected,
  choose,
  notify,
  tree,
  highlight,
  clear,
  height,
  resize,
}: Props) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [page, setPage] = useState<MapPage>()
  const [detail, setDetail] = useState(false)
  const [zoom, setZoom] = useState(2)
  const [offset, jump] = useState(0)
  const [focus, focusOn] = useState<number>()
  const [bounds, setBounds] = useState([0, 0])
  const [w, h] = bounds
  const cells = useMemo(() => grid(w, h, scales[zoom]), [w, h, zoom])
  const limit = cells.length
  const start = page?.offset ?? 0,
    total = page?.total ?? 0
  const [tip, setTip] = useState<{ tile: Tile; path: string; x: number; y: number }>()
  const [pinned, pin] = useState<Tile>()
  function go(next: number) {
    focusOn(undefined)
    jump(next)
  }
  function switchView(files: boolean) {
    setDetail(files)
    jump(0)
    focusOn(files ? selected : undefined)
    pin(undefined)
  }
  useEffect(() => {
    const c = canvas.current!
    const observer = new ResizeObserver(() => setBounds([c.clientWidth, c.clientHeight]))
    observer.observe(c)
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    let active = true
    setPage(undefined)
    setTip(undefined)
    if (detail)
      api<MapPage>('get_file_tiles', { id, parent, limit, offset, focus })
        .then((r) => {
          if (active) setPage(r)
        })
        .catch((e) => {
          if (active) notify(String(e))
        })
    return () => {
      active = false
    }
  }, [id, parent, notify, detail, limit, offset, focus])
  const tiles = useMemo<Tile[]>(
    () => (detail ? (page?.rows ?? []) : (tree?.tiles ?? [])),
    [page, tree, detail],
  )
  const boxes = useMemo(
    () =>
      detail
        ? cells.slice(0, tiles.length).map((b) => ({ ...b, header: 0, depth: 0 }))
        : tree
          ? nested(tree, w, h)
          : [],
    [detail, tree, w, h, cells, tiles],
  )
  const folders = useMemo(
    () => new Map(tree?.tiles.filter((r) => r.ext === null && r.id !== null).map((r) => [r.id, r])),
    [tree],
  )
  const colors = useMemo(
    () => new Map(tree?.extensions.map((e, i) => [e.ext, extensionColor(e.ext, i)])),
    [tree],
  )
  function path(tile: Tile) {
    if ('path' in tile) return String(tile.path)
    const parts = [tile.name || t('Інші файли й папки')]
    let p = folders.get(tile.parent)
    while (p) {
      parts.push(p.name)
      p = folders.get(p.parent)
    }
    return [tree?.path.replace(/\\$/, ''), ...parts.reverse()].join('\\')
  }
  useEffect(() => {
    pin(undefined)
  }, [selected])
  useEffect(() => {
    const c = canvas.current!
    const d = devicePixelRatio
    c.width = Math.round(w * d)
    c.height = Math.round(h * d)
    const ctx = c.getContext('2d')!
    ctx.scale(d, d)
    ctx.fillStyle = '#18191b'
    ctx.fillRect(0, 0, w, h)
    const outlines: Box[] = []
    const shades: Box[] = []
    for (const b of boxes) {
      const r = tiles[b.index]
      const folder = r.ext === null
      const color = folder
        ? r.id === null
          ? '#56595e'
          : '#38393c'
        : (colors.get(r.ext!) ?? extensionColor(r.ext!, -1))
      ctx.fillStyle = color
      ctx.fillRect(b.x, b.y, b.w, b.h)
      if (folder) {
        if (b.header || b.w > 40)
          label(ctx, b, (r.name || t('Інші файли й папки')) + ' (' + size(r.size, units) + ')')
        if (b.depth < 4 && b.h > 24 && b.w > 24)
          shades.push({ ...b, y: b.y + b.header, h: b.h - b.header })
      } else {
        shade(ctx, b, false)
        if (b.w >= 4 && b.h >= 4) {
          ctx.strokeStyle = '#0004'
          ctx.lineWidth = 0.65
          ctx.strokeRect(b.x + 0.3, b.y + 0.3, b.w - 0.6, b.h - 0.6)
        }
        if (b.w >= 60 && b.h >= 18) label(ctx, b, r.name + ' (' + size(r.size, units) + ')')
        if (highlight !== undefined && highlight !== r.ext) {
          ctx.fillStyle = '#070809be'
          ctx.fillRect(b.x, b.y, b.w, b.h)
        }
      }
      if (
        (pinned ? pinned === r : r.id === selected) ||
        (highlight !== undefined && highlight === r.ext)
      )
        outlines.push(b)
    }
    for (const b of shades) shade(ctx, b, true)
    ctx.strokeStyle = '#fff'
    for (const b of outlines) {
      ctx.lineWidth = b.w < 12 || b.h < 12 ? 1 : 2
      const gap = ctx.lineWidth / 2
      ctx.strokeRect(b.x + gap, b.y + gap, Math.max(0, b.w - 2 * gap), Math.max(0, b.h - 2 * gap))
    }
  }, [boxes, tiles, w, h, units, colors, highlight, pinned, selected])
  function hit(e: React.MouseEvent) {
    const { offsetX: x, offsetY: y } = e.nativeEvent
    for (let i = boxes.length - 1; i >= 0; i--) {
      const b = boxes[i]
      if (x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h) return tiles[b.index]
    }
  }
  function activate(e: React.MouseEvent, double: boolean) {
    const r = hit(e)
    if (!r) return
    if (r.id === null) {
      if (r.parent === parent) switchView(true)
      else choose({ parent, id: r.parent, dir: true }, true)
      return
    }
    if (!double && r.parent !== parent) {
      pin(r)
      return
    }
    choose({ parent: r.parent, id: r.id, dir: r.ext === null }, double)
  }
  return (
    <div className="treemap" style={{ height }}>
      <div
        className="splitter"
        role="separator"
        onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onPointerMove={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId))
            resize(
              Math.max(145, e.currentTarget.parentElement!.getBoundingClientRect().bottom - e.clientY),
            )
        }}
      />
      <div className="mapTools">
        <button aria-pressed={!detail} onClick={() => switchView(false)}>
          {t('Карта')}
        </button>
        <button aria-pressed={detail} onClick={() => switchView(true)}>
          {t('Усі файли')}
        </button>
        {!detail && (
          <span className="mapPath">{tip ? tip.path : pinned ? path(pinned) : tree?.path}</span>
        )}
        {highlight !== undefined && (
          <button title={t('Зняти виділення')} onClick={clear}>
            {highlight ? '.' + highlight : t('Без розширення')} ×
          </button>
        )}
        {detail && (
          <>
            <small>{t('Одна клітинка на файл')}</small>
            <button
              title={t('Зменшити')}
              disabled={zoom === 0}
              onClick={() => {
                go(start)
                setZoom(zoom - 1)
              }}
            >
              −
            </button>
            <button
              title={t('Збільшити')}
              disabled={zoom === scales.length - 1}
              onClick={() => {
                go(start)
                setZoom(zoom + 1)
              }}
            >
              +
            </button>
            <button title={t('Попередня сторінка')} disabled={!start} onClick={() => go(start - limit)}>
              ‹
            </button>
            <input
              type="number"
              min={1}
              max={Math.ceil(total / limit) || 1}
              key={start + '-' + limit}
              defaultValue={1 + Math.floor(start / limit)}
              aria-label={t('Сторінка')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') e.currentTarget.blur()
              }}
              onBlur={(e) => {
                const p = Math.max(
                  1,
                  Math.min(Math.ceil(total / limit), Math.floor(Number(e.target.value) || 1)),
                )
                e.target.value = String(p)
                go((p - 1) * limit)
              }}
            />
            <span>/ {Math.ceil(total / limit) || 1}</span>
            <button
              title={t('Наступна сторінка')}
              disabled={start + limit >= total}
              onClick={() => go(start + limit)}
            >
              ›
            </button>
            <button
              title={t('Найменші файли')}
              disabled={start + limit >= total}
              onClick={() => go(total - 1)}
            >
              »
            </button>
          </>
        )}
      </div>

      <canvas
        ref={canvas}
        aria-label={t('Карта')}
        onMouseMove={(e) => {
          const tile = hit(e)
          setTip(
            tile
              ? {
                  tile,
                  path: path(tile),
                  x: Math.max(0, Math.min(innerWidth - 326, e.clientX + 12)),
                  y: Math.max(4, e.clientY - 112),
                }
              : undefined,
          )
        }}
        onMouseLeave={() => setTip(undefined)}
        onClick={(e) => activate(e, false)}
        onDoubleClick={(e) => activate(e, true)}
      />
      {(!detail ? tree : page) && !tiles.length && (
        <small className="noMap">
          {detail ? t('Немає файлів') : t('Немає файлів ненульового розміру')}
        </small>
      )}
      {tip && (
        <div className="tip" style={{ left: tip.x, top: tip.y }}>
          <b>{tip.tile.name || t('Інші файли й папки')}</b>
          <div>
            {size(tip.tile.size, units)} ·{' '}
            {tip.tile.ext === null
              ? tip.tile.id === null
                ? t('Інші')
                : t('Папка')
              : tip.tile.ext || t('Без розширення')}
          </div>
          <small>{tip.path}</small>
        </div>
      )}
    </div>
  )
}
