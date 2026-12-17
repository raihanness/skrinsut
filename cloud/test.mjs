import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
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
  for (const path of [
    '/owner.key',
    '/upload.key',
    '/data/owner.key',
    '/data/upload.key',
    '/.env',
    '/gallery.sqlite',
  ])
    assert.equal((await request(path)).status, 404)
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
  assert.equal(config.headers.get('cache-control'), 'private, no-store')
  assert.ok(!cloud.config.includes(admin))
  assert.ok(cloud.config.includes(upload))
  assert.equal(await config.text(), cloud.config)
  const visibleKeys = await (await request('/api/keys', 'GET', access())).text()
  assert.ok(!visibleKeys.includes(upload) && !visibleKeys.includes(admin))
  assert.equal(
    (
      await request('/api/connect', 'POST', {
        ...access(),
        'X-Skrinsut': '1',
        'Sec-Fetch-Site': 'cross-site',
      })
    ).status,
    403,
  )
  assert.equal((await request('/api/connect', 'POST', auth)).status, 401)
  const protectedPost = (password, headers = auth) =>
    request(
      '/api/images/protected',
      'POST',
      { ...headers, 'Content-Type': 'application/vnd.skrinsut.protected' },
      Buffer.concat([Buffer.from(password + '\n'), png]),
    )
  assert.equal((await protectedPost('test-password', { 'X-Skrinsut': '1' })).status, 401)
  assert.equal((await protectedPost('short')).status, 400)
  const locked = await success(await protectedPost('test-password'))
  const lockedPath = '/i/' + locked.id + '.png'
  assert.equal((await request(lockedPath)).status, 403)
  assert.equal((await request('/api/view/' + locked.id)).status, 403)
  const initialGrant = cookie(await json('/api/unlock/' + locked.id, { password: 'test-password' }))
  assert.equal((await request(lockedPath, 'GET', { cookie: initialGrant })).status, 200)
  const lockedView = '/api/view/' + locked.id
  const lockedMeta = await success(await request(lockedView, 'GET', { cookie: initialGrant }))
  assert.ok(lockedMeta.viewToken && !('views' in lockedMeta))
  assert.equal((await json(lockedView, { token: lockedMeta.viewToken })).status, 403)
  await success(await json(lockedView, { token: lockedMeta.viewToken }, initialGrant))
  assert.equal((await list()).views, 1)
  await json('/api/images/' + locked.id, {}, session, 'DELETE')
  assert.equal((await list()).views, 0)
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
  for (const page of [file, file + '?download', view, '/s/' + saved.id]) {
    assert.equal((await request(page, 'HEAD')).status, 200)
    assert.equal((await request(page)).status, 200)
  }
  assert.equal((await list()).views, 0)
  assert.ok(!('viewToken' in (await success(await request(view, 'GET', access())))))
  const { viewToken } = await success(await request(view))
  assert.ok(viewToken)
  await success(await json(view, { token: viewToken }, session))
  await success(await json(view, { token: 'bad' }))
  assert.equal((await list()).views, 0)
  await Promise.all([json(view, { token: viewToken }), json(view, { token: viewToken })])
  assert.equal((await list()).views, 1)
  assert.equal((await list()).images[0].views, 1)
  const stale = await success(await request(view))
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
  assert.equal((await json(view, { token: stale.viewToken })).status, 403)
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
  assert.equal((await list()).views, 1)
  const db = new DatabaseSync(join(dir, 'gallery.sqlite'))
  db.prepare('UPDATE shots SET expires=? WHERE id=?').run(Date.now() - 1, saved.id)
  db.close()
  for (const p of [file, view, '/s/' + saved.id]) assert.equal((await request(p)).status, 404)
  assert.equal((await list()).total, 0)
  assert.equal((await list()).views, 0)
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
  const second = cookie(await json('/api/login', { key: admin }))
  assert.equal((await json('/api/logout-all', {})).status, 401)
  assert.equal((await request('/api/logout-all', 'POST', auth)).status, 401)
  await success(await json('/api/logout-all', {}, second))
  assert.equal((await request('/api/images', 'GET', { cookie: second })).status, 401)
  assert.equal((await request('/api/images', 'GET', access())).status, 401)
  assert.ok((await post(png)).ok)
  session = cookie(await json('/api/login', { key: admin }))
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

