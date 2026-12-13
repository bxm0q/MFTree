import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, globSync } from 'node:fs'
import { messages, t, translateError, setLanguage } from '../src/lib/i18n.ts'
import { size } from '../src/lib/format.ts'

test('Локалізація та незмінність шляхів', () => {
  for (const [lang, label, bytes] of [
    ['ru', 'Обзор', 'Б'],
    ['en', 'Overview', 'B'],
    ['uk', 'Огляд', 'Б'],
    ['pl', 'Przegląd', 'B'],
  ] as const) {
    setLanguage(lang)
    assert.equal(t('Огляд '), label + ' ')
    assert.equal(size(1), '1 ' + bytes)
    const path = 'D:\\Огляд — Файл.txt'
    assert.equal(translateError(path + ' — Файл змінено'), path + ' — ' + t('Файл змінено'))
    assert.equal(translateError('Файл змінено — ' + path), t('Файл змінено') + ' — ' + path)
  }
  setLanguage('ru')
})
test('Усі статичні підписи мають переклад', () => {
  for (const values of Object.values(messages))
    assert.ok(values.length === 3 && values.every((s) => s.trim()))
  for (const file of globSync('src/**/*.tsx')) {
    const src = readFileSync(file, 'utf8')
    for (const [, label] of src.matchAll(/['"]([^'"\n]*[а-яА-ЯіїєІ][^'"\n]*)['"]/g)) {
      const key = label.trim().replaceAll('\\\\', '\\')
      if (!['Русский', 'Українська'].includes(key)) assert.ok(Object.hasOwn(messages, key), key)
    }
  }
})
