import { createHmac, randomBytes, timingSafeEqual } from 'node:crypto'

const random = (n) => randomBytes(n).toString('base64url')
const status = (k) =>
  k.revoked
    ? 'Revoked'
    : k.expires && k.expires <= Date.now()
      ? 'Expired'
      : k.disabled
        ? 'Disabled'
        : 'Active'
const sources = [
  { id: 'web', name: 'Gallery' },
  { id: 'legacy', name: 'Earlier uploads' },
]

export function uploadKeys(db, ownerKey, original, origin, fail) {
  // Separate tables keep the previous release's ten-column INSERT compatible with rollback.
  db.exec(`
    PRAGMA foreign_keys=ON;
    CREATE TABLE IF NOT EXISTS upload_keys(
      id TEXT PRIMARY KEY, name TEXT NOT NULL COLLATE NOCASE UNIQUE, nonce TEXT,
      quota INTEGER, expires INTEGER, disabled INTEGER NOT NULL DEFAULT 0,
      revoked INTEGER, uploads INTEGER NOT NULL DEFAULT 0, lastUsed INTEGER
    );
    INSERT INTO upload_keys(id,name) SELECT 'desktop','My Desktop'
      WHERE NOT EXISTS(SELECT 1 FROM upload_keys WHERE id='desktop');
    CREATE TABLE IF NOT EXISTS shot_uploads(
      shot TEXT PRIMARY KEY REFERENCES shots(id) ON DELETE CASCADE, uploader TEXT NOT NULL, bytes INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS by_uploader ON shot_uploads(uploader,bytes);
  `)
  const find = db.prepare('SELECT * FROM upload_keys WHERE id=?')
  const get = (id) => {
    const k = find.get(id)
    if (!k) fail(404, 'Upload key not found.')
    return k
  }
  // A private, random nonce allows re-downloading a key without storing bearer tokens in SQLite.
  function token(k) {
    if (k.id === 'desktop' && !k.nonce) return original
    const mac = createHmac('sha256', ownerKey)
      .update('upload:' + k.id + ':' + k.nonce)
      .digest('base64url')
    return k.id + '_' + mac
  }
  function authenticate(auth) {
    if (!auth || !/^Bearer [\w-]{32,128}$/.test(auth)) return null
    const value = auth.slice(7)
    const id =
      value.length === original.length && timingSafeEqual(Buffer.from(value), Buffer.from(original))
        ? 'desktop'
        : value.slice(0, -44)
    const k = find.get(id)
    if (!k || status(k) !== 'Active') return null
    const expected = token(k)
    return value.length === expected.length && timingSafeEqual(Buffer.from(value), Buffer.from(expected))
      ? id
      : null
  }
  function config(id, optional = false) {
    const k = get(id)
    if (status(k) !== 'Active') {
      if (optional) return null
      fail(409, 'This upload key is inactive. Open Upload keys to manage access.')
    }
    return 'server=' + origin + '\ntoken=' + token(k) + '\nexpiry=never\n'
  }
  function list() {
    return db
      .prepare(
        `SELECT k.id,name,quota,expires,disabled,revoked,uploads,lastUsed,
        COALESCE(sum(bytes),0) AS used, count(shot) AS stored
      FROM upload_keys k LEFT JOIN shot_uploads ON uploader=k.id GROUP BY k.id ORDER BY k.rowid`,
      )
      .all()
      .map((k) => ({ ...k, status: status(k), disabled: !!k.disabled }))
  }
  const uploaders = () => [...sources, ...db.prepare('SELECT id,name FROM upload_keys ORDER BY rowid').all()]
  function save(id, data) {
    const k = id ? get(id) : {}
    if (k.revoked) fail(409, 'Revoked keys cannot be changed.')
    const name = typeof data.name === 'string' ? data.name.trim() : k.name
    if (
      (data.name !== undefined && typeof data.name !== 'string') ||
      !name ||
      name.length > 50 ||
      /[\x00-\x1f\x7f]/.test(name)
    )
      fail(400, 'Enter a name of 1 to 50 characters.')
    if (
      sources.some((s) => s.name.toLowerCase() === name.toLowerCase()) ||
      db.prepare('SELECT 1 FROM upload_keys WHERE name=? AND id<>?').get(name, id || '')
    )
      fail(409, 'Choose a different name. That one is already used.')
    const quota = data.quota === undefined ? (k.quota ?? null) : data.quota
    const expires = data.expires === undefined ? (k.expires ?? null) : data.expires
    if (quota !== null && (!Number.isSafeInteger(quota) || quota <= 0))
      fail(400, 'Enter a positive storage limit.')
    if (
      expires !== null &&
      (!Number.isSafeInteger(expires) ||
        expires > 8640000000000000 ||
        (expires !== k.expires && expires <= Date.now()))
    )
      fail(400, 'Choose a future expiration.')
    if (data.disabled !== undefined && typeof data.disabled !== 'boolean') fail(400, 'Invalid key status.')
    const disabled = Number(data.disabled ?? k.disabled ?? false)
    if (id)
      db.prepare('UPDATE upload_keys SET name=?, quota=?, expires=?, disabled=? WHERE id=?').run(
        name,
        quota,
        expires,
        disabled,
        id,
      )
    else {
      id = random(12)
      db.prepare('INSERT INTO upload_keys(id,name,nonce,quota,expires,disabled) VALUES(?,?,?,?,?,?)').run(
        id,
        name,
        random(32),
        quota,
        expires,
        disabled,
      )
    }
    return { id }
  }
  function change(id, action) {
    if (get(id).revoked) fail(409, 'This key has been revoked.')
    if (action === 'regenerate') db.prepare('UPDATE upload_keys SET nonce=? WHERE id=?').run(random(32), id)
    else if (action === 'revoke')
      db.prepare('UPDATE upload_keys SET revoked=?,nonce=NULL WHERE id=?').run(Date.now(), id)
    else fail(400, 'Unknown key action.')
    return { id }
  }
  function store(auth, uploader, shot, bytes, insert) {
    db.exec('BEGIN IMMEDIATE')
    try {
      const now = Date.now()
      if (uploader !== 'web') {
        // Recheck after reading and converting the image. Access or quota can change mid-upload.
        if (authenticate(auth) !== uploader) fail(401, 'This upload key is no longer active.')
        const { quota } = get(uploader)
        if (quota !== null) {
          db.prepare('DELETE FROM shots WHERE expires IS NOT NULL AND expires<=?').run(now)
          const { used } = db
            .prepare('SELECT coalesce(sum(bytes),0) AS used FROM shot_uploads WHERE uploader=?')
            .get(uploader)
          if (used + bytes > quota) fail(409, 'Storage limit reached. Contact the gallery owner.')
        }
        db.prepare('UPDATE upload_keys SET uploads=uploads+1,lastUsed=? WHERE id=?').run(now, uploader)
      }
      insert()
      db.prepare('INSERT INTO shot_uploads(shot,uploader,bytes) VALUES(?,?,?)').run(shot, uploader, bytes)
      db.exec('COMMIT')
    } catch (e) {
      if (db.isTransaction) db.exec('ROLLBACK')
      throw e
    }
  }
  return { authenticate, config, list, uploaders, save, change, store }
}
