import { mkdtempSync, mkdirSync, linkSync, writeFileSync, symlinkSync } from 'node:fs'
import { join, dirname } from 'node:path'
import { tmpdir } from 'node:os'

const root = mkdtempSync(join(tmpdir(), 'MFTree-Test-'))
function file(path, bytes, seed = 1) {
  const dest = join(root, path)
  mkdirSync(dirname(dest), { recursive: true })
  writeFileSync(dest, Buffer.alloc(bytes, seed), { flag: 'wx' })
}
file('.mftree-test', 1)
file('Documents/report.txt', 1024)
file('Documents/report-copy.txt', 1024)
file('Documents/different.txt', 1024, 2)
file('Images/image01.jpg', 32000)
file('Images/image02.png', 700000, 3)
file('Archives/archive.zip', 2 ** 20)
file('Archives/archive-copy.zip', 2 ** 20)
file('Nested/Level1/Level2/Level3/data.bin', 37)
file('Українська папка/Звіт.txt', 0)
file('Українська папка/Приклад документа.txt', 8192)
file('Unicode/日本語.txt', 1)
file('Excluded/skip.dat', 112)
file('Large/data.bin', 3 * 2 ** 20, 7)
file('Temporary/temp.tmp', 42)
file('recording.mp4', 2 ** 20 + 1064, 8)
file('photo.png', 2 ** 19, 9)
file('readme.pdf', 301764, 10)
file('bundle.zip', 936000, 11)
for (const name of ['Empty', 'Hardlinks', 'ReparsePoints']) mkdirSync(join(root, name))
try {
  linkSync(join(root, 'Documents/report.txt'), join(root, 'Hardlinks/report.txt'))
  symlinkSync(root, join(root, 'ReparsePoints/loop'), 'junction')
} catch (e) {
  console.warn(e.message)
}
console.log(root)
