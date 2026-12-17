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
  const font = await request('/Geist.woff2')
  assert.equal(font.headers.get('content-type'), 'font/woff2')
  assert.match(font.headers.get('content-security-policy'), /font-src 'self'/)
  assert.equal(Buffer.from(await font.arrayBuffer()).toString('ascii', 0, 4), 'wOF2')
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
  const protectedPost = (password, headers = auth) =>
    request('/api/images/protected', 'POST',
      { ...headers, 'Content-Type': 'application/vnd.skrinsut.protected' },
      Buffer.concat([Buffer.from(password + '\n'), png]))
  assert.equal((await protectedPost('test-password', { 'X-Skrinsut': '1' })).status, 401)
  assert.equal((await protectedPost('short')).status, 400)
  const locked = await success(await protectedPost('test-password'))
  const lockedPath = '/i/' + locked.id + '.png'
  assert.equal((await request(lockedPath)).status, 403)
  assert.equal((await request('/api/view/' + locked.id)).status, 403)
  const initialGrant = cookie(await json('/api/unlock/' + locked.id, { password: 'test-password' }))
  assert.equal((await request(lockedPath, 'GET', { cookie: initialGrant })).status, 200)
  await json('/api/images/' + locked.id, {}, session, 'DELETE')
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
      const key = await success(await json('/api/keys', { name: 'Test desktop' }, session))
      const settings = await json('/api/keys/' + key.id + '/config', {}, session)
      assert.equal(settings.status, 200)
      const { stdout } = await promisify(execFile)(
        'cargo',
        ['test', '--locked', '--release', '--', '--include-ignored', '--test-threads=1'],
        {
          cwd: join(import.meta.dirname, '..'),
          env: { ...process.env, SKRINSUT_TEST_SETTINGS: await settings.text() },
          timeout: 180000,
        },
      )
      console.log(stdout)
      const images = (await list()).images.filter((item) => item.uploader === key.id)
      const item = images.find((image) => !image.locked)
      const protectedImage = images.find((image) => image.locked)
      assert.ok(protectedImage)
      assert.equal((await request('/i/' + protectedImage.id + '.png')).status, 403)
      assert.ok(item)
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

