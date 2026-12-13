import { t } from '../lib/i18n'
import { Icon } from '../components/Icon'
import { date, size, number } from '../lib/format'
import type { Drive } from '../lib/api'

export function Overview({
  drives,
  units,
  scan,
  busy,
}: {
  drives: Drive[] | null
  units: string
  scan: (root: string, serial: number) => void
  busy: boolean
}) {
  return (
    <section className="scroll overview">
      <h3>
        {t('Накопичувачі ')}
        {drives?.length ? <span>· {drives.length}</span> : null}
      </h3>
      {!drives ? (
        <p>{t('Отримання відомостей…')}</p>
      ) : !drives.length ? (
        <p>{t('Немає доступних дисків. Під’єднайте накопичувач та оновіть список.')}</p>
      ) : (
        <div className="drives">
          {drives.map((d) => {
            const used = BigInt(d.total) - BigInt(d.free)
            const percent = Number(d.total) ? Number((used * 1000n) / BigInt(d.total)) / 10 : 0
            return (
              <div className="drive" key={d.root}>
                <div className="identity">
                  <div className="driveIcon">
                    <Icon name="disk" n={24} />
                  </div>
                  <div>
                    <strong title={d.label}>
                      {d.label || (d.fixed ? t('Локальний диск') : t('Знімний диск'))} (
                      {d.root.slice(0, 2)})
                    </strong>
                    <small>
                      {d.fs} <i>·</i> {size(d.total, units)}
                    </small>
                  </div>
                </div>
                <div className="space">
                  <div>
                    <span>
                      {size(used, units)}
                      {t(' зайнято')}
                    </span>
                    <b>{number(percent)}%</b>
                  </div>
                  <div className="track">
                    <div
                      style={{
                        width: percent + '%',
                        background: percent >= 90 ? 'var(--warn)' : undefined,
                      }}
                    />
                  </div>
                  <small>
                    {t('Вільно ')}
                    {size(d.free, units)}
                  </small>
                </div>
                <div className="last">
                  <small>{t('Останнє сканування')}</small>
                  {d.last ? date(d.last) : t('Ще не сканували')}
                </div>
                <button
                  disabled={busy || d.fs !== 'NTFS'}
                  title={
                    d.fs === 'NTFS'
                      ? t('Швидке сканування NTFS з дозволу Windows')
                      : t('Для сканування MFT потрібен диск NTFS')
                  }
                  onClick={() => scan(d.root, d.serial)}
                >
                  <Icon name="scan" />
                  {d.fs === 'NTFS' ? t('Сканувати') + ' MFT' : t('Потрібен NTFS')}
                </button>
              </div>
            )
          })}
        </div>
      )}
      <p className="mftHint">
        {t('MFT читає метадані всього тому, включно із закритими папками. Потрібен дозвіл Windows.')}
      </p>
    </section>
  )
}
