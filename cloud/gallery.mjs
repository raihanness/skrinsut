import { statfsSync } from 'node:fs'
import { crc32 } from 'node:zlib'

// PNG files are already compressed. Store them directly, without temporary files.
function zip(rows) {
  const entries = [],
    directory = []
  let offset = 0
  for (const { id, png } of rows) {
    const name = Buffer.from('Skrinsut-' + id + '.png')
    const header = Buffer.alloc(30)
    header.writeUInt32LE(0x04034b50)
    header.writeUInt16LE(20, 4)
    header.writeUInt16LE(33, 12)
    header.writeUInt32LE(crc32(png), 14)
    header.writeUInt32LE(png.length, 18)
    header.writeUInt32LE(png.length, 22)
    header.writeUInt16LE(name.length, 26)
    const central = Buffer.alloc(46)
    central.writeUInt32LE(0x02014b50)
    central.writeUInt16LE(20, 4)
    header.copy(central, 6, 4)
    central.writeUInt32LE(offset, 42)
    directory.push(central, name)
    entries.push(header, name, png)
    offset += 30 + name.length + png.length
  }
  const end = Buffer.alloc(22)
  end.writeUInt32LE(0x06054b50)
  end.writeUInt16LE(rows.length, 8)
  end.writeUInt16LE(rows.length, 10)
  end.writeUInt32LE(
    directory.reduce((n, b) => n + b.length, 0),
    12,
  )
  end.writeUInt32LE(offset, 16)
  return [...entries, ...directory, end]
}

export function gallery(db, dir, fail, expiry) {
  db.exec('PRAGMA foreign_keys=ON')
  db.exec('BEGIN IMMEDIATE')
  try {
    db.exec(
      "CREATE TABLE IF NOT EXISTS organization(shot TEXT PRIMARY KEY REFERENCES shots(id) ON DELETE CASCADE, favorite INTEGER NOT NULL DEFAULT 0, collection TEXT NOT NULL DEFAULT '', single_use INTEGER NOT NULL DEFAULT 0, consumed INTEGER)",
    )
    db.exec('CREATE INDEX IF NOT EXISTS collections ON organization(collection)')
    if (!db.prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name='activity'").get()) {
      db.exec(
        'CREATE TABLE activity(day TEXT PRIMARY KEY,uploads INTEGER NOT NULL DEFAULT 0,views INTEGER NOT NULL DEFAULT 0)',
      )
      db.exec(
        "INSERT INTO activity(day,uploads) SELECT date(created/1000,'unixepoch'),count(*) FROM shots GROUP BY 1",
      )
    }
    db.exec('COMMIT')
  } catch (error) {
    db.exec('ROLLBACK')
    throw error
  }
  const addUpload = db.prepare(
    "INSERT INTO activity(day,uploads) VALUES(date('now'),1) ON CONFLICT(day) DO UPDATE SET uploads=uploads+1",
  )
  const addView = db.prepare(
    "INSERT INTO activity(day,views) VALUES(date('now'),1) ON CONFLICT(day) DO UPDATE SET views=views+1",
  )
  const record = db.prepare(
    'INSERT INTO shot_views(shot_id,views) VALUES(?,1) ON CONFLICT(shot_id) DO UPDATE SET views=views+1',
  )
  function transaction(fn) {
    db.exec('BEGIN IMMEDIATE')
    try {
      const value = fn()
      db.exec('COMMIT')
      return value
    } catch (error) {
      db.exec('ROLLBACK')
      throw error
    }
  }
  function view(id) {
    record.run(id)
    addView.run()
  }
  const claim = db.prepare(
    'UPDATE organization SET consumed=? WHERE shot=? AND single_use=1 AND consumed IS NULL',
  )
  function reveal(id) {
    return transaction(() => {
      const now = Date.now()
      if (!claim.run(now, id).changes) fail(404, 'This link is unavailable.')
      const row = db
        .prepare('SELECT png FROM shots WHERE id=? AND (expires IS NULL OR expires>?)')
        .get(id, now)
      if (!row) fail(404, 'This link has expired.')
      view(id)
      return row.png
    })
  }
  function update(id, data) {
    const { favorite, collection, singleUse } = data
    if (favorite === undefined && collection === undefined && singleUse === undefined) return
    db.prepare('INSERT OR IGNORE INTO organization(shot) VALUES(?)').run(id)
    if (favorite !== undefined) {
      if (typeof favorite !== 'boolean') fail(400, 'Invalid favorite.')
      db.prepare('UPDATE organization SET favorite=? WHERE shot=?').run(+favorite, id)
    }
    if (collection !== undefined) {
      if (typeof collection !== 'string' || collection.length > 60 || /[\x00-\x1f\x7f]/.test(collection))
        fail(400, 'Choose a collection name up to 60 characters.')
      db.prepare('UPDATE organization SET collection=? WHERE shot=?').run(collection.trim(), id)
    }
    if (singleUse !== undefined) {
      if (typeof singleUse !== 'boolean') fail(400, 'Invalid link setting.')
      // Editing a title cannot re-arm a consumed link.
      db.prepare('UPDATE organization SET single_use=?,consumed=NULL WHERE shot=? AND single_use<>?').run(
        +singleUse,
        id,
        +singleUse,
      )
    }
  }
  function bulk({ ids, action, value }) {
    if (
      !Array.isArray(ids) ||
      !ids.length ||
      ids.length > 100 ||
      new Set(ids).size !== ids.length ||
      ids.some((id) => typeof id !== 'string' || !/^[\w-]{24}$/.test(id))
    )
      fail(400, 'Select 1 to 100 screenshots.')
    const slots = ids.map(() => '?').join(',')
    return transaction(() => {
      const { count, total } = db
        .prepare('SELECT count(*) count,sum(size) total FROM shots WHERE id IN (' + slots + ')')
        .get(...ids)
      if (count !== ids.length) fail(409, 'A screenshot is no longer available. Refresh the gallery.')
      if (action === 'download') {
        if (total > 64 * 1024 * 1024) fail(413, 'Select up to 64 MiB per download.')
        return zip(db.prepare('SELECT id,png FROM shots WHERE id IN (' + slots + ')').all(...ids))
      }
      if (action === 'delete') db.prepare('DELETE FROM shots WHERE id IN (' + slots + ')').run(...ids)
      else if (action === 'expiry')
        db.prepare('UPDATE shots SET expires=? WHERE id IN (' + slots + ')').run(expiry(value), ...ids)
      else if ((action === 'collection' || action === 'favorite') && value !== undefined) {
        for (const id of ids) update(id, { [action]: value })
      } else fail(400, 'Unknown gallery action.')
    })
  }
  function stats() {
    const { bavail, bsize } = statfsSync(dir)
    const totals = db
      .prepare(
        'SELECT count(*) total,coalesce(sum(size),0) png,coalesce(sum(coalesce(bytes-size,length(thumb))),0) thumbnails FROM shots LEFT JOIN shot_uploads ON shot=id',
      )
      .get()
    const days = db.prepare("SELECT * FROM activity WHERE day>=date('now','-29 days') ORDER BY day").all()
    return { ...totals, free: bavail * bsize, days, today: new Date().toISOString().slice(0, 10) }
  }
  return { bulk, stats, update, transaction, reveal, view, upload: () => addUpload.run() }
}