test('Turnstile gates owner sign-in only and never serves the secret', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'skrinsut-turnstile-'))
  const siteKey = 'synthetic-site-key'
  const secretKey = randomBytes(32).toString('hex')
  const options = { dir, origin, admin, upload, siteKey, secretKey }
  for (const override of [{ siteKey: '' }, { secretKey: '' }, { siteKey: '"bad"' }, { siteKey: secretKey }])
    assert.throws(() => createCloud({ ...options, ...override }), /TURNSTILE/)
  const envFile = join(dir, 'turnstile.env')
  writeFileSync(envFile, 'TURNSTILE_SITE_KEY=' + siteKey)
  assert.throws(() => createCloud({ dir, origin }), /turnstile.env/)
  writeFileSync(envFile, 'TURNSTILE_SITE_KEY=' + siteKey + '\nTURNSTILE_SECRET_KEY=' + secretKey)
  const { server, loginLink } = createCloud({ dir, origin, admin, upload })
  t.after(async () => {
    server.close()
    await once(server, 'close')
    rmSync(dir, { recursive: true, force: true })
  })
  server.listen(port, '127.0.0.1')
  await once(server, 'listening')
  const realFetch = globalThis.fetch
  const calls = []
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    if (url.startsWith(origin + '/')) return realFetch(url, options)
    calls.push({ url, options })
    const token = options.body.get('response')
    if (token === 'network') throw Error('unavailable')
    if (token === 'error') return new Response('failure', { status: 500 })
    return Response.json({
      success: token !== 'invalid',
      action: token === 'action' ? 'something_else' : 'owner_login',
      hostname: token === 'host' ? 'unrelated.example' : '127.0.0.1',
    })
  })
  assert.equal(loginLink, origin)
  for (const path of ['/turnstile.env', '/data/turnstile.env'])
    assert.equal((await request(path)).status, 404)
  const gate = await request('/')
  assert.match(gate.headers.get('content-security-policy'), /frame-src https:\/\/challenges.cloudflare.com/)
  const html = await gate.text()
  assert.ok(html.includes(siteKey) && !html.includes(secretKey))
  assert.ok(!html.includes(admin) && !html.includes(upload))
  assert.doesNotMatch(html, /type="password"/)
  const verify = (token) => json('/api/challenge', { token })
  const signIn = (ticket = '', key = admin) => json('/api/login', { key }, ticket)
  assert.equal((await signIn()).status, 403)
  for (const token of [null, '', 'a'.repeat(2049)]) assert.equal((await verify(token)).status, 403)
  assert.equal(calls.length, 0)
  for (const token of ['host', 'action', 'invalid']) assert.equal((await verify(token)).status, 403)
  for (const token of ['network', 'error']) assert.equal((await verify(token)).status, 503)
  const one = cookie(await verify('first'))
  assert.equal((await signIn(one, 'incorrect')).status, 401)
  assert.equal((await signIn(one)).status, 403)
  const result = await verify('second')
  assert.match(result.headers.get('set-cookie'), /HttpOnly; SameSite=Strict; Max-Age=120/)
  const ticket = cookie(result)
  const form = await request('/', 'GET', { cookie: ticket })
  assert.doesNotMatch(form.headers.get('content-security-policy'), /cloudflare/)
  assert.match(await form.text(), /type="password"/)
  const session = cookie(await signIn(ticket))
  assert.equal((await signIn(ticket)).status, 403)
  assert.equal((await request('/api/keys', 'GET', { cookie: session })).status, 200)
  for (const { url, options } of calls) {
    assert.equal(url, 'https://challenges.cloudflare.com/turnstile/v0/siteverify')
    assert.equal(options.method, 'POST')
    assert.equal(options.redirect, 'error')
    assert.deepEqual([...options.body.keys()].sort(), ['response', 'secret'])
    assert.ok(options.body.get('secret') === secretKey)
    assert.ok(!options.body.toString().includes(admin))
  }
  const png = await sharp({ create: { width: 4, height: 4, channels: 3, background: '#abcd00' } })
    .png()
    .toBuffer()
  const shot = await success(
    await request('/api/images', 'POST', { ...auth, 'Content-Type': 'image/png' }, png),
  )
  const page = await request('/s/' + shot.id)
  assert.doesNotMatch(page.headers.get('content-security-policy'), /cloudflare/)
  assert.doesNotMatch(await page.text(), /challenge.js|owner-check/)
  assert.equal((await request('/i/' + shot.id + '.png')).status, 200)
})

test('HTTPS gallery uses host-only secure owner sessions and has no local login link', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'skrinsut-https-'))
  const publicURL = origin.replace('http:', 'https:')
  const { server, loginLink } = createCloud({ dir, origin: publicURL, admin, upload })
  t.after(async () => {
    server.close()
    await once(server, 'close')
    rmSync(dir, { recursive: true, force: true })
  })
  // Simulate TLS terminated by the reverse proxy on the same host.
  server.listen(port, '127.0.0.1')
  await once(server, 'listening')
  assert.equal(loginLink, publicURL)
  const first = await json('/api/login', { key: admin })
  const header = first.headers.get('set-cookie')
  assert.match(header, /^__Host-skr_owner=/)
  assert.match(header, /Path=\/; HttpOnly; SameSite=Strict; Max-Age=86400; Secure/)
  assert.doesNotMatch(header, /Domain=/i)
  const second = await json('/api/login', { key: admin }, cookie(first))
  assert.equal((await request('/api/keys', 'GET', { cookie: cookie(first) })).status, 401)
  assert.equal((await request('/api/keys', 'GET', { cookie: cookie(second) })).status, 200)
})

