import { t } from '../lib/i18n'
import { number, size } from '../lib/format'
import { extensionColor, type Tree } from '../lib/treemap'
export function Extensions({
  tree,
  units,
  active,
  pick,
}: {
  tree?: Tree
  units: string
  active?: string
  pick: (value?: string) => void
}) {
  return (
    <section className="extensions">
      <div className="extLine extHead">
        <span>{t('Розширення')}</span>
        <span>{t('Частка')}</span>
        <span>{t('Розмір')}</span>
        <span>{t('Файли')}</span>
      </div>
      <div className="extList">
        {tree?.extensions.map((r, i) => {
          const label = r.ext ? '.' + r.ext : t('Без розширення')
          const percent = Number(tree.size) ? (100 * Number(r.size)) / Number(tree.size) : 0
          return (
            <button
              key={r.ext}
              className="extLine"
              aria-pressed={active === r.ext}
              title={label + ' · ' + size(r.size, units)}
              onClick={() => pick(active === r.ext ? undefined : r.ext)}
            >
              <span>
                <i style={{ backgroundColor: extensionColor(r.ext, i) }} />
                {label}
              </span>
              <span>
                {percent > 0 && percent < 0.1
                  ? '<' + number(0.1)
                  : number(Math.round(percent * 10) / 10)}
                %
              </span>
              <span>{size(r.size, units)}</span>
              <span>{number(r.count)}</span>
            </button>
          )
        })}
      </div>
    </section>
  )
}
