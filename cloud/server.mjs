import { createServer } from 'node:http'
import { createHmac, randomBytes, scrypt, timingSafeEqual } from 'node:crypto'
import { parseEnv, promisify } from 'node:util'
import { DatabaseSync } from 'node:sqlite'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { spawn } from 'node:child_process'
import sharp from 'sharp'
import { gallery } from './gallery.mjs'
import { uploadKeys } from './keys.mjs'

const root = fileURLToPath(new URL('.', import.meta.url))
const secret = (n = 32) => randomBytes(n).toString('base64url')
const derive = promisify(scrypt)
const MAX = 20 * 1024 * 1024
const lifetime = { never: 0, hour: 3600, day: 86400, week: 604800, month: 2592000 }
const mime = {
  'index.html': 'text/html',
  'app.js': 'text/javascript',
  'challenge.js': 'text/javascript',
  'style.css': 'text/css',
  'Geist.woff2': 'font/woff2',
  'Geist-OFL.txt': 'text/plain',
  'mark.svg': 'image/svg+xml',
}
const assets = Object.fromEntries(
  Object.keys(mime).map((k) => [k, readFileSync(join(root, 'web', k), k.endsWith('.woff2') ? null : 'utf8')]),
)
const safe = (a, b) => {
  const x = Buffer.from(a),
    y = Buffer.from(b)
  return x.length === y.length && timingSafeEqual(x, y)
}
function fail(status, message) {
  throw Object.assign(new Error(message), { status })
}
function expiry(v) {
  if (typeof v !== 'string' || !Object.hasOwn(lifetime, v)) fail(400, 'Unknown expiration.')
  return lifetime[v] ? Date.now() + 1000 * lifetime[v] : null
}
async function body(req, max = 4096) {
  if (+req.headers['content-length'] > max) fail(413, 'File too large. The limit is 20 MiB.')
  const chunks = []
  let size = 0
  for await (const chunk of req.iterator({ destroyOnReturn: false })) {
    size += chunk.length
    if (size > max) fail(413, 'Request too large.')
    chunks.push(chunk)
  }
  return Buffer.concat(chunks)
}
async function json(req) {
  const data = await body(req)
  try {
    const obj = JSON.parse(data)
    if (obj && typeof obj === 'object' && !Array.isArray(obj)) return obj
  } catch {}
  fail(400, 'Invalid request.')
}
function title(text) {
  return (
    String(text ?? '')
      .replace(/[\x00-\x1f\x7f]/g, ' ')
      .trim()
      .slice(0, 100) || 'Screenshot'
  )
}
function getKey(dir, name, env) {
  if (env) {
    if (!/^[a-zA-Z0-9_-]{32,128}$/.test(env)) throw Error(name + ' needs 32 to 128 URL-safe characters.')
    return env
  }
  const path = join(dir, name + '.key')
  if (!existsSync(path)) writeFileSync(path, secret() + '\n', { mode: 0o600, flag: 'wx' })
  const key = readFileSync(path, 'utf8').trim()
  if (!/^[a-zA-Z0-9_-]{32,128}$/.test(key)) throw Error('Invalid ' + name + '.key')
  return key
}
// Short-lived, single-use tickets. Keep memory bounded even when a viewer
// never loads the PNG or abandons the sign-in flow.
function tickets(limit) {
  const pending = new Map()
  const valid = (id, purpose) => {
    const entry = pending.get(id)
    return !!entry && entry.purpose === purpose && entry.until > Date.now()
  }
  return {
    issue(purpose) {
      if (pending.size >= limit) pending.delete(pending.keys().next().value)
      const id = secret()
      pending.set(id, { purpose, until: Date.now() + 120000 })
      return id
    },
    valid,
    consume(id, purpose) {
      return valid(id, purpose) && pending.delete(id)
    },
  }
}

