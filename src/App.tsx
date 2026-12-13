import { t, setLanguage, translateError } from './lib/i18n'
import { useState, useEffect, useRef, useCallback } from 'react'
import { api, channel, defaults, type Summary, type Drive, type Progress } from './lib/api'
import { number, size, time } from './lib/format'
import { Icon, type IconName } from './components/Icon'
import { ConfirmDialog, type Prompt } from './components/ConfirmDialog'
import { FileTable } from './components/FileTable'
import { Overview } from './pages/Overview'
import { SettingsPage } from './pages/Settings'
import { History } from './pages/History'
import { Cleanup, type Bin, type Clean } from './pages/Cleanup'
import { Duplicates, type Found } from './pages/Duplicates'
import { review, ResultDialog, type Report, type Remove } from './pages/Removal'
import './styles/pages.css'
import logo from '../assets/logo.svg'
import { version } from '../package.json'

const sections = [
  'Огляд',
  'Аналіз дисків',
  'Великі файли',
  'Дублікати',
  'Очищення',
  'Історія',
  'Налаштування',
]
const icons: IconName[] = ['home', 'disk', 'large', 'copy', 'clean', 'history', 'settings']
export default function App() {
  const [section, go] = useState(0)
  const [compact, toggle] = useState(false)
  const [drives, setDrives] = useState<Drive[] | null>(null)
  const [summary, setSummary] = useState<Summary>()
  const [progress, setProgress] = useState<Progress>()
  const [cancelled, cancel] = useState(false)
  const [prompt, ask] = useState<Prompt>()
  const [message, setMessage] = useState('')
  const timer = useRef(0)
  const counter = useRef(0)
  const [settings, setSettings] = useState(defaults)
  function configure(s: typeof settings) {
    setLanguage(s.language)
    setSettings(s)
  }
  const units = settings.size_units
  const [found, setFound] = useState<Found>()
  const [clean, setClean] = useState<Clean>()
  const [report, setReport] = useState<Report>()
  const [pending, setPending] = useState(false)
  const [historyVersion, renew] = useState(0)
  const [systemLight, setLight] = useState(matchMedia('(prefers-color-scheme: light)').matches)
  const busy = !!progress || pending
  const notify = useCallback((s: string) => {
    setMessage(translateError(s))
    clearTimeout(timer.current)
    timer.current = window.setTimeout(() => setMessage(''), 6500)
  }, [])
  const refresh = useCallback(() => {
    api<Drive[]>('list_drives')
      .then(setDrives)
      .catch((e) => notify(String(e)))
  }, [notify])
  useEffect(refresh, [refresh])
  useEffect(() => {
    api<typeof settings>('settings', { reset: false })
      .then(configure)
      .catch((e) => notify(String(e)))
    const mq = matchMedia('(prefers-color-scheme: light)')
    const update = () => setLight(mq.matches)
    mq.addEventListener('change', update)
    return () => mq.removeEventListener('change', update)
  }, [notify])
  function save(value?: typeof settings) {
    api<typeof settings>('settings', { value, reset: !value })
      .then((s) => {
        configure(s)
        if (s.duplicate_min_bytes !== settings.duplicate_min_bytes) setFound(undefined)
      })
      .catch((e) => notify(String(e)))
  }
  function clear() {
    const run = () =>
      api('delete_history', { scan: false })
        .then(() => {
          renew((v) => v + 1)
          refresh()
          notify(t('Історію очищено'))
        })
        .catch((e) => notify(String(e)))
    if (settings.confirm_history_clear)
      ask({
        title: t('Очистити історію?'),
        body: t('Усі записи буде вилучено. Файли на диску залишаться без змін.'),
        accept: t('Очистити'),
        run,
      })
    else void run()
  }
  function finish(r: Report) {
    setReport(r)
    setSummary(undefined)
    setClean(undefined)
    setFound(undefined)
    refresh()
  }
  const remove: Remove = (source, ids, bin, category) => {
    setPending(true)
    review(
      source,
      ids,
      bin,
      category,
      units,
      ask,
      (token) => void perform<Report>(t('Перевірка файлів'), 'execute_removal', { token }, finish),
    )
      .catch((e) => notify(String(e)))
      .finally(() => setPending(false))
  }
  function empty(bin: Bin) {
    ask({
      title: t('Очистити кошик на ') + bin.root + '?',
      body:
        t('Об’єктів ') +
        bin.items +
        ' · ' +
        size(bin.bytes, units) +
        t('. Буде остаточно видалено весь вміст кошика цього диска, включно з файлами з інших програм.'),
      accept: t('Очистити кошик'),
      danger: true,
      run: () => {
        setPending(true)
        api<Report>('empty_recycle_bin', { bin })
          .then(finish)
          .catch((e) => notify(String(e)))
          .finally(() => setPending(false))
      },
    })
  }
  async function perform<T>(
    stage: string,
    cmd: string,
    params: Record<string, unknown>,
    done: (r: T) => void,
  ) {
    const id = ++counter.current
    cancel(false)
    setProgress({ id, stage, files: 0, dirs: 0, bytes: '0', skipped: 0, elapsed: 0 })
    try {
      const result = await api<T>(cmd, {
        ...params,
        id,
        channel: channel((p) => setProgress((prev) => (prev?.id === p.id ? p : prev))),
      })
      done(result)
    } catch (e) {
      notify(String(e))
    } finally {
      setProgress(undefined)
    }
  }
  function scan(root: string, serial?: number) {
    if (busy) return
    function run() {
      go(1)
      setSummary(undefined)
      setFound(undefined)
      void perform<Summary>(
        t('Очікування дозволу Windows'),
        'start_scan',
        { root, serial: serial ?? drives?.find((d) => root.startsWith(d.root))?.serial },
        (s) => {
          setSummary(s)
          refresh()
          if (!s.saved) notify(t('Не вдалося записати сканування в історію'))
        },
      )
    }
    const drive = drives?.find((d) => root.toLowerCase().startsWith(d.root.toLowerCase()))
    if (drive && drive.fs !== 'NTFS') return notify(t('Для сканування MFT потрібен диск NTFS'))
    if (summary && settings.confirm_rescan)
      ask({
        title: t('Замінити результати?'),
        body: t('Поточне дерево буде закрито. Нове сканування охопить ') + root,
        accept: t('Сканувати'),
        run,
      })
    else run()
  }
  const folder = () =>
    api<string | null>('choose_folder')
      .then((p) => {
        if (p) scan(p)
      })
      .catch((e) => notify(String(e)))
  return (
    <div
      className={'app ' + (compact ? 'compact' : '')}
      data-theme={settings.theme === 'system' ? (systemLight ? 'light' : 'dark') : settings.theme}
    >
      <aside>
        <div className="brand">
          <img width="29" src={logo} alt="" />
          <strong>MFTree</strong>
        </div>
        <nav>
          {sections.map((label, i) => (
            <button
              key={i}
              title={t(label)}
              className={i === section ? 'active' : ''}
              onClick={() => go(i)}
            >
              <Icon name={icons[i]} n={18} />
              <span>{t(label)}</span>
            </button>
          ))}
        </nav>
        <div className="version">
          <span>v{version}</span>
          <button
            className="plain"
            onClick={() => toggle(!compact)}
            title={t('Згорнути або розгорнути панель')}
          >
            <Icon name="panel" />
          </button>
        </div>
      </aside>
      <main>
        <header>
          <h1>{t(sections[section])}</h1>
          {section === 1 && !!drives?.length && (
            <select
              aria-label={t('Сканувати диск')}
              disabled={busy}
              value=""
              onChange={(e) => {
                if (e.target.value) scan(e.target.value)
              }}
            >
              <option value="">{t('Сканувати диск…')}</option>
              {drives
                .filter((d) => d.fs === 'NTFS')
                .map((d) => (
                  <option value={d.root} key={d.root}>
                    {d.root} {d.label}
                  </option>
                ))}
            </select>
          )}
          {section === 0 && (
            <button disabled={busy} onClick={refresh} title={t('Оновити список')}>
              <Icon name="refresh" />
            </button>
          )}
          {summary && section > 0 && section <= 3 && (
            <>
              <span className="root" title={summary.root}>
                {summary.root}
              </span>
              <button
                disabled={busy}
                onClick={() => scan(summary.root, summary.serial)}
                title={t('Сканувати повторно')}
              >
                <Icon name="refresh" />
              </button>
            </>
          )}
          {section <= 1 && (
            <button className="primary" disabled={busy} onClick={folder}>
              <Icon name="folder" />
              {t('Обрати папку')}
            </button>
          )}
        </header>
        {pending && !progress && (
          <div className="progress">
            {t('Перевірка операції…')}
            <progress />
          </div>
        )}
        {progress && (
          <div className="progress">
            <b>{cancelled ? t('Скасування…') : t(progress.stage)}</b>
            <span>
              {t('Файлів ')}
              {number(progress.files)}
            </span>
            <span>
              {t('Папок ')}
              {number(progress.dirs)}
            </span>
            <span>
              {t('Пропущено ')}
              {number(progress.skipped)}
            </span>
            <span>{size(progress.bytes, units)}</span>
            <span>{time(progress.elapsed)}</span>
            <button
              disabled={cancelled}
              onClick={() => {
                cancel(true)
                void api('cancel_operation', { id: progress.id })
              }}
            >
              {t('Скасувати')}
            </button>
            <progress />
          </div>
        )}
        {section === 0 && <Overview {...{ drives, units, scan, busy }} />}
        {section > 0 && section <= 3 && !summary && !busy && (
          <div className="blank">
            <Icon name="disk" n={36} />
            <h2>{t('Оберіть диск для аналізу')}</h2>
            <p>{t('Проскануйте диск або окрему папку.')}</p>
            <button onClick={() => go(0)}>
              {t('До огляду ')}
              <Icon name="arrow" />
            </button>
          </div>
        )}
        {(section === 1 || section === 2) && summary && (
          <>
            <FileTable
              key={section}
              summary={summary}
              units={units}
              large={section === 2}
              notify={notify}
            />
            <div className="status bottom">
              <b>MFT</b>
              {t(' · Файлів ')}
              {number(summary.progress.files)}
              {t(' · Папок ')}
              {number(summary.progress.dirs)}
              {t(' · Пропущено')}{' '}
              <span
                title={
                  t('Пошкоджені або неповні записи') +
                  ' ' +
                  summary.progress.invalid +
                  ' · ' +
                  t('Без батьківської папки') +
                  ' ' +
                  summary.progress.unlinked
                }
              >
                {number(summary.progress.skipped)}
              </span>{' '}
              · {number(summary.progress.elapsed / 1000)} {t('с')}
            </div>
          </>
        )}
        {section === 3 && summary && (
          <Duplicates
            key={found?.id}
            {...{ found, units, busy, notify, remove }}
            min={settings.duplicate_min_bytes}
            start={() => {
              setFound(undefined)
              void perform<Found>(
                t('Пошук дублікатів'),
                'find_duplicates',
                { scan: summary.progress.id, min: settings.duplicate_min_bytes },
                setFound,
              )
            }}
          />
        )}
        {section === 4 && (
          <Cleanup
            {...{ clean, units, busy, remove, empty, notify }}
            drives={drives ?? []}
            start={(folder) => {
              setClean(undefined)
              void perform<Clean>(
                t('Очікування дозволу Windows'),
                'analyze_cleanup',
                { folder },
                setClean,
              )
            }}
          />
        )}
        {section === 5 && (
          <History key={historyVersion} {...{ scan, units, busy, ask, refresh, clear, notify }} />
        )}
        {section === 6 && <SettingsPage config={settings} {...{ save, ask, notify, clear }} />}
      </main>
      {message && (
        <div role="status" className="toast">
          {message}
          <button className="plain" onClick={() => setMessage('')}>
            <Icon name="close" />
          </button>
        </div>
      )}
      {report && <ResultDialog report={report} units={units} close={() => setReport(undefined)} />}
      {prompt && <ConfirmDialog key={prompt.title} prompt={prompt} close={() => ask(undefined)} />}
    </div>
  )
}
