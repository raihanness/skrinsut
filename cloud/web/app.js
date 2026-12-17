const $ = (id) => document.getElementById(id)
const paths = {
  star: 'm12 3 2.9 5.9 6.5 1-4.7 4.6 1.1 6.5-5.8-3-5.8 3 1.1-6.5-4.7-4.6 6.5-1Z',
  chart: 'M4 4v16h16M9 15v-4m5 4V5m5 10V9',
  key: 'M14 13a6 6 0 1 0-3-3l-8 8v4h4v-3h3v-3l4-3M17 7h.01',
  plus: 'M5 12h14M12 5v14',
  desktop: 'M3 4h18v13H3zM12 17v4M8 21h8',
  exit: 'M10 4H4v16h6M9 12h12m-5-5 5 5-5 5',
  upload: 'M4 15v5h16v-5M12 16V3M6 9l6-6 6 6',
  link: 'M10 13a4.5 4.5 0 0 0 7 0l3-3a4.5 4.5 0 0 0-6-7l-2 2M14 11a4.5 4.5 0 0 0-7 0l-3 3a4.5 4.5 0 0 0 6 7l2-2',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  grid: 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  list: 'M4 5h1m4 0h11M4 12h1m4 0h11M4 19h1m4 0h11',
  folder: 'M2 5h8l3 3h9l-2 12H4zM4 12h16',
  lock: 'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 5v2',
  close: 'M6 6l12 12M6 18 18 6',
  arrow: 'M4 12h16m-7-7 7 7-7 7',
  back: 'M20 12H4m7 7-7-7 7-7',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
  eye: 'M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  download: 'M4 15v5h16v-5M12 3v12M6 9l6 6 6-6',
  trash: 'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
  edit: 'M4 16 16 4l4 4L8 20H4zM13 7l4 4',
  used: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M6 6l12 12',
  once: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M10.5 9.5 12.5 8v8',
}
const icon = (k) =>
  '<svg viewBox="0 0 24 24" stroke="currentColor" fill="none" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' +
  paths[k] +
  '"/></svg>'
document.querySelectorAll('[data-i]').forEach((i) => (i.innerHTML = icon(i.dataset.i)))
const shared = location.pathname.startsWith('/s/') ? location.pathname.slice(3) : null
const local = location.protocol === 'http:'
const ownerCheck = !!document.querySelector('meta[name="owner-check"]')
const viewLabel = (count) => count.toLocaleString() + (count === 1 ? ' view' : ' views')
const uploadLabel = (count) => count.toLocaleString() + (count === 1 ? ' upload' : ' uploads')
const share = (id) => location.origin + '/s/' + id
const direct = (id) => location.origin + '/i/' + id + '.png'
const size = (n) =>
  n >= 1073741824
    ? (n / 1073741824).toFixed(1) + ' GB'
    : n > 1048575
      ? (n / 1048576).toFixed(1) + ' MB'
      : Math.ceil(n / 1024) + ' KB'
const date = (n) => new Date(n).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
const relative = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' })
const capital = (s) => s.charAt(0).toLocaleUpperCase() + s.slice(1)
// Recent cards read as "5 minutes ago". Anything older than a week shows the date.
function ago(n) {
  const seconds = Math.round((Date.now() - n) / 1000)
  if (seconds < 60) return capital(relative.format(0, 'second'))
  if (seconds < 3600) return capital(relative.format(-Math.floor(seconds / 60), 'minute'))
  if (seconds < 86400) return capital(relative.format(-Math.floor(seconds / 3600), 'hour'))
  if (seconds < 604800) return capital(relative.format(-Math.floor(seconds / 86400), 'day'))
  return new Date(n).toLocaleDateString(undefined, { dateStyle: 'medium' })
}
const touch = matchMedia('(pointer: coarse)').matches
const seen = new Set()
const busy = (button, on) => {
  button.disabled = on
  if (on) button.setAttribute('aria-busy', 'true')
  else button.removeAttribute('aria-busy')
}
const expiryOptions =
  '<option value="never">Never</option><option value="hour">In 1 hour</option><option value="day">In 1 day</option><option value="week">In 7 days</option><option value="month">In 30 days</option>'
const modal = $('modal')
let timer,
  serial = 0,
  searchTimer,
  previous = ''
function toast(message) {
  const t = $('toast')
  ;(modal.open ? modal : document.body).append(t)
  t.textContent = message
  t.hidden = false
  clearTimeout(timer)
  timer = setTimeout(() => (t.hidden = true), 3600)
}
const guard =
  (fn) =>
  async (...args) => {
    try {
      await fn(...args)
    } catch (e) {
      toast(e.message)
    }
  }