test('Individual upload keys, migration and owner-only management', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'skrinsut-keys-'))
  const database = join(dir, 'gallery.sqlite')
  const png = await sharp({ create: { width: 32, height: 20, channels: 3, background: '#33aacc' } })
    .png()
    .toBuffer()
  // A gallery from v0.3 has no attribution information.
  const old = new DatabaseSync(database)
  old.exec(
    'CREATE TABLE shots(id TEXT PRIMARY KEY,title TEXT,created INTEGER,expires INTEGER,pass TEXT,w INTEGER,h INTEGER,size INTEGER,png BLOB,thumb BLOB)',
  )
  old
    .prepare('INSERT INTO shots VALUES(?,?,?,NULL,NULL,32,20,?,?,?)')
    .run('a'.repeat(24), 'Before upgrade', Date.now(), png.length, png, png)
  old.close()
  let server, session
  async function start() {
    server = createCloud({ dir, origin, admin, upload }).server
    server.listen(port, '127.0.0.1')
    await once(server, 'listening')
    session = cookie(await json('/api/login', { key: admin }))
  }
  async function stop() {
    if (server?.listening) {
      server.close()
      await once(server, 'close')
    }
  }
  t.after(async () => {
    await stop()
    rmSync(dir, { recursive: true, force: true })
  })
  await start()
  const read = (path) => request('/api/' + path, 'GET', { cookie: session }).then(success)
  const edit = (path, data = {}, method = 'POST') => json('/api/' + path, data, session, method)
  const config = async (id) => {
    const r = await edit('keys/' + id + '/config')
    assert.equal(r.status, 200)
    assert.match(r.headers.get('content-disposition'), /Cloud\.skrinsut/)
    const lines = (await r.text()).trim().split('\n')
    assert.equal(lines[0], 'server=' + origin)
    assert.equal(lines[2], 'expiry=never')
    assert.ok(/^token=[\w-]{32,128}$/.test(lines[1]))
    return lines[1].slice(6)
  }
  const post = (token) =>
    request(
      '/api/images',
      'POST',
      { 'Content-Type': 'image/png', 'X-Skrinsut': '1', Authorization: 'Bearer ' + token },
      png,
    )
  assert.equal((await read('images?uploader=legacy')).count, 1)
  assert.equal((await read('keys'))[0].name, 'My Desktop')
  assert.ok((await config('desktop')) === upload)
  assert.equal((await post(upload)).status, 201)
  assert.equal((await read('images?uploader=desktop')).count, 1)
  assert.equal(
    (
      await request(
        '/api/images',
        'POST',
        { 'Content-Type': 'image/png', 'X-Skrinsut': '1', cookie: session },
        png,
      )
    ).status,
    201,
  )
  assert.equal((await read('images?uploader=web')).count, 1)
  for (const data of [
    { name: '' },
    { name: 'test', quota: -2 },
    { name: 'test', expires: 1 },
    { name: 43 },
    { name: 'test', disabled: 'true' },
  ])
    assert.equal((await edit('keys', data)).status, 400)
  assert.equal((await request('/api/keys', 'POST', { cookie: session }, '{}')).status, 403)
  const { id } = await success(await edit('keys', { name: 'Friend', expires: Date.now() + 60000 }))
  const path = 'keys/' + id
  const patch = (data) => edit(path, data, 'PATCH').then(success)
  const stats = async () => (await read('keys')).find((k) => k.id === id)
  assert.equal((await edit('keys', { name: 'friend' })).status, 409)
  const token = await config(id)
  const guest = { Authorization: 'Bearer ' + token, 'X-Skrinsut': '1' }
  assert.equal((await json('/api/login', { key: token })).status, 401)
  for (const [url, method] of [
    ['keys', 'GET'],
    ['keys', 'POST'],
    [path, 'PATCH'],
    [path, 'DELETE'],
    [path + '/config', 'POST'],
    [path + '/regenerate', 'POST'],
    ['images', 'GET'],
    ['connect', 'POST'],
  ]) {
    assert.equal((await request('/api/' + url, method, guest)).status, 401)
  }
  const shot = await success(await post(token))
  const first = await stats()
  assert.equal(first.uploads, 1)
  assert.ok(first.lastUsed && first.used > 0 && !('nonce' in first) && !JSON.stringify(first).includes(token))
  assert.equal((await read('images?uploader=' + id)).images[0].id, shot.id)
  assert.equal((await read('images?uploader=' + id + '&filter=locked')).count, 0)
  assert.equal((await request('/api/images/' + shot.id, 'DELETE', guest)).status, 401)
  assert.ok(!('uploader' in (await success(await request('/api/view/' + shot.id)))))
  await patch({ quota: first.used * 2, name: 'Friend 2' })
  const statuses = await Promise.all([post(token), post(token)])
  assert.deepEqual(statuses.map((r) => r.status).sort(), [201, 409])
  assert.equal((await stats()).uploads, 2)
  await success(await edit('images/' + shot.id, {}, 'DELETE'))
  assert.equal((await stats()).used, first.used)
  const another = await success(await post(token))
  const db = new DatabaseSync(database)
  db.prepare('UPDATE shots SET expires=? WHERE id=?').run(Date.now() - 1, another.id)
  assert.equal((await post(token)).status, 201)
  db.prepare('UPDATE upload_keys SET expires=? WHERE id=?').run(Date.now() - 1, id)
  db.close()
  assert.equal((await stats()).status, 'Expired')
  assert.equal((await post(token)).status, 401)
  await patch({ expires: null, quota: null, disabled: true })
  assert.equal((await post(token)).status, 401)
  assert.equal((await edit(path + '/config')).status, 409)
  await patch({ disabled: false })
  assert.equal((await post(token)).status, 201)
  await success(await edit(path + '/regenerate'))
  const rotated = await config(id)
  assert.ok(rotated !== token)
  assert.equal((await post(token)).status, 401)
  const kept = await success(await post(rotated))
  await stop()
  await start()
  assert.ok((await config(id)) === rotated)
  assert.equal((await stats()).uploads, 6)
  await success(await edit(path, {}, 'DELETE'))
  assert.equal((await post(rotated)).status, 401)
  assert.equal((await edit(path + '/regenerate')).status, 409)
  assert.equal((await edit(path, { disabled: false }, 'PATCH')).status, 409)
  assert.equal((await request('/i/' + kept.id + '.png')).status, 200)
  assert.equal((await post(upload)).status, 201)
  await success(await edit('keys/desktop/regenerate'))
  assert.equal((await post(upload)).status, 401)
  const newDesktop = await config('desktop')
  assert.equal((await post(newDesktop)).status, 201)
  await success(await edit('keys/desktop', {}, 'DELETE'))
  await stop()
  await start()
  assert.equal((await edit('connect')).status, 409)
  for (const disabled of [newDesktop, upload, rotated, token])
    assert.equal((await post(disabled)).status, 401)
  assert.equal((await stats()).status, 'Revoked')
})
