import { t } from '../lib/i18n'
import { useEffect, useState } from 'react'
import { api, type Drive } from '../lib/api'
import { size, date } from '../lib/format'
import { Pager } from './History'
import { RemoveBar, type Remove } from './Removal'
import { Icon } from '../components/Icon'

type Item = { id: number; path: string; size: string; modified: number | null }
export type Bin = { root: string; serial: number; items: number; bytes: string }
export type Clean = {
  id: number
  manual: boolean
  root: string
  skipped: number
  categories: { count: number; bytes: string }[]
}
const rules = [
  [
    'Тимчасові файли користувача',
    'Файли в LocalAppData\\Temp без змін понад сім днів. Програми можуть створити їх знову.',
  ],
  [
    'Тимчасові дані програм',
    'Папки Diagnostics і VSFeedback у Temp. Після видалення старих даних частина діагностики стане недоступною.',
  ],
  [
    'Звіти про помилки',
    'Дампи в CrashDumps. Після видалення їх не можна буде використати для діагностики.',
  ],
  ['Вибрана папка', 'Перегляньте кожен файл самостійно. У цій папці можуть бути важливі дані.'],
]
type Props = {
  drives: Drive[]
  clean?: Clean
  start: (folder?: string) => void
  units: string
  busy: boolean
  remove: Remove
  empty: (b: Bin) => void
  notify: (s: string) => void
}
export function Cleanup({ drives, clean, start, units, busy, remove, empty, notify }: Props) {
  const [cat, expand] = useState<number>()
  const [offset, setOffset] = useState(0)
  const [items, setItems] = useState<Item[]>([])
  const [chosen, select] = useState<number[]>([])
  const fixed = drives.filter((d) => d.fixed && d.fs === 'NTFS')
  const [root, setRoot] = useState(fixed[0]?.root)
  const [bin, setBin] = useState<Bin>()
  const [error, setError] = useState('')
  useEffect(() => {
    if (!clean || cat === undefined) return
    let active = true
    api<Item[]>('get_cleanup_items', { id: clean.id, category: cat, offset })
      .then((r) => {
        if (active) setItems(r)
      })
      .catch((e) => notify(String(e)))
    return () => {
      active = false
    }
  }, [clean, cat, offset, notify])
  useEffect(() => {
    if (!root) return
    let active = true
    setBin(undefined)
    setError('')
    api<Bin>('get_recycle_bin_info', { root })
      .then((b) => {
        if (active) setBin(b)
      })
      .catch((e) => {
        if (active) setError(String(e))
      })
    return () => {
      active = false
    }
  }, [root, busy])
  function change(i?: number) {
    expand(i)
    select([])
    setOffset(0)
    setItems([])
  }
  function custom() {
    api<string | null>('choose_folder')
      .then((path) => {
        if (path) {
          change()
          start(path)
        }
      })
      .catch((e) => notify(String(e)))
  }
  const manualOnly = clean?.manual
  return (
    <section className="scroll">
      <div className="bar">
        <h3>{t('Перевірка файлів')}</h3>
        <button disabled={busy} onClick={custom}>
          <Icon name="folder" />
          {t('Перевірити папку')}
        </button>
        <button
          className="primary"
          disabled={busy}
          onClick={() => {
            change()
            start()
          }}
        >
          {t('Проаналізувати')}
        </button>
      </div>
      <p>
        {t(
          'Вибирайте файли вручну. Видалення доступне на фіксованих дисках NTFS. Закрийте програми, що використовують ці файли.',
        )}
      </p>
      {clean && (
        <p className="path">
          {clean.root}
          {t(' · Пропущено ')}
          {clean.skipped}
        </p>
      )}
      <div className="groups">
        {rules.map(([title, hint], i) => {
          if (clean ? (i === 3) !== manualOnly : i === 3) return null
          const c = clean?.categories[i]
          return (
            <div className="group" key={title}>
              <div>
                <div className="grow">
                  <strong>{t(title)}</strong>
                  <small>{t(hint)}</small>
                </div>
                {c && (
                  <>
                    <span>
                      {c.count} · {size(c.bytes, units)}
                    </span>
                    <button
                      disabled={!c.count || busy}
                      onClick={() => change(cat === i ? undefined : i)}
                    >
                      {cat === i ? t('Згорнути') : t('Переглянути')}
                    </button>
                  </>
                )}
              </div>
              {clean && c && cat === i && (
                <>
                  {items.map((r) => (
                    <label key={r.id}>
                      <input
                        type="checkbox"
                        disabled={busy || (!chosen.includes(r.id) && chosen.length >= 250)}
                        checked={chosen.includes(r.id)}
                        onChange={(e) =>
                          select(
                            e.target.checked ? [...chosen, r.id] : chosen.filter((id) => id !== r.id),
                          )
                        }
                      />
                      <span className="path grow" title={r.path}>
                        {r.path}
                      </span>
                      <small>{date(r.modified)}</small>
                      {size(r.size, units)}
                    </label>
                  ))}
                  <Pager
                    offset={offset}
                    total={c.count}
                    change={(o) => {
                      setItems([])
                      setOffset(o)
                    }}
                  />
                  <RemoveBar
                    busy={busy}
                    remove={remove}
                    source={clean.id}
                    category={cat}
                    chosen={chosen}
                  />
                </>
              )}
            </div>
          )
        })}
      </div>
      <h3>{t('Кошик')}</h3>
      <div className="group">
        <div>
          <select
            aria-label={t('Том кошика')}
            disabled={busy}
            value={root}
            onChange={(e) => setRoot(e.target.value)}
          >
            {fixed.map((d) => (
              <option key={d.root}>{d.root}</option>
            ))}
          </select>
          <div className="grow">
            {bin
              ? t('Об’єктів ') + bin.items + ' · ' + size(bin.bytes, units)
              : t(error) || t('Немає даних')}
            <small>{t('Очищення остаточно видалить усі об’єкти кошика на вибраному диску.')}</small>
          </div>
          <button className="danger" disabled={!bin?.items || busy} onClick={() => bin && empty(bin)}>
            {t('Очистити кошик')}
          </button>
        </div>
      </div>
    </section>
  )
}
