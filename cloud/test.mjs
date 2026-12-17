import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { once } from 'node:events'
import { promisify } from 'node:util'
import { execFile } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { DatabaseSync } from 'node:sqlite'
import sharp from 'sharp'
import { createCloud } from './server.mjs'

const admin = randomBytes(32).toString('hex'),
  upload = randomBytes(32).toString('hex')
const port = 48751,
  origin = 'http://127.0.0.1:' + port
const auth = { Authorization: 'Bearer ' + upload }
const request = (path, method = 'GET', headers = {}, body) =>
  fetch(origin + path, { method, headers: { Connection: 'close', ...headers }, body })
const json = (path, obj, cookie = '', method = 'POST') =>
  request(
    path,
    method,
    { 'Content-Type': 'application/json', 'X-Skrinsut': '1', cookie },
    JSON.stringify(obj),
  )
const cookie = (r) => r.headers.get('set-cookie').split(';')[0]
const success = async (r) => {
  const data = await r.json()
  assert.ok(r.ok, JSON.stringify(data))
  return data
}
test('Self-hosted screenshot lifecycle', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'skrinsut-test-'))
  let cloud
  async function start() {
    cloud = createCloud({ dir, origin, admin, upload })
    cloud.server.listen(port, '127.0.0.1')
    await once(cloud.server, 'listening')
  }
  async function stop() {
    if (cloud.server.listening) {
      cloud.server.close()
      await once(cloud.server, 'close')
    }
  }
  t.after(async () => {
    await stop()
    rmSync(dir, { recursive: true, force: true })
  })
  await start()
  const png = await sharp({ create: { width: 64, height: 29, channels: 3, background: '#354667' } })
    .png()
    .toBuffer()
  const post = (buffer, headers = auth, expiry = 'day') =>
    request('/api/images?expiry=' + expiry, 'POST', { 'Content-Type': 'image/png', ...headers }, buffer)
  assert.equal((await request('/api/images')).status, 401)
  assert.equal((await request('/api/images', 'GET', auth)).status, 401)
  assert.equal((await post(png, { 'X-Skrinsut': '1' })).status, 401)
  assert.equal((await post(png, { ...auth, Origin: 'https://invalid.example' })).status, 403)
  assert.equal((await post(png, auth, 'bogus')).status, 400)
  assert.equal((await post(Buffer.from('invalid'))).status, 422)
  assert.equal((await json('/api/login', { key: 'no' })).status, 401)
  const key = cloud.loginLink.split('=')[1]
  let session = cookie(await json('/api/login', { key }))
  assert.equal((await json('/api/login', { key })).status, 401)
  const access = () => ({ cookie: session })
  const list = () => request('/api/images', 'GET', access()).then(success)
  const config = await request('/api/connect', 'POST', { ...access(), 'X-Skrinsut': '1' })
  assert.equal(await config.text(), cloud.config)
  assert.equal((await request('/api/connect', 'POST', auth)).status, 401)
  const saved = await success(await post(png))
  const path = '/api/images/' + saved.id,
    view = '/api/view/' + saved.id,
    file = '/i/' + saved.id + '.png'
  assert.match(saved.id, /^[\w-]{24}$/)
  assert.equal(saved.url, origin + '/s/' + saved.id)
  assert.equal((await list()).total, 1)
  assert.equal((await request(file)).headers.get('Content-Type'), 'image/png')
  assert.equal((await request('/thumb/' + saved.id)).status, 401)
  assert.equal(
    (await request('/thumb/' + saved.id, 'GET', access())).headers.get('Content-Type'),
    'image/webp',
  )
  assert.equal((await request(path, 'DELETE', auth)).status, 401)
  assert.equal((await request(path, 'PATCH', auth, '{}')).status, 401)
  assert.equal((await request('/thumb/' + saved.id, 'GET', auth)).status, 401)
  assert.equal((await request(file)).headers.get('Cache-Control'), 'private, no-store')
  assert.equal((await request(path, 'DELETE', access())).status, 403)
  const update = (data) => json(path, data, session, 'PATCH').then(success)
  await update({ title: 'Test capture', password: 'correct-horse', expiry: 'never' })
  assert.equal((await request(file + '?download', 'GET', auth)).status, 403)
  assert.equal((await request(file, 'HEAD')).status, 403)
  assert.equal(
    (await request(file, 'GET', access())).headers.get('Cross-Origin-Resource-Policy'),
    'same-origin',
  )
  assert.equal((await request(file)).status, 403)
  assert.equal((await request(view)).status, 403)
  assert.ok(!(await (await request('/s/' + saved.id)).text()).includes('og:image'))
  assert.equal((await json('/api/unlock/' + saved.id, { password: 'wrong' })).status, 403)
  const grant = cookie(await json('/api/unlock/' + saved.id, { password: 'correct-horse' }))
  assert.equal((await request(file, 'GET', { cookie: grant })).status, 200)
  assert.equal((await request('/api/images', 'GET', { cookie: grant })).status, 401)
  await update({ password: 'different-password' })
  assert.equal((await request(file, 'GET', { cookie: grant })).status, 403)
  await update({ password: null })
  assert.equal((await request(file)).status, 200)
  await stop()
  await start()
  session = cookie(await json('/api/login', { key: admin }))
  assert.equal((await list()).images[0].title, 'Test capture')
  const db = new DatabaseSync(join(dir, 'gallery.sqlite'))
  db.prepare('UPDATE shots SET expires=? WHERE id=?').run(Date.now() - 1, saved.id)
  db.close()
  for (const p of [file, view, '/s/' + saved.id]) assert.equal((await request(p)).status, 404)
  assert.equal((await list()).total, 0)
  const another = await success(await post(png))
  await success(await json('/api/images/' + another.id, {}, session, 'DELETE'))
  assert.equal((await request('/i/' + another.id + '.png')).status, 404)
  if (process.env.TEST_DESKTOP === '1') {
    await t.test('Windows desktop to gallery', async () => {
      const { stdout } = await promisify(execFile)(
        'cargo',
        ['test', '--locked', '--release', '--', '--include-ignored', '--test-threads=1'],
        {
          cwd: join(import.meta.dirname, '..'),
          env: { ...process.env, SKRINSUT_TEST_SETTINGS: cloud.config },
          timeout: 180000,
        },
      )
      console.log(stdout)
      const item = (await list()).images[0]
      assert.equal(item.w, 778)
      assert.equal(item.h, 360)
      const bytes = Buffer.from(await (await request('/i/' + item.id + '.png')).arrayBuffer())
      const pixel = await sharp(bytes)
        .extract({ left: 63, top: 224, width: 1, height: 1 })
        .removeAlpha()
        .raw()
        .toBuffer()
      assert.equal(pixel.toString('hex'), 'ff465c')
    })
  }
  await json('/api/logout', {}, session)
  assert.equal((await request('/api/images', 'GET', access())).status, 401)
  assert.equal((await request('/api/connect', 'POST', { ...access(), 'X-Skrinsut': '1' })).status, 401)
})