async function api(path, method = 'GET', data) {
  const headers = { 'X-Skrinsut': '1' }
  let body
  if (data instanceof File) {
    body = data
    headers['Content-Type'] = data.type
  } else if (data) {
    body = JSON.stringify(data)
    headers['Content-Type'] = 'application/json'
  }
  const r = await fetch('/api/' + path, { headers, method, body })
  if (!r.ok) {
    const info = await r.json().catch(() => ({}))
    throw Object.assign(new Error(info.error || 'Request failed. Try again.'), { status: r.status })
  }
  if (path.startsWith('reveal/') || (path === 'bulk' && data?.action === 'download')) return r.blob()
  return path === 'connect' || path.endsWith('/config') ? r.blob() : r.json()
}
async function copy(text) {
  try {
    await navigator.clipboard.writeText(text)
    toast(
      text.startsWith('[') || text.startsWith('![')
        ? 'Markdown copied'
        : text.startsWith('#')
          ? text + ' copied'
          : local
            ? 'Local link copied (this PC only)'
            : 'Link copied',
    )
  } catch {
    prompt('Copy this value', text)
  }
}
function popup(html, wide = false) {
  $('body').innerHTML = html
  modal.classList.toggle('wide', wide)
  if (!modal.open) modal.showModal()
  else modal.scrollTop = 0
}
$('close').onclick = () => modal.close()
modal.onclose = () => {
  $('body').replaceChildren()
  $('toast').hidden = true
}
modal.onclick = (e) => {
  const r = modal.getBoundingClientRect()
  if (
    e.target === modal &&
    (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
  )
    modal.close()
}
function login() {
  if (ownerCheck && (!$('library').hidden || !$('keysPage').hidden)) {
    location.replace('/')
    return
  }
  previous = ''
  selectMode(false)
  $('collection').replaceChildren()
  $('stats').textContent = ''
  if (modal.open) modal.close()
  $('keysPage').hidden = true
  $('keyList').replaceChildren()
  $('uploader').replaceChildren()
  $('signin').hidden = false
  $('library').hidden = $('tools').hidden = $('foot').hidden = true
  $('items').replaceChildren()
  if (shared) {
    $('loginTitle').textContent = 'Protected screenshot'
    $('loginHelp').textContent = 'Enter the password from the person who shared this link.'
    $('keyLabel').textContent = 'Password'
    $('key').autocomplete = 'off'
    $('key').maxLength = 200
    $('hint').hidden = true
  } else if (!local) {
    $('hint').textContent = ownerCheck
      ? 'Verification is valid for one attempt within two minutes.'
      : 'Only the gallery owner can sign in.'
  }
  $('key').focus()
}
$('access').onsubmit = guard(async (e) => {
  e.preventDefault()
  const key = $('key').value
  $('key').value = ''
  if (shared) {
    await api('unlock/' + shared, 'POST', { password: key })
    await showShared()
  } else {
    const submit = e.currentTarget.querySelector('button')
    if (submit.disabled) return
    busy(submit, true)
    try {
      await api('login', 'POST', { key })
    } catch (err) {
      if (ownerCheck) {
        $('loginHelp').textContent = err.message
        $('key').disabled = $('key').hidden = $('keyLabel').hidden = $('hint').hidden = true
        submit.textContent = 'Verify again'
        submit.type = 'button'
        submit.onclick = () => location.replace('/')
        return
      }
      throw err
    } finally {
      busy(submit, false)
    }
    await load()
  }
})
$('logout').onclick = guard(async () => {
  await api('logout', 'POST')
  location.replace('/')
})
$('logoutAll').onclick = () => {
  popup(
    '<div class="pad"><h2>Sign out all browsers?</h2><p>This includes the current browser. You will need your owner key to sign in again. Upload keys and shared links will keep working.</p>' +
      '<div class="actions"><button id="keepSessions">Cancel</button><button id="endSessions" class="danger">Sign out everywhere</button></div></div>',
  )
  $('keepSessions').onclick = () => modal.close()
  $('endSessions').onclick = guard(async () => {
    await api('logout-all', 'POST')
    location.replace('/')
  })
}
$('connect').onclick = guard(async () => {
  const active = (await api('keys')).filter(activeKey)
  if (!active.length) {
    await showKeys()
    return toast('Create or enable an upload key first.')
  }
  popup(
    '<div class="pad"><h2>Connect desktop</h2><p>Upload directly from the Skrinsut capture toolbar.</p><ol><li>Download your settings file below.</li><li>Right-click the Skrinsut tray icon and choose <strong>Settings → Cloud → Import file</strong>.</li><li>Select the file and confirm the server address. Click <strong>Save</strong> and then <strong>OK</strong>. Press <kbd>Ctrl</kbd> <kbd>D</kbd> in a capture to upload.</li></ol><small>This file contains your private upload key. Delete the downloaded copy after importing.</small><div class="actions"><button class="primary" id="config">' +
      icon('download') +
      'Download settings</button></div></div>',
  )
  const choice = document.createElement('select')
  choice.id = 'connectionKey'
  choice.append(new Option('Choose an upload key', ''), ...active.map((k) => new Option(k.name, k.id)))
  choice.value = active.some((k) => k.id === 'desktop') ? 'desktop' : ''
  const label = document.createElement('label')
  label.htmlFor = choice.id
  label.textContent = 'Upload key'
  $('body').querySelector('ol').before(label, choice)
  $('config').disabled = !choice.value
  choice.onchange = () => ($('config').disabled = !choice.value)
  $('config').onclick = guard(() => downloadKey('keys/' + choice.value + '/config'))
})
async function downloadKey(path) {
  const url = URL.createObjectURL(await api(path, 'POST'))
  const a = document.createElement('a')
  a.href = url
  a.download = 'Cloud.skrinsut'
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 5000)
}
let names = new Map()
const chosen = new Set()
let selecting = false
function syncSelection() {
  $('selected').textContent = chosen.size + ' selected'
  for (const el of $('items').children) {
    el.classList.toggle('selected', chosen.has(el.dataset.id))
    el.querySelector('.check').checked = chosen.has(el.dataset.id)
  }
  for (const id of ['organize', 'expire', 'zip', 'removeBatch']) {
    const button = $(id)
    button.disabled = !chosen.size || button.hasAttribute('aria-busy')
  }
}
function selectMode(on) {
  selecting = on
  chosen.clear()
  $('select').textContent = on ? 'Done' : 'Select'
  $('select').setAttribute('aria-pressed', String(on))
  $('batch').hidden = !on
  $('items').classList.toggle('selecting', on)
  syncSelection()
}
$('select').onclick = () => selectMode(!selecting)
$('all').onclick = () => {
  const ids = [...$('items').children].map((el) => el.dataset.id).slice(0, 100)
  const clear = ids.every((id) => chosen.has(id))
  chosen.clear()
  if (!clear) ids.forEach((id) => chosen.add(id))
  if ($('items').children.length > 100 && !clear) toast('Selected the first 100 screenshots.')
  syncSelection()
}
function collections() {
  $('folders').replaceChildren(
    ...[...$('collection').options].slice(1).map((o) => new Option(o.text, o.value)),
  )
}
const collectionInput =
  '<label for="folder">Collection</label><input id="folder" placeholder="Type a name or leave blank to remove" maxlength="60" list="folders"><datalist id="folders"></datalist>'
