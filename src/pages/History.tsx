import { t } from '../lib/i18n'
import { useEffect, useState } from 'react'
import { api } from '../lib/api'
import { date, time, size, number } from '../lib/format'
import { Icon } from '../components/Icon'
import type { Prompt } from '../components/ConfirmDialog'
export type Entry = {
  id: number
  root: string
  date: number
  duration: number
  files: number
  failed: number
  operation: string
  bytes: string
  freed: string | null
  status: string
  serial: number
}
export const operations: Record<string, string> = {
  scan: 'Сканування',
  recycle: 'Переміщення до кошика',
  delete: 'Остаточне видалення',
  empty: 'Очищення кошика',
}
export function Pager({
  offset,
  total,
  change,
  step = 100,
}: {
  offset: number
  total: number
  change: (o: number) => void
  step?: number
}) {
  if (total <= step && offset === 0) return null
  return (
    <div className="pager">
      <button disabled={!offset} onClick={() => change(Math.max(0, offset - step))}>
        {t('Назад')}
      </button>
      <small>
        {t('Сторінка ')}
        {offset / step + 1}
      </small>
      <button disabled={offset + step >= total} onClick={() => change(offset + step)}>
        {t('Далі')}
      </button>
    </div>
  )
}
export function History({
  scan,
  clear,
  refresh,
  units,
  notify,
  ask,
  busy,
}: {
  scan: (p: string, s: number) => void
  clear: () => void
  refresh: () => void
  units: string
  notify: (s: string) => void
  ask: (p: Prompt) => void
  busy: boolean
}) {
  const [rows, setRows] = useState<Entry[]>([])
  const [offset, setOffset] = useState(0)
  const [rev, bump] = useState(0)
  useEffect(() => {
    let active = true
    api<Entry[]>('get_history', { offset })
      .then((items) => {
        if (active) setRows(items)
      })
      .catch((e) => notify(String(e)))
    return () => {
      active = false
    }
  }, [offset, rev, busy, notify])
  function remove(e: Entry) {
    ask({
      title: t('Вилучити запис?'),
      body: t('Файли на диску залишаться без змін.'),
      accept: t('Вилучити'),
      run: () => {
        api('delete_history', { id: e.id, scan: e.operation === 'scan' })
          .then(() => {
            if (rows.length === 1 && offset) setOffset(offset - 50)
            bump(rev + 1)
            refresh()
          })
          .catch((e) => notify(String(e)))
      },
    })
  }
  return (
    <section className="scroll">
      <div className="bar">
        <p>{t('Зведення завершених операцій. Дерево файлів не зберігається.')}</p>
        <button onClick={clear} disabled={!rows.length || busy}>
          {t('Очистити історію')}
        </button>
      </div>
      {!rows.length ? (
        <p className="empty">{t('Історія порожня')}</p>
      ) : (
        <div className="group">
          {rows.slice(0, 50).map((e) => (
            <div className="history" key={e.operation + e.id}>
              <div className="grow">
                <strong>{t(operations[e.operation])}</strong>
                <small className="path" title={e.root}>
                  {e.root}
                </small>
              </div>
              <div>
                {date(e.date)}
                <small>{time(e.duration)}</small>
              </div>
              <div>
                {size(e.bytes, units)}
                <small>
                  {t('Файлів ')}
                  {number(e.files)}
                </small>
              </div>
              <div>
                {e.status === 'completed' ? t('Завершено') : t('З пропусками')}
                <small>
                  {e.freed !== null
                    ? t('Зміна вільного місця ') + size(e.freed, units)
                    : t('Пропущено ') + e.failed}
                </small>
              </div>
              {e.operation === 'scan' && (
                <button
                  disabled={busy}
                  className="plain"
                  title={t('Сканувати повторно')}
                  onClick={() => scan(e.root, e.serial)}
                >
                  <Icon name="refresh" />
                </button>
              )}
              <button
                className="plain"
                title={t('Вилучити запис')}
                disabled={busy}
                onClick={() => remove(e)}
              >
                <Icon name="bin" />
              </button>
            </div>
          ))}
        </div>
      )}
      <Pager offset={offset} total={offset + rows.length} step={50} change={setOffset} />
    </section>
  )
}
