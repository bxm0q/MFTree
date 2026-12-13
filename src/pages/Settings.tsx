import { t } from '../lib/i18n'
import type { Settings } from '../lib/api'
import { api } from '../lib/api'
import type { Prompt } from '../components/ConfirmDialog'
import { Icon } from '../components/Icon'
import logo from '../../assets/logo.svg'
import { version } from '../../package.json'
import { useState, useEffect } from 'react'

type Props = {
  config: Settings
  save: (value?: Settings) => void
  ask: (p: Prompt) => void
  notify: (s: string) => void
  clear: () => void
}
export function SettingsPage({ config, save, ask, notify, clear }: Props) {
  const [minimum, setMin] = useState(String(config.duplicate_min_bytes / 1048576))
  useEffect(() => setMin(String(config.duplicate_min_bytes / 1048576)), [config.duplicate_min_bytes])
  function add() {
    api<string | null>('choose_folder')
      .then((path) => {
        if (path && !config.exclusions.some((p) => p.toLowerCase() === path.toLowerCase()))
          save({ ...config, exclusions: [...config.exclusions, path] })
      })
      .catch((e) => notify(String(e)))
  }
  return (
    <section className="scroll preferences">
      <h3>{t('Вигляд')}</h3>
      <div className="group">
        <label>
          {t('Мова')}
          <select
            value={config.language}
            onChange={(e) => save({ ...config, language: e.target.value as Settings['language'] })}
          >
            <option value="ru">Русский</option>
            <option value="en">English</option>
            <option value="uk">Українська</option>
            <option value="pl">Polski</option>
          </select>
        </label>
        <label>
          {t('Тема')}{' '}
          <select
            value={config.theme}
            onChange={(e) => save({ ...config, theme: e.target.value as Settings['theme'] })}
          >
            <option value="dark">{t('Темна')}</option>
            <option value="light">{t('Світла')}</option>
            <option value="system">{t('Системна')}</option>
          </select>
        </label>
        <label>
          {t('Одиниці розміру')}
          <select
            value={config.size_units}
            onChange={(e) => save({ ...config, size_units: e.target.value as Settings['size_units'] })}
          >
            <option value="binary">{t('Двійкові (KiB, MiB, GiB)')}</option>
            <option value="decimal">{t('Десяткові (KB, MB, GB)')}</option>
          </select>
        </label>
      </div>
      <h3>{t('Сканування')}</h3>
      <div className="group">
        <label>
          {t('Мінімальний розмір дубліката, MiB')}
          <input
            type="number"
            value={minimum}
            min="0"
            max="1000000000"
            step="any"
            onChange={(e) => setMin(e.target.value)}
            onBlur={() => {
              const n = Number(minimum)
              if (!minimum || n < 0 || n > 1e9) {
                setMin(String(config.duplicate_min_bytes / 1048576))
                return
              }
              save({ ...config, duplicate_min_bytes: Math.round(n * 1048576) })
            }}
          />
        </label>
        <div>
          <div>
            {t('Винятки')}
            <small>{t('Ці папки пропускатимуться під час наступного сканування.')}</small>
          </div>
          <button onClick={add}>
            <Icon name="add" />
            {t('Додати папку')}
          </button>
        </div>
        {config.exclusions.map((path) => (
          <div key={path}>
            <span className="path">{path}</span>
            <button
              title={t('Прибрати виняток')}
              className="plain"
              onClick={() =>
                save({ ...config, exclusions: config.exclusions.filter((p) => p !== path) })
              }
            >
              <Icon name="close" />
            </button>
          </div>
        ))}
      </div>
      <h3>{t('Підтвердження')}</h3>
      <div className="group">
        <label>
          {t('Запитувати перед заміною результатів')}
          <input
            type="checkbox"
            checked={config.confirm_rescan}
            onChange={(e) => save({ ...config, confirm_rescan: e.target.checked })}
          />
        </label>
        <label>
          {t('Запитувати перед очищенням історії')}
          <input
            type="checkbox"
            checked={config.confirm_history_clear}
            onChange={(e) => save({ ...config, confirm_history_clear: e.target.checked })}
          />
        </label>
        <div>
          <small>{t('Видалення файлів завжди потребує підтвердження.')}</small>
          <button onClick={clear}>{t('Очистити історію')}</button>
        </div>
      </div>
      <h3>{t('Про програму')}</h3>
      <div className="group">
        <div>
          <div className="identity">
            <img width="40" alt="" src={logo} />
            <div>
              <strong>MFTree {version}</strong>
              <small>{t('Аналіз дискового простору у Windows · Rust, Tauri, React, SQLite')}</small>
            </div>
          </div>
          <button
            onClick={() =>
              ask({
                title: t('Скинути налаштування?'),
                body: t('Винятки буде прибрано. Історія збережеться.'),
                accept: t('Скинути'),
                run: () => {
                  save()
                  setMin('1')
                },
              })
            }
          >
            {t('Скинути налаштування')}
          </button>
        </div>
      </div>
    </section>
  )
}