function bulk(action) {
  const ids = [...chosen]
  const deleting = action === 'delete'
  const field = deleting
    ? '<p>This permanently removes the selected screenshots and their links.</p>'
    : action === 'expiry'
      ? '<label for="expiration">Expire links</label><select id="expiration">' + expiryOptions + '</select>'
      : collectionInput
  popup(
    '<form id="batchForm" class="pad"><h2>' +
      (deleting ? 'Delete ' : 'Update ') +
      ids.length +
      ' screenshot' +
      (ids.length === 1 ? '' : 's') +
      '</h2>' +
      field +
      '<div class="actions"><button type="button" id="cancelBatch">Cancel</button><button class="' +
      (deleting ? 'danger' : 'primary') +
      '">' +
      (deleting ? 'Delete permanently' : 'Apply') +
      '</button></div></form>',
  )
  if (action === 'collection') collections()
  $('cancelBatch').onclick = () => modal.close()
  $('batchForm').onsubmit = guard(async (e) => {
    e.preventDefault()
    const value = deleting ? undefined : $(action === 'expiry' ? 'expiration' : 'folder').value
    const submit = e.submitter
    if (submit) busy(submit, true)
    try {
      await api('bulk', 'POST', { action, ids, value })
      modal.close()
      selectMode(false)
      await load()
    } finally {
      if (submit) busy(submit, false)
    }
  })
}
$('organize').onclick = () => bulk('collection')
$('expire').onclick = () => bulk('expiry')
$('removeBatch').onclick = () => bulk('delete')
$('zip').onclick = guard(async () => {
  busy($('zip'), true)
  try {
    const blob = await api('bulk', 'POST', { action: 'download', ids: [...chosen] })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = 'Skrinsut.zip'
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 30000)
  } finally {
    $('zip').removeAttribute('aria-busy')
    syncSelection()
  }
})
$('activity').onclick = guard(async () => {
  const data = await api('stats')
  const days = Array.from({ length: 30 }, (_, i) => {
    const day = new Date(Date.parse(data.today) - (29 - i) * 86400000).toISOString().slice(0, 10)
    return data.days.find((d) => d.day === day) || { day, uploads: 0, views: 0 }
  })
  const total = (key) => days.reduce((n, d) => n + d[key], 0)
  popup(
    '<div class="pad activity"><h2>Storage and activity</h2><p>Current gallery</p><div id="capacity"></div><h3>Last 30 days (UTC)</h3><p id="totals"></p><div id="chart"></div><small>Uploads and share views per day. View history starts with Cloud 0.7.</small></div>',
  )
  for (const [label, value] of [
    ['Screenshots', data.total.toLocaleString()],
    ['PNG images', size(data.png)],
    ['Thumbnails', size(data.thumbnails)],
    ['Disk space available', size(data.free)],
  ]) {
    const row = document.createElement('div')
    const amount = document.createElement('strong')
    amount.textContent = value
    row.append(label, amount)
    $('capacity').append(row)
  }
  $('totals').textContent = uploadLabel(total('uploads')) + ', ' + viewLabel(total('views'))
  for (const key of ['uploads', 'views']) {
    const max = Math.max(1, ...days.map((d) => d[key]))
    const row = document.createElement('div')
    row.className = 'bars ' + key
    for (const d of days) {
      const bar = document.createElement('meter')
      bar.max = max
      bar.value = d[key]
      bar.title = d.day + ', ' + (key === 'uploads' ? uploadLabel(d.uploads) : viewLabel(d.views))
      bar.setAttribute('aria-label', bar.title)
      row.append(bar)
    }
    const label = document.createElement('small')
    label.textContent = key === 'views' ? 'Views' : 'Uploads'
    $('chart').append(label, row)
  }
})