const challengePage = readFileSync(join(root, 'web', 'challenge.html'), 'utf8')
async function verifyTurnstile(token, secretKey, hostname) {
  if (typeof token !== 'string' || !token.length || token.length > 2048)
    fail(403, 'Please complete the verification.')
  let data
  try {
    const response = await fetch('https://challenges.cloudflare.com/turnstile/v0/siteverify', {
      method: 'POST',
      body: new URLSearchParams({ secret: secretKey, response: token }),
      redirect: 'error',
      signal: AbortSignal.timeout(7000),
    })
    if (!response.ok) throw Error()
    data = await response.json()
  } catch {
    fail(503, 'Verification is unavailable. Please retry shortly.')
  }
  if (data?.success !== true || data.hostname !== hostname || data.action !== 'owner_login')
    fail(403, 'Verification failed or expired. Please retry.')
}

// Tunnel deployments can keep these two credentials in the private data mount.
// Do not import arbitrary file entries into the Node process environment.
function turnstileSettings(dir) {
  let text
  try {
    text = readFileSync(join(dir, 'turnstile.env'), 'utf8')
  } catch (error) {
    if (error.code === 'ENOENT') return {}
    throw Error('Cannot read turnstile.env. Check the file permissions.')
  }
  const settings = parseEnv(text)
  const siteKey = settings.TURNSTILE_SITE_KEY
  const secretKey = settings.TURNSTILE_SECRET_KEY
  if (!siteKey || !secretKey || Object.keys(settings).length !== 2)
    throw Error('Set both Turnstile keys in turnstile.env or remove the file.')
  return { siteKey, secretKey }
}

