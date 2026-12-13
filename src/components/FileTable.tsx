import { t } from '../lib/i18n'
import { useState, useRef, useEffect, useLayoutEffect } from 'react'
import { Extensions } from './Extensions'
import type { Tree } from '../lib/treemap'
import { Treemap } from './Treemap'
import '../styles/map.css'
import { api, type Row, type Page, type Summary } from '../lib/api'
import { date, size, number } from '../lib/format'
import { Icon } from './Icon'

export const categories = ['Відео', 'Зображення', 'Архіви', 'Документи', 'Програми', 'Інші']
export function FileTable({
  summary,
  units,
  large,
  notify,
}: {
  summary: Summary
  units: string
  large: boolean
  notify: (s: string) => void
}) {
  const id = summary.progress.id
  const [map, toggle] = useState(true)
  const [parent, setParent] = useState(0)
  const [tree, setTree] = useState<Tree>()
  const [highlight, pick] = useState<string>()
  const [mapHeight, setMapHeight] = useState(335)
  const [search, setSearch] = useState('')
  const [text, setText] = useState('')
  const [ext, setExt] = useState('')
  const [category, setCategory] = useState('')
  const [min, setMin] = useState('100')
  const [sort, setSort] = useState('size')
  const [asc, setAsc] = useState(false)
  const [page, setPage] = useState<Page>()
  const [selected, select] = useState<Row>()
  const [menu, setMenu] = useState<{ x: number; y: number }>()
  const box = useRef<HTMLDivElement>(null)
  const [top, setTop] = useState(0)
  const [height, setHeight] = useState(400)
  const [offset, setOffset] = useState(0)
  const pendingFocus = useRef<number | undefined>(undefined)
  const [focus, setFocus] = useState<number>()
  const query = JSON.stringify({
    parent,
    text,
    large,
    min: Math.floor(Math.min(1e9, Math.max(0, Number(min))) * 1048576),
    ext,
    category,
    sort,
    asc,
  })
  useEffect(() => {
    const t = setTimeout(() => setText(search), 200)
    return () => clearTimeout(t)
  }, [search])
  useLayoutEffect(() => {
    const el = box.current!
    const ro = new ResizeObserver(() => setHeight(el.clientHeight))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])
  useLayoutEffect(() => {
    setPage(undefined)
    setOffset(0)
    setTop(0)
    box.current!.scrollTop = 0
    select(undefined)
    setFocus(pendingFocus.current)
    pendingFocus.current = undefined
  }, [query])
  const showMap = map && !large && !text
  useEffect(() => {
    let active = true
    setTree(undefined)
    pick(undefined)
    if (showMap)
      api<Tree>('get_treemap', { id, parent })
        .then((data) => {
          if (active) setTree(data)
        })
        .catch((e) => {
          if (active) notify(String(e))
        })
    return () => {
      active = false
    }
  }, [id, parent, showMap, notify])
  const rowHeight = 32
  const total = page?.total ?? 0
  const maxHeight = Math.min(16000000, total * rowHeight)
  const ratio = Math.max(1, (total * rowHeight - height) / Math.max(1, maxHeight - height))
  const start = Math.max(0, Math.floor((top * ratio) / rowHeight) - 10)
  const end = Math.min(total, start + Math.ceil(height / rowHeight) + 22)
  useEffect(() => {
    let active = true
    api<Page>('get_directory', { id, query: JSON.parse(query), offset, focus })
      .then((p) => {
        if (!active) return
        setPage(p)
        if (focus !== undefined) {
          const k = Math.max(
            1,
            (p.total * rowHeight - height) /
              Math.max(1, Math.min(16000000, p.total * rowHeight) - height),
          )
          box.current!.scrollTop = (p.offset * rowHeight) / k
          select(p.rows[0])
          setFocus(undefined)
          setOffset(Math.max(0, p.offset - 30))
        }
      })
      .catch((e) => {
        if (active) notify(String(e))
      })
    return () => {
      active = false
    }
  }, [id, query, offset, focus])
  function navigate(index: number) {
    setSearch('')
    setText('')
    setParent(index)
    setMenu(undefined)
  }
  function show(row: Row, open = false) {
    void api('show_in_explorer', { id, item: row.id, open }).catch((e) => notify(String(e)))
  }
  function enter(row: Row) {
    if (row.dir) navigate(row.id)
    else show(row, large)
  }
  const crumbs = page?.crumbs ?? []
  const cols = [
    ['name', t('Назва')],
    ['size', t('Розмір')],
    ...(large
      ? []
      : [
          ['share', t('Частка')],
          ['files', t('Файли')],
        ]),
    ['ext', t('Тип')],
    ['modified', t('Змінено')],
  ]
  return (
    <div
      className={'fileView ' + (large ? 'large' : '')}
      onClick={() => setMenu(undefined)}
      onKeyDown={(e) => {
        if (e.key === 'Escape') setMenu(undefined)
      }}
    >
      <div className="tools">
        {!large && (
          <>
            <button
              title={t('На рівень вище')}
              disabled={crumbs.length < 2}
              onClick={() => navigate(crumbs[crumbs.length - 2][0])}
            >
              <Icon name="up" />
            </button>
            <div className="crumbs">
              {crumbs.map(([i, name], k) => (
                <span key={i}>
                  {k > 0 && <Icon name="next" n={13} />}
                  <button title={name} onClick={() => navigate(i)}>
                    {!k && name.length > 3 ? name.split('\\').pop() : name}
                  </button>
                </span>
              ))}
            </div>
          </>
        )}
        {large && (
          <>
            <label>
              {t('Від')}{' '}
              <input
                type="number"
                min="0"
                max="1000000000"
                value={min}
                onChange={(e) => setMin(e.target.value)}
              />{' '}
              MiB
            </label>
            <input
              className="ext"
              placeholder="mp4, zip, pdf"
              aria-label={t('Розширення')}
              value={ext}
              onChange={(e) => setExt(e.target.value)}
            />
            <select value={category} onChange={(e) => setCategory(e.target.value)}>
              <option value="">{t('Усі категорії')}</option>
              {categories.map((c) => (
                <option key={c} value={c}>
                  {t(c)}
                </option>
              ))}
            </select>
          </>
        )}
        {!large && (
          <button title={t('Показати або сховати карту')} onClick={() => toggle(!map)}>
            <Icon name="map" />
          </button>
        )}
        <label className="search">
          <Icon name="search" />
          <input
            type="search"
            placeholder={t('Пошук за назвою')}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </label>
      </div>
      <div className={'browserPane' + (showMap ? ' withMap' : '')}>
        <div className="filePane">
          <div className="grid head">
            {cols.map(([key, label]) => (
              <button
                key={key}
                className={key}
                disabled={key === 'share'}
                onClick={() => {
                  setSort(key)
                  setAsc(key === sort ? !asc : key === 'name')
                }}
              >
                {label} {sort === key ? (asc ? '↑' : '↓') : ''}
              </button>
            ))}
            <span />
          </div>
          <div
            ref={box}
            className="rows"
            onScroll={(e) => {
              const t = e.currentTarget.scrollTop
              setTop(t)
              setMenu(undefined)
              const pos = Math.floor((t * ratio) / rowHeight)
              if (pos < offset + 12 || pos > offset + 140) setOffset(Math.max(0, pos - 55))
            }}
          >
            {!page ? (
              <p className="empty">{t('Завантаження…')}</p>
            ) : !total ? (
              <p className="empty">{t('Немає об’єктів для відображення')}</p>
            ) : (
              <div style={{ height: maxHeight, position: 'relative' }}>
                {page.rows.map((row, k) => {
                  const i = page.offset + k
                  if (i < start || i >= end) return null
                  const percent = Number(page.size) ? (Number(row.size) * 100) / Number(page.size) : 0
                  function context(x: number, y: number) {
                    select(row)
                    setMenu({ x: Math.min(x, innerWidth - 245), y: Math.min(y, innerHeight - 174) })
                  }
                  return (
                    <div
                      role="button"
                      tabIndex={0}
                      key={row.id}
                      title={row.path}
                      style={{ top: i * rowHeight - top * (ratio - 1) }}
                      className={'grid row ' + (selected?.id === row.id ? 'selected' : '')}
                      onClick={() => select(row)}
                      onDoubleClick={() => enter(row)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') enter(row)
                      }}
                      onContextMenu={(e) => {
                        e.preventDefault()
                        context(e.clientX, e.clientY)
                      }}
                    >
                      <span className="name">
                        <Icon name={row.dir ? 'folder' : 'file'} />
                        <span>{row.name}</span>
                      </span>
                      <span className="size">{size(row.size, units)}</span>
                      {!large && (
                        <>
                          <span className="share">
                            <span style={{ width: percent + '%' }} />
                            {percent > 0 && percent < 0.05
                              ? '<' + number(0.1)
                              : number(Math.round(percent * 10) / 10)}
                            %
                          </span>
                          <span className="files">{row.dir ? number(row.files) : '—'}</span>
                        </>
                      )}
                      <span className="ext">
                        {row.dir ? t('Папка') : row.ext.toUpperCase() || t('Файл')}
                      </span>
                      <span className="modified">{date(row.modified)}</span>
                      <button
                        className="plain"
                        title={t('Дії')}
                        onDoubleClick={(e) => e.stopPropagation()}
                        onKeyDown={(e) => e.stopPropagation()}
                        onClick={(e) => {
                          e.stopPropagation()
                          context(e.clientX, e.clientY)
                        }}
                      >
                        <Icon name="more" />
                      </button>
                    </div>
                  )
                })}
              </div>
            )}
          </div>
        </div>
        {showMap && <Extensions tree={tree} units={units} active={highlight} pick={pick} />}
      </div>
      {menu && selected && (
        <div className="menu" style={{ top: menu.y, left: menu.x }}>
          {(selected.dir || large) && (
            <button onClick={() => enter(selected)}>
              {selected.dir ? t('Відкрити папку') : t('Відкрити файл')}
            </button>
          )}
          <button onClick={() => show(selected)}>{t('Показати у Провіднику')}</button>
          <button
            onClick={() =>
              navigator.clipboard
                .writeText(selected.path)
                .then(() => notify(t('Шлях скопійовано')))
                .catch(() => notify(t('Не вдалося скопіювати шлях')))
            }
          >
            {t('Копіювати шлях')}
          </button>
          {!large && crumbs.length > 1 && (
            <button onClick={() => navigate(crumbs[crumbs.length - 2][0])}>
              {t('До батьківської папки')}
            </button>
          )}
        </div>
      )}
      {showMap && (
        <Treemap
          key={parent}
          tree={tree}
          highlight={highlight}
          clear={() => pick(undefined)}
          height={mapHeight}
          resize={setMapHeight}
          id={id}
          parent={parent}
          selected={selected?.id}
          units={units}
          notify={notify}
          choose={(r, d) => {
            if (d && r.dir) navigate(r.id)
            else if (r.parent !== parent) {
              pendingFocus.current = r.id
              navigate(r.parent)
            } else setFocus(r.id)
          }}
        />
      )}
      <div className="status">
        <span>
          {t('Об’єктів ')}
          {number(total)}
        </span>
        <span title={t('Сума розмірів за шляхами. Може відрізнятися від місця на диску.')}>
          {t('Логічний розмір ')}
          {size(page?.size ?? 0, units)}
        </span>
        <span title={selected?.path}>{selected?.path}</span>
      </div>
    </div>
  )
}