function card(item) {
  const el = document.createElement('article')
  el.className = 'card'
  el.dataset.id = item.id
  el.innerHTML =
    '<button class="preview"><img loading="lazy" alt=""><span class="badge">' +
    (item.singleUse
      ? '<span class="once-icon">' +
        icon(item.consumed ? 'used' : 'once') +
        '</span><span class="badge-label">' +
        (item.consumed ? 'Used' : 'Once') +
        '</span>'
      : '') +
    (item.locked ? icon('lock') : '') +
    (item.expires ? icon('clock') : '') +
    '</span></button><div class="details"><button class="name"></button><div class="meta"><span class="meta-text"><span class="meta-date"></span><span class="meta-size"></span></span><button class="icon" aria-label="Copy share link" title="Copy share link">' +
    icon('link') +
    '</button></div></div>'
  const get = (s) => el.querySelector(s)
  const thumb = get('img')
  // Fade in a thumbnail the first time only, so background refreshes don't flicker.
  if (seen.has(item.id)) thumb.classList.add('loaded')
  thumb.onload = thumb.onerror = () => {
    seen.add(item.id)
    thumb.classList.add('loaded')
  }
  thumb.src = '/thumb/' + item.id
  const flags = [
    item.singleUse ? (item.consumed ? 'one-time link (used)' : 'one-time link') : '',
    item.locked ? 'password protected' : '',
    item.expires ? 'expires ' + date(item.expires) : '',
  ].filter(Boolean)
  get('.preview').setAttribute('aria-label', ['View ' + item.title, ...flags].join(', '))
  if (flags.length) get('.badge').title = capital(flags.join(', '))
  get('.name').textContent = item.title
  const check = document.createElement('input')
  check.type = 'checkbox'
  check.className = 'check'
  check.setAttribute('aria-label', 'Select ' + item.title)
  const favorite = document.createElement('button')
  favorite.className = 'favorite icon'
  favorite.innerHTML = icon('star')
  favorite.title = item.favorite ? 'Remove from favorites' : 'Add to favorites'
  favorite.setAttribute('aria-label', favorite.title)
  favorite.setAttribute('aria-pressed', String(!!item.favorite))
  favorite.onclick = guard(async () => {
    await api('images/' + item.id, 'PATCH', { favorite: !item.favorite })
    await load()
  })
  el.append(check, favorite)
  const toggle = () => {
    if (chosen.has(item.id)) chosen.delete(item.id)
    else if (chosen.size < 100) chosen.add(item.id)
    else toast('Select up to 100 screenshots at a time.')
    syncSelection()
  }
  check.onchange = toggle
  get('.name').onclick = get('.preview').onclick = () => (selecting ? toggle() : viewer(item))
  if (item.collection) get('.name').title = 'Collection: ' + item.collection
  get('.meta-date').textContent = ago(item.created)
  get('.meta-date').title = date(item.created)
  get('.meta-date').dataset.time = item.created
  get('.meta-size').textContent = size(item.size)
  const views = document.createElement('span')
  views.className = 'meta-views'
  views.title = views.ariaLabel = viewLabel(item.views)
  views.innerHTML = icon('eye')
  views.append(item.views.toLocaleString())
  get('.meta-text').append(views)
  get('.meta .icon').setAttribute('aria-label', 'Copy share link for ' + item.title)
  get('.meta .icon').onclick = () =>
    item.consumed ? toast('This one-time link was already used.') : copy(share(item.id))
  return el
}
async function load(more = false, background = false) {
  const n = ++serial
  const q = $('query').value.trim(),
    filter = $('filter').value
  const uploader = $('uploader').value
  const collection = $('collection').value
  const offset = more ? $('items').childElementCount : 0
  let result
  try {
    result = await api('images?' + new URLSearchParams({ q, filter, uploader, collection, offset }))
  } catch (e) {
    if (e.status === 401) return login()
    throw e
  }
  if (n !== serial) return
  const snapshot = JSON.stringify([q, filter, uploader, collection, result])
  if (background && (snapshot === previous || modal.open || selecting)) return
  if (!more && selecting) selectMode(false)
  previous = more ? '' : snapshot
  $('signin').hidden = true
  $('keysPage').hidden = true
  $('keysNav').hidden = false
  names = new Map(result.uploaders.map((k) => [k.id, k.name]))
  $('uploader').replaceChildren(
    new Option('All uploaders', ''),
    ...result.uploaders.map((k) => new Option(k.name, k.id)),
  )
  $('uploader').value = uploader
  $('collection').replaceChildren(
    new Option('All collections', ''),
    ...result.collections.map((name) => new Option(name, name)),
  )
  $('collection').value = collection
  if (collection && !result.collections.includes(collection)) return load()
  $('library').hidden = $('tools').hidden = $('foot').hidden = false
  $('location').textContent = local ? 'Local server (this PC only)' : location.host
  const { total, count, bytes, images, views } = result
  $('stats').textContent =
    total + ' image' + (total === 1 ? '' : 's') + ', ' + size(bytes) + ' in PNGs, ' + viewLabel(views)
  if (!more) $('items').replaceChildren()
  images.forEach((item) => $('items').append(card(item)))
  $('more').hidden = offset + images.length >= count
  $('empty').hidden = count > 0
  const filtered = collection || q || filter !== 'all' || uploader
  $('emptyTitle').textContent = filtered ? 'No screenshots found' : 'Drop your first screenshot'
  $('emptyHelp').hidden = !!filtered
  $('browse').innerHTML = filtered ? 'Clear filters' : icon('folder') + 'Choose images'
  $('browse').onclick = filtered
    ? () => {
        $('query').value = ''
        $('collection').value = ''
        $('filter').value = 'all'
        $('uploader').value = ''
        guard(load)()
      }
    : choose
}
$('more').onclick = guard(() => load(true))
$('query').oninput = () => {
  clearTimeout(searchTimer)
  searchTimer = setTimeout(guard(load), 180)
}
$('collection').onchange = guard(() => load())
$('filter').onchange = guard(() => load())
$('uploader').onchange = guard(() => load())
for (const k of ['grid', 'list'])
  $(k).onclick = () => {
    $('items').classList.toggle('list', k === 'list')
    for (const name of ['grid', 'list']) $(name).setAttribute('aria-pressed', String(name === k))
  }
