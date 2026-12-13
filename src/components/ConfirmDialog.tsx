import { t } from '../lib/i18n'
import { useEffect, useRef, type ReactNode } from 'react'
export type Prompt = {
  title: string
  body: ReactNode
  accept: string
  danger?: boolean
  run: () => void
}
export function ConfirmDialog({ prompt, close }: { prompt: Prompt; close: () => void }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    ref.current?.showModal()
  }, [])
  return (
    <dialog ref={ref} onCancel={close} aria-label={prompt.title}>
      <h2>{prompt.title}</h2>
      <div className="message">{prompt.body}</div>
      <footer>
        <button autoFocus onClick={close}>
          {t('Скасувати')}
        </button>
        <button
          className={prompt.danger ? 'danger' : 'primary'}
          onClick={() => {
            close()
            prompt.run()
          }}
        >
          {prompt.accept}
        </button>
      </footer>
    </dialog>
  )
}
