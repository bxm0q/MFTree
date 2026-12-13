import { t, translateError } from '../lib/i18n'
import { api } from '../lib/api'
import { size } from '../lib/format'
import type { Prompt } from '../components/ConfirmDialog'
import { operations, type Entry } from './History'

export type Remove = (source: number, ids: number[], bin: boolean, category?: number) => void
export type Report = { entry: Entry; errors: string[]; saved: boolean }
type Review = { paths: string[]; token: string; bytes: string; bin: boolean }
export function RemoveBar({
  busy,
  source,
  chosen,
  category,
  remove,
}: {
  busy: boolean
  source: number
  chosen: number[]
  category?: number
  remove: Remove
}) {
  return (
    <div className="remove">
      <small className="grow">
        {t('Вибрано ')}
        {chosen.length}
        {t(' з 250 можливих за раз')}
      </small>
      <button
        disabled={!chosen.length || busy}
        className="danger"
        onClick={() => remove(source, chosen, false, category)}
      >
        {t('Видалити назавжди')}
      </button>
      <button disabled={!chosen.length || busy} onClick={() => remove(source, chosen, true, category)}>
        {t('Перемістити до кошика')}
      </button>
    </div>
  )
}
export async function review(
  source: number,
  ids: number[],
  bin: boolean,
  category: number | undefined,
  units: string,
  ask: (p: Prompt) => void,
  execute: (token: string) => void,
) {
  const preview = await api<Review>('prepare_removal', { source, ids, category, bin })
  const list = (
    <div className="review">
      {preview.paths.map((p) => (
        <div key={p}>{p}</div>
      ))}
    </div>
  )
  const total = t('Файлів ') + preview.paths.length + ' · ' + size(preview.bytes, units)
  const run = () => execute(preview.token)
  ask({
    title: bin ? t('Перемістити до кошика?') : t('Видалити назавжди?'),
    body: (
      <>
        {total}
        {list}
        {bin
          ? t('Переміщення до кошика не звільняє місце на цьому диску.')
          : t('Відновити ці файли з кошика буде неможливо.')}
      </>
    ),
    accept: bin ? t('До кошика') : t('Продовжити'),
    danger: !bin,
    run: bin
      ? run
      : () =>
          ask({
            title: t('Підтвердіть остаточне видалення'),
            body: (
              <>
                {total}
                {list}
                {t('Цю дію не можна скасувати.')}
              </>
            ),
            accept: t('Видалити назавжди'),
            danger: true,
            run,
          }),
  })
}
export function ResultDialog({
  report,
  units,
  close,
}: {
  report: Report
  units: string
  close: () => void
}) {
  const e = report.entry
  return (
    <div className="shade">
      <section className="report" role="dialog" aria-modal="true">
        <h2>{t(operations[e.operation])}</h2>
        <p>
          {t('Оброблено ')}
          {e.files} · {size(e.bytes, units)}
          {t('. Пропущено ')}
          {e.failed}.
        </p>
        {e.freed !== null && (
          <p>
            {t('Зміна вільного місця за час операції — ')}
            {size(e.freed, units)}.
          </p>
        )}
        {e.operation === 'recycle' && <p>{t('Місце звільниться після очищення кошика.')}</p>}
        {!report.saved && <p>{t('Не вдалося зберегти запис історії.')}</p>}
        {!!report.errors.length && (
          <div className="review">
            {report.errors.map((s, i) => (
              <div key={i}>{translateError(s)}</div>
            ))}
          </div>
        )}
        <p>{t('Для актуальних результатів повторіть сканування.')}</p>
        <footer>
          <button autoFocus onClick={close}>
            {t('Закрити')}
          </button>
        </footer>
      </section>
    </div>
  )
}