function choose() {
  $('files').value = ''
  $('files').click()
}
$('upload').onclick = choose
$('files').onchange = (e) => prepare([...e.target.files])
const onceInput =
  '<label class="toggle"><input type="checkbox" id="once">One-time link</label><small>Anyone with access can reveal it once. Direct image links are disabled. You keep the original in your gallery.</small>'
function prepare(files) {
  if (!files.length || $('library').hidden || modal.open) return
  if (
    files.some(
      (f) => !['image/png', 'image/jpeg', 'image/webp'].includes(f.type) || f.size > 20 * 1024 * 1024,
    )
  )
    return toast('Choose PNG, JPEG or WebP files up to 20 MiB each.')
  popup(
    '<form id="send" class="pad"><h2>Upload images</h2><p id="filenames"></p><label for="expiration">Expire links</label><select id="expiration">' +
      expiryOptions +
      '</select>' +
      onceInput +
      '<p>Anyone with a link can view that image. You can set a password in Edit after uploading.</p><div class="actions"><button class="primary" id="sendBtn">' +
      icon('upload') +
      'Upload</button></div></form>',
  )
  $('filenames').textContent = files.length === 1 ? files[0].name : files.length + ' images'
  $('send').onsubmit = guard(async (e) => {
    e.preventDefault()
    const btn = $('sendBtn'),
      expiry = $('expiration').value,
      singleUse = $('once').checked ? '1' : '0'
    busy(btn, true)
    let last
    try {
      while (files.length) {
        btn.textContent = 'Uploading (' + files.length + ' left)'
        const file = files[0]
        last = await api(
          'images?' + new URLSearchParams({ title: file.name.replace(/\.[^.]+$/, ''), expiry, singleUse }),
          'POST',
          file,
        )
        files.shift()
      }
      $('query').value = ''
      $('collection').value = ''
      $('filter').value = 'all'
      $('uploader').value = ''
      modal.close()
      await load()
      toast('Upload complete')
    } finally {
      busy(btn, false)
      btn.textContent = 'Upload'
      if (files.length && last) await load()
    }
  })
}
document.ondragover = (e) => {
  e.preventDefault()
  if (!modal.open && !$('library').hidden) $('drop').hidden = false
}
document.ondragleave = (e) => {
  if (!e.relatedTarget) $('drop').hidden = true
}
document.ondrop = (e) => {
  e.preventDefault()
  $('drop').hidden = true
  prepare([...e.dataTransfer.files])
}
document.onpaste = (e) => {
  if (e.clipboardData.files.length) prepare([...e.clipboardData.files])
}
document.addEventListener('keydown', (e) => {
  const typing = e.target.closest?.('input, textarea, select, [contenteditable]')
  if (e.key !== '/' || typing || e.ctrlKey || e.metaKey || e.altKey) return
  if (modal.open || $('library').hidden) return
  e.preventDefault()
  $('query').focus()
})
function viewer(item, blobURL) {
  const html =
    '<div class="viewer"><img id="photo" alt="Screenshot"></div><div class="readout"><span class="readout-swatch"><canvas id="chip" width="16" height="16" hidden></canvas><span id="readHex" class="readout-hex"></span></span><span id="readRgba" class="readout-rgba"></span><span id="read" class="readout-hint"></span></div><div class="info"><div><h2 id="title"></h2><div id="info" class="info-meta"></div></div><div class="actions"><button id="link" class="primary">' +
    icon('link') +
    'Copy link</button><button id="direct">Direct PNG</button><button id="markdown">Markdown</button><a id="download" class="button icon" aria-label="Download PNG" title="Download PNG">' +
    icon('download') +
    '</a>' +
    (shared
      ? ''
      : '<button id="edit">' +
        icon('edit') +
        'Edit</button><button class="icon danger" id="delete" title="Delete" aria-label="Delete">' +
        icon('trash') +
        '</button>') +
    '</div></div>'
  if (shared) {
    $('shared').hidden = $('signin').hidden = true
    $('shared').className = 'box'
    $('shared').innerHTML = html
    $('shared').hidden = false
    // Keep private screenshot names out of browser history, even after unlocking.
    const title = item.singleUse ? 'One-time screenshot' : item.locked ? 'Protected screenshot' : item.title
    document.title = title + ' - Skrinsut'
  } else popup(html, true)
  $('read').textContent = touch
    ? 'Tap the image to copy a color'
    : 'Point at the image to inspect colors, click to copy HEX'
  $('title').textContent = item.title
  const parts = [
    [item.w + ' × ' + item.h, true],
    [size(item.size), true],
    !shared ? [viewLabel(item.views), true] : null,
    !shared && names.has(item.uploader) ? ['Uploaded by ' + names.get(item.uploader), false] : null,
    !shared && item.collection ? [item.collection, false] : null,
    item.singleUse ? [item.consumed ? 'Link used' : 'One-time link', false] : null,
    item.locked ? ['Password protected', false] : null,
    item.expires ? ['Expires ' + date(item.expires), false] : null,
  ].filter(Boolean)
  $('info').replaceChildren(
    ...parts.map(([text, numeric]) => {
      const span = document.createElement('span')
      if (numeric) span.className = 'numeric'
      span.textContent = text
      return span
    }),
  )
  const photo = $('photo')
  if (shared && item.viewToken) {
    photo.addEventListener(
      'load',
      () => {
        // Count successful viewer loads only. A counter failure never blocks viewing.
        api('view/' + item.id, 'POST', { token: item.viewToken }).catch(() => {})
      },
      { once: true },
    )
  }
  photo.src = blobURL || direct(item.id)
  photo.onerror = () => ($('read').textContent = 'Image unavailable, link may have expired')
  $('link').onclick = () => copy(share(item.id))
  $('direct').hidden = !!(item.locked || item.singleUse)
  $('markdown').hidden = !!(item.consumed || blobURL)
  $('link').hidden = !!(item.consumed || blobURL)
  $('markdown').onclick = () =>
    copy(
      item.locked || item.singleUse
        ? '[Screenshot](' + share(item.id) + ')'
        : '![Screenshot](' + direct(item.id) + ')',
    )
  $('direct').onclick = () => copy(direct(item.id))
  $('download').href = blobURL || direct(item.id) + '?download'
  $('download').download = 'Skrinsut.png'
  const chip = $('chip'),
    ctx = chip.getContext('2d', { willReadFrequently: true })
  function inspect(e) {
    if (!photo.naturalWidth) return
    const r = photo.getBoundingClientRect()
    const x = Math.min(item.w - 1, Math.max(0, Math.floor(((e.clientX - r.x) * item.w) / r.width)))
    const y = Math.min(item.h - 1, Math.max(0, Math.floor(((e.clientY - r.y) * item.h) / r.height)))
    ctx.clearRect(0, 0, 16, 16)
    ctx.imageSmoothingEnabled = false
    ctx.drawImage(photo, x, y, 1, 1, 0, 0, 16, 16)
    const [a, b, c, d] = ctx.getImageData(0, 0, 1, 1).data
    const hex =
      '#' +
      [a, b, c]
        .map((v) => v.toString(16).padStart(2, '0'))
        .join('')
        .toUpperCase()
    chip.hidden = false
    $('readHex').textContent = hex
    $('readRgba').textContent = 'rgba(' + [a, b, c, +(d / 255).toFixed(2)].join(', ') + ')'
    $('read').textContent = touch ? 'Tap another spot to copy its color' : 'Click to copy HEX'
    return hex
  }
  photo.onpointermove = inspect
  photo.onclick = (e) => {
    const hex = inspect(e)
    if (hex) copy(hex)
  }
  if (!shared) {
    $('edit').onclick = () => edit(item)
    $('delete').onclick = () => {
      popup(
        '<div class="pad"><h2>Delete this screenshot?</h2><p>The image and its links will stop working. This cannot be undone.</p><div class="actions"><button id="back">Cancel</button><button class="danger" id="confirm">Delete screenshot</button></div></div>',
      )
      $('back').onclick = () => viewer(item)
      $('confirm').onclick = guard(async () => {
        await api('images/' + item.id, 'DELETE')
        modal.close()
        await load()
        toast('Screenshot deleted')
      })
    }
  }
}
function edit(item) {
  popup(
    '<form class="pad" id="settings"><h2>Edit screenshot</h2><label for="rename">Title</label><input id="rename" maxlength="100" required>' +
      collectionInput +
      onceInput +
      '<label for="expiration">Expiration</label><select id="expiration"><option value="">Keep current setting</option>' +
      expiryOptions +
      '</select><label for="pass">Link password</label><input id="pass" type="password" minlength="8" maxlength="200" autocomplete="new-password" placeholder="At least 8 characters"><p id="pwhelp"></p><div class="actions"><button class="primary">Save changes</button>' +
      (item.locked ? '<button type="button" class="danger" id="remove">Remove password</button>' : '') +
      '</div></form>',
  )
  $('rename').value = item.title
  collections()
  $('folder').value = item.collection
  $('once').checked = !!item.singleUse
  if (item.consumed)
    $('once').parentElement.nextElementSibling.textContent =
      'Already used. Unchecking makes the original link reusable by anyone who has it and any required password.'
  $('pwhelp').textContent = item.locked
    ? 'Leave blank to keep the existing password.'
    : 'Leave blank to allow access by link.'
  let remove = false
  if (item.locked)
    $('remove').onclick = () => {
      remove = !remove
      $('pass').disabled = remove
      $('remove').textContent = remove ? 'Undo removal' : 'Remove password'
      $('pwhelp').textContent = remove
        ? 'After saving, anyone with the link can view this image.'
        : 'Leave blank to keep the existing password.'
    }
  $('settings').onsubmit = guard(async (e) => {
    e.preventDefault()
    await api('images/' + item.id, 'PATCH', {
      title: $('rename').value,
      collection: $('folder').value === item.collection ? undefined : $('folder').value,
      singleUse: $('once').checked === !!item.singleUse ? undefined : $('once').checked,
      expiry: $('expiration').value || undefined,
      password: remove ? null : $('pass').value || undefined,
    })
    modal.close()
    await load()
    toast('Changes saved')
  })
}
async function showShared() {
  try {
    const item = await api('view/' + shared)
    if (!item.reveal) return viewer(item)
    document.title = 'One-time screenshot - Skrinsut'
    $('signin').hidden = true
    $('shared').className = 'box login'
    $('shared').innerHTML =
      '<h1>One-time screenshot</h1><p>Reveal it once. After you open it, refreshing or reopening this link won’t show the screenshot again.</p><button id="reveal" class="primary">Reveal screenshot</button>'
    $('shared').hidden = false
    $('reveal').onclick = guard(async () => {
      busy($('reveal'), true)
      try {
        const data = await api('reveal/' + shared, 'POST', {})
        viewer(item, URL.createObjectURL(data))
      } catch (err) {
        $('shared').hidden = true
        $('missing').hidden = false
        throw err
      }
    })
  } catch (e) {
    if (e.status === 403) {
      document.title = 'Protected screenshot - Skrinsut'
      return login()
    }
    document.title = 'Link unavailable - Skrinsut'
    $('missing').hidden = false
    $('signin').hidden = true
  }
}
guard(async () => {
  if (shared) return showShared()
  if (local && !ownerCheck && location.hash.startsWith('#login=')) {
    const key = location.hash.slice(7)
    history.replaceState(null, '', '/')
    try {
      await api('login', 'POST', { key })
    } catch {
      toast('Sign in with your owner key.')
    }
  }
  await load()
})()
window.onfocus = () => {
  if (!selecting && !modal.open && !$('library').hidden && $('items').childElementCount <= 30) guard(load)()
}
// A desktop upload can finish just after the gallery regains focus.
setInterval(() => {
  if (!document.hidden)
    for (const el of document.querySelectorAll('.meta-date[data-time]')) {
      const label = ago(+el.dataset.time)
      if (el.textContent !== label) el.textContent = label
    }
  if (!document.hidden && !modal.open && !$('keysPage').hidden) showKeys(true).catch(() => {})
  if (
    !selecting &&
    !document.hidden &&
    !modal.open &&
    !$('library').hidden &&
    $('items').childElementCount <= 30
  ) {
    load(false, true).catch(() => {})
  }
}, 8000)