export function createCloud({ dir, origin, admin, upload, siteKey = '', secretKey = '', local = false }) {
  const url = new URL(origin)
  if (
    url.origin !== origin ||
    (url.protocol !== 'https:' &&
      !(url.protocol === 'http:' && ['127.0.0.1', 'localhost'].includes(url.hostname)))
  )
    throw Error('Use a bare HTTPS origin or HTTP on localhost, without a trailing slash.')
  if (!local && !siteKey && !secretKey) {
    const file = turnstileSettings(dir)
    siteKey = file.siteKey || ''
    secretKey = file.secretKey || ''
  }
  const challenge = !!(siteKey || secretKey)
  const validKey = (v) => typeof v === 'string' && /^[\w-]{1,256}$/.test(v)
  if (challenge && (!validKey(siteKey) || !validKey(secretKey) || siteKey === secretKey))
    throw Error('Configure both TURNSTILE_SITE_KEY and TURNSTILE_SECRET_KEY with distinct valid values.')
  const cookiePrefix = url.protocol === 'https:' ? '__Host-' : ''
  const ownerCookie = cookiePrefix + 'skr_owner'
  const verifyCookie = cookiePrefix + 'skr_verified'
  const verification = tickets(128)
  const views = tickets(4096)
  mkdirSync(dir, { recursive: true, mode: 0o700 })
  const ownerKey = getKey(dir, 'owner', admin)
  const uploadKey = getKey(dir, 'upload', upload)
  if (ownerKey === uploadKey) throw Error('Owner and upload keys must differ.')
  if (challenge && [ownerKey, uploadKey].some((k) => k === siteKey || k === secretKey))
    throw Error('Turnstile keys must be separate from gallery credentials.')
  const db = new DatabaseSync(join(dir, 'gallery.sqlite'))
  db.exec('PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;')
  db.exec(
    'CREATE TABLE IF NOT EXISTS shots(id TEXT PRIMARY KEY,title TEXT,created INTEGER,expires INTEGER,pass TEXT,w INTEGER,h INTEGER,size INTEGER,png BLOB,thumb BLOB); CREATE INDEX IF NOT EXISTS recent ON shots(created DESC); CREATE INDEX IF NOT EXISTS expiry ON shots(expires);',
  )
  const keys = uploadKeys(db, ownerKey, uploadKey, origin, fail)
  // Preserve the original shots layout for older servers and rollback.
  db.exec(`CREATE TABLE IF NOT EXISTS shot_views(
    shot_id TEXT PRIMARY KEY REFERENCES shots(id) ON DELETE CASCADE,
    views INTEGER NOT NULL DEFAULT 0
  )`)
  const library = gallery(db, dir, fail, expiry)
  let downloading = false
  const fields = 'id,title,created,expires,w,h,size,pass IS NOT NULL AS locked'
  const purge = () => db.prepare('DELETE FROM shots WHERE expires IS NOT NULL AND expires<=?').run(Date.now())
  purge()
  const timer = setInterval(purge, 60000).unref()
  let oneTime = !challenge && url.protocol === 'http:' ? secret() : null,
    issued = Date.now(),
    inFlight = 0
  const attempts = new Map()
  function throttle(id) {
    let row = attempts.get(id)
    if (!row || row.until < Date.now()) {
      row = { count: 0, until: Date.now() + 60000 }
      if (attempts.size > 1024) attempts.delete(attempts.keys().next().value)
      attempts.set(id, row)
    }
    if (++row.count > 15) fail(429, 'Too many attempts. Try again in a minute.')
  }
  const sessions = new Map()
  // Bound memory spent on scrypt even across different protected links.
  let passwordJobs = 0
  async function passwordHash(password, salt) {
    if (passwordJobs >= 2) fail(429, 'The server is busy. Retry shortly.')
    passwordJobs++
    try {
      return (await derive(password, salt, 32)).toString('hex')
    } finally {
      passwordJobs--
    }
  }
  async function makePassword(password) {
    if (typeof password !== 'string' || password.length < 8 || password.length > 200)
      fail(400, 'Use a password of 8 to 200 characters.')
    const salt = secret(16)
    return salt + '.' + (await passwordHash(password, salt))
  }
  const sign = (text) => createHmac('sha256', ownerKey).update(text).digest('base64url')
  const server = createServer({ requestTimeout: 45000, headersTimeout: 10000 }, async (req, res) => {
    res.setHeader('Cache-Control', 'private, no-store')
    res.setHeader('X-Content-Type-Options', 'nosniff')
    res.setHeader('X-Frame-Options', 'DENY')
    res.setHeader('Permissions-Policy', 'camera=(), microphone=(), geolocation=(), payment=()')
    res.setHeader('X-Robots-Tag', 'noindex, nofollow, noarchive')
    res.setHeader('Referrer-Policy', 'no-referrer')
    const policy = (verify = false) => {
      const cf = verify ? ' https://challenges.cloudflare.com' : ''
      res.setHeader(
        'Content-Security-Policy',
        "default-src 'none'; script-src 'self'" +
          cf +
          "; connect-src 'self'; " +
          (verify ? 'frame-src' + cf + '; ' : '') +
          "style-src 'self'; font-src 'self'; img-src 'self' blob:; base-uri 'none'; frame-ancestors 'none'; form-action 'self'",
      )
    }
    policy()
    const send = (code, data, type = 'application/json') => {
      res.writeHead(code, { 'Content-Type': type })
      res.end(type === 'application/json' ? JSON.stringify(data) : data)
    }
    const ok = (obj) => send(200, obj)
    const cookie = (name, value, age) =>
      res.setHeader(
        'Set-Cookie',
        name +
          '=' +
          value +
          '; Path=/; HttpOnly; SameSite=Strict; Max-Age=' +
          age +
          (url.protocol === 'https:' ? '; Secure' : ''),
      )
    try {
      if (req.headers.host !== url.host) fail(400, 'Server address mismatch.')
      const { pathname: path, searchParams: q } = new URL(req.url, origin)
      const method = req.method,
        read = method === 'GET' || method === 'HEAD'
      const cookies = Object.fromEntries((req.headers.cookie || '').split(/;\s*/).map((s) => s.split('=')))
      const sid = cookies[ownerCookie]
      const owner = sessions.get(sid) > Date.now()
      const bearer = keys.authenticate(req.headers.authorization)
      if (
        !read &&
        ((req.headers['sec-fetch-site'] &&
          !['same-origin', 'none'].includes(req.headers['sec-fetch-site'])) ||
          (req.headers.origin && req.headers.origin !== origin) ||
          (!bearer && req.headers['x-skrinsut'] !== '1'))
      )
        fail(403, 'Invalid request origin.')
      const file = path.slice(1)
      if (read && file !== 'index.html' && Object.hasOwn(assets, file))
        return send(200, assets[file], mime[file] + (mime[file].startsWith('text/') ? '; charset=utf-8' : ''))
      const page = (tags = '', status = 200) =>
        send(status, assets['index.html'].replace('<!--meta-->', tags), 'text/html; charset=utf-8')
      if (read && path === '/') {
        if (challenge && !owner && !verification.valid(cookies[verifyCookie], 'owner')) {
          policy(true)
          return send(200, challengePage.replace('SITE_KEY', siteKey), 'text/html; charset=utf-8')
        }
        return page(challenge ? '<meta name="owner-check" content="required">' : '')
      }
      if (challenge && method === 'POST' && path === '/api/challenge') {
        throttle('challenge')
        const { token } = await json(req)
        await verifyTurnstile(token, secretKey, url.hostname)
        cookie(verifyCookie, verification.issue('owner'), 120)
        return ok({ ok: true })
      }
      if (read && path === '/health') return ok({ ok: true })
      if (method === 'POST' && path === '/api/login') {
        const { key } = await json(req)
        if (challenge && !verification.consume(cookies[verifyCookie], 'owner'))
          fail(403, 'Please verify again before signing in.')
        throttle('login')
        if (
          typeof key !== 'string' ||
          !(safe(key, ownerKey) || (oneTime && Date.now() - issued < 300000 && safe(key, oneTime)))
        )
          fail(401, 'Invalid or expired sign-in key.')
        sessions.delete(sid)
        oneTime = null
        attempts.delete('login')
        for (const [id, until] of sessions) if (until <= Date.now()) sessions.delete(id)
        if (sessions.size >= 50) sessions.delete(sessions.keys().next().value)
        const id = secret()
        sessions.set(id, Date.now() + 86400000)
        cookie(ownerCookie, id, 86400)
        return ok({ ok: true })
      }
      if (method === 'POST' && (path === '/api/logout' || path === '/api/logout-all')) {
        if (path === '/api/logout-all') {
          if (!owner) fail(401, 'Sign in to manage sessions.')
          sessions.clear()
        } else sessions.delete(sid)
        cookie(ownerCookie, '', 0)
        return ok({ ok: true })
      }
      const keyRoute = path.match(/^\/api\/keys(?:\/([\w-]+)(?:\/(config|regenerate))?)?$/)
      if (keyRoute || path === '/api/connect') {
        if (!owner) fail(401, 'Sign in to manage desktop access.')
        const [, id, action] = keyRoute || [null, 'desktop', 'config']
        if (read && !id) {
          purge()
          return ok(keys.list())
        }
        if (!action && ((!id && method === 'POST') || (id && method === 'PATCH')))
          return ok(keys.save(id, await json(req)))
        if (id && !action && method === 'DELETE') return ok(keys.change(id, 'revoke'))
        if (action === 'regenerate' && method === 'POST') return ok(keys.change(id, action))
        if (action !== 'config' || method !== 'POST') fail(405, 'Method not allowed.')
        const config = keys.config(id)
        res.setHeader('Content-Disposition', 'attachment; filename="Cloud.skrinsut"')
        return send(200, config, 'text/plain')
      }
      const protectedUpload = path === '/api/images/protected'
      if ((path === '/api/images' || protectedUpload) && method === 'POST') {
        if (!owner && !bearer) fail(401, 'A valid upload key is required.')
        const formats = protectedUpload
          ? ['application/vnd.skrinsut.protected']
          : ['image/png', 'image/jpeg', 'image/webp']
        if (!formats.includes(req.headers['content-type'])) fail(415, 'Choose a PNG, JPEG or WebP image.')
        const expires = expiry(q.get('expiry') || 'never')
        if (inFlight >= 3) fail(503, 'The server is busy. Retry shortly.')
        inFlight++
        try {
          let bytes = await body(req, MAX)
          let pass = null
          if (protectedUpload) {
            // UTF-8 password, one newline, then the original PNG. Never put
            // the password in the URL, a request header or the gallery title.
            const end = bytes.indexOf(10)
            if (end < 8 || end > 800) fail(400, 'Invalid protected upload.')
            const password = bytes.toString('utf8', 0, end)
            if (!Buffer.from(password).equals(bytes.subarray(0, end))) fail(400, 'Invalid password.')
            bytes = bytes.subarray(end + 1)
            pass = await makePassword(password)
          }
          if (!(
            bytes.subarray(0, 8).equals(Buffer.from('89504e470d0a1a0a', 'hex')) ||
            (bytes[0] === 255 && bytes[1] === 216 && bytes[2] === 255) ||
            (bytes.toString('ascii', 0, 4) === 'RIFF' && bytes.toString('ascii', 8, 12) === 'WEBP')
          ))
            fail(422, 'Unrecognized image format.')
          let png, thumb, info
          try {
            const image = sharp(bytes, { limitInputPixels: 40000000, failOn: 'warning' })
            const meta = await image.metadata()
            if (!['png', 'jpeg', 'webp'].includes(meta.format) || (meta.pages || 1) > 1) throw Error()
            // Apply EXIF orientation before re-encoding. Both outputs intentionally
            // use Sharp's metadata-free defaults, verified with tagged inputs.
            const result = await image.autoOrient().png().toBuffer({ resolveWithObject: true })
            png = result.data
            info = result.info
            thumb = await sharp(png, { limitInputPixels: 40000000 })
              .resize({ width: 640, height: 400, fit: 'inside', withoutEnlargement: true })
              .webp({ quality: 83 })
              .toBuffer()
          } catch {
            fail(422, 'Use a valid still PNG, JPEG or WebP up to 40 megapixels.')
          }
          if (png.length > MAX * 2) fail(413, 'The converted PNG exceeds 40 MiB.')
          const id = secret(18),
            created = Date.now()
          const name = title(
            q.get('title') || 'Screenshot ' + new Date(created).toISOString().slice(0, 16).replace('T', ' '),
          )
          keys.store(req.headers.authorization, bearer || 'web', id, png.length + thumb.length, () => {
            library.upload()
            db.prepare('INSERT INTO shots VALUES(?,?,?,?,?,?,?,?,?,?)').run(
              id,
              name,
              created,
              expires,
              pass,
              info.width,
              info.height,
              png.length,
              png,
              thumb,
            )
            if (q.get('singleUse') === '1') library.update(id, { singleUse: true })
          })
          if (req.headers.accept === 'text/plain') return send(201, id, 'text/plain')
          return send(201, {
            id,
            url: origin + '/s/' + id,
            direct: q.get('singleUse') === '1' ? null : origin + '/i/' + id + '.png',
            expires,
          })
        } finally {
          inFlight--
        }
      }
      if (path === '/api/stats' && read) {
        if (!owner) fail(401, 'Sign in first.')
        purge()
        return ok(library.stats())
      }
      if (path === '/api/bulk' && method === 'POST') {
        if (!owner) fail(401, 'Sign in first.')
        const data = await json(req)
        if (!(sessions.get(sid) > Date.now())) fail(401, 'Sign in first.')
        if (data.action === 'download' && downloading) fail(429, 'Wait for the current archive to finish.')
        purge()
        const archive = library.bulk(data)
        if (!archive) return ok({ ok: true })
        downloading = true
        res.once('close', () => {
          downloading = false
        })
        res.writeHead(200, {
          'Content-Type': 'application/zip',
          'Content-Disposition': 'attachment; filename="Skrinsut.zip"',
        })
        for (const part of archive) res.write(part)
        return res.end()
      }
      if (path === '/api/images' && read) {
        if (!owner) fail(401, 'Sign in to see your screenshots.')
        purge()
        const offset = Math.max(0, parseInt(q.get('offset')) || 0)
        const filter = {
          favorites: ' AND favorite=1',
          single: ' AND single_use=1',
          locked: ' AND pass IS NOT NULL',
          expiring: ' AND expires IS NOT NULL',
        }[q.get('filter')]
        const collection = q.get('collection')
        const uploader = q.get('uploader')
        const where =
          ' FROM shots LEFT JOIN shot_uploads ON shot_uploads.shot=id LEFT JOIN shot_views ON shot_id=id LEFT JOIN organization ON organization.shot=id' +
          ' WHERE instr(lower(title),lower(?))>0' +
          (typeof filter === 'string' ? filter : '') +
          (collection ? ' AND collection=?' : '') +
          (uploader ? " AND coalesce(uploader,'legacy')=?" : '')
        const search = (q.get('q') || '').slice(0, 100)
        const args = [search, ...[collection, uploader].filter(Boolean)]
        const stats = db
          .prepare(
            'SELECT count(*) total,coalesce(sum(size),0) bytes,coalesce(sum(views),0) views ' +
              'FROM shots LEFT JOIN shot_views ON shot_id=id',
          )
          .get()
        const { count } = db.prepare('SELECT count(*) count' + where).get(...args)
        const images = db
          .prepare(
            'SELECT ' +
              fields +
              ",coalesce(uploader,'legacy') AS uploader,coalesce(views,0) AS views, coalesce(favorite,0) favorite, coalesce(collection,'') collection, coalesce(single_use,0) singleUse,consumed" +
              where +
              ' ORDER BY coalesce(favorite,0) DESC,created DESC,id LIMIT 30 OFFSET ?',
          )
          .all(...args, offset)
        const collections = db
          .prepare(
            "SELECT DISTINCT collection FROM organization WHERE collection<>'' ORDER BY collection COLLATE NOCASE",
          )
          .all()
          .map((r) => r.collection)
        return ok({ ...stats, count, images, collections, uploaders: keys.uploaders() })
      }
      const match = path.match(
        /^\/(s|i|thumb|api\/images|api\/view|api\/reveal|api\/unlock)\/([A-Za-z0-9_-]{24})(\.png)?$/,
      )
      if (!match || (match[1] === 'i') !== !!match[3]) fail(404, 'Not found.')
      const [, route, id] = match
      if ((route === 'api/images' || route === 'thumb') && !owner) fail(401, 'Sign in first.')
      // Read the request first so access, expiration and the counter update
      // are checked together without yielding to a concurrent edit or delete.
      const patch = method === 'PATCH' && route === 'api/images' ? await json(req) : null
      const password =
        patch?.password === undefined || patch.password === null ? null : await makePassword(patch.password)
      if (patch && !(sessions.get(sid) > Date.now())) fail(401, 'Sign in first.')
      const event = method === 'POST' && route === 'api/view' ? await json(req) : null
      const row = db
        .prepare('SELECT ' + fields + ',pass FROM shots WHERE id=? AND (expires IS NULL OR expires>?)')
        .get(id, Date.now())
      if (!row && route === 's' && read) return page('', 404)
      if (!row) fail(404, 'This link has expired or been deleted.')
      const { pass, ...item } = row
      const once = db.prepare('SELECT consumed FROM organization WHERE shot=? AND single_use=1').get(id)
      if (once && !owner && (once.consumed || route === 'i')) {
        if (route === 's' && read) return page('', 404)
        fail(404, 'This link is unavailable.')
      }
      if (once) item.singleUse = true
      if (pass || once || route === 'thumb') res.setHeader('Cross-Origin-Resource-Policy', 'same-origin')
      const grant = cookiePrefix + 'skr_' + id
      const [until, proof] = (cookies[grant] || '').split('.')
      const unlocked =
        owner || !pass || (Number(until) > Date.now() && safe(proof || '', sign(id + pass + until)))
      if (read && route === 's') {
        const meta =
          '<meta property="og:title" content="Shared screenshot - Skrinsut"><meta property="og:type" content="website">'
        return page(
          meta +
            (pass || once
              ? ''
              : '<meta property="og:image" content="' +
                origin +
                '/i/' +
                id +
                '.png"><meta name="twitter:card" content="summary_large_image">'),
        )
      }
      if (method === 'POST' && route === 'api/unlock' && pass) {
        throttle('share:' + id)
        const { password } = await json(req)
        const [salt, digest] = pass.split('.')
        if (
          typeof password !== 'string' ||
          password.length > 200 ||
          !safe(await passwordHash(password, salt), digest)
        )
          fail(403, 'Incorrect password.')
        const end = Date.now() + 3600000
        cookie(grant, end + '.' + sign(id + pass + end), 3600)
        return ok({ ok: true })
      }
      if (!unlocked) fail(403, 'Password required.')
      if (once && !owner) {
        if (route === 'api/reveal' && method === 'POST' && req.headers['x-skrinsut'] === '1') {
          return send(200, library.reveal(id), 'image/png')
        }
        if (route === 'api/view' && read)
          return ok({
            id,
            singleUse: true,
            reveal: true,
            w: item.w,
            h: item.h,
            size: item.size,
            locked: item.locked,
            title: 'One-time screenshot',
          })
        fail(405, 'Open this screenshot on its share page.')
      }
      if (route === 'api/view' && read) {
        if (method === 'GET' && !owner) item.viewToken = views.issue(id)
        return ok(item)
      }
      if (event) {
        if (!owner && views.consume(event.token, id)) library.transaction(() => library.view(id))
        return ok({ ok: true })
      }
      if (read && (route === 'i' || route === 'thumb')) {
        const preview = route === 'thumb'
        const data = db
          .prepare('SELECT ' + (preview ? 'thumb' : 'png') + ' AS image FROM shots WHERE id=?')
          .get(id)
        if (q.has('download'))
          res.setHeader('Content-Disposition', 'attachment; filename="Skrinsut-' + id + '.png"')
        return send(200, data.image, preview ? 'image/webp' : 'image/png')
      }
      if (route === 'api/images' && method === 'DELETE') {
        db.prepare('DELETE FROM shots WHERE id=?').run(id)
        return ok({ ok: true })
      }
      if (patch) {
        library.transaction(() => {
          library.update(id, patch)
          if (patch.title !== undefined || patch.expiry !== undefined || patch.password !== undefined) {
            db.prepare('UPDATE shots SET title=?,expires=?,pass=? WHERE id=?').run(
              title(patch.title ?? row.title),
              patch.expiry === undefined ? row.expires : expiry(patch.expiry),
              patch.password === undefined ? pass : password,
              id,
            )
          }
        })
        return ok({ ok: true })
      }
      fail(405, 'Method not allowed.')
    } catch (e) {
      if (!e.status) console.error('Request failed:', e.code || e.name)
      if (!res.headersSent)
        send(e.status || 500, { error: e.status ? e.message : 'The server could not finish that request.' })
      req.resume()
    }
  })
  server.on('close', () => {
    clearInterval(timer)
    db.close()
  })
  return {
    server,
    get config() {
      return keys.config('desktop', true)
    },
    loginLink: oneTime ? origin + '/#login=' + oneTime : origin,
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const local = process.argv.includes('--local')
  const port = local ? 47831 : Number(process.env.PORT || 47831)
  const origin = local ? 'http://127.0.0.1:47831' : process.env.PUBLIC_URL || 'http://127.0.0.1:' + port
  const dir = resolve(local ? join(root, 'data') : process.env.DATA_DIR || join(root, 'data'))
  const { server, config, loginLink } = createCloud({
    dir,
    origin,
    local,
    admin: local ? undefined : process.env.OWNER_KEY,
    upload: local ? undefined : process.env.UPLOAD_KEY,
    siteKey: local ? undefined : process.env.TURNSTILE_SITE_KEY,
    secretKey: local ? undefined : process.env.TURNSTILE_SECRET_KEY,
  })
  server.on('error', (e) => {
    console.error(
      e.code === 'EADDRINUSE' ? 'Port already in use. Check whether Skrinsut Cloud is running.' : e.message,
    )
    process.exitCode = 1
  })
  server.listen(port, local ? '127.0.0.1' : process.env.HOST || '127.0.0.1', () => {
    console.log('Skrinsut Cloud   ' + origin + '\nData directory   ' + dir + '\nStop with Ctrl+C.')
    if (local) {
      if (config && process.env.LOCALAPPDATA) {
        const folder = join(process.env.LOCALAPPDATA, 'Skrinsut')
        mkdirSync(folder, { recursive: true })
        const file = join(folder, 'cloud.ini')
        if (!existsSync(file)) writeFileSync(file, config, { mode: 0o600, flag: 'wx' })
        else if (readFileSync(file, 'utf8').trim() !== config.trim())
          console.log('Kept your existing desktop settings. Use Connect desktop to switch servers.')
      }
      console.log('Local links only work on this PC. Sign in again with data/owner.key.')
      if (process.platform === 'win32' && !process.argv.includes('--no-browser'))
        spawn(
          join(process.env.SystemRoot, 'System32', 'rundll32.exe'),
          ['url.dll,FileProtocolHandler', loginLink],
          {
            windowsHide: true,
            stdio: 'ignore',
          },
        ).unref()
    }
  })
  for (const event of ['SIGTERM', 'SIGINT']) process.once(event, () => server.close())
}
