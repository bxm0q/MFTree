import { t } from '../lib/i18n'
import { useState, useEffect } from 'react'
import { api, type Row } from '../lib/api'
import { size, date, number } from '../lib/format'
import { Pager } from './History'
import { RemoveBar, type Remove } from './Removal'
export type Found = { id: number; count: number; copies: number; estimate: string; skipped: number }
type Group = { group: number; count: number; bytes: string; estimate: string; rows: [Row, number][] }
type Props = {
  found?: Found
  min: number
  units: string
  busy: boolean
  start: () => void
  notify: (s: string) => void
  remove: Remove
}
export function Duplicates({ found, min, units, busy, start, notify, remove }: Props) {
  const [groups, load] = useState<Group[]>([])
  const [offset, setOffset] = useState(0)
  const [part, setPart] = useState(0)
  const [group, expand] = useState<number>()
  const [rows, show] = useState<[Row, number][]>([])
  const [chosen, select] = useState<number[]>([])
  useEffect(() => {
    if (!found) return
    let active = true
    api<Group[]>('get_duplicate_groups', {
      id: found.id,
      offset: group === undefined ? offset : part,
      group,
    })
      .then((g) => {
        if (active) {
          if (group === undefined) load(g)
          else show(g[0].rows)
        }
      })
      .catch((e) => notify(String(e)))
    return () => {
      active = false
    }
  }, [found, offset, part, group, notify])
  function change(i?: number) {
    expand(i)
    setPart(0)
    show([])
    select([])
  }
  return (
    <section className="scroll">
      <div className="bar">
        <p>
          {t('Порівняння вмісту файлів від ')}
          {size(Math.max(1, min), units)} · BLAKE3
        </p>
        <button className="primary" onClick={start} disabled={busy}>
          {t('Знайти дублікати')}
        </button>
      </div>
      {!found ? (
        <p>{t('Розмір можна змінити в налаштуваннях. Пошук не видаляє файли.')}</p>
      ) : (
        <>
          <h3>
            {t('Груп ')}
            {number(found.count)}
            {t(' · Зайвих копій ')}
            {number(found.copies)}
            {t(' · Можна звільнити до')} {size(found.estimate, units)}
          </h3>
          {found.skipped > 0 && (
            <p>
              {t('Пропущено недоступних або змінених файлів ')}
              {found.skipped}
            </p>
          )}
          <div className="groups">
            {groups.map((g) => (
              <div className="group" key={g.group}>
                <button
                  className="summary"
                  onClick={() => change(group === g.group ? undefined : g.group)}
                >
                  <b>{group === g.group ? '−' : '+'}</b>
                  {t('Група ')}
                  {g.group + 1} · {g.count} × {size(g.bytes, units)}
                  <small>
                    {t('До ')}
                    {size(g.estimate, units)}
                  </small>
                </button>
                {group === g.group && (
                  <>
                    {rows.map(([r, links]) => (
                      <label key={r.id}>
                        <input
                          type="checkbox"
                          checked={chosen.includes(r.id)}
                          disabled={
                            busy ||
                            links > 1 ||
                            (!chosen.includes(r.id) && chosen.length >= Math.min(250, g.count - 1))
                          }
                          onChange={(e) =>
                            select(
                              e.target.checked ? [...chosen, r.id] : chosen.filter((i) => i !== r.id),
                            )
                          }
                        />
                        <div className="grow">
                          <strong>{r.name}</strong>
                          <small className="path" title={r.path}>
                            {r.path}
                          </small>
                        </div>
                        {links > 1 && (
                          <small>
                            {t('Жорсткі посилання · ')}
                            {links}
                          </small>
                        )}
                        <small>{date(r.modified)}</small>
                      </label>
                    ))}
                    <Pager
                      offset={part}
                      total={g.count}
                      change={(x) => {
                        show([])
                        setPart(x)
                      }}
                    />
                    <RemoveBar {...{ busy, remove, chosen }} source={found.id} />
                  </>
                )}
              </div>
            ))}
          </div>
          <Pager
            offset={offset}
            step={25}
            total={found.count}
            change={(o) => {
              setOffset(o)
              change()
            }}
          />
        </>
      )}
    </section>
  )
}