// Owner-only upload keys. Names and dates are always rendered as text.
const mib = 1024 * 1024
const activeKey = (key) => key.status === 'Active'
function keyRow(key) {
  const row = document.createElement('div')
  row.className = 'keyRow'
  row.innerHTML = `<div><strong></strong><small></small></div>
    <div class="total" data-label="Uploads"></div>
    <div data-label="Storage"><span></span><progress hidden></progress></div>
    <div class="last" data-label="Last used"></div>
    <div><span class="state"></span></div>
    <div class="row"><button class="icon saveKey" title="Download settings">${icon('download')}</button><button class="manage">Manage</button></div>`
  const get = (selector) => row.querySelector(selector)
  get('strong').textContent = key.name
  get('small').textContent = key.revoked
    ? 'Revoked ' + date(key.revoked)
    : key.expires
      ? (key.status === 'Expired' ? 'Expired ' : 'Expires ') + date(key.expires)
      : 'No expiration'
  get('.total').textContent = key.uploads.toLocaleString()
  get('[data-label="Storage"] span').textContent =
    size(key.used) + ' / ' + (key.quota ? size(key.quota) : 'Unlimited')
  if (key.quota) {
    const bar = get('progress')
    bar.max = key.quota
    bar.value = key.used
    bar.hidden = false
    bar.setAttribute('aria-label', 'Storage used by ' + key.name)
  }
  get('.last').textContent = key.lastUsed ? date(key.lastUsed) : 'Never'
  const state = get('.state')
  state.textContent = activeKey(key) && key.quota && key.used >= key.quota ? 'Full' : key.status
  state.classList.add(state.textContent.toLowerCase())
  const download = get('.saveKey')
  download.hidden = !activeKey(key)
  download.setAttribute('aria-label', 'Download settings for ' + key.name)
  download.onclick = guard(() => downloadKey('keys/' + key.id + '/config'))
  get('.manage').onclick = () => keyDialog(key)
  get('.manage').setAttribute('aria-label', 'Manage ' + key.name)
  return row
}
let keySnapshot = ''
async function showKeys(background = false) {
  clearTimeout(searchTimer)
  const n = ++serial
  selectMode(false)
  let keys
  try {
    keys = await api('keys')
  } catch (e) {
    if (e.status === 401) return login()
    throw e
  }
  if (n !== serial) return
  const snapshot = JSON.stringify(keys)
  if (background && (modal.open || keySnapshot === snapshot)) return
  keySnapshot = snapshot
  $('library').hidden = $('keysNav').hidden = true
  $('keysPage').hidden = false
  $('keyList').replaceChildren(...keys.map(keyRow))
  return keys
}
$('keysNav').onclick = guard(() => showKeys())
$('toGallery').onclick = guard(() => load())
$('newKey').onclick = () => keyDialog()
function localTime(ms) {
  if (!ms) return ''
  const d = new Date(ms)
  return new Date(ms - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16)
}
function keyDialog(key) {
  const path = key ? 'keys/' + key.id : 'keys'
  const canEdit = !key?.revoked
  popup(`<form class="pad" id="keyForm">
    <h2>${key ? 'Manage key' : 'Create upload key'}</h2>
    <p id="keyHelp"></p>
    <label for="keyName">Name</label>
    <input id="keyName" maxlength="50" placeholder="Person or device" required>
    <label for="keyQuota">Storage limit (MB)</label>
    <input id="keyQuota" type="number" min="0.01" max="10000000" step="0.01" placeholder="Unlimited">
    <label for="keyExpiry">Expiration (local time)</label>
    <input id="keyExpiry" type="datetime-local">
    <small>Leave either limit blank to skip it. Existing links keep their own expiration dates.</small>
    ${canEdit ? '<div class="actions"><button class="primary">' + (key ? 'Save changes' : 'Create key') + '</button></div>' : ''}
    </form>
    ${
      key
        ? `<div class="keyActions pad">
      ${activeKey(key) ? '<button id="keyDownload">' + icon('download') + 'Download settings</button>' : ''}
      <button id="byKey">View screenshots</button>
      ${
        canEdit
          ? `<button id="toggleKey">${key.disabled ? 'Enable' : 'Disable'}</button>
        <button id="rotateKey">Regenerate</button><button class="danger" id="revokeKey">Revoke</button>`
          : ''
      }
    </div>`
        : ''
    }`)
  $('keyHelp').textContent = key?.revoked
    ? 'This key was permanently revoked.'
    : key?.id === 'desktop'
      ? 'This is the key used by Connect desktop.'
      : 'Each settings file grants upload access only. Send it privately.'
  $('keyName').value = key?.name || ''
  $('keyQuota').value = key?.quota ? key.quota / mib : ''
  $('keyExpiry').value = localTime(key?.expires)
  if (!canEdit) for (const field of $('keyForm').querySelectorAll('input')) field.disabled = true
  else $('keyName').focus()
  async function apply(method, data, message, action = '', offerDownload = false) {
    const buttons = modal.querySelectorAll('button:not(#close)')
    for (const b of buttons) b.disabled = true
    try {
      const result = await api(path + action, method, data)
      const updated = (await showKeys())?.find((k) => k.id === result.id)
      if (!updated || !modal.open) return
      if (offerDownload && activeKey(updated)) {
        popup(
          `<div class="pad"><h2>Settings ready</h2><p id="recipient"></p><p>Import the file from the tray menu under Settings → Cloud → Import file. Anyone with the file can upload.</p><div class="actions"><button class="primary" id="readyDownload">${icon('download')}Download settings</button><button id="done">Done</button></div></div>`,
        )
        $('recipient').textContent = 'Send Cloud.skrinsut privately to ' + updated.name + '.'
        $('readyDownload').onclick = guard(() => downloadKey('keys/' + result.id + '/config'))
        $('done').onclick = () => modal.close()
      } else {
        modal.close()
        toast(message)
      }
    } finally {
      for (const b of buttons) b.disabled = false
    }
  }
  $('keyForm').onsubmit = guard(async (e) => {
    e.preventDefault()
    if (!canEdit) return
    const expires = $('keyExpiry').value
    await apply(
      key ? 'PATCH' : 'POST',
      {
        name: $('keyName').value.trim(),
        quota: $('keyQuota').value ? Math.round($('keyQuota').valueAsNumber * mib) : null,
        expires:
          expires === localTime(key?.expires)
            ? (key?.expires ?? null)
            : expires
              ? new Date(expires).getTime()
              : null,
      },
      'Key saved',
      '',
      !key,
    )
  })
  if (!key) return
  $('byKey').onclick = guard(async () => {
    modal.close()
    $('query').value = ''
    $('filter').value = 'all'
    $('collection').value = ''
    $('uploader').replaceChildren(new Option(key.name, key.id))
    await load()
  })
  if (!canEdit) return
  if (activeKey(key)) $('keyDownload').onclick = guard(() => downloadKey(path + '/config'))
  $('toggleKey').onclick = guard(() =>
    apply('PATCH', { disabled: !key.disabled }, key.disabled ? 'Key enabled' : 'Key disabled'),
  )
  function confirmAction(revoke) {
    const action = revoke ? 'Revoke' : 'Regenerate'
    popup(`<div class="pad"><h2 id="confirmName"></h2>
      <p>${revoke ? 'This permanently blocks uploads with this key. You cannot enable it again.' : 'The old settings file will stop working immediately. Import a new file on each device that uses this key.'} Existing screenshots and links will stay available.</p>
      <div class="actions"><button id="cancelKey">Cancel</button><button class="danger" id="confirmKey">${action} key</button></div></div>`)
    $('confirmName').textContent = action + ' "' + key.name + '"?'
    $('cancelKey').onclick = () => keyDialog(key)
    $('confirmKey').onclick = guard(() =>
      revoke
        ? apply('DELETE', null, 'Key revoked')
        : apply('POST', null, 'Key regenerated', '/regenerate', true),
    )
    $('cancelKey').focus()
  }
  $('rotateKey').onclick = () => confirmAction(false)
  $('revokeKey').onclick = () => confirmAction(true)
}
