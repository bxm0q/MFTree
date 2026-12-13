import { test } from 'node:test'
import assert from 'node:assert/strict'
import { layout, grid, nested, extensionColor } from '../src/lib/treemap.ts'
import { size } from '../src/lib/format.ts'
test('Карта зберігає площу без перекриттів', () => {
  const values = [0, 2, 7, 50, 15, 1, 25]
  for (const [w, h] of [
    [630, 200],
    [100, 800],
    [300, 300],
  ]) {
    const boxes = layout(values, w, h)
    assert.equal(boxes.length, 6)
    for (const a of boxes) {
      assert.ok(Math.abs((a.w * a.h) / (w * h) - values[a.index] / 100) < 1e-8)
      assert.ok(a.x >= 0 && a.y >= 0 && a.x + a.w <= w + 1e-6 && a.y + a.h <= h + 1e-6)
      for (const b of boxes)
        if (a !== b)
          assert.ok(
            a.x + a.w <= b.x + 1e-6 ||
              b.x + b.w <= a.x + 1e-6 ||
              a.y + a.h <= b.y + 1e-6 ||
              b.y + b.h <= a.y + 1e-6,
          )
    }
  }
  assert.deepEqual(layout([0, 0], 1, 1), [])
})
test('Одиниці та цілі значення', () => {
  assert.equal(size(1024), '1 KiB')
  assert.equal(size(1000, 'decimal'), '1 KB')
  assert.equal(size(2n ** 60n), '1 EiB')
})
test('Кожен файл має окрему видиму клітинку', () => {
  for (const [w, h] of [
    [680, 70],
    [1920, 250],
    [4096, 2160],
  ]) {
    for (const zoom of [16, 40, 160]) {
      const cells = grid(w, h, zoom)
      assert.ok(cells.length > 0 && cells.length <= 500)
      assert.equal(new Set(cells.map((c) => c.x + ',' + c.y)).size, cells.length)
      for (const c of cells) {
        assert.ok(c.x >= 0 && c.y >= 0 && c.x + c.w <= w + 1e-6 && c.y + c.h <= h + 1e-6)
        assert.ok(c.w >= Math.min(w, zoom) && c.h >= Math.min(h, zoom))
      }
    }
  }
})
test('Вкладені папки та файли обмежені батьківським прямокутником', () => {
  const tree = {
    root: 0,
    path: 'D:',
    size: '100',
    extensions: [],
    tiles: [
      { id: 1, parent: 0, size: '80', ext: null, name: 'A' },
      { id: 2, parent: 0, size: '20', ext: 'txt', name: 'b.txt' },
      { id: 3, parent: 1, size: '60', ext: 'txt', name: 'c.txt' },
      { id: 4, parent: 1, size: '20', ext: 'png', name: 'd.png' },
    ],
  }
  const boxes = nested(tree, 1000, 300)
  assert.equal(boxes.length, 4)
  const dir = boxes[0]
  assert.equal(dir.w * dir.h, 240000)
  assert.ok(dir.header > 0)
  const inner = boxes.filter((b) => b.depth === 1)
  assert.equal(inner.length, 2)
  for (const b of inner) {
    assert.ok(
      b.y >= dir.y + dir.header &&
        b.x >= dir.x &&
        b.x + b.w <= dir.x + dir.w &&
        b.y + b.h <= dir.y + dir.h,
    )
  }
  assert.ok(Math.abs((inner[0].w * inner[0].h) / (inner[1].w * inner[1].h) - 3) < 0.03)
  assert.notEqual(extensionColor('txt', 0), extensionColor('png', 1))
  assert.deepEqual(nested(tree, 0, 120), [])
})