test('Private organization, bulk changes, metadata removal and atomic one-time access', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'skrinsut-gallery-'))
  const { server } = createCloud({ dir, origin, admin, upload })
  server.listen(port, '127.0.0.1')
  await once(server, 'listening')
  t.after(async () => {
    server.close()
    await once(server, 'close')
    rmSync(dir, { recursive: true, force: true })
  })
  const session = cookie(await json('/api/login', { key: admin }))
  const owner = { cookie: session }
  const read = async (path = 'images') => success(await request('/api/' + path, 'GET', owner))
  const png = await sharp({ create: { width: 42, height: 24, channels: 3, background: '#abcdef' } })
    .withExif({ IFD0: { Artist: 'private author' } })
    .withMetadata()
    .jpeg()
    .toBuffer()
  assert.ok((await sharp(png).metadata()).exif)
  const put = async (params = '') =>
    success(await request('/api/images' + params, 'POST', { ...auth, 'Content-Type': 'image/jpeg' }, png))
  const a = await put('?singleUse=1'),
    b = await put()
  const ids = [a.id, b.id]
  const patch = (id, data) => json('/api/images/' + id, data, session, 'PATCH')
  const bulk = (action, value, items = ids) => json('/api/bulk', { ids: items, action, value }, session)
  assert.equal(a.direct, null)
  for (const path of ['/i/' + b.id + '.png', '/thumb/' + b.id]) {
    const data = Buffer.from(await (await request(path, 'GET', owner)).arrayBuffer())
    const meta = await sharp(data).metadata()
    for (const field of ['exif', 'icc', 'iptc', 'xmp']) assert.equal(meta[field], undefined)
  }
  assert.equal((await request('/api/stats', 'GET', auth)).status, 401)
  assert.equal(
    (await request('/api/bulk', 'POST', auth, JSON.stringify({ action: 'delete', ids }))).status,
    401,
  )
  assert.equal((await bulk('delete', null, [a.id, a.id])).status, 400)
  assert.equal((await bulk('delete', null, [a.id, 'z'.repeat(24)])).status, 409)
  assert.equal((await bulk('collection', 'x'.repeat(61))).status, 400)
  await success(await bulk('collection', 'Design'))
  await success(await bulk('expiry', 'hour'))
  await success(await patch(a.id, { favorite: true }))
  const filtered = await read('images?filter=favorites&collection=Design')
  assert.equal(filtered.count, 1)
  assert.equal(filtered.images[0].id, a.id)
  assert.equal((await read('images?filter=expiring')).count, 2)
  assert.deepEqual(filtered.collections, ['Design'])
  const archive = Buffer.from(await (await bulk('download')).arrayBuffer())
  assert.equal(archive.readUInt32LE(0), 0x04034b50)
  assert.equal(archive.readUInt16LE(archive.length - 12), 2)
  for (const id of ids) assert.ok(archive.includes('Skrinsut-' + id + '.png'))
  const page = '/s/' + a.id,
    view = '/api/view/' + a.id,
    direct = '/i/' + a.id + '.png',
    reveal = '/api/reveal/' + a.id
  assert.ok(!(await (await request(page)).text()).includes('og:image'))
  assert.equal((await request(direct)).status, 404)
  assert.equal((await request(direct, 'GET', owner)).status, 200)
  assert.equal((await request(reveal)).status, 405)
  assert.equal((await request(reveal, 'POST')).status, 403)
  assert.equal((await json(reveal, {}, session)).status, 405)
  const prompt = await success(await request(view))
  assert.ok(prompt.reveal)
  for (const field of ['favorite', 'collection', 'viewToken', 'views']) assert.ok(!(field in prompt))
  await success(await patch(a.id, { password: 'test password' }))
  assert.equal((await json(reveal, {})).status, 403)
  const grant = cookie(await json('/api/unlock/' + a.id, { password: 'test password' }))
  const race = await Promise.all([json(reveal, {}, grant), json(reveal, {}, grant)])
  assert.deepEqual(race.map((r) => r.status).sort(), [200, 404])
  assert.equal(race.find((r) => r.ok).headers.get('content-type'), 'image/png')
  await success(await patch(a.id, { singleUse: true, title: 'Changed' }))
  assert.equal((await request(page)).status, 404)
  assert.equal((await request(view, 'GET', { cookie: grant })).status, 404)
  assert.equal((await request(direct, 'GET', { cookie: grant })).status, 404)
  assert.equal((await read('images?filter=single')).images[0].views, 1)
  const stats = await read('stats')
  assert.equal(stats.total, 2)
  assert.ok(stats.free >= 0 && stats.thumbnails > 0 && stats.png > 0)
  assert.equal(
    stats.days.reduce((sum, d) => sum + d.uploads, 0),
    2,
  )
  assert.equal(
    stats.days.reduce((sum, d) => sum + d.views, 0),
    1,
  )
  await success(await bulk('delete'))
  assert.equal((await read()).total, 0)
  assert.deepEqual((await read()).collections, [])
})
